//! 組み込みSFTPサーバー(`sftp` feature、既定オフ)。
//!
//! 固定IPを持たない自宅サーバー等でも、`open-web-server`プロセス自体が
//! SFTPサーバー機能を持つことで、外部の`sshd`/`vsftpd`等への依存を増やさず
//! 「単一バイナリで完結する」という既存の設計思想(`ddns.rs`/`acme.rs`と
//! 同じ)に合わせる。2026-12-11、`russh`+`russh-sftp`から依存なしの同期実装
//! `rstd-ssh`(aon-co-jp/RStd)のサーバー側(`rstd_ssh::server`)と SFTP v3
//! サーバー(`rstd_ssh::sftp_server`)へ置き換えた。接続ごとに OS スレッドで動く
//! (同時接続は`MAX_CONNECTIONS`まで)。鍵交換は mlkem768x25519-sha256 を最優先。
//!
//! # 有効化
//! `OPEN_WEB_SERVER_SFTP_BIND`(例: `0.0.0.0:2222`)を設定した場合のみ起動する
//! (未設定なら何もしない、既存のTLS/DDNSと同じ「オプトイン」設計)。
//!
//! # 認証
//! 公開鍵認証を基本とし、`OPEN_WEB_SERVER_SFTP_AUTHORIZED_KEYS_FILE`
//! (OpenSSH形式の`authorized_keys`)で許可鍵を管理する。パスワード認証は
//! セキュリティ上の既定オフとし、`OPEN_WEB_SERVER_SFTP_ALLOW_PASSWORD_AUTH=true`
//! + `OPEN_WEB_SERVER_SFTP_PASSWORD`で明示opt-inできる(平文比較ではなく
//! 定数時間比較、ただし公開鍵認証の方が強く推奨される)。
//!
//! # ルートディレクトリ・パストラバーサル対策
//! `OPEN_WEB_SERVER_SFTP_ROOT`(既定は `./sftp-root`)配下に閉じ込める。
//! `static_files.rs`の`canonicalize()` + `starts_with`パターンと同じ方針を
//! ここでも踏襲する(`resolve_within_root`参照)。

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use rstd_ssh::server::{self, AuthKey, Subsystem};
use rstd_ssh::sftp_server::SftpServer;
use rstd_ssh::PrivateKey;

/// 同時に処理するSSH接続数の上限(超えた接続はすぐ閉じる)。
const MAX_CONNECTIONS: usize = 32;

/// `authorized_keys`(OpenSSH形式)をパースして、許可された公開鍵の集合を返す。
/// 各行はコメント込みのフル行(`ssh-ed25519 AAAA... comment`)を許容する。
/// 対応する鍵は ssh-ed25519 と ssh-rsa(2048ビット以上、署名は rsa-sha2-256/512)。
pub fn load_authorized_keys(path: &Path) -> anyhow::Result<Vec<AuthKey>> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("failed to read authorized_keys file '{}': {e}", path.display()))?;
    let mut keys = Vec::new();
    for (lineno, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match AuthKey::from_openssh(line) {
            Ok(key) => keys.push(key),
            Err(e) => {
                tracing::warn!(lineno = lineno + 1, error = %e, "skipping unparsable authorized_keys line");
            }
        }
    }
    Ok(keys)
}

/// `OPEN_WEB_SERVER_SFTP_BIND` が設定されていればSFTPサーバーを起動する。
/// 未設定なら何もしない(既存のTLS/DDNSと同じ「オプトイン」設計)。
pub fn spawn_if_configured() {
    let Ok(bind_addr) = std::env::var("OPEN_WEB_SERVER_SFTP_BIND") else {
        return;
    };

    let root = std::env::var("OPEN_WEB_SERVER_SFTP_ROOT").unwrap_or_else(|_| "./sftp-root".to_string());
    let root = PathBuf::from(root);
    if let Err(e) = std::fs::create_dir_all(&root) {
        tracing::error!(error = %e, root = %root.display(), "failed to create SFTP root directory; SFTP server not started");
        return;
    }
    let root = match root.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(error = %e, "failed to canonicalize SFTP root; SFTP server not started");
            return;
        }
    };

    let authorized_keys = match std::env::var("OPEN_WEB_SERVER_SFTP_AUTHORIZED_KEYS_FILE") {
        Ok(path) => match load_authorized_keys(Path::new(&path)) {
            Ok(keys) => keys,
            Err(e) => {
                tracing::error!(error = %e, "failed to load authorized_keys; SFTP server not started");
                return;
            }
        },
        Err(_) => Vec::new(),
    };

    let allow_password = std::env::var("OPEN_WEB_SERVER_SFTP_ALLOW_PASSWORD_AUTH")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let password = std::env::var("OPEN_WEB_SERVER_SFTP_PASSWORD").ok();

    if authorized_keys.is_empty() && !(allow_password && password.is_some()) {
        tracing::warn!(
            "OPEN_WEB_SERVER_SFTP_BIND is set but no authorized_keys and no opted-in password are configured; \
             the SFTP server will start but no client will be able to authenticate"
        );
    }

    let host_key = match load_or_create_host_key(&host_key_path()) {
        Ok(k) => k,
        Err(e) => {
            tracing::error!(error = %e, "failed to load SFTP host key; SFTP server not started");
            return;
        }
    };
    let listener = match TcpListener::bind(&bind_addr) {
        Ok(l) => l,
        Err(e) => {
            tracing::error!(error = %e, %bind_addr, "failed to bind SFTP listener");
            return;
        }
    };
    let app = SftpApp { root, authorized_keys: Arc::new(authorized_keys), allow_password, password: Arc::new(password) };
    let mut config = server::Config::new(host_key);
    config.auth_rejection_time = std::time::Duration::from_secs(1);
    tracing::info!(%bind_addr, root = %app.root.display(), "open-web-server embedded SFTP server listening");
    std::thread::spawn(move || run(listener, config, app));
}

/// ホスト鍵の保存先(`OPEN_WEB_SERVER_SFTP_HOST_KEY_FILE`、既定`./sftp_host_key`)。
/// SFTPルート配下には置かない(クライアントから取得できてしまうため)。
fn host_key_path() -> PathBuf {
    PathBuf::from(std::env::var("OPEN_WEB_SERVER_SFTP_HOST_KEY_FILE").unwrap_or_else(|_| "./sftp_host_key".to_string()))
}

/// ホスト鍵をファイルから読む。無ければ生成して保存する。
/// 再起動のたびに鍵が変わると、クライアントに「ホスト鍵が変わった(中間者攻撃の恐れ)」
/// 警告が毎回出るため、永続化する。形式は openssh-key-v1(ssh-ed25519)で、
/// russh 版が保存した鍵もそのまま読める。
fn load_or_create_host_key(path: &Path) -> anyhow::Result<PrivateKey> {
    if path.exists() {
        let text = std::fs::read_to_string(path)?;
        return PrivateKey::from_openssh(text.trim()).map_err(|e| anyhow::anyhow!("failed to parse SFTP host key {}: {e}", path.display()));
    }
    let key = PrivateKey::generate_ed25519();
    let pem = key.to_openssh("open-web-server-sftp").map_err(|e| anyhow::anyhow!("failed to encode SFTP host key: {e}"))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, pem.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    tracing::info!(path = %path.display(), "generated and saved a new SFTP host key");
    Ok(key)
}

fn run(listener: TcpListener, config: server::Config, app: SftpApp) {
    let active = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            active.fetch_sub(1, Ordering::SeqCst);
            tracing::warn!("too many SFTP connections; dropping one");
            continue;
        }
        let peer = stream.peer_addr().ok();
        let (config, mut app, active) = (config.clone(), app.clone(), active.clone());
        std::thread::spawn(move || {
            match server::serve(&config, stream, &mut app) {
                Ok(user) => tracing::debug!(?peer, ?user, "SFTP connection closed"),
                Err(e) => tracing::debug!(?peer, error = %e, "SFTP connection ended with error"),
            }
            active.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

#[derive(Clone)]
struct SftpApp {
    root: PathBuf,
    authorized_keys: Arc<Vec<AuthKey>>,
    allow_password: bool,
    password: Arc<Option<String>>,
}

impl server::Handler for SftpApp {
    fn auth_publickey(&mut self, _user: &str, key: &AuthKey) -> bool {
        self.authorized_keys.iter().any(|allowed| allowed == key)
    }

    fn auth_password(&mut self, _user: &str, provided: &str) -> bool {
        self.allow_password && matches!(self.password.as_ref(), Some(expected) if subtle_eq(expected.as_bytes(), provided.as_bytes()))
    }

    fn subsystem(&mut self, _user: &str, name: &str) -> Option<Box<dyn Subsystem>> {
        if name != "sftp" {
            return None;
        }
        match SftpServer::new(&self.root) {
            Ok(s) => Some(Box::new(s)),
            Err(e) => {
                tracing::error!(error = %e, "SFTP root is not available");
                None
            }
        }
    }
}

/// 定数時間比較(既存の`open-web-server-wire::subtle`利用パターンに合わせ、
/// タイミング攻撃対策としてパスワード比較にも同種の防御を入れる)。
fn subtle_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstd_ssh::client::{self, KnownHostsHandler};
    use rstd_ssh::KnownHosts;

    #[test]
    fn subtle_eq_matches_equal_and_rejects_different() {
        assert!(subtle_eq(b"secret", b"secret"));
        assert!(!subtle_eq(b"secret", b"secrxt"));
        assert!(!subtle_eq(b"secret", b"short"));
    }

    #[test]
    fn spawn_if_configured_is_a_noop_without_env_var() {
        std::env::remove_var("OPEN_WEB_SERVER_SFTP_BIND");
        spawn_if_configured();
    }

    #[test]
    fn resolve_within_root_rejects_parent_traversal() {
        let tmp = std::env::temp_dir().join(format!("owsftp-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let root = tmp.canonicalize().unwrap();
        let sub = SftpServer::new(&root).unwrap();
        std::fs::write(root.join("ok.txt"), b"hello").unwrap();
        assert!(sub.resolve("ok.txt").is_ok());
        let escape_target = root.parent().unwrap().join("owsftp-escape-marker.txt");
        std::fs::write(&escape_target, b"leak").unwrap();
        assert!(sub.resolve("../owsftp-escape-marker.txt").is_err(), "path traversal outside SFTP root must be rejected");
        let _ = std::fs::remove_file(&escape_target);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn authorized_keys_lines_are_parsed_and_bad_lines_skipped() {
        let tmp = std::env::temp_dir().join(format!("owsftp-ak-{}", uuid::Uuid::new_v4()));
        let k = PrivateKey::generate_ed25519();
        std::fs::write(&tmp, format!("# c\n{} me@host\nnot-a-key\n\n", k.public_openssh())).unwrap();
        let keys = load_authorized_keys(&tmp).unwrap();
        assert_eq!(keys, vec![AuthKey::from_openssh(&k.public_openssh()).unwrap()]);
        let _ = std::fs::remove_file(&tmp);
    }

    /// エンドツーエンド: rstd-ssh のクライアントが実TCPループバック上でこのモジュールの
    /// サーバーへ接続し、公開鍵認証→mkdir→アップロード→一覧→ダウンロード→削除まで通す。
    #[test]
    fn real_sftp_client_roundtrip_over_loopback() {
        let tmp_root = std::env::temp_dir().join(format!("owsftp-e2e-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_root).unwrap();
        let root = tmp_root.canonicalize().unwrap();
        let client_key = PrivateKey::generate_ed25519();
        let host_key = PrivateKey::generate_ed25519();
        let host_pub = host_key.public_key().to_openssh();
        let app = SftpApp {
            root: root.clone(),
            authorized_keys: Arc::new(vec![AuthKey::from_openssh(&client_key.public_openssh()).unwrap()]),
            allow_password: false,
            password: Arc::new(None),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut config = server::Config::new(host_key);
        config.auth_rejection_time = std::time::Duration::from_millis(50);
        std::thread::spawn(move || run(listener, config, app));

        let kh = KnownHosts::parse(&format!("[127.0.0.1]:{port} {host_pub}\n"));
        let mut h = client::connect(Arc::new(client::Config::default()), ("127.0.0.1", port), KnownHostsHandler::new("127.0.0.1", port, kh)).unwrap();
        assert!(h.authenticate_publickey("sftp-e2e-test-user", &client_key).unwrap());
        let mut ch = h.channel_open_session().unwrap();
        ch.request_subsystem(true, "sftp").unwrap();
        let mut sftp = rstd_ssh::sftp::SftpSession::new(ch).unwrap();
        sftp.create_dir("uploads").unwrap();
        let payload = b"open-web-server embedded SFTP roundtrip test payload".to_vec();
        sftp.write("uploads/roundtrip.txt", &payload).unwrap();
        let names: Vec<String> = sftp.read_dir("uploads").unwrap().into_iter().map(|e| e.file_name).collect();
        assert!(names.contains(&"roundtrip.txt".to_string()), "{names:?}");
        assert_eq!(sftp.read("uploads/roundtrip.txt").unwrap(), payload);
        sftp.remove_file("uploads/roundtrip.txt").unwrap();
        assert!(!root.join("uploads/roundtrip.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
