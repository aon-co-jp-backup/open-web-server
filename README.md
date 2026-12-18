> Latest translations / 翻訳の最新版: [0-LATEST-TRANSLATIONS.md](0-LATEST-TRANSLATIONS.md)

# open-web-server

## 管理API・公開API: REST 全廃 → Connect(POST、RJSON)(2026-11-04)

旧 `GET/POST/PUT/DELETE /admin/...`・`/api/v1/...`・`/internal/db/state/...` はすべて削除した。呼び方は
`POST /open_web_server.admin.Admin/<Method>`(公開APIは `open_web_server.api.Api/<Method>`)、
`content-type: application/json`、本文は JSON オブジェクト(空でも可)。認証は従来どおり `x-admin-token` または
`Authorization: Bearer <KeyGuardianのキー>`。本文は RJSON の `parse_secure`(2MiB・深さ32・重複キー拒否)で検査する。
成功は常に 200(配列は `{"items":[…]}`、文字だけの応答は `{"message":"…"}`)、失敗は `{"code":"…","message":"…"}`。
旧パスパラメータ・クエリは本文のフィールドへ(`host`・`domain`・`base_domain`・`subdomain`・`path_prefix`・`target`・`key`・`commit_id`)。
実装は `crates/open-web-server-gateway/src/connect.rs`。REST のまま残すのは `/healthz`・`/healthz/ddns`・ACME チャレンジ・`/demo`・静的配信・テナントへの素通しのみ。

| 旧REST | Connect(`Admin/…`) | 本文の主なフィールド |
|---|---|---|
| POST/GET `/admin/tenants` | `AddTenant` / `ListTenants` | TenantConfig |
| PUT `/admin/tenants/:host` | `UpdateTenant` | `host` + TenantConfig |
| DELETE `/admin/tenants/:host[?path_prefix=]` | `RemoveTenant` | `host`, `path_prefix` |
| POST/DELETE `/admin/tenants/:host/tls` | `UpsertTenantTls` / `RemoveTenantTls` | `host`, `cert_pem`, `key_pem` |
| POST `/admin/tenants/:host/tls/acme` | `ObtainTenantTlsViaAcme`(acme) | `host`, `directory_url`, `contact_email` |
| POST/GET/DELETE `/admin/web-vhosts[...]` | `UpsertWebVhost` / `ListWebVhosts` / `RemoveWebVhost` / `ImportWebVhost` / `UpdateWebVhostCompatMode` | `host` ほか |
| POST/GET/DELETE `/admin/redirects[...]` | `UpsertRedirect` / `ListRedirects` / `RemoveRedirect` | `host` |
| GET/POST `/admin/power-profile` | `GetPowerProfile` / `SetPowerProfile` | `profiles` |
| GET/POST `/admin/auto-update` | `GetAutoUpdate` / `SetAutoUpdate`(auto-update) | `enabled` |
| GET `/admin/watchdog/status`・`expectations`、POST `.../expectations/:host` | `GetWatchdogStatus` / `ListWatchdogExpectations` / `SetWatchdogExpectations` | `host`, `expected_substrings` |
| POST/GET/DELETE `/admin/keys[...]` | `IssueKey` / `KeyStatus` / `RevokeKey` | `owner` |
| `/admin/2fa/*`・`/admin/login/*` | `Enroll2fa` / `Confirm2fa` / `Verify2fa` / `RequestLoginOtp` / `VerifyLogin`(admin-2fa) | 従来どおり |
| `/admin/disaster-email-backup[/verify]` | `SetDisasterEmailBackup` / `VerifyDisasterEmailBackup` | 従来どおり |
| GET `/admin/sftp/connection-info[?host=]` | `GetSftpConnectionInfo` | `host`(任意) |
| POST/GET/DELETE `/admin/ddns/...` | `SetupFreeDomain` / `ListFreeDomains` / `RemoveFreeDomain` | `domain`, `token` |
| POST/GET/DELETE `/admin/custom-domain/ipv6-auto-update[...]` | `SetupIpv6AutoUpdate` / `ListIpv6AutoUpdate` / `RemoveIpv6AutoUpdate` | `base_domain`, `subdomain` |
| GET `/internal/db/state/:target/:key/at/:commit_id` | `GetStateAtCommit` | `target`, `key`, `commit_id` |
| POST `/api/v1/items/grant`・`/transactions/charge` | `Api/GrantItem` / `Api/Charge`(`Idempotency-Key` ヘッダ必須) | 従来どおり |

呼び出し元: 証明書更新フック `scripts/certbot-deploy-hook-open-web-server.sh`(VPS では `/etc/letsencrypt/renewal-hooks/deploy/50-open-web-server.sh`)、
Android `DdnsSetupActivity.kt`、`open-easy-web`(`src/api_free_domain.rs`・`server/src/appserver_registration.rs`)を Connect へ移行済み。
`admin-2fa-hardening` ブランチ(未マージ)は `tenants.rs`・`tls.rs`・`lib.rs` のルートと認証、上記フックを変更しているため、マージ時に衝突する(`x-tls-token` と `/admin/2fa/reset` は未取り込み)。
**本文中の旧REST名(`POST /admin/tenants` 等)の記述は、上の対応表で読み替えること。**

**検証結果と本番反映(2026-11-05)**: `cargo test --workspace`(`--test-threads=1`)全通過、実サーバーへ curl で全メソッド(401/400/重複キー400/200、旧REST 404)、
open-easy-web の画面(WASM)をローカルで起動し、ビルトインブラウザで「無料ドメイン」パネルの一覧・SFTP情報・登録ボタンを実操作して、
OPTIONS(204)→ POST `Admin/ListFreeDomains`・`Admin/GetSftpConnectionInfo`・`Admin/SetupFreeDomain` が通ることをネットワークログで確認(登録は `ddns` feature 無しのビルドのため設計どおり 503)。
本番(VPS)へは別ポートの試験起動→入れ替え→自動ロールバック付きで反映済み(glibc 2.39 以下、`--features fastcgi-client,domain-watchdog`、本番は従来から `ddns` 無し)。
証明書更新フック(`/etc/letsencrypt/renewal-hooks/deploy/50-open-web-server.sh`)も同時に Connect 版へ差し替えた。退避: `*.before-connect-20261105084151`。
確認済み(追補): `ddns` 付きビルドで画面から登録→一覧→削除(`Admin/RemoveFreeDomain` 200)を実操作、更新フックは VPS 上で手動実行して `UpsertTenantTls` が 200 で反映されることを確認。未確認: 証明書の実更新(certbot が実際に呼ぶ瞬間)、Android/iOS の実機。

**管理者の認証強化(admin-2fa-hardening)を Connect 版 main へ統合・本番反映(2026-11-06)**:
- 経路別の資格: `UpsertTenantTls`/`RemoveTenantTls`/`ObtainTenantTlsViaAcme` だけ `x-tls-token`(`OPEN_WEB_SERVER_TLS_TOKEN`、ループバック限定)を受ける。誤った TLS トークンは静的トークンにフォールバックしない。TLS トークンは他のメソッドでは使えない。
- 静的トークンは fail-closed: `OPEN_WEB_SERVER_ADMIN_TOKEN` 未設定なら管理APIは 503(開発用に `OPEN_WEB_SERVER_ADMIN_INSECURE_DEV=true`)。`OPEN_WEB_SERVER_ADMIN_STATIC_TOKEN_MODE` は `any`(既定)/`loopback`/`off`。本番の `/etc/open-web-server/admin.env` には `ADMIN_TOKEN`・`TLS_TOKEN`・SMTP・`KEY_STORE_PATH` が設定済みで、既定の `any` のため従来の呼び出しは変わらない。
- 2FA: `Admin/Reset2fa`(静的トークン+ループバック)、ログインキーTTL 2時間、`RequestLoginOtp`/`VerifyLogin` のレート制限、**失敗した検証はそのメールOTPを失効させる**(請求し直す)、**同じ30秒ステップの TOTP は再利用不可**(確認直後のログインは次のステップまで待つ)、2FAストアは 0600。
- 本番機能セットは `admin-2fa,domain-watchdog,fastcgi-client,ddns,sftp`(`.github/workflows/prod-build.yml`)。VPS は 2026-11-06 に glibc 2.39 のこのビルドへ入れ替え済み(退避: `open-web-server.before-connect-20261106111238`)。
- 統合で見つけた不具合: マージ後の証明書フックが変数展開を失って壊れていた(`if [ -n "" ]`)ため、配備スクリプトの自動検査で自動ロールバックされ、修正後に再配備した(本番は一度も止まっていない)。
- 手元の `F:\open-web-server` は `main-connect`(`origin/main` 追従)へ切り替えた。`admin-2fa-hardening` ブランチは main に含まれており、削除していない。

> 📌 **更新(2026-08-25): セキュリティ監査で`russh`/`h2`の既知脆弱性を
> 修正**。組み込みSFTPサーバー(`sftp`feature、既定オフ)が使う
> `russh`にHigh(CVSS 7.5)の脆弱性2件があり、0.63.1へアップグレード
> して修正しました(サーバー側APIの破壊的変更に追従、実SSH/SFTP
> クライアントによるE2Eテストで非回帰を確認)。`h2`のDoS脆弱性も
> 修正済み。詳細は[CLAUDE.md](CLAUDE.md)参照。

> 📌 保留タスク(2026-08-06): 東芝SBM・DeepSeek技術の組み込み構想あり。詳細は[CLAUDE.md](CLAUDE.md)参照。

**Rust + tokio/hyper 自前実装 Web サーバー — 課金アイテム・金融データを「消失させない」ために設計**

3D オンラインゲームの課金アイテム購入やクレジットカード決済のような、
ミッションクリティカルな 24/7/365 ワークロード向けの Web サーバーです。
`open-runo`(Federation Gateway)・`aruaru-db`(分散 Git-on-SQL DB)と
4 層防御通信で連携し、再送・プロセス再起動・ネットワーク瞬断があっても
二重課金やデータ消失が起きない設計になっています。

> 補足: ルーティング/ハンドラの API 形状は元の Poem 実装と互換性を保っていますが、
> パッケージとしては Poem に**依存しません**(2026-07-10 に tokio/hyper 直接実装へ移行済み)。

## 命名・関連リポジトリとの位置付け

**`open-web-server`** という名称は、ユーザーによって命名されました。
本リポジトリはクライアント向けの入口(REST API、冪等 WAL 先行書き込み)を
担当し、`open-runo`(または `poem-cosmo-tauri`、Federation Gateway)経由で
`aruaru-db`(分散 Git-on-SQL データベース)へ課金・金融データの確定を
届けます。

**`aruaru-server`** は `aruaru-db` リポジトリ内の実行バイナリクレート
(`aruaru-db/crates/aruaru-server`、PostgreSQL ワイヤプロトコル互換の
pgwire サーバー本体)で、こちらは開発の過程で Claude が名付けたもの
です。`aruaru-db` という分散データベースそのもののエンジン部分
(`aruaru-query`・`aruaru-wire`・`aruaru-dist` 等)を1つの起動可能な
サーバーとしてまとめた、`aruaru-db` エコシステムの「本体」に相当します
——`open-web-server`/`open-runo`/`poem-cosmo-tauri` から見ると、これら
すべてが最終的にデータを預ける先の永続化層です。

**別リポジトリとして切り出す必要はありません**——`aruaru-server` は
既に `aruaru-db` という単一の Cargo workspace 内の1クレート
(`[[bin]] name = "aruaru-server"`)として実装されており、`aruaru-query`
(SQL エンジン)・`aruaru-wire`(pgwire プロトコル)・`aruaru-dist`
(Raft分散合意)等、密結合した他クレートと同じ workspace で一緒に
ビルド・バージョン管理される設計になっています。分離すると、これらの
内部APIをクレート境界を越えて公開・安定化する必要が生じ、開発上の
メリットなくコストだけが増えます。

📖 詳細: [日本語](README-Japan.md) / [English](README-English.md) /
[中文](README-Chinese.md) / [한국어](README-Korea.md) / [Español](README-Spain.md) /
[Français](README-France.md) / [Deutsch](README-Germany.md) / [Italiano](README-Italy.md) /
[Русский](README-Russia.md) / [العربية](README-Arabic.md)

## 6 本柱

1. **4 層防御通信**(`open-web-server-wire`) — TLS 1.3 + HKDF 相互認証 + ChaCha20-Poly1305 + seq/timestamp リプレイ対策
2. **消失しない書き込み**(`open-web-server-ledger`) — Idempotency-Key 必須の WAL 先行書き込み + 3 ホップコミット
3. **open-runo / aruaru-db との密結合** — `Client → open-web-server → open-runo → aruaru-db`
4. **OpenTelemetry トレーシング**(`open-web-server-gateway`) — 各ハンドラのスパンを OTLP または標準出力へエクスポート(詳細は [README-Japan.md](README-Japan.md#4-opentelemetry-によるトレーシング-open-web-server-gatewaytelemetry))
5. **UDP-IP 冗長経路**(`open-web-server-wire::udp_channel`, 2026-07-11) — TCP経由の権威コミットと並行して、暗号化+HMAC付きのUDP即時通知をベストエフォートで送出(再送なし・第一実装。詳細は [README-Japan.md](README-Japan.md#5-udp-ip-冗長経路-open-web-server-wireudp_channel-2026-07-11))
6. **目標アーキテクチャ: 通信層・DB書き込みの四重化**(2026-07-13更新) — 課金/金融/証券/クレジットカードデータをネットワーク上で失わないため、通信層は TCP-IP・UDP-IP・QUIC・MPTCP/SCTP相当の4方式、DB書き込みは PostgreSQL(ACID)・aruaru-db・マルチリージョン同期レプリケーション・独立監査ログの4系統を目標とする。**通信層4方式・DB書き込み4系統とも実装完了**: ①TCP-IP・②UDP-IP(既存)、③QUIC(`quic_channel`, `quinn`ベース、実TLS1.3+実UDPソケットで検証)、④MPTCP/SCTP代替(Windowsにはカーネル実装が無いため`aggligator`クレートによるユーザー空間代替、その旨明記の上で実ループバック検証済み)。①PostgreSQL WAL(`sqlx`ベース、ライブ接続はサンドボックスに無く未検証)、②aruaru-db×ZFSスナップショット連携(aruaru-db側で実装、実RAID-Z2プールで検証済み)、③マルチリージョン同期レプリケーション(`multi_region::MultiRegionReplicator`, 実SQLite2系統への同期書き込み+障害ポリシー選択、実I/Oで検証済み)、④独立監査ログ(`audit_log::FileAuditLog`, 実ファイルI/Oで検証済み)。残るは VersionLessAPI+Git版管理ハイブリッドの読み出し側クエリAPI(open-runoとの連携が必要)のみ(詳細は [README-Japan.md](README-Japan.md#6-目標アーキテクチャ-通信層dbの四重化) と [CLAUDE.md](CLAUDE.md#拡張要件2026-07-11ユーザー指示目標アーキテクチャ実装は段階的に))。
7. **静的ファイル + PHP配信**(`static_files`/`php_server`/`web_vhost`, 2026-07-20) — Apache+Nginxハイブリッド配信エンジンへの第一歩。ホスト名ごとにdocrootを割り当て、静的アセットは直接配信(パストラバーサル対策込み)、それ以外は`php -S`サブプロセスへのリバースプロキシで処理する。実際に`audiocafe.tokyo`(既存PHPサイト)を配信して検証済み(詳細は[README-Japan.md](README-Japan.md#7-静的ファイル--php配信apachenginxハイブリッド配信エンジンへの第一歩2026-07-20)参照)。
8. **IOWN/APN×Smart-TCPハイブリッド適応制御 + 圧縮/暗号化のハードウェアアクセラレータ抽象化**(2026-07-23) — [`RS-SmartTCP`](https://github.com/aon-co-jp/RS-SmartTCP)がRFC 6298/9002準拠のSRTT/RTTVAR EWMAで実測RTT/ジッターからネットワーク品質を判定し、IOWN/APNのような光ネットワーク級を検知した際にリトライ間隔等を積極化する(**正直な開示**: IOWN/APN自体はNTTが構築する物理telecom基盤であり本クレートが「実装」する対象ではない)。`open-web-server-wire::accel`は圧縮+暗号化をCPU(実装済み)/GPU/NPU/専用ハードウェアアクセラレータ(未実装の拡張点、安全にCPUへフォールバック)で切り替え可能にする抽象化。
9. **組み込みSFTPサーバー + UPnP自動ポート開放**(`sftp`/`upnp` feature、2026-07-23) — 固定IPを持たない自宅サーバー等でも外部の`sshd`に頼らずSFTP接続を受けられる(`russh`/`russh-sftp`、公開鍵認証・パストラバーサル対策込み)。UPnP IGD(`igd-next`)によるポート自動開放は明示opt-in(`OPEN_WEB_SERVER_UPNP_AUTO_FORWARD=true`)の補助機能で、失敗してもSFTPサーバー起動はブロックしない。`Connect Admin/GetSftpConnectionInfo`で接続情報(ホスト・ポート・接続コマンド例)を1回のAPI呼び出しで確認できる。実SFTPクライアントでのmkdir/アップロード/一覧取得/ダウンロード/削除の往復まで実証済み(詳細は[PORTING.md §4.8](PORTING.md#48-組み込みsftpサーバー--upnp自動ポート開放2026-07-23新設任意)、[CLAUDE.md](CLAUDE.md)の同日HANDOFF参照)。
10. **無料DDNS(DuckDNS)自動ドメイン取得〜自動更新、最大20ドメイン対応**(`ddns` feature、2026-07-23) — 固定IPを持たない環境向けに、無料で・有効期限切れの心配無く使えるサブドメイン(DuckDNS、No-IPと異なり30日ごとの手動確認が不要)を`OPEN_WEB_SERVER_DUCKDNS_DOMAIN`/`OPEN_WEB_SERVER_DUCKDNS_TOKEN`の2環境変数だけで自動取得・自動更新する(`free_domain.rs`)。1インスタンスにつき最大20ドメインまで動的登録・自動更新でき(`tenant_router::TenantRegistry`と同じ`RwLock<HashMap<..>>`パターン、21件目以降は明示的な400エラーで拒否)、管理API`Connect Admin/SetupFreeDomain`(複数回呼べば追加登録)・`Connect Admin/ListFreeDomains`(一覧+残り枠)・`Connect Admin/RemoveFreeDomain`(削除)で運用する。`Connect Admin/GetSftpConnectionInfo`は生IPよりDuckDNSホスト名を優先して返し(`?host=`で複数ドメインから選択可)、「一度設定すれば変わらない」SFTP接続コマンドが得られる。**正直な開示**: DuckDNSアカウント自体の取得(トークン発行)はユーザー自身のOAuthログインが必要で自動化しない。**2026-07-23、実DuckDNSエンドポイント(`https://www.duckdns.org/update`)へダミーの無効トークンで実接続検証済み**: `HTTP 200`+プレーンテキストボディ`KO`(無効トークン時)が実際に返ることを確認し、`update_duckdns()`の`body.trim_start().starts_with("OK")`判定ロジックが実際のDuckDNS応答形式と一致していることを裏取りできた(実DuckDNSアカウント作成・有効トークンでの成功系E2Eは今回も未実施、ユーザー自身の作業として残る)。`open-easy-web`側に対応する一覧+追加フォーム形式のウィザードUIも追加済み(詳細は[PORTING.md §4.9](PORTING.md#49-無料ddnsduckdns自動ドメイン取得自動更新2026-07-23新設ddns-feature配下)、[CLAUDE.md](CLAUDE.md)の同日HANDOFF参照)。
11. **CORS対応**(`middleware::cors`、2026-07-23、既定無効・オプトイン) — `open-easy-web`のドメイン設定ウィザード(別オリジンのブラウザ上WASM)が管理API(`/admin/*`)を`fetch()`で叩けるようにする。`OPEN_WEB_SERVER_CORS_ALLOWED_ORIGINS`(カンマ区切り)未設定時はCORSヘッダーを一切付与せず既存動作を完全維持。設定時のみ、許可オリジンからの通常リクエストへ`Access-Control-Allow-Origin`等を付与し、`OPTIONS`プリフライトを`dispatch`より先に`204`で処理する(`x-admin-token`を含む`Access-Control-Allow-Headers`)。実HTTP経由の統合テスト2件(許可/拒否オリジンでのヘッダー有無、プリフライト応答)で検証済み。
12. **Android版(3電源プロファイル対応、実エミュレータで`/healthz`応答を実証済み)**(2026-07-23〜24) — `android/`配下にKotlin製の単一Activityシェルを新設。`cargo ndk`でクロスビルドした`open-web-server`実行ファイル(`arm64-v8a`/`x86_64`両ABI)を`libopenwebserver.so`としてリネームし`jniLibs/`に同梱、`nativeLibraryDir`(W^X制約下でも実行可能な領域、`useLegacyPackaging=true`で明示的に展開させる)から`ProcessBuilder`で起動し、起動後に自分自身へ`GET /healthz`を投げて応答を確認する構成。**3電源プロファイル(🔋省電力/⚖️通常/🔌常時電源接続)を実装**——`ProfileSelectActivity`(起動時選択画面)+ホーム画面上の専用アイコン3種(`activity-alias`、色分け+ラベル文字列でプロファイル名を明示)、常時電源接続のみ`PARTIAL_WAKE_LOCK`を保持。open-easy-webウィザードへのワンタップ導線ボタンも追加。**実エミュレータ(`Pixel_9_Pro`)への`adb install`→起動→実際に`GET /healthz -> 200 "ok"`が返ることをスクリーンショットで確認済み**(adbの`unauthorized`問題は、GUI操作可能なセッションでウィンドウ付きエミュレータを完全ブートまで待つことで解消)。フォアグラウンドサービス化・APK署名/配布・実機(物理端末)での確認は今回のスコープ外(詳細・検証結果・正直な制限事項は[CLAUDE.md](CLAUDE.md)の同日HANDOFF参照)。

13. **省メモリ/省電力モードの実行時切替+組み合わせ選択化**(2026-07-26) — 稼働中の`MainActivity`/デスクトップ管理APIから`WakeLock`取得/解放・ヘルスチェックポーリング間隔・ログ保持サイズを**再起動無しで**即座に切り替えられるようにした上で、同日中にさらに**4プロファイル(省メモリ/省電力/通常/常時電源接続)を排他選択から組み合わせ選択(独立フラグ)へ再設計**。Windows/Linux/Androidの全バージョンで、省メモリ+省電力のように複数を同時に有効化できる(各数値設定は「アクティブな全フラグのうちより保守的な値」で合成される)。省電力+常時電源接続という意味論的に矛盾する組み合わせは、常時電源接続がバッテリー節約軸(ポーリング間隔延長)を無効化し自身の値(短縮)を優先する一方、省メモリの独立軸には影響しない、という設計判断をコード内コメントで明記。デスクトップ版`power_profile.rs`は`PowerProfileFlags`、Android版`PowerProfile.kt`は`ActiveProfiles`として同じ合成ルールを実装し、`Connect Admin/SetPowerProfile`のペイロードも単一文字列`{"profile": "..."}`から配列`{"profiles": [...]}`へ変更(空配列=通常)。Android側`ProfileSelectActivity`もボタン4択からチェックボックス3個+起動ボタンへ変更。ホーム画面アイコンは複数フラグ有効時に優先順位(省メモリ>省電力>常時電源接続>通常)で1つの代表アイコンを表示。実`cargo test`・実HTTP統合テストで検証(詳細は[CLAUDE.md](CLAUDE.md)の2026-07-26 HANDOFF参照)。

> ⚠️ **通信層4方式の正直な位置づけ(2026-07-23、日英Web検索で再検証)**: ①②③(TCP/UDP/QUIC)は決済業界の実務と整合するが、④(MPTCP/SCTP代替の`aggligator`)は「金融機関が実際に複数物理経路を冗長化する方法(SD-WAN等のネットワークインフラ層)」とはレイヤーが異なる、次善策としての位置づけ(詳細は[CLAUDE.md](CLAUDE.md)の同日エントリ参照)。

13. **構造化アクセスログ + サイズローテーション**(`access_log`、2026-07-24新設、既定無効・オプトイン) — Nginx/Apacheの運用ベストプラクティス(日英Web検索で確認)を参考に、JSON Lines形式の永続アクセスログを追加。`OPEN_WEB_SERVER_ACCESS_LOG_PATH`設定時のみ有効化し、`OPEN_WEB_SERVER_ACCESS_LOG_MAX_BYTES`(既定10MiB)超過で`.1.gz`へgzip圧縮ローテーション、`OPEN_WEB_SERVER_ACCESS_LOG_MAX_BACKUPS`(既定5)世代までシフト保持する。実バイナリでのローテーション+gzip展開まで実機検証済み(詳細は[PORTING.md §4.11](PORTING.md#411-構造化アクセスログローテーション2026-07-24新設既定無効オプトイン)参照)。
14. **RS-LinkFusion(WAN/LAN/WiFiボンディング)との連携を実機検証**(2026-07-24) — `open-web-server`は`OPEN_WEB_SERVER_BIND`でbindアドレスを外部注入するだけでネットワークインターフェースに関知しない設計のため、[RS-LinkFusion](https://github.com/aon-co-jp/RS-LinkFusion)のボンディングトンネル経由での動作に**追加のコード変更は不要**と実機検証(3プロセス・実TCPソケットでのcurl疎通)で確認した。TUN仮想アダプタ方式(`gateway-serve`/`gateway-connect`)は管理者権限が必要なためこの開発環境では未検証(詳細は[PORTING.md §4.12](PORTING.md#412-rs-linkfusionwanlanwifiボンディングとの連携2026-07-24実機検証済み追加コード不要)参照)。
15. **Apache/Nginxヴァーチャルホストプロファイルをいつでも切替可能に + Nginx `limit_req`相当のレート制限**(2026-08-03) — `Connect Admin/UpdateWebVhostCompatMode`を新設し、稼働中いつでも(インストール時に限らず)docroot等を再送せずApache互換/Nginx互換モードだけを安全に切り替えられるようにした(`WebVhostRegistry::set_compat_mode()`、既存の永続化機構経由で再起動後も維持)。加えて`rate_limit.rs`(クライアントIPごとのトークンバケット、`OPEN_WEB_SERVER_RATE_LIMIT_RPS`/`_BURST`、既定無効)で、バースト超過時に`429`を即座に返すNginx `limit_req`相当のレート制限を実装(実HTTP統合テストで検証済み)。より深いApache互換(`.htaccess`相当のリライトルール等)・実設定ファイルのパース/インポート・RPoem(Tomcat相当)の独自価値の再定義は、改善計画として[CLAUDE.md](CLAUDE.md)の2026-08-03 HANDOFFに日英併記で記録済み(未着手、次回以降の優先課題)。

*English*: Also added Nginx `limit_req`-equivalent per-client-IP
request rate limiting (`rate_limit.rs`, token bucket, opt-in via
`OPEN_WEB_SERVER_RATE_LIMIT_RPS`/`_BURST`, returns `429` immediately
once burst is exhausted — verified with real end-to-end HTTP tests).
Also added Apache `.htaccess`-style `RewriteRule` support
(`rewrite.rs`, `WebVhostConfig.rewrite_rules`) — regex pattern →
substitution, first-match-wins, internal rewrite or external `301`
redirect. Verified with 6 unit tests + 1 real end-to-end HTTP test.
And `Connect Admin/ImportWebVhost` (`config_import.rs`) reads the
basic vhost fields (ServerName/server_name, DocumentRoot/root,
PHP-FPM address) from a real Apache `<VirtualHost>` or Nginx
`server{}` block — scoped to "basic vhost definition" per user
confirmation, works for any domain/subdomain use case (mail/file/
backup/DB admin web UIs). **This completes all 4 items of the
2026-08-03 improvement plan** (RewriteRule, rate limiting, config
import, RPoem value redefinition — see [CLAUDE.md](CLAUDE.md)).

*English*: Added `Connect Admin/UpdateWebVhostCompatMode` so the
Apache/Nginx-compat virtual host mode can be switched at any time
while running (not just at install time), without resending
docroot/php_enabled — persisted via the existing mechanism and
survives restarts. A broader improvement plan (deeper Apache
compatibility, deeper Nginx compatibility, real config-file
parsing/import, and redefining RPoem's unique value as the
"Tomcat equivalent") is recorded bilingually in [CLAUDE.md](CLAUDE.md)'s
2026-08-03 HANDOFF entry (not yet started, next-priority candidates).

16. **RPoem(Tomcat相当)との実接続E2E検証 + リバースプロキシの接続レース耐性 + Android版外付けHDD対応**(2026-08-04) — `open-runo-appserver::tenant_bridge::dispatcher_from_tenants`(`TenantRegistry`との橋渡し関数、以前は単体テストのみ)を、実際に2つの実バイナリ(open-web-server本体+RPoemの`ThreadedProxyServer`)を同時起動して初めてE2E検証した。その過程で見つかった「動的登録直後のバックエンドへの初回リクエストが一時的に502になる」レースに対し、`proxy.rs`へ接続失敗限定(到達後のエラー応答は対象外)の1回リトライを追加(実TCP接続での単体テスト2件で検証)。Android版には「💽 外付けHDDをストレージに使う(root)」機能を新設——root化端末でUSB外付けHDDへ`web_vhosts.toml`/TLS証明書/KeyGuardianキーストア等の実データを保存できる(`su -c id`でroot到達性を確認できない場合は内部ストレージへ黙ってフォールバックせず起動を拒否)。詳細は[PORTING.md §9・§10](PORTING.md#9-リバースプロキシの接続レース耐性2026-08-04追加)、[CLAUDE.md](CLAUDE.md)の同日HANDOFF参照。
17. **open-web-server⇔RPoem「4層4重」連携の再検証**(2026-09-30) — 上記16.の実証から約2ヶ月後、現状の健全性が問われたため`cargo test --workspace`をopen-web-server・RPoem双方で実行し、自動テストの範囲でリグレッションが無いことを確認した(`tenant_router`・`proxy`・`ledger_fusion`を含む全テスト成功)。実バイナリ2プロセス同時起動の手動E2E手順自体は今回未再実施。詳細は[PORTING.md §11](PORTING.md#11-open-web-serverrpoem4層4重連携の再検証2026-09-30破損なし)参照。

## クイックスタート(5分で動かす)

3プロセスを別ターミナルで起動します(依存する順に①→②→③)。

```bash
# ① aruaru-db (分散 Git-on-SQL DB)
cargo run -p aruaru-server -- --data ./data --raft-id 1

# ② open-runo (Federation Gateway)
cargo run -p open-runo-gateway

# ③ open-web-server (このリポジトリの本体。デフォルトで 0.0.0.0:8080 で待受)
OPEN_RUNO_ENDPOINT=https://127.0.0.1:8443 \
  cargo run -p open-web-server-gateway
```

起動したら、別ターミナルから課金アイテムを1つ付与してみます
(`Idempotency-Key` ヘッダは必須 — 無いと `400 Bad Request` になります):

```bash
curl -X POST http://127.0.0.1:8080/api/v1/items/grant \
  -H "Content-Type: application/json" \
  -H "Idempotency-Key: 11111111-1111-1111-1111-111111111111" \
  -d '{
    "idempotency_key": "11111111-1111-1111-1111-111111111111",
    "account_id": "user-42",
    "item_id": "sword_of_flame",
    "quantity": 1
  }'
```

同じ `Idempotency-Key` で**もう一度同じリクエストを送っても**、アイテムが
二重に付与されることはありません(§0 のゼロロス使命そのものの動作確認)。
レスポンスの `db_commit_id` が非 null になっていれば、`aruaru-db` への
コミットまで完了しています。

決済(クレジットカード等)も同じ形で叩けます:

```bash
curl -X POST http://127.0.0.1:8080/api/v1/transactions/charge \
  -H "Content-Type: application/json" \
  -H "Idempotency-Key: 22222222-2222-2222-2222-222222222222" \
  -d '{
    "idempotency_key": "22222222-2222-2222-2222-222222222222",
    "account_id": "user-42",
    "amount_cents": 999,
    "currency": "JPY"
  }'
```

ヘルスチェック(認証不要): `curl http://127.0.0.1:8080/healthz`

環境変数: `OPEN_RUNO_ENDPOINT`(既定 `https://127.0.0.1:8443`)、
`OPEN_WEB_SERVER_BIND`(既定 `0.0.0.0:8080`)。

## 新しいエンドポイントを追加する(最小の例)

Web フレームワークを使わない自前実装なので、新しいエンドポイントの追加は
「① リクエスト/レスポンス型を定義 → ② ハンドラ関数を書く → ③ `main.rs` の
`dispatch()` に1行足す」の3ステップだけです。以下は在庫確認用の
`GET /api/v1/items/:account_id` を追加する最小例です。

```rust
// crates/open-web-server-gateway/src/handlers/items.rs に追記

use crate::response::json_response;

/// `GET /api/v1/items/status?account_id=user-42`
pub async fn item_status(state: Arc<AppState>, req: Request<Incoming>) -> Response<BoxBody> {
    // クエリパラメータなど任意のパース処理をここに書く
    let account_id = req
        .uri()
        .query()
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("account_id=")))
        .unwrap_or_default()
        .to_string();

    // 実際の照会ロジックは state.ledger や独自のクエリ経由で実装する
    json_response(StatusCode::OK, &serde_json::json!({ "account_id": account_id }))
}
```

```rust
// crates/open-web-server-gateway/src/main.rs の dispatch() に1行追加

match (method, path.as_str()) {
    (Method::POST, "/api/v1/items/grant") => handlers::items::grant_item(state, req).await,
    (Method::GET, "/api/v1/items/status") => handlers::items::item_status(state, req).await, // ← 追加
    (Method::POST, "/api/v1/transactions/charge") => {
        handlers::transactions::charge(state, req).await
    }
    (Method::GET, "/healthz") => text_response(StatusCode::OK, "ok"),
    _ => text_response(StatusCode::NOT_FOUND, "not found"),
}
```

書き込み系(POST)のエンドポイントを追加する場合は、`middleware::idempotency::check`
の対象パス一覧(`crates/open-web-server-gateway/src/middleware/idempotency.rs` の
`needs_key` 判定)にパスのプレフィックスを追加するのを忘れないでください —
これを忘れると Idempotency-Key 必須化(§0 のゼロロス保証の要)が効かない
エンドポイントを作ってしまいます。

## 固定IP取得サービス(ロリポップ!固定IPアクセス等)経由での公開(2026-08-06追加)

プロバイダのISP契約とは独立に、月額500円程度で固定IPを取得できる
VPN型サービス([ロリポップ!固定IPアクセス](https://vpn.lolipop.jp/)等、
WireGuardプロトコル採用)を使ってopen-web-serverを外部公開したい場合、
**open-web-server自体に専用のコードは不要**——`OPEN_WEB_SERVER_BIND`が
任意のIPへbindできる既存の設計をそのまま使える。

1. WireGuardクライアントをセットアップする(2通り):
   - **ルーター側**(WireGuard対応ルーターの場合、TP-Link等公式ガイド
     参照): 配下の全端末が固定IPの恩恵を受けられる。
   - **PC/スマホ単体**(ルーター非対応の場合): 該当デバイスへ
     [WireGuard公式アプリ](https://www.wireguard.com/install/)を
     インストールし設定ファイルを読み込む。
2. `scripts/detect-wireguard-bind.sh`(Linux/macOS)または
   `scripts/detect-wireguard-bind.ps1`(Windows)で、WireGuardが割り当てた
   インターフェースIPを検出する。
3. 検出したIPを`OPEN_WEB_SERVER_BIND`に指定して起動する
   (例: `OPEN_WEB_SERVER_BIND=10.x.x.x:80 ./open-web-server`)。

**正直な開示**: 実際の固定IPサービス契約が無いため、この手順自体の
実地検証(実際に固定IP経由で外部到達できるか)は未実施。詳細は
`CLAUDE.md`のHANDOFF参照。

## macOS向けインストール(2026-08-06追加)

Linux(`install.sh`、systemdサービス登録)・Windows(`install.ps1`)に続き、
`install-macos.sh`(launchd用plistを`~/Library/LaunchAgents/`へ配置する
ユーザーレベルサービス登録)を追加した。

**正直な開示**: この開発環境はWindows機であり、実際のmacOS環境での
ビルド・`launchctl`実行・動作確認は一切行っていない。検証はシェル構文
検証(`bash -n`相当)・plistのXML構文検証に留まる。launchdのplist書式・
`launchctl bootstrap`/`load`の使い分けは2026年時点(macOS Ventura〜
Sequoia世代)の日英Web検索で確認したが、実機での動作は未検証。
80/443番のような特権ポートを使いたい場合は`/Library/LaunchDaemons/`への
システムレベル配置+sudoが必要になるが、今回は未対応(次回の課題)。

```
curl -fsSL https://github.com/aon-co-jp/open-web-server/releases/latest/download/open-web-server-macos-x86_64.tar.gz | tar xz
./install-macos.sh
# plist内の環境変数(OPEN_WEB_SERVER_DOMAINS_FILE等)を編集後:
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/jp.co.aon.open-web-server.plist
```

対になる`uninstall-macos.sh`も用意した。

**クロスコンパイルについて**: `cargo build --target x86_64-apple-darwin`/
`aarch64-apple-darwin`は、Appleのプロプライエタリなツールチェーン
(Xcode Command Line Tools、リンカ`ld64`等)を必要とし、Windows環境からは
通常クロスコンパイルできない。この開発環境で実際に試すことも意味が薄い
と判断し、`.github/workflows/release.yml`に`build-macos`ジョブ
(`macos-latest`ランナー)を追加してCI側でビルドする方針にした
(`continue-on-error: true`で他OSのリリースはブロックしない)。**このジョブ
が実際に動作するかは次回タグpush時のCI実行で確認する必要がある**——
現時点では未検証。

## 自己ホスト構成の方針(2026-07-21策定、2026-07-22完了・DONE)

`runo.tokyo/open-web-server`(紹介ページ)は当初nginxの`alias`による
静的ファイル直接配信で公開していたが、**それでは`open-web-server`自身が
Apache/Nginx相当のWebサーバーであることを実証できていない**という
指摘を受け、構成を切り替えた。**2026-07-22、実VPS上で完了・実HTTPS
検証済み**(詳細は`CLAUDE.md`のHANDOFF「2026-07-22」節参照)。

**実施内容**:

1. VPS上に`open-web-server`をデプロイし、`web_vhosts.toml`
   (`host="runo.tokyo"`, `docroot="/root/open-web-server/site"`,
   `php_enabled=false`)で紹介ページ(`site/index.html`)を配信させた
   (`OPEN_WEB_SERVER_WEB_VHOSTS_FILE`環境変数、詳細は
   `web_vhosts.toml.example`参照)。ポート`127.0.0.1:8103`
   (`OPEN_WEB_SERVER_BIND`)でsystemdサービス`open-web-server.service`
   として常駐。
2. **手前のリバースプロキシ設定について(当初方針からの実装上の判断
   変更)**: 当初は`open-easy-web`の`scripts/gen-vhost.sh --stack=proxy`
   で生成する方針だったが、実際に検証したところ同スクリプトは
   **ドメイン単位で新規vhostサーバーブロック一式を生成する**設計
   (`<DOMAIN> <BIND_IP> [UPSTREAM]`)であり、本件のように**既存の
   `runo.tokyo`サーバーブロック内の1つの`location`だけ**
   (`/rgit/`等と同居)を`alias`から`proxy_pass`に差し替えるという
   ユースケースには噛み合わない(ドメイン全体を再生成する形になり、
   同居している他の`location`定義を壊すリスクがある)と判断した。
   そのため、既に同じ`runo.tokyo`設定ファイルで実績のあるRGitと同じ
   パターン(`location /rgit/ { proxy_pass http://127.0.0.1:8090/; ... }`)
   に倣い、`/etc/nginx/conf.d/runo-tokyo-tls.conf`の443(SSL)サーバー
   ブロック内の`location /open-web-server/`を`alias`から`proxy_pass
   http://127.0.0.1:8103/`へ直接書き換えた(ポート80のリダイレクト
   専用ブロックではなくSSLブロックであることを事前に確認済み——RGit
   導入時に一度これを誤った既知の落とし穴があるため)。
3. **実証**: `https://runo.tokyo/open-web-server/`が実際に
   `open-web-server`プロセス経由で配信されていることを、`nginx -t`
   だけでなく実際に(a) 正常系で`curl`が200と`<title>open-web-server</title>`
   を返すこと、(b) `systemctl stop open-web-server`でプロセスを一時停止
   すると同URLが**502**に変わること(=静的aliasではなく本当にプロキシ
   していることの証明)、(c) `systemctl start`で再開すると200に戻ること、
   の3段階で確認した(単に`nginx -t`が通っただけで「完了」と報告しない
   よう徹底)。

進捗・実機検証結果は`CLAUDE.md`のHANDOFF節に記録する。

## 構成(4 クレート)

`open-web-server-core`(ドメイン型/エラー) ・ `open-web-server-wire`(4 層防御通信) ・
`open-web-server-ledger`(冪等 WAL + 3 ホップコミット) ・ `open-web-server-gateway`(tokio/hyper ゲートウェイ)。
詳細は [docs/architecture.md](docs/architecture.md) / [docs/integration.md](docs/integration.md)。

## License

Apache-2.0

## JSON処理の使用方針: `parse_secure_sonic`(速い型+安全)と`sonic-rs`は使える所では全て使う(2026-10-14、ユーザー指示)
正本は[`RJSON`](https://github.com/aon-co-jp/RJSON)(`README.md`・`PORTING.md`)。

**方針**: JSONを読む所は、使える所では**全て** `rjson`(RJSON)の `parse_secure_sonic`(`fast`機能、結果は`sonic_rs::Value`)を使う。
`sonic-rs` を直接使える所(型付き構造体への読み込みなど)も同様。使えない所は `parse_secure`(結果は`serde_json::Value`)を使う。
外部から来る信頼できない入力(HTTP本文・ネットワーク越しのファイル・アップロード)は、**必ずサイズ・深さ・重複キーの上限つき**で読む。

**実測(7 MB・4万件)**: `serde_json` 200 ms / `parse_secure` 217 ms / **`parse_secure_sonic` 83 ms(約2.4倍速い、防御込み)** / `sonic-rs`そのまま 33 ms(約6倍、防御なし)。
`serde_json::Value`に読む限りSIMDでもほぼ速くならない(188 ms)。**速さの源は、結果を連続した領域に詰め込む値の型**。

**使える所 / 使えない所**
- ✅ 読み取り中心で、JSONを大きく・頻繁に読む所(キャッシュJSON、設定、APIの応答、ログ、インデックス)。
- ✅ 外部からの入力の入口(速さより防御が目的。`parse_secure`でも可)。
- ⚠️ `serde_json::Value`を関数間で受け渡している既存コードは、型を`sonic_rs::Value`に直す書き換えが要る(`JsonValueTrait`/`JsonContainerTrait`のメソッド)。書き換えずに`serde_json::Value`へ読むと速くならない。
- ❌ WASM(`rjson::light`、依存ゼロ)、PHP/JavaScript側のJSON処理(Rustの部品は使えない)。
- 注意: 依存先の`sonic-rs`は内部で`unsafe`を使う(自前コードに`unsafe`は無い)。小さなJSON(数KB)では体感差が出ない。速度目的の書き換えは、実測で効く所から。

**導入**: `Cargo.toml`に `rjson = { path = "../RJSON", features = ["fast"] }`。使用例は`RJSON/README.md`。

**このリポジトリでの適用状況**: 未適用(方針のみ)。コードの切り替えは、JSONを大きく・頻繁に読む所から実測して順に行う。

---

作者 / Author: 石 塚 正 浩（MASAHIRO ISHIZUKA） (https://github.com/aon-co-jp)

## API 方針: REST 全廃・gRPC / Connect へ (2026-11-04)

### 日本語
- **REST は全廃する。新しい API は REST で作らない。** ブラウザや `curl` から呼ぶ API は **Connect の単純呼び出し**(`POST /<パッケージ>.<Service>/<Method>`、`content-type: application/json`、本文は JSON)、サービス間は **gRPC / gRPC-web**(RPoem の管理API `open_runo.admin.v1.Admin` と同じ流儀)。ストリーミングは、必要になってから。
- **既存の REST は、触るときに順に移す。** 移したら旧 REST の経路は消す。移行が終わるまで残るが、**新規には追加しない**。
- **JSON は RJSON に統一**する(読み込みは `from_str_secure` / `parse_secure` でサイズ・深さ・重複キーの上限つき、書き出しは `rjson::fast`)。ブラウザの WASM に `prost` は入れない(サイズが増えるため)。
- **例外(自分たちの API ではなく、相手の規格が決めているもの)**: ACME、OAuth/OIDC のコールバック、第三者(GitHub など)からの Webhook、ヘルスチェック、静的ファイル配信、OTLP など。これらは規格どおりの HTTP を受ける。
- 参考実装: `RPoem`(`open_runo.admin.v1.Admin`)、`open-easy-web`(`server/src/connect.rs`、`proto/open_easy_web/admin/v1/admin.proto`)。
- ※ このリポジトリのコードが既に方針どおりかどうかは、各リポジトリの現状による。この節は方針の記録であり、コードの変更を意味しない。

### English
- **REST is being abolished. New APIs are not built as REST.** APIs called from browsers or `curl` use **Connect unary calls** (`POST /<package>.<Service>/<Method>`, `content-type: application/json`, JSON body); service-to-service calls use **gRPC / gRPC-web** (the same style as RPoem's admin API `open_runo.admin.v1.Admin`). Streaming only when it is actually needed.
- **Existing REST endpoints are migrated one by one, when they are touched.** The old REST route is removed once migrated. Until migration is finished they remain, but **no new ones are added**.
- **JSON is unified on RJSON**: reading with `from_str_secure` / `parse_secure` (size, depth and duplicate-key limits), writing with `rjson::fast`. `prost` is not put into browser WASM (it would grow the binary).
- **Exceptions (shapes dictated by someone else's standard, not our own API)**: ACME, OAuth/OIDC callbacks, webhooks from third parties (e.g. GitHub), health checks, static file serving, OTLP, and so on. These accept plain HTTP as the standard requires.
- Reference implementations: `RPoem` (`open_runo.admin.v1.Admin`) and `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Note: whether the code in a given repository already follows this policy depends on that repository. This section records the policy; it does not mean the code has been changed.

### Deutsch (KI-Übersetzung, redaktionell überarbeitet; noch nicht von Muttersprachlern geprüft)
- **REST wird vollständig abgeschafft; neue APIs entstehen nicht mehr als REST.** APIs, die aus dem Browser oder per `curl` aufgerufen werden, verwenden **unäre Connect-Aufrufe** (`POST /<Paket>.<Service>/<Methode>`, `content-type: application/json`, JSON-Body). Zwischen Diensten kommen **gRPC bzw. gRPC-web** zum Einsatz, im selben Stil wie die Admin-API von RPoem (`open_runo.admin.v1.Admin`). Streaming wird erst ergänzt, wenn es tatsächlich gebraucht wird.
- **Bestehende REST-Endpunkte werden schrittweise umgestellt, und zwar immer dann, wenn man ohnehin an ihnen arbeitet.** Sobald ein Endpunkt umgestellt ist, wird die alte REST-Route entfernt. Bis zum Abschluss der Migration bleiben die übrigen bestehen, es werden aber **keine neuen mehr hinzugefügt**.
- **JSON wird einheitlich über RJSON verarbeitet**: Gelesen wird mit `from_str_secure` bzw. `parse_secure` (mit Obergrenzen für Größe, Verschachtelungstiefe und doppelte Schlüssel), geschrieben mit `rjson::fast`. `prost` wird nicht in das Browser-WASM aufgenommen, da es die Datei vergrößern würde.
- **Ausnahmen (Schnittstellen, deren Form ein fremder Standard vorgibt und die nicht zu unserer eigenen API gehören)**: ACME, OAuth/OIDC-Callbacks, Webhooks von Drittanbietern (z. B. GitHub), Health-Checks, die Auslieferung statischer Dateien, OTLP und Ähnliches. Diese nehmen, wie vom jeweiligen Standard verlangt, gewöhnliches HTTP entgegen.
- Referenzimplementierungen: `RPoem` (`open_runo.admin.v1.Admin`) und `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Hinweis: Ob der Code eines einzelnen Repositorys diese Richtlinie bereits erfüllt, hängt vom jeweiligen Repository ab. Dieser Abschnitt dokumentiert lediglich die Richtlinie; er besagt nicht, dass der Code schon angepasst wurde.

### Русский (перевод выполнен с помощью ИИ и отредактирован; носителями языка пока не проверен)
- **От REST мы полностью отказываемся; новые API больше не создаются в стиле REST.** API, к которым обращаются из браузера или через `curl`, используют **унарные вызовы Connect** (`POST /<пакет>.<Service>/<Method>`, `content-type: application/json`, тело запроса — JSON). Для взаимодействия между сервисами применяются **gRPC и gRPC-web** — в том же стиле, что и административный API RPoem (`open_runo.admin.v1.Admin`). Потоковая передача данных добавляется лишь тогда, когда в ней действительно возникает необходимость.
- **Существующие REST-эндпоинты переводятся поэтапно — по мере того, как с ними приходится работать.** После перевода старый REST-маршрут удаляется. Пока миграция не завершена, оставшиеся эндпоинты сохраняются, но **новые не добавляются**.
- **Работа с JSON унифицирована на основе RJSON**: чтение — через `from_str_secure` или `parse_secure` (с ограничениями на размер, глубину вложенности и повторяющиеся ключи), запись — через `rjson::fast`. `prost` в браузерный WASM не включается, поскольку это увеличило бы размер файла.
- **Исключения (интерфейсы, форму которых определяет чужой стандарт, а не наш собственный API)**: ACME, обратные вызовы OAuth/OIDC, вебхуки сторонних сервисов (например, GitHub), проверки работоспособности, раздача статических файлов, OTLP и тому подобное. Такие интерфейсы принимают обычный HTTP, как того требует соответствующий стандарт.
- Эталонные реализации: `RPoem` (`open_runo.admin.v1.Admin`) и `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Примечание: соответствует ли код конкретного репозитория этой политике, зависит от самого репозитория. Данный раздел лишь фиксирует политику и не означает, что код уже изменён.

## API 方針の補足: 用語の整理と使い分け (2026-11-04)

### 日本語
**1つに統一するものではなく、別の層の話です。** 「REST の代わり」になるのは Connect・gRPC・GraphQL だけで、WASM は画面を作る技術です。

| 用語 | 何か | REST の代わりか |
|---|---|---|
| REST | URL と HTTP メソッドで操作を表す API の作り方 | 全廃する側 |
| **Connect** | `POST /サービス名/メソッド名` に JSON を送る形式。`curl` でもブラウザの `fetch` でも呼べる | はい(**採用**) |
| **gRPC** | 同じ「サービス/メソッド」の考え方を、バイナリ(protobuf)と HTTP/2 で行う形式。速く、ストリーミングも得意 | はい(**サービス同士に採用**) |
| gRPC-web | gRPC のブラウザ向けの変形版 | はい(必要なら) |
| GraphQL | 欲しい項目を問い合わせる形式 | 一部だけ(**問い合わせ(読み取り)専用**) |
| WASM | Rust をブラウザの中で動かす仕組み | いいえ(画面を作る技術) |

- **ブラウザの画面や `curl` から呼ぶ API は Connect**(POST、JSON を RJSON で読み書き)。ブラウザの WASM は素の gRPC を話せず、Connect なら `fetch` のままで、`prost` を足さずに済む(画面のサイズも増えない)。
- **サービス同士の通信(サーバー間、重い処理、ストリーミング)は gRPC。** 多くは Connect で足りるので、ストリーミングが必要になった所だけ gRPC に上げる。
- **GraphQL は、まとめて問い合わせたいときの読み取り専用。** 書き込み(操作)には使わない。
- **WASM は画面を作る技術として、そのまま使う。** 画面から呼ぶ API が Connect になっただけ。
- 外部の規格が形を決めるもの(ACME、OAuth のコールバック、第三者の Webhook、ヘルスチェック、静的ファイル、OTLP)は、規格どおりの HTTP のまま。
- **迷ったら Connect。**

### English
**These are not alternatives to unify; they sit at different layers.** Only Connect, gRPC and GraphQL can replace REST; WASM is a way to build the UI.

| Term | What it is | Replaces REST? |
|---|---|---|
| REST | API style that expresses operations through URLs and HTTP methods | The thing being abolished |
| **Connect** | `POST /Service/Method` with a JSON body; callable from `curl` and from a browser `fetch` | Yes (**adopted**) |
| **gRPC** | The same service/method idea over binary (protobuf) and HTTP/2; fast, good at streaming | Yes (**for service-to-service**) |
| gRPC-web | A browser-friendly variant of gRPC | Yes (if needed) |
| GraphQL | A query language: ask for exactly the fields you want | Partly (**read-only queries**) |
| WASM | Runs Rust inside the browser | No (a UI technology) |

- **APIs called from browser screens or `curl` use Connect** (POST, JSON read and written with RJSON). Browser WASM cannot speak plain gRPC; with Connect it stays a `fetch`, and `prost` is not needed (the binary does not grow).
- **Service-to-service calls (server to server, heavy work, streaming) use gRPC.** Connect is enough in most places; move a call to gRPC only where streaming is actually needed.
- **GraphQL is read-only**, for queries that gather several pieces of data. It is not used for writes (operations).
- **WASM stays as the way to build the UI.** The API it calls simply became Connect.
- Interfaces whose shape an outside standard dictates (ACME, OAuth callbacks, third-party webhooks, health checks, static files, OTLP) stay plain HTTP.
- **When in doubt, use Connect.**

### Deutsch (KI-Übersetzung, sprachlich überarbeitet; noch nicht von Muttersprachlern geprüft)
**Es geht nicht darum, eine einzige Technik auszuwählen – die Begriffe liegen auf unterschiedlichen Ebenen.** Als Ersatz für REST kommen nur Connect, gRPC und GraphQL in Frage; WASM dagegen ist eine Technik, mit der die Benutzeroberfläche gebaut wird.

| Begriff | Was ist das? | Ersatz für REST? |
|---|---|---|
| REST | Ein API-Stil, bei dem Operationen über URLs und HTTP-Methoden ausgedrückt werden | wird abgeschafft |
| **Connect** | `POST /Dienst/Methode` mit JSON im Body; aufrufbar mit `curl` ebenso wie mit `fetch` im Browser | ja (**gewählt**) |
| **gRPC** | Dasselbe Prinzip aus Dienst und Methode, aber über binäres protobuf und HTTP/2; schnell und gut für Streaming geeignet | ja (**zwischen Diensten**) |
| gRPC-web | Eine für den Browser angepasste Variante von gRPC | ja (bei Bedarf) |
| GraphQL | Abfragesprache, mit der man genau die benötigten Felder anfordert | teilweise (**nur für lesende Abfragen**) |
| WASM | Führt Rust-Code direkt im Browser aus | nein (Technik für die Oberfläche) |

- **APIs, die von Browseroberflächen oder per `curl` aufgerufen werden, verwenden Connect** (POST; JSON wird mit RJSON gelesen und geschrieben). WASM im Browser kann kein reines gRPC sprechen. Mit Connect bleibt es bei einem gewöhnlichen `fetch`, und `prost` ist nicht nötig – die WASM-Datei wird dadurch nicht größer.
- **Für die Kommunikation zwischen Diensten (Server zu Server, rechenintensive Aufgaben, Streaming) wird gRPC eingesetzt.** In den meisten Fällen reicht Connect aus; auf gRPC wird nur dort umgestellt, wo Streaming tatsächlich gebraucht wird.
- **GraphQL dient ausschließlich lesenden Abfragen**, wenn mehrere Informationen gebündelt abgefragt werden sollen. Für Schreibzugriffe (Operationen) wird es nicht verwendet.
- **WASM bleibt die Technik für die Oberfläche.** Geändert hat sich lediglich, dass die aufgerufene API nun auf Connect beruht.
- Schnittstellen, deren Form durch einen externen Standard festgelegt ist (ACME, OAuth-Callbacks, Webhooks von Drittanbietern, Health-Checks, statische Dateien, OTLP), bleiben gewöhnliches HTTP.
- **Im Zweifel: Connect.**

### Русский (перевод выполнен с помощью ИИ и литературно отредактирован; носителями языка пока не проверен)
**Это не варианты, из которых нужно выбрать один, а технологии разных уровней.** Заменить REST могут только Connect, gRPC и GraphQL; WASM же — это способ создания пользовательского интерфейса.

| Термин | Что это | Заменяет REST? |
|---|---|---|
| REST | Стиль построения API, при котором операции выражаются через URL и HTTP-методы | отменяется |
| **Connect** | `POST /Сервис/Метод` с телом в формате JSON; вызывается как из `curl`, так и из браузерного `fetch` | да (**выбран**) |
| **gRPC** | Тот же принцип «сервис — метод», но поверх двоичного формата protobuf и HTTP/2; работает быстро и хорошо подходит для потоковой передачи | да (**для связи между сервисами**) |
| gRPC-web | Адаптированный для браузера вариант gRPC | да (при необходимости) |
| GraphQL | Язык запросов: клиент запрашивает ровно те поля, которые ему нужны | частично (**только запросы на чтение**) |
| WASM | Позволяет выполнять код на Rust прямо в браузере | нет (технология для интерфейса) |

- **API, которые вызываются из браузерных интерфейсов или через `curl`, строятся на Connect** (POST; JSON читается и записывается через RJSON). Браузерный WASM не умеет работать с «чистым» gRPC. С Connect достаточно обычного `fetch`, а `prost` не требуется — размер WASM-файла не увеличивается.
- **Для обмена между сервисами (сервер — сервер, ресурсоёмкие задачи, потоковая передача) применяется gRPC.** В большинстве случаев достаточно Connect; на gRPC переходят только там, где потоковая передача действительно необходима.
- **GraphQL используется только для чтения**, когда нужно получить сразу несколько связанных данных. Для записи (операций) он не применяется.
- **WASM по-прежнему остаётся технологией для интерфейса.** Изменилось лишь то, что вызываемый им API теперь построен на Connect.
- Интерфейсы, форма которых задана внешним стандартом (ACME, обратные вызовы OAuth, вебхуки сторонних сервисов, проверки работоспособности, статические файлы, OTLP), остаются обычным HTTP.
- **Если есть сомнения — выбирайте Connect.**


## 2026-11-15 RPoem「分身の術」ホスティング(別アカウントでの再開用) / Bunshin hosting (resume on another account)

### 日本語
RPoem「分身の術」ホスティング(1VPSに1回入れ、全サイトを分身で非同期・マルチスレッド収容)の仕様・到達点・未了・**再開用メッセージ**は、正本の `open-easy-web/CLAUDE.md` と `open-easy-web/PORTING.md` 末尾の同名節、および `open-easy-web/docs/RPOEM_BUNSHIN_HOSTING_SPEC.md` にある。このリポジトリの該当部分: `crates/open-web-server-gateway/src/sites.rs`(`sites.toml`展開・ポート自動割当)、`tenant_router.rs`(`max_concurrent`・`managed_by`・セマフォ)、`state.rs`(`load_sites_from_env`)、feature `site-fleet`(コミット `a862f61`・`c971a38`、push済み)。

### English
The spec, status, open items and the **resume message** for RPoem "bunshin" hosting (install once per VPS, host every site with shadow-clone workers, async and multi-threaded) live in the same-named section at the end of `open-easy-web/CLAUDE.md` and `open-easy-web/PORTING.md`, and in `open-easy-web/docs/RPOEM_BUNSHIN_HOSTING_SPEC.md`. This repository's part: `crates/open-web-server-gateway/src/sites.rs` (`sites.toml` expansion, auto ports), `tenant_router.rs` (`max_concurrent`, `managed_by`, semaphore), `state.rs` (`load_sites_from_env`), feature `site-fleet` (commits `a862f61`, `c971a38`, pushed).

## 2026-11-17 追記: 実プロセス通し確認の完了・再開用メッセージ更新(別アカウントでの再開用) / Real-process E2E done, resume message updated (resume on another account)

### 日本語
実プロセス通し確認(起動・転送・503上限・crash復帰)は完了。詳細・限界・次にやること・**最新の再開用メッセージ**は、正本の `open-easy-web/CLAUDE.md` と `open-easy-web/PORTING.md` 末尾の同名節にある。このリポジトリの該当部分: `crates/open-web-server-gateway/tests/e2e_site_fleet.rs`(新規。`cargo test --offline -p open-web-server-gateway --features site-fleet --test e2e_site_fleet -- --nocapture` をWSLで)。

### English
The real-process E2E (start, forward, 503 limit, crash recovery) is done. Details, limits, next steps and the **latest resume message** are in the same-named section at the end of `open-easy-web/CLAUDE.md` and `open-easy-web/PORTING.md`. This repository's part: `crates/open-web-server-gateway/tests/e2e_site_fleet.rs` (new; run in WSL with `cargo test --offline -p open-web-server-gateway --features site-fleet --test e2e_site_fleet -- --nocapture`).

> 2026-11-17: 再開用メモは`PORTING.md`末尾を参照 / Resume memo: see the end of `PORTING.md`.

## Versionless API の方針 / Versionless API policy (2026-11-25)
**日本語**: このリポジトリのAPIは **Versionless**(URL・パッケージ名に `v1` 等を付けず、互換性を壊さず足すだけで進化させる)。欄は足すだけ・足す欄は省略可能・知らない欄は無視・名前変更は新名を足して旧を非推奨に(期限は既定で6か月以上、使用0を確認してから削除)・enumは未知の値を許容・安全上の緊急修正は例外。既存の `.v1` は呼び出し側を壊さないよう当面残し、版なしの別名を追加して段階的に畳む。詳細・出典は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md) 末尾。適用はこれから順に行う。
**English**: This repository's APIs are **Versionless**: no `v1` in URLs or package names; evolve by adding only, without breaking compatibility. Only add fields, new fields are optional, ignore unknown fields, rename by adding the new name and deprecating the old (default deadline 6 months or more, remove only after confirming zero use), tolerate unknown enum values, emergency security fixes are the exception. Existing `.v1` names stay for now so callers do not break; a versionless alias is added and `.v1` is retired in stages. Details and sources: the end of [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md). Rollout is step by step.

## 完成まで作り切る方針 / Finish everything policy (2026-11-27)
**日本語**: 全リポジトリで、**未確認は自動で確認し、未実施は実施し、未了は完成させる**(確認を求めず進める)。使用頻度が低いと判断される機能や、**1から作り直す大規模開発になる内容でも、やめずに最後まで開発・TEST・DEBUGする**(別の方式で済ませない、後回しにしない)。進め方: 調査(英語・日本語の検索とGitHub) → 設計 → 実装 → 実機/実データで確認 → 失敗は原因を直して再試験 → README・CLAUDE・PORTING・POLICY を日英で更新 → push。「できた」と書くのは実測した範囲だけ、確認できなかった所は「未確認」と正直に書く。例外(確認を取る): 元に戻せない削除、秘密の公開、所有者の認証・決済・実機操作が要るもの、利用者のシステム設定の変更。
**English**: In every repository, **verify what is unverified, do what is not yet done, and finish what is unfinished** automatically, without asking. Even features that look rarely used, or work that means **a large rewrite from scratch, are developed, tested and debugged to the end** (no substituting another approach, no postponing). Method: research (English and Japanese search plus GitHub) -> design -> implement -> verify on real devices or data -> fix causes and retest on failure -> update README, CLAUDE, PORTING and POLICY in Japanese and English -> push. Write "done" only for what was measured, and say "unverified" honestly for the rest. Exceptions that still need confirmation: irreversible deletions, publishing secrets, anything needing the owner's authentication, payment or real-device actions, and changes to the user's system settings.

## 2026-12-03 Windows の backend 確認と非推奨呼び出しの修正 / Windows backends checked, deprecated calls fixed

**日本語**
- Windows で COBOL の小さな見本を rust-poem・rpoem・rporea で生成し、ビルド・起動・呼び出し200を確認。rust-poem と rpoem は画面200・無い名前404・大きい本文413も確認(rporea は呼び出しと画面のみ)。
- open-web-server の `open-web-server-wire` にあった非推奨の `from_slice` を置き換え、警告6件が消えた。同クレートの試験24件成功。本番の入れ替えはしていない。
- 未確認: C・C++・Fortran の Windows 生成(C コンパイラなし)、rust-wasm 画面、RMojo。

**English**
- On Windows, a small COBOL sample generated with rust-poem, rpoem and rporea builds, starts and answers 200. rust-poem and rpoem also gave page 200, unknown name 404 and oversized body 413 (only the call and page were checked for rporea).
- Replaced deprecated `from_slice` calls in open-web-server's `open-web-server-wire`; the six warnings are gone and the crate's 24 tests pass. No production swap.
- Unverified: C, C++ and Fortran generation on Windows (no C compiler), the rust-wasm page, RMojo.

**再開メッセージ / Resume message**: 前の続きです。`F:\runo\PORTING.md` の末尾を読み、rust-wasm 画面の WASM 化、RMojo、Windows の C 系生成を進めてください。 / Continuing: read the end of `F:\runo\PORTING.md`, then work on a real WASM page, RMojo and C-family generation on Windows.

## 2026-12-05 Windows インストーラー / Windows installer

**日本語**: アンインストールは `{app}` フォルダーごと消さず、利用者のデータと設定を残します。(`installer/windows/` の方。実機の試験は未実施)。リリースは zip のままで、`.exe` 化は未対応です。

**English**: Uninstall no longer deletes the whole app folder, so user data and settings are kept. (the script under `installer/windows/`; not tested). Releases are still zip only; `.exe` is not done yet.

## 2026-12-11 組み込みSFTPサーバーを russh から rstd-ssh へ / Embedded SFTP server moved from russh to rstd-ssh

**日本語**: `sftp` feature の組み込みSFTPサーバー(`crates/open-web-server-gateway/src/sftp.rs`)を、`russh`+`russh-sftp` から、依存なしの [`rstd-ssh`](https://github.com/aon-co-jp/RStd) のサーバー側(`rstd_ssh::server`)と SFTP v3 サーバー(`rstd_ssh::sftp_server`)へ置き換えた。設定の環境変数(`OPEN_WEB_SERVER_SFTP_*`)と保存済みホスト鍵(openssh-key-v1)はそのまま使える。
- 接続ごとに OS スレッドで動く(同時32接続まで)。鍵交換は mlkem768x25519-sha256(ポスト量子ハイブリッド)を最優先、curve25519-sha256(strict KEX)も可。
- 認証: authorized_keys の ssh-ed25519・ssh-rsa(2048 ビット以上、署名は rsa-sha2-256/512)、明示した場合のパスワード(定数時間比較)。exec・シェル・転送は出さない。認証前の認証以外のメッセージは切断(Erlang/OTP CVE-2025-32433 の教訓)。
- SFTP: ルート配下に閉じ込め(`..` と外を指すシンボリックリンクを拒否)。open/read/write/opendir/readdir/stat/lstat/fstat/setstat/fsetstat/remove/mkdir/rmdir/realpath/rename。readlink/symlink は未対応。
- 実測: lib の SFTP 試験7件(rstd-ssh クライアントでのループバック往復を含む)と、実バイナリを起動する e2e 試験(公開鍵の許可・拒否、パスワードの正誤、1MB 往復、rename、setstat のサイズと更新日時、ルート外の拒否、再起動後もホスト鍵が同じ)が成功。`cargo tree -e normal` に russh は出ない。
- 本番(VPS)の入れ替えはしていない(親セッションの指示)。
- 調査と採否は RStd の PORTING.md「調査記録 2026-12-11 SSH サーバー側」に記録。

**English**: The `sftp` feature's embedded SFTP server (`crates/open-web-server-gateway/src/sftp.rs`) moved from `russh` + `russh-sftp` to the dependency-free [`rstd-ssh`](https://github.com/aon-co-jp/RStd) server side (`rstd_ssh::server`) and SFTP v3 server (`rstd_ssh::sftp_server`). The `OPEN_WEB_SERVER_SFTP_*` settings and the saved host key (openssh-key-v1) keep working.
- One OS thread per connection (up to 32 at once). Key exchange prefers mlkem768x25519-sha256 (post-quantum hybrid); curve25519-sha256 (strict KEX) also works.
- Auth: authorized_keys with ssh-ed25519 or ssh-rsa (2048+, rsa-sha2-256/512 signatures), and a password only when opted in (constant-time comparison). No exec, shell or forwarding. Any non-auth message before authentication ends the connection (the Erlang/OTP CVE-2025-32433 lesson).
- SFTP is confined to the root (`..` and symlinks pointing outside are refused): open/read/write/opendir/readdir/stat/lstat/fstat/setstat/fsetstat/remove/mkdir/rmdir/realpath/rename. readlink/symlink are not supported.
- Measured: the 7 SFTP lib tests (including a loopback round trip with the rstd-ssh client) and the real-binary e2e test (allowed and refused keys, right and wrong password, 1 MB round trip, rename, setstat size and mtime, escapes refused, host key unchanged after restart) pass. russh no longer appears in `cargo tree -e normal`.
- Production (VPS) was not swapped (per the parent session's instruction).
- Research and adopt/reject notes: RStd PORTING.md, "Research log 2026-12-11: SSH server side".

## Versionless API policy

Evolve each public API surface compatibly without adding versioned routes such as /v1. Add optional fields and operations, keep existing fields and behavior, and deprecate before removal. Remove a deprecated contract only after usage data confirms it is unused and a migration path is documented. Keep package release versions separate from wire-contract versions. Preserve existing versioned identifiers as compatibility aliases during staged migrations. Use trusted GraphQL operations through open-cosmo or generated ConnectRPC/gRPC where this repository participates in service communication. Do not introduce REST handlers or clients. See POLICY.md and PORTING.md.
