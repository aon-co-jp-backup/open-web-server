# 設計思想・開発方針・開発環境ルール(全リポジトリ共通ヘッダー、2026-07-15追記)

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

> ## 🎯 aruaru-db×RPoem SET連携方針(2026-08-29、全リポジトリ横展開)
> **正本はaruaru-db/CLAUDE.md冒頭「🎯最重要・最優先で常に念頭に置く
> こと」**: aruaru-dbはRPoemとSET(対)で使うことで初めて「REST API
> 不要・WunderGraph Cosmo有料版(Enterprise)互換」という価値が
> 成立する設計であり、REST APIの代替をただ闇雲に作ることは避ける
> べきという戒めが記されている。**このリポジトリ(open-web-server)は
> 「分身の術」による動的テナント登録・4層4重通信でaruaru-dbと連携する
> ため、自身の管理REST APIをGraphQLへ移行する提案をする際は、必ず
> 「これはaruaru-db+RPoem SETとの連携価値を強化するか」を自問する
> こと**(闇雲な代替を避ける)。別アカウント/別セッションから再開する
> 場合は、まずaruaru-db/CLAUDE.md冒頭の「🔄 セッション再開用メモ」を
> 読むこと。
>
> **📌 保留タスク(2026-08-06、次回セッションで着手予定)/ Pending task (added 2026-08-06, to be started next session)**:
> ユーザー指示により、**東芝の疑似量子コンピューター技術(Simulated
> Bifurcation Machine)**と**DeepSeekの技術**(インターネットニュースだけ
> でなく、論文〈DeepSeek-V3/R1テクニカルレポート等〉・実装ノウハウの
> ブログまで日英両言語でGoogle/GitHub調査)を、`dream-os`/`open-directx`/
> `open-cuda`/`aruaru-llm`/`open-web-server`/`RPoem`/`open-raid-z`/
> `aruaru-db`の8リポジトリへ組み込む構想がある。東芝SBMは`dream-os`
> (`sbm_ising`カーネル、64スピンPoC)に実装済み——他リポジトリへの適用は
> 各リポジトリで「何を最適化するか」を先に特定してから着手すること
> (このリポジトリ固有の候補は未検討、次回調査対象)。DeepSeekは前回調査で
> 「数千枚のGPUを1枚に圧縮する技術」という主張は確認できなかった(誤解・
> 誇張と判断済み)——今回は論文・実装ブログまで調査範囲を広げ、実在する
> 技術(MLA・DeepSeekMoE・FP8混合精度学習等)を特定してから適用箇所を
> 検討すること。詳細は`dream-os/CLAUDE.md`の同日HANDOFF参照。
>
> By user instruction, there is a plan to incorporate **Toshiba's
> pseudo-quantum-computer technology (Simulated Bifurcation Machine)**
> and **DeepSeek's technology** (researched via Google/GitHub in both
> Japanese and English, going beyond news articles to actual papers
> like the DeepSeek-V3/R1 technical reports and implementation-notes
> blogs) into 8 repositories: `dream-os`, `open-directx`, `open-cuda`,
> `aruaru-llm`, `open-web-server`, `RPoem`, `open-raid-z`, and
> `aruaru-db`. Toshiba SBM is already implemented in `dream-os` (the
> `sbm_ising` kernel, a 64-spin PoC) — applying it elsewhere requires
> first identifying a concrete optimization problem in each repo (not
> yet investigated for this repo). The previous DeepSeek research found
> no evidence for a "compress thousands of GPUs into one" technology
> (judged to be a misunderstanding/exaggeration) — this time, broaden
> the research to papers and implementation blogs, identify real
> techniques (MLA, DeepSeekMoE, FP8 mixed-precision training, etc.),
> then decide where they apply. See the same-day HANDOFF entry in
> `dream-os/CLAUDE.md` for details.


## 1. 比較的新しい言語・フレームワークの参照資料一覧

Rust自体は歴史があるが、本エコシステムが採用する **Poem** のような
比較的新しい・情報量がまだ少なめのWebフレームワークは、Python+FastAPIの
ような広く普及した組み合わせと比べ、AIモデルの学習データ・公開されている
実装例/Q&A/ブログ記事の絶対量が少ない傾向がある。そのため、AI駆動開発
(Claude等)がこれらを扱う際、実装の勘違い・API名の記憶違い・古いバージョン
のAPIでの実装(本プロジェクトで実際に複数回発生した既知の失敗パターン)に
よる**手戻り・いたちごっこ**が起きやすい。

対策として、AIが作業を始める際は、以下から**そのタスクに必要な部分だけ**を
先に参照してから実装に着手すること(全部読む必要はない。関連しそうな1〜2件を
拾い読みする程度で十分)。これにより歩留まりが上がり、AI駆動開発の手戻りが
減ることが期待される。

| 技術 | 公式ドキュメント | GitHub | 補足・ブログ等 |
|---|---|---|---|
| Rust言語本体 | https://doc.rust-lang.org/book/ | https://github.com/rust-lang/rust | https://blog.rust-lang.org/ |
| Poem(Webフレームワーク) | https://docs.rs/poem/latest/poem/ | https://github.com/poem-web/poem | https://crates.io/crates/poem |
| Tokio(非同期ランタイム) | https://tokio.rs/tokio/tutorial | https://github.com/tokio-rs/tokio | https://tokio.rs/blog |
| async-graphql | https://async-graphql.github.io/async-graphql/en/index.html | https://github.com/async-graphql/async-graphql | https://crates.io/crates/async-graphql |
| Tauri | https://tauri.app/ | https://github.com/tauri-apps/tauri | https://tauri.app/blog/ |
| wasm-bindgen / web-sys | https://rustwasm.github.io/wasm-bindgen/ | https://github.com/rustwasm/wasm-bindgen | https://rustwasm.github.io/docs/book/ |
| SurrealDB | https://surrealdb.com/docs | https://github.com/surrealdb/surrealdb | https://surrealdb.com/blog |
| sqlx | https://docs.rs/sqlx/latest/sqlx/ | https://github.com/launchbadge/sqlx | |
| WinFsp | https://winfsp.dev/ | https://github.com/winfsp/winfsp | |
| DirectX 12 / DirectML | https://learn.microsoft.com/en-us/windows/win32/direct3d12/directx-12-programming-guide | https://github.com/microsoft/DirectML | https://devblogs.microsoft.com/directx/ |
| WebAssembly(wasm32全般) | https://webassembly.org/ | https://github.com/WebAssembly | https://rustwasm.github.io/docs/book/ |

> ⚠️ **重要な注意(正直な開示)**: このURL一覧は、Web検索ツールを持たない
> セッションで学習データに基づき記載したものであり、**実在性・現在の
> 有効性・記載内容の正確性を検証していない**。特にAI(Claude含む)が
> このリストを鵜呑みにして実装や回答の根拠にすることは避け、
> **開発者自身が実際にアクセスして確認する**か、Web検索が使える
> セッションで一次情報を再確認してから利用すること。リンク切れ・
> リダイレクト・バージョン変更(特にAPIの破壊的変更)の可能性を
> 常に考慮する。新しい技術を追加する場合はこの表に追記していくこと。

## 2. AI駆動開発ツールに関する所感(2026-07-15、ユーザー所感として記録)

2026-07-15時点、ChatGPT等の汎用AIチャットは小規模なWebアプリ程度までは
開発できるものの、システムがある程度複雑・大規模になると出戻りが大きくなり、
一度に扱えるプログラムサイズにもすぐ限界が来る傾向がある。

Claude Code / Claude Desktopは、ローカルドライブを直接指定してファイルの
読み書きができ、GitHubリポジトリの読み出し(本プロジェクトのような
複数リポジトリにまたがるエコシステム)にも対応できるため、本プロジェクトの
ような規模のAI駆動開発には適していると考えられる。新しくAI駆動開発環境を
セットアップする際の選択肢として推奨する。

---

# 技術スタック・開発ルール(open-web-server)

このリポジトリ、および関連プロジェクト(`open-runo`/`aruaru-db`/`aruaru-web`/
`open-raid-z`/`poem-cosmo-tauri`)で開発・保守を行う際は、以下を基本方針とする。
作業ドライブは `F:\open-runo`(E:ドライブは2026-07-10に消失、以後Fが実体)。
この節は [`open-raid-z`](https://github.com/aon-co-jp/open-raid-z) の
`CLAUDE.md` を正本とし、各プロジェクトへコピーして同期する
(最終同期: 2026-07-11、open-raid-z側の2026-07-10方針転換を反映)。

## 方針転換(2026-07-10、最終確定)

ユーザー指示により以下へ転換・確定。**Tauri・Poem・WunderGraph Cosmo(有料版
含む)を外部パッケージ/ライブラリとして直接依存させることはしない**。ただし
各ツールが提供する**機能・API形状・体験には互換性を保ち**、Rust標準ライブラリ
+ tokio/hyper で自前実装して置き換える(依存だけを断ち、機能面の互換性は
維持する)。**`poem-cosmo-tauri` と `open-runo` は2リポジトリを同時並行で
開発する**(2026-07-10、再確定)。どちらもTauri/Poemを含まない構成。
実装(例: crates/open-runo-routerのPoem→tokio/hyper移行)はpoem-cosmo-tauri
側で先行させ、動作確認できたファイルをopen-runoへミラーする運用とする。

**このリポジトリ固有の既知ギャップ**: `open-web-server-gateway` クレートは
本節執筆時点(2026-07-11)でまだ `poem`/`poem-openapi` パッケージに直接依存
したままで、tokio/hyper直接実装への移行は未着手。フロントエンド
(aruaru-web ネイティブUI相当)を持たないバックエンド専用リポジトリのため、
上記の「WASMフロントエンド」方針は直接は適用されないが、バックエンドの
Poem依存除去は他リポジトリと同じ方針に従うべき残作業として認識している。

**poem-cosmo-tauri と open-runo の違い(2026-07-11、ユーザー確認済み、
open-raid-z正本より転記)**: 両者は共通コア(Cosmo有料版機能のOSS Rust
再実装)を持つが**全く違うリポジトリのプロジェクト**であり統合対象では
ない。poem-cosmo-tauri はさらに範囲が広く、Poem/Tauriの**全機能を
AI駆動開発で一から自作・再現する**という上乗せ目標を持つ(open-runoには
ない)。詳細は open-raid-z の `CLAUDE.md` を参照。

## フロントエンド(2026-07-10、方針更新)

- Tauriパッケージには直接依存しない。ただしTauriのデスクトップUI体験・
  `invoke()`的なコマンド呼び出しインターフェースとは互換性を保つ。
- **HTML5/CSS3・TypeScript・Bootstrap・Node.jsのスタックは廃止**。
  Rustをメイン言語としてフロントエンドとバックエンドを統合し、
  **WebAssembly (WASM)** に置き換える(コンパイル対象はRust →
  `wasm32-unknown-unknown`)。DOM操作・`invoke()`相当の呼び出しは
  Rust製WASMモジュール側で行い、TypeScript/Node.jsのビルドチェーンには
  依存しない。https://webassembly.org/ | https://rustwasm.github.io/
- open-web-server自体はバックエンド専用リポジトリのため直接のWASM UIは
  持たないが、将来の管理画面(ロードマップ参照)はこの方針に従いRust/WASMで
  実装する(Tauriは使わない)。

## バックエンド・コア

- **Rust**(メイン言語、標準ライブラリ中心): https://www.rust-lang.org/ja/ | https://github.com/rust-lang/rust
- **tokio** + **hyper**(Webフレームワークなしで直接HTTPサーバを自前実装):
  https://tokio.rs/ | https://docs.rs/hyper/latest/hyper/
- Poemパッケージには依存しないが、Poemのルーティング/ハンドラAPI形状とは
  互換性のあるインターフェースを維持しながらtokio/hyper直接実装へ移行する
  (本リポジトリの `open-web-server-gateway` は上記「既知ギャップ」の通り
  この移行がまだ未実施)。

### パフォーマンス・並行処理方針(2026-07-13、ユーザー指示)

システム全体として、4層4重の通信・DB冗長化によるハイセキュリティを
保ちつつ、ハイパースレッディング/マルチコア/マルチスレッドを活かした
高速性を両立させる。**非同期(tokio、マルチスレッドランタイム)を基本**
とし、必要な場面(CPU負荷の高い計算・厳密な順序保証が必要な処理等)での
み同期処理を用いる。実装はRust + tokio/hyper(Poem互換のAPI形状は
維持しつつ、`poem`パッケージには直接依存しない——既存方針の通り)を
中心とする。具体的な着眼点: (1) `#[tokio::main]`のランタイムflavorが
誤ってcurrent_threadに固定されていないか確認する、(2) async関数内で
同期I/O(`std::fs::*`等)やCPU負荷の高い処理を直接呼ばず、
`tokio::task::spawn_blocking`へ退避する、(3) チェックサム計算・圧縮・
統計処理等のCPU律速な処理は`rayon`等によるデータ並列化を検討する、
(4) セキュリティクリティカルなホットパス(レート制限・リプレイ対策等)の
排他ロックが並行スループットのボトルネックになっていないか確認する。

## このリポジトリ固有の役割(2026-07-13、要約を統合・整理)

open-web-server は、3Dオンラインゲームのアイテム課金や、クレジットカード
決済のような金融データを扱う、24時間365日ノンストップ運用の
ミッションクリティカルな Web サーバー。**Rust + tokio/hyper**(Poemには
直接依存しない、2026-07-10のスタック転換済み。ルーティング/ハンドラの
API形状はPoem互換)で実装し、**4層防御通信による高セキュリティと
高速性の両立**、および**ZFS互換(open-raid-z)とACID互換(PostgreSQL)の
ハイブリッド技術**を核として、`aruaru-db`・`open-raid-z`・`open-runo`と
連携する多層防御アーキテクチャにより、ネットワーク瞬断・プロセス
再起動・リトライが起きても「二重課金」も「データ消失」も起こさない
設計を実現する。

`open-web-server-wire`(4層防御通信: TLS 1.3 → 相互認証 → AEAD
ペイロード暗号化 → seq/timestampリプレイ対策)→
`open-web-server-ledger`(冪等WAL + 3ホップコミット + 独立監査ログ +
マルチリージョン同期レプリケーション)→ `open-runo`(Federation
Gateway)→ `aruaru-db`(分散Git-on-SQL、ZFS互換スナップショット連携
込み)の経路で、二重課金・データ消失を防ぐ。詳細な到達状況は下記
「拡張要件」節を参照。

### 拡張要件(2026-07-11、ユーザー指示——目標アーキテクチャ、実装は段階的に)

> ⚠️ **通信層(3-④)の位置づけ訂正・再検証(2026-07-23、日英Web検索で
> 裏取り)**: ユーザーから「本当に最先端の4層4重通信か」と再検証を
> 求められ、改めて日英両言語で調査した。①TCP(権威パス)・②UDP
> (即時通知)・③QUIC(単一経路)は現行の実務(決済業界のスマートリトライ、
> 暗号資産取引基盤でのgRPC/QUIC系採用例)と整合することを確認できた
> ([GR4VY: Payment retry logic 2026](https://gr4vy.com/posts/payment-retry-logic-explained-smart-retries-for-failed-transactions-in-2026/)、
> [gRPC low latency trading 2026](https://www.sachith.co.uk/grpc-when-low-latency-really-matters-ci-cd-automation-practical-guide-mar-8-2026/))。
> **しかし④(`aggligator`によるMPTCP/SCTP代替)は、技術的には正直な
> 実装だが、実際の金融機関が「複数物理経路の冗長化」を実現する方法とは
> レイヤーが異なる**——金融機関は物理経路冗長化を**SD-WAN(複数ISP/
> 専用線をネットワーク層で束ねる、サブ2秒フェイルオーバー)**という
> インフラ層で解決しており、アプリケーションコード側でMPTCP的な集約を
> 自前実装する構成は業界の主流ではないことを確認した
> ([Cisco: SD-WAN for Financial Services](https://www.cisco.com/c/dam/m/en_us/solutions/industries/financial-services/new-financial-services-landscape-of-networking/SD-WAN-for-Financial-Services.pdf))。
> `aggligator`自体は実在する現役メンテナンスのクレートであり嘘は無いが
> (`mptcp_channel`モジュールdoc参照)、「これが金融業界の最先端の
> 物理経路冗長化そのものだ」という主張は誇張であり、正しくは「本物の
> SD-WAN/ネットワークインフラ層の冗長化が無い開発環境における、
> アプリケーション層での代替・次善策」という位置づけである。本番運用
> では、この層の真の代替はSD-WAN等のネットワークインフラ導入であり、
> `mptcp_channel`はそれが無い場合のソフトウェアのみでの次善策として
> 維持する(削除はしない、正直な位置づけの明記のみ)。

`open-web-server` と `poem-cosmo-tauri`(または `open-runo`)を用い、さらに
**PostgreSQL・`aruaru-db`・`open-raid-z`** を組み合わせて、3Dオンライン
ゲームの課金アイテム・金融データ・証券データ・クレジットカード情報等が
**ネットワーク上で紛失しない**ことを目的とした以下の仕組みを実装する。

**2026-07-11 改訂: 三層三重 → 四層四重へ拡張(ユーザー指示・ネット調査済み)**。
当初「TCP-IP・UDP-IPの三層三重通信」としていたが、ユーザーの指摘により
2026年時点の通信・DB冗長化のより現実的な到達点を調査した結果、
「TCP+UDPの2種類だけ」は最新の実践として十分ではなく、以下の**4層4重**
構成が実在の技術で裏付けられると判断し、目標を書き換える(出典は本節末尾)。

1. **VersionLessAPI(バージョンレス)とバージョン管理のハイブリッド**:
   エンドポイント自体はVersionLessAPI(open-runo/poem-cosmo-tauriのcosmo
   部分が既に提供)としつつ、データそのものは `aruaru-db`(Git-on-SQL、
   コミット単位の変更履歴)でバージョン管理する——APIはバージョンレス、
   データは完全な変更履歴を保持、というハイブリッド。(変更なし)
2. **Git管理 + ディスク冗長化基盤(2026-07-11、ZFS↔DATABASEの関連性を
   ネット調査の上で追記)**: `aruaru-db` の Git-on-SQL 特性を使い、課金
   アイテム/金融/証券データの全変更をコミットとして記録し、任意時点への
   復元・差分監査を可能にする。`open-raid-z`(RAID-Z2/Z3相当のディスク
   冗長化、実体はZFS類似設計)をこのGit履歴・データ本体の永続化層の冗長化
   基盤として組み合わせる。**ZFS系ストレージとDATABASE(PostgreSQL/
   aruaru-db)の読み書きには実務上の裏付けのある関連性があり、単なる
   「ディスク冗長化」以上の直接的なメリットがある**:
   - **チェックサムの多層防御**: ZFSは全ブロックを読み取り時に検証し、
     ext4等では見逃されるサイレント破損を検出できる。PostgreSQL自身の
     チェックサムとは異なる障害モードを捕捉するため、両方を有効にする
     ことが推奨される([PostgreSQL on ZFS: Tuning, Snapshots,
     Pitfalls](https://sumguy.com/postgresql-on-zfs-tuning-snapshots/))。
   - **Copy-on-Writeによるpartial write対策**: ZFSは既存データを
     決してその場で上書きしないため、部分書き込み(torn page)への
     天然の防御になる——ZFSの上で動かす場合、PostgreSQLの
     `full_page_writes`を無効化しても安全という実務知見がある(同上)。
   - **ZIL/SLOGによる同期書き込みの耐久性**: ZFS Intent Log(ZIL)は
     同期書き込み(DBのトランザクションコミットが典型例)のデータを
     確定応答前にログへ書き込み、専用の高速デバイス(SLOG)で
     オフロードできる——PostgreSQLのWAL・aruaru-dbのコミット確定という
     「同期書き込みで確実性を保証する」場面と直接関係する
     ([Workload Tuning, OpenZFS
     documentation](https://openzfs.github.io/openzfs-docs/Performance%20and%20Tuning/Workload%20Tuning.html))。
   - **recordsizeチューニングによる書き込み増幅の回避**: ZFSは
     recordsize単位でCopy-on-Writeするため、DBの実際のページ/ブロック
     サイズ(PostgreSQLは8KB等)とrecordsizeが不一致だと書き込み増幅が
     発生する。DBデータセットのrecordsizeをDB側のブロックサイズに
     合わせることが推奨される
     ([ZFS on Postgres: Recordsize Mismatch and Write
     Amplification](https://tech-champion.com/database/postgresql/zfs-on-postgres-recordsize-mismatch-and-write-amplification/))。
   - **aruaru-db(Git-on-SQL)とZFSスナップショット/クローンの概念的親和性**:
     ZFSのスナップショットはCopy-on-Writeブロックへの参照であり、
     `zfs clone`はスナップショットを起点に分岐(Gitのブランチに相当する
     操作)でき、`zfs send`/増分sendでリモートプールへ複製できる——
     Gitのコンテンツアドレス指向な履歴管理とは実装が異なるが、
     「変更前のブロックを保持したまま新しい版を作る」という設計思想は
     共通する([Using ZFS to Version Control Large
     Datasets](https://gist.github.com/CMCDragonkai/1a4860671145b295fe7a4d8bc3968e87)、
     [ZFS Essentials: Copy-on-write &
     Snapshots](https://www.open-e.com/blog/copy-on-write-snapshots/))。
     これにより、aruaru-dbのGitコミット履歴(アプリケーション層の版管理)
     とは**独立した**、ファイルシステム層のスナップショット/複製という
     もう1系統の冗長性を追加できる——片方(Gitコミット履歴)が壊れても
     もう片方(ZFSスナップショット)から復元できる、という二重化。
     **調査結果と次回新規開発予定(2026-07-11、ユーザー判断)**: aruaru-dbが
     使うRaft分散合意によるレプリケーションとZFSスナップショットを直接
     統合する確立された技術・実装は調査時点(2026-07-11)で既存の文献からは
     見つからなかった。しかし**これは「確立技術が無いから断念する」では
     なく「新規性のある発見であり、実装可能なので次回パスで新規開発する」
     という判断とする**(ユーザー指示)。具体的な着眼点: aruaru-dbが
     Raftログエントリ(コミット)を確定するタイミングに合わせて`open-raid-z`
     側のZFS類似スナップショットを同期的に(または非同期でベストエフォート
     に)取得することで、アプリケーション層(Gitコミット履歴)とファイル
     システム層(ZFSスナップショット)の**2つの独立した版管理機構の間に
     時刻・トランザクション単位での対応関係**を持たせる——これにより
     「Gitコミット履歴からの復元」と「特定時点のZFSスナップショットからの
     復元」のどちらでも同じ論理的な状態に到達できることを保証する、という
     新規の統合パターンになりうる。既存の確立技術が無い分野なので、
     設計・プロトタイプ・実バイナリでの検証を伴う本格的な開発タスクとして
     次回パス以降で着手する。
   - これらは`open-raid-z`側の実装(スナップショット・チェックサム・
     recordsize相当の設定)を、単なる「下にあるディスク冗長化層」ではなく
     「DB書き込みパスと積極的に協調させるべき層」として扱うべき根拠となる。
     具体的な実装(recordsize設定の露出、ZIL/SLOG相当の同期書き込み
     経路の追加、**aruaru-dbコミットとZFSスナップショットのタイミング連携
     [次回新規開発予定、上記参照]**等)は今後のパスで検討する(今回は
     ドキュメント上の関連性整理のみ、コード変更なし)。
3. **通信層の四重化(TCP-IP・UDP-IP・QUIC/MPQUIC・MPTCPまたはSCTP)**:
   単純な「TCP1系+UDP1系」の二種類ではなく、**性質の異なる4つの伝送方式**
   を並行させることで、単一プロトコル・単一経路の欠陥(輻輳制御の弱さ・
   単一NIC/回線への依存等)からも独立した耐障害性を持たせる:
   - **① TCP-IP**(既存、確実な到達保証が必要な本体データ用途、権威パス)
   - **② UDP-IP**(既存実装済み、低遅延の即時通知・ハートビート用途、
     fire-and-forget)
   - **③ QUIC(理想的にはMultipath QUIC=MPQUIC)**: UDP上に構築されるが
     TLS1.3組み込み・0-RTT再接続・単一コネクション内での複数ストリーム
     多重化を持ち、TCP/UDPどちらとも異なる耐障害特性を持つ第3の伝送方式。
     MPQUICは複数の物理経路(例: Wi-Fi+モバイル回線)に単一のQUIC
     コネクションを分散できる([Multipath QUIC, ACM CoNEXT
     2017](https://dl.acm.org/doi/10.1145/3143361.3143370))。
   - **④ Multipath TCP(MPTCP)またはSCTP(CMT-SCTP)**: 単一の論理
     コネクションを複数の物理ネットワークパス(マルチホーミング)へ
     同時分散させることで、通信「経路」自体の冗長化を担う——①②③が
     主に「プロトコルの性質」による冗長化であるのに対し、④は「物理経路」
     による冗長化という異なる軸を追加する
     ([CMT-SCTP and MPTCP Multipath Transport Protocols: A Comprehensive
     Review](https://www.mdpi.com/2079-9292/11/15/2384))。
   - 既存の`open-web-server-wire`の「4層防御通信」(TLS→相互認証→AEAD
     payload暗号化→seq/timestampリプレイ対策、2026-07-11に3層から4層へ
     拡張)はセキュリティ層であり、この4層4重通信(伝送路の冗長化)とは
     別軸として両立させる(前回HANDOFFの整理を維持)。
4. **DATABASE書き込みの四重化(PostgreSQL・aruaru-db・マルチリージョン
   同期レプリケーション・独立監査ログ)**: 単純な「PostgreSQL+aruaru-dbの
   2箇所」ではなく、以下4つの独立した永続化先へ同一トランザクションを
   反映する:
   - **① PostgreSQL**(ACIDトランザクション保証。金融システムに
     eventual consistencyは許されずACIDが必須、2026年のフィンテック新規
     プロジェクトでもPostgreSQLがデフォルト選択であり続けるとされる —
     [Best Database for Financial Data: Guide
     2026](https://www.ispirer.com/blog/best-database-for-financial-data)
     参照)
   - **② aruaru-db**(Git履歴・分散耐障害性、既存踏襲)
   - **③ マルチリージョン同期レプリケーション**: 地理的に離れた
     リージョン間で同期複製することで、単一データセンター障害からの
     独立性を確保する。同期方式は一貫性を保つがレイテンシとのトレード
     オフがあり、非同期方式は性能面で有利だが障害時のデータ損失リスクが
     残る、というトレードオフを踏まえて選択する
     ([Architecture Strategies for Designing for Redundancy, Microsoft
     Azure Well-Architected
     Framework](https://learn.microsoft.com/en-us/azure/well-architected/reliability/redundancy))。
   - **④ 独立した監査用トランザクションログ**: 金融機関が実際に採用する
     パターンとして、主系とは**別システムの冗長トランザクションログ**を
     保持し、二重処理やデータ不整合の検知・突き合わせに用いる——これは
     ①②③のような「同一データの複製」ではなく「独立した検証手段」という
     異なる役割を持つ第4の永続化先。
   - `open-runo-db::DualBackend`(またはこのリポジトリ固有の同等機構)の
     整合性自動検証・自動修復パターンを、2系統から4系統へ拡張する形で
     踏襲する。

**実装方針**: 上記は目標アーキテクチャ全体像であり、一度に全て実装しようと
せず、段階的に検証可能な単位に分割して進めること。各段階で実バイナリ・
実ネットワーク通信による検証を行い、型チェックのみで「完了」と報告しない。
詳細な進捗は本ファイルのHANDOFF節に記録する。

**進捗(2026-07-13更新、監査ログ実装後)**: (4)の**④独立監査
トランザクションログを実装**(`open-web-server-ledger::audit_log::
FileAuditLog`)。PostgreSQL/aruaru-db/マルチリージョン同期レプリケーション
のいずれとも技術的に独立した追記専用ファイルへ、`Ledger::commit()`が
WAL先行書き込み直後に1レコード(SHA-256チェックサム付き)を追記する。
`scan_and_verify()`でサイレント破損を検出、`reconcile()`でWAL側の確定
済みキー集合と突き合わせて「監査ログにあるがWAL未確定」「監査ログ内で
同一キー重複」を検出できる。`Ledger::enable_audit_log(path)`で任意
有効化、書き込み失敗は権威パスをブロックしない(UDP冗長経路と同じ設計
方針)。実ファイルI/O・チェックサム破損検出・突き合わせレポート・
`Ledger::commit`経由の統合の計4テストで実証済み(`cargo test -p
open-web-server-ledger`で13件中4件が新規)。(4)の①PostgreSQL(前回実装、
未検証)・②aruaru-db(未着手)・③マルチリージョン同期レプリケーション
(未着手)・④独立監査ログ(今回実装)という状態。
**進捗(2026-07-13、通信層の四重化)**: 上記(3)のうち①TCP-IP・②UDP-IPに加え、
**③QUICを実装**(`open-web-server-wire::quic_channel`、`quinn`クレート、
実TLS1.3ハンドシェイク+双方向ストリームの実UDPソケット結合テストで検証済み。
単一経路QUICであり、MPQUICへの拡張は範囲外)。
**④MPTCP/SCTPは調査の上、正直なブロッカーと判断し代替実装を追加**
(`open-web-server-wire::mptcp_channel`)。このWindows開発環境では
カーネルMPTCP(Windowsにネイティブサポート無し)・カーネルSCTP
(主要Rustクレート`lksctp`/`sctp-rs`/`tokio-sctp`はいずれもLinux
`lksctp-tools`前提、Windows版`sctp-sys`は「実験的」ドライバ依存)の
いずれも実ソケット検証が不可能であることを確認した。そのため、
同じ目的(物理経路マルチホーミングによる伝送路冗長化)をユーザー空間で
実現する`aggligator`/`aggligator-transport-tcp`クレート(公式docに
"serves the same purpose as Multipath TCP and SCTP... completely
implemented in user space"と明記)を採用し、実ループバックTCPソケット上の
集約接続でのラウンドトリップ結合テストで検証した。**これは本物の
カーネルMPTCP/SCTPではない**——調査の詳細・判断根拠は
`mptcp_channel`モジュールdocに明記。
上記(4)のうち**①PostgreSQLのWAL実装を追加**(`open-web-server-ledger::PostgresWal`、
`sqlx`クレート、実`BEGIN`/`COMMIT`トランザクション境界。**ただしこの
サンドボックス環境には到達可能なライブPostgreSQLが無く実DB接続検証は
未実施**——SQL構築ロジックの単体テストと`DATABASE_URL`設定時のみ動く
`#[ignore]`統合テストで検証可能性を確保)。**④独立監査ログ・
③マルチリージョン同期レプリケーションも実装完了**
(`open-web-server-ledger::audit_log::FileAuditLog`・`multi_region::
MultiRegionReplicator`、実SQLiteリージョン2つへの同期書き込み+
厳格/N-of-M縮退の両障害ポリシーを実I/Oで検証済み、詳細は上記進捗ノート
参照)。**これで(4)は概念上4系統(①②③④)すべて実装済み**
(①のみ実PostgreSQL接続での検証は未実施だったが、**2026-07-13の別パスで
WSL2上のライブPostgreSQLに対して実接続検証済みとなった**——詳細は本節
末尾の同日付HANDOFFエントリ参照。これで(4)は①②③④すべて実装・検証済み)。
(1)は書き込み側は既に
機能済み、読み出し側(commit_id指定クエリ)が未着手(調査済み・下記参照)。
**(2)のaruaru-db×ZFSスナップショット連携は aruaru-db側で第一段実装を
完了**(`aruaru-dist::snapshot_pairing`+`raid_z_backend`、詳細は
aruaru-db側のCLAUDE.md HANDOFF参照)。残るは(1)の読み出しAPIのみ。
**(1)について今回調査した結果(未着手のまま、理由を明記)**:
`Ledger::commit()`のTCP経由フォワード先(`forward_once`)は現状
`open-runo`のHTTPエンドポイントへのモックであり、本リポジトリ単体には
実際のaruaru-db連携コードが存在しない(`open-runo`/`aruaru-db`側の
実装を跨ぐ)。`MutationReceipt.db_commit_id`は既に配線されており
(aruaru-db発行のcommit_idをそのままクライアントへ返す設計、上記
`forward_once`の`db_commit_id`必須チェック参照)、これ自体はVersionLessAPI
+ Git版管理ハイブリッドの「書き込み側」の実質的な配線と言える。しかし
「commit_idを指定して過去状態を問い合わせる」読み出し側のクエリ
API(拡張要件(1)が真に求める新規ギャップ)は`open-web-server`側に
一切存在しない——`open-web-server-gateway`のハンドラ一覧
(`grant_item`/`charge`等)を確認したが、GET系の状態照会エンドポイント
自体がまだ無く、追加するには`open-runo`側のFederation Gateway経由で
aruaru-dbへの読み出しルートを新設する必要がある(open-runo/aruaru-db
側の実装を要する2リポジトリ以上の作業)。1パスで安全に検証可能な単位に
収めるため今回は見送り、次回パスで`open-web-server-gateway`に
`GET /internal/db/state/:target/at/:commit_id`相当のハンドラ第一実装
(open-runo側の対応する読み出しエンドポイントとセットで)に着手する。

## API設計思想(参考・概念のみ)

- **VersionLess API**という考え方を参考にする(WunderGraphのブログ/podcast参照)。
- **WunderGraph Cosmo**: パッケージとしては直接依存させない。GraphQL
  Federation / VersionlessAPI というAPI形状・コンセプトのみ参考にし、
  Rust標準+tokio/hyperで互換性を保ちつつ自前実装する。
  https://github.com/wundergraph/cosmo

## 契約不要の独自AI(open-cuda × aruaru-llm SET、2026-07-18追記、正本はopen-raid-z参照)

外部AI事業者との有償契約・APIキー(OpenAI等)を必要としない、自前完結の
AI機能が必要になった場合は、`open-cuda` + `aruaru-llm` のSET構成を標準
として使うこと。詳細は`open-raid-z/CLAUDE.md`の同名節を参照。

## 「分身の術」構成の対象拡大(2026-07-18追記、正本はopen-raid-z参照)

このリポジトリ(`open-web-server`)が先行実装した「分身の術」
(共有バックエンドインスタンスへの動的テナント登録、個別インストール
不要)を、`open-cuda`・`aruaru-llm`・`RPoem`・`RCosmo`・`open-raid-z`・
`aruaru-db`にも適用する。管理は`open-easy-web`側の
`appserver_registration.rs`を拡張して行う想定。現状`aruaru-llm`にのみ
`src/tenants.rs`実装済み、他への展開・`open-easy-web`側の統合は未着手
(次回以降の実装対象)。詳細は`open-raid-z/CLAUDE.md`参照。

## 関連プロジェクト

- **open-runo**(poem-cosmo-tauriと同時並行開発。2026-07-10付けで開発再開):
  https://github.com/aon-co-jp/open-runo
- **open-web-server**(このリポジトリ): https://github.com/aon-co-jp/open-web-server
- **aruaru-db**: https://github.com/aon-co-jp/aruaru-db
- **open-easy-web**(第二のKUSANAGI、ドメイン/サブドメイン簡単登録+HTTPS
  自動監視/発行/更新の易操作ツール。高速化機能は含まない、2026-07-13に
  aruaru-webから分離): https://github.com/aon-co-jp/open-easy-web
- **aruaru-web**(2026-07-13廃止。役割はopen-easyweb(易操作)と
  open-runo/poem-cosmo-tauri(高速化)へ分割継承済み): https://github.com/aon-co-jp/aruaru-web
- **open-raid-z**(開発ルールの正本): https://github.com/aon-co-jp/open-raid-z
- **rs-to-readme**: https://github.com/aon-co-jp/rs-to-readme
- **poem-cosmo-tauri**(open-runoと同時並行開発。Poem→tokio/hyper移行の
  実装先行地点): https://github.com/aon-co-jp/RPoem

### テナント別方針: aruaru.tokyo / audiocafe.tokyo(2026-07-14、ユーザー指示・訂正あり)

- **aruaru.tokyo** — `open-easy-web`用に用意されたドメイン。TenantRegistryへの
  登録対象はこちら。
- **audiocafe.tokyo** — 実在するドメインだが、`open-easy-web`のテナントとして
  登録する対象**ではない**(2026-07-14、ユーザー訂正)。別の使い道として
  以下の構成方針のみ記録しておく(TenantRegistryへの登録は行わない)。
  - **現状(2026-07中旬)**: PHPベース。ApacheがCONOHA VPS上で稼働している
    想定(具体的なポート/構成は未調査)。
  - **当面の方針**: PHPをいきなり置き換えるのではなく、**Apache配下で
    `open-runo`を高速化ミドルウェアとして動かす**構成にする(open-runoは
    高速化担当)。
  - **将来方針**: なるべく早い段階でRust + Poemベースへ移行し、AIによって
    動的に変化するサイトにする。
  - 次回(PC版)調査事項: CONOHA VPS上のApache/PHPの実配置(ポート、
    `sites-enabled`構成)。

## 運用ルール

- **開発中はこの`CLAUDE.md`を、コード変更のコミット/pushと必ず一緒に push する**。
- 実装で迷った場合は、学習データからの推測より公式ドキュメントを優先して参照する。
- 作業ドライブが変わった場合は、この節と関連プロジェクトの引き継ぎ資料を更新する。
- **ローカル作業ドライブ(`F:\open-runo`)上の各リポジトリは、常にリモート
  (GitHub)の最新コミットに追従させておくこと**(`git fetch`/`git pull`を
  こまめに実行する。ローカルにのみ存在する未コミット変更がある場合は、
  上書き前に必ず内容を確認し、必要なら `git stash` で退避してから最新化
  する)。
- **無人自動開発(確認不要・自動デバッグ)のタイミングでは、スケジュール実行待ちに
  せず、1パス内でできる限り連続して作業を進める**こと。小さく検証可能な単位
  (1ハンドラ/1機能ごとに `cargo test` → commit → push)を保ちながらも、
  次の増分に進む前にバックグラウンド待機で止まらない。
- **各無人開発パスの最後には、必ず以下を実行すること**(ユーザー指示、
  2026-07-11): (1) 世界10ヶ国語のREADME(`README-<言語>.md`、日本語・
  英語・中国語簡体字・韓国語・スペイン語・フランス語・ドイツ語・
  イタリア語・ロシア語・アラビア語)を、そのパスで行った実装内容に
  合わせて更新する、(2) 他プロジェクトへのお引越し可能ファイル
  (`PORTING.md`)を同様に最新の実装内容に合わせて更新する、(3) この
  開発環境ルール(`CLAUDE.md`)のHANDOFF節・現状節を更新して保存する、
  (4) 上記(1)〜(3)を含む全ての変更をコミットしてpushする。この4点を
  終えてから、そのパスを終了する。
- **ドキュメント(parity調査・ギャップ一覧・HANDOFF等)に「未調査」「未着手」
  「意図的に先送り」「将来検討」等と記録されている項目を見つけた場合、
  それは承認待ちの提案ではなく、次に着手すべき実装対象そのものである**
  (ユーザー指示、2026-07-12)。「ご指示はありますか?」のように追加の
  確認を求めて手を止めず、確認不要でそのまま実装を進めること。
  優先度・実現可能性の判断は自分で行ってよいが、「未着手だから今回は
  見送る」という判断そのものをユーザーへの確認なしに下してはならない
  ——見送る場合も、まず着手を試み、真に不可能/著しく非現実的と判明した
  場合のみ、その理由をドキュメントに明記した上で次の項目に進む。
- **技術選定・仕様確認で迷った場合、必要に応じて日本語と英語の両方で
  Google検索し、Claude(自分自身)の知識・推論も動員し、GitHubでも
  調査すること**(ユーザー指示、2026-07-13)。
  学習データからの推測だけに頼らず、実在するクレート・ライブラリの
  現状(バージョン・メンテナンス状況・プラットフォーム対応)や、
  最新の実務知見(2026年時点のベストプラクティス等)を実際に検索して
  裏付けを取ってから実装判断を下す。日本語のみ・英語のみでは見つからない
  情報が言語を変えると見つかることがあるため、両言語での検索を基本とする。
- **日英Web検索の結果、CockroachDB/TiKV等の最先端の実運用システムが
  既に対応済みと判明した技術的ギャップは、「今のところは大丈夫」という
  報告に留めず、確認を求めず自動でそのまま実装に着手すること**
  (ユーザー指示、2026-07-23。正本は`open-raid-z/CLAUDE.md`同日エントリ
  参照)。
- **よほど確認が必要な場面(重大な破壊的操作・仕様の根本方針転換等)を
  除き、確認を求めて手を止めないこと**(ユーザー指示、2026-07-13)。
  技術選定や実装方法で分からないこと・迷うことがあれば、まず上記の通り
  日本語・英語両方でのGoogle検索・GitHub調査を行い、それでも判断が
  つかない場合は自分の工学的判断で最も妥当な選択をして実装を進める。
  「〜については確認が必要です」と言って作業を止め、ユーザーの回答を
  待つことを既定の振る舞いにしない。
- **ユーザーが開発方針・開発環境ルールを口頭で示した場合、それを記憶だけに
  頼らず必ずこの`CLAUDE.md`(該当リポジトリのHANDOFF/運用ルール/関連
  プロジェクト等の適切な節)に書き込み、その場でコミット/pushすること**
  (ユーザー指示、2026-07-14)。「毎回保存」とは、方針が更新されるたびに
  都度反映することを指し、セッション末尾やHANDOFFタイミングまで
  まとめて後回しにしない。
- **バックグラウンド実行(ビルド・テスト・サブエージェント)を「見失わない」
  ための定期確認と、無人での自動再実行**(ユーザー指示、2026-07-18、
  正本は`open-raid-z/CLAUDE.md`参照)。背景: 実際に発生した事象として、
  (a) サブエージェント並列起動時、完了通知前にタスク管理側のIDが失効し
  `No task found`となった(実作業自体は`git status`/`git diff`で裏取り
  でき正常完了していた——**タスク管理メタデータの消失と実際の作業結果は
  別物**)、(b) サブエージェントが最終応答として実装要約ではなく独り言的な
  テキストのみ返した(これも実際にはファイル変更が完了していた)、
  (c) 長時間ビルドがタイムアウトで打ち切られ`could not compile`相当の
  ログが出たが実際は単なる時間切れだった(タイムアウトを伸ばして再実行
  したら成功)。対応方針: (1) バックグラウンド処理が動いている間は放置
  せず一定間隔で状態を能動的に確認する(無意味な高頻度ポーリングはしない)。
  (2) タスク管理システムの応答を鵜呑みにせず、`git status`/`git diff`・
  ビルド/テストログの実際の中身(本物のコンパイルエラーかタイムアウトに
  よる強制終了(exit code 124/143等)かの区別)・生成物の実在確認で必ず
  裏取りする。(3) 裏取りの結果、作業が実際に失われている/失敗している
  場合は確認を求めず自動的に再実行・修正する。(4) 作業自体は完了して
  おり通知だけ欠落していた場合は、二重実行を避けその旨を記録して先に
  進む。(5) これらの判断はユーザーへの確認なしに自分で行ってよい。

## 現状(このリポジトリ固有)

- `cargo check --workspace` / `cargo test --workspace` は成功する(4クレート構成、
  2026-07-13時点(マルチリージョン同期レプリケーション実装後)で
  全35テストがgreen(+1件は要ライブPostgreSQLの`#[ignore]`): gateway 4件 /
  ledger 17件(postgres_wal SQL構築ロジック4件・audit_log単体3件+
  `Ledger::commit`経由の統合1件・multi_region単体3件+`Ledger::commit`
  経由の統合1件を含む) / wire 14件(quic_channel結合テスト2件・
  mptcp_channel結合テスト1件を含む)。
- 4クレートの実装(`core`/`wire`/`auth`/`payload_crypto`/`tls`/`ledger`/`gateway`の
  各handler・middleware)はスタブなし。`todo!()`/`unimplemented!()`/`TODO`/`FIXME`は
  リポジトリ全体で0件(2026-07-11巡回時点でも再確認済み)。`handlers/wal.rs` の
  `InMemoryWal` は本番実装(sled/RocksDB/aruaru-db)への差し替え前提の参照実装で
  あることをdocコメントで明示済み — これは「隠れたスタブ」ではなく意図した設計。
- `open-web-server-gateway` に OpenTelemetry 連携(`src/telemetry.rs`)を追加済み
  (2026-07-11)。`grant_item`/`charge` ハンドラがスパン化され、
  `OTEL_EXPORTER_OTLP_ENDPOINT` の有無で OTLP/HTTP エクスポートと標準出力
  フォールバックを切り替える。テストはインメモリエクスポータで検証。

## 運用ルール追記(2026-07-18、正本はopen-raid-zのCLAUDE.md参照) — 確認不要の自動継続・リミット解除後の自動再開

- **コンテキストウインドウ・5時間利用制限・その他のセッション中断が
  発生し、その後リミットが解除されて新しいセッションが開始された場合、
  「続けてよろしいですか」等の確認を挟まず、毎回自動的に前回セッションの
  続きの作業を再開すること**(ユーザー指示、2026-07-18)。具体的には:
  1. セッション開始時、各リポジトリの`git status`/`git log`と、この
     `CLAUDE.md`(および他プロジェクトのCLAUDE.md)のHANDOFF節・
     「次にすべきこと」記載を確認し、未完了・未pushの作業が無いかを
     まず裏取りする(タスク管理メタデータを鵜呑みにしない既存方針と
     同じ姿勢で、実際のgit状態を確認する)。
  2. 未完了作業が見つかった場合、ユーザーへの確認を求めず、そのまま
     自動的に検証(build/test)→修正→コミット→pushまで完了させる。
  3. 完了している場合は、各CLAUDE.mdの「次にすべきこと」「未着手・
     未完成」に記載された次の項目へ確認なしに着手する(既存の
     「未着手だからといって確認を求めて手を止めない」方針の延長)。
  4. 「続けてよろしければそのまま自動開発を継続します」のような、
     続行そのものを尋ねる確認は今後一切行わない(ユーザー指示、
     2026-07-18)。作業内容の要約・進捗報告はしてよいが、それは
     承認を求めるものではなく完了報告として書く。
  5. こまめにコミット・pushしておくことで、次回セッションが「どこから
     再開すべきか」を迷わず`git log`/CLAUDE.mdから機械的に判断できる
     ようにしておく(区切りがついた時点で都度コミット・pushする既存
     方針との組み合わせ)。


## 運用ルール追記(2026-07-19、正本はopen-raid-zのCLAUDE.md参照) — 白画面バグ等を見逃さない検証徹底

- **WEB/UIを持つ機能を実装した後は、ビルド成功・`cargo test`・curlでの
  ステータスコード確認だけで「完了」と報告せず、実際に画面が正しく
  表示される(白画面・レンダリング崩れ・コンソールエラーが無い)ところ
  まで確認すること**(ユーザー指示、2026-07-19)。
  1. ブラウザ操作が可能な環境では、実際にページを開いて表示内容
     (見出し・本文・想定した要素の存在)とコンソールエラーの有無を
     確認する。
  2. ブラウザ操作ができない環境では、少なくとも`curl`等でHTMLボディの
     中身を取得し、期待される文字列が実際に含まれているかを確認する
     ——ステータスコード200だけを見て「動作確認済み」としない。
  3. 白画面・エラー・期待した内容の欠落等の不具合が見つかった場合は、
     確認を求めず自動的に原因調査・修正・再確認まで行う。
  4. 本番ドメインが未取得・DNS未設定なだけの状態は上記の「白画面
     バグ」とは別物であり、混同しない(`localhost`確認で代替可)。



## セッション末尾チェックポイント(2026-07-25、リミット接近のため記録・未検証)

open-easy-web/open-raid-z/aruaru-dbとのSET構成として、標準単独メール
ディザスタバックアップ機能(`open_raid_z_core::offsite_backup`の
`EmailBackupTarget`を再利用、VPS分散同期の設定なしでも単体で動作する
設計)をバックグラウンドエージェントが実装中に、コンテキストリミット
接近のため中断。

**新規ファイル(未コミットだった作業をこのチェックポイントでコミット)**:
- `crates/open-web-server-gateway/src/handlers/disaster_email_backup.rs`
- `crates/open-web-server-ledger/src/disaster_email_backup.rs`
- 上記2ファイルを使うための`Cargo.toml`(gateway/ledger両方)・
  `handlers/mod.rs`・`main.rs`の配線変更。

**検証結果(2026-07-25、次回セッション開始時に実施)**: `cargo build
--workspace`警告のみ(既存のdead-code警告、今回の変更とは無関係)、
エラー無し。`cargo test --workspace --features
open-web-server-gateway/disaster_email_backup,open-web-server-ledger/
disaster_email_backup`は**153件全green**(gateway 110件+ledger 22件
[新規`disaster_email_backup`テスト2件含む]+wire 21件、postgres_wal
の1件はDATABASE_URL未設定によりignore、既存の想定通り)。上記の
「未検証」懸念は解消——実際にビルド・テストが通ることを確認済み。

- 次にすべきこと: (1) `cargo build --workspace`/`cargo test --workspace`
  を実行し実際に通ることを確認、(2) 問題があれば修正、(3) aruaru-db側の
  同種の実装(未着手)、(4) home PC/スマホ/タブレットを汎用バックアップ
  ターゲットとして扱えるという設計メモをopen-easy-web/open-raid-z側へ
  追記(未着手)。

## HANDOFF (直近の自動巡回ログ、上が最新)

### 2026-09-24 実障害: 全ドメインの証明書更新が失敗していた → 修正・全ドメイン更新済み

- **症状**: 2026-09-24 03:07 の certbot-renew が「All renewals failed」。Let's Encrypt の応答は
  `unauthorized ... /.well-known/acme-challenge/<token>: 404`。放置すると 2026-10-11 の runo.tokyo から
  順に全サイトの HTTPS が切れる状態だった(realdata.pro のデプロイ作業中に発見)。
- **原因**: certbot は webroot 方式(`/var/www/acme-webroot`)で認証ファイルを置く。前段が open-web-server に
  切り替わった後、このディレクトリを配信する仕組みが無く、`challenge_response_handler` はインメモリの
  `ChallengeStore` しか見ていなかった。加えて、certbot が更新しても `TLS_CERT_DIR`(`/root/open-web-server/tls-certs`)
  へ反映する仕組みも無かった。
- **対応**:
  1. `acme.rs`: ストアに無いトークンは `OPEN_WEB_SERVER_ACME_WEBROOT`(未指定なら存在する場合に限り `/var/www/acme-webroot`)
     から返すようにした。トークンは base64url 文字のみ、4KiB 以下(commit 4357340)。
     VPS は `8596ec3`(VPS だけにある未 push のコミット)の上に cherry-pick して `9e4fd68` にし、ビルド・再起動した
     (応答の停止は 0.14 秒)。元の実行ファイルは `/root/open-web-server/open-web-server.bak-20260924`。
  2. certbot の deploy hook `/etc/letsencrypt/renewal-hooks/deploy/50-open-web-server.sh`
     (リポジトリの `scripts/certbot-deploy-hook-open-web-server.sh` と同じ内容)を追加した。更新された証明書を
     `TLS_CERT_DIR` へコピーし、`POST /admin/tenants/<名前>/tls` で再起動なしに登録する。秘密鍵は 600 に揃える。
  3. 既存 9 系統を更新し、realdata.pro を新規取得した。certbot の管理外だった fbi/icpo/nasa.tokyo(10/27 期限)は、
     `www.` 付きで certbot 管理に移した。全 13 系統の期限は 2026-12-23。`certbot renew --dry-run` は全件成功。
- **未整理**:
  - VPS の `/root/open-web-server` は origin/main より 27 コミット遅れ、1 コミット(8596ec3)先行している。
    8596ec3 は GitHub に未 push。
  - `/root/open-web-server` の権限が 777 になっている(`/root` 自体は 550 なので、他ユーザーからは到達できない)。

### 2026-09-07 easy-web.duckdns.org を easy-web.tokyo の追加アクセス経路として登録(ユーザー指示、有料ドメイン更新費用を無料DuckDNSで代替する検討の一環)

ユーザー指示「easy-web.tokyoは、easy-web.duckdns.orgに変更して運用して」
への対応。**既存の`easy-web.tokyo`は一切変更・削除していない**——追加で
`easy-web.duckdns.org`からも同じ内容へアクセスできるようにした(ユーザーが
`AskUserQuestion`で「追加でduckdns.orgも使えるようにする(推奨)」を選択、
完全移行〈TLS証明書再発行・大量の参照更新を伴う破壊的作業〉は選ばな
かった)。

1. **VPS実IP確認**: `curl -4 ifconfig.me` → `160.251.237.162`。
2. **DuckDNS登録**: サブドメイン`easy-web`(`easy-web.tokyo`のように
   ドット入りのサブドメイン名`easy-web.tokyo.duckdns.org`はDuckDNS側で
   拒否〈`KO`〉されることを実際に確認済み——サブドメイン名は英数字と
   ハイフンのみ許容)。`https://www.duckdns.org/update?domains=easy-web
   &token=...&ip=160.251.237.162`→`OK`、`nslookup easy-web.duckdns.org`で
   実際にVPSの実IPへ解決されることを確認。
3. **5分間隔の自動更新systemdタイマー**(`duckdns-easy-web.timer`/
   `.service`)を新設・有効化——open-english側の`open-english.duckdns.org`
   と同じ設計(本番稼働中の`open-web-server`バイナリには`ddns`feature
   が含まれていないため、独立したsystemdタイマーで直接DuckDNS更新APIを
   叩く方式、本体には一切手を加えていない)。
4. **`POST /admin/tenants`で`domains.toml`の`host = "easy-web.tokyo"`の
   全22エントリ(ルート+`/open-redmine`・`/rs-git`・`/open-gitea`・
   `/rs-sync`・各`/demo`系・`/rs-link-fusion`・`/open-raid-z`・
   `/aruaru-db`・`/open-web-server`・`/ddns`・`/open-english`・`/v1`・
   `/open-cg-cad`・`/open-kagaku`)を`host = "easy-web.duckdns.org"`で
   複製登録**(既存の`easy-web.tokyo`エントリはそのまま、新規ホスト名
   としての追加のみ)。管理API経由の登録は`domains.toml`へ即座に
   永続化される(`TenantRegistry::persist`)ため、再起動後も維持される
   ことを`grep -c`で確認済み(22件)。
5. **実機検証(型チェックのみで完了と報告しない方針の徹底)**: VPS
   ローカルから`Host: easy-web.duckdns.org`ヘッダ付きで`/`・
   `/open-english/`・`/rs-sync/`がいずれも200を返すことを確認、さらに
   **実際にこの開発機から`http://easy-web.duckdns.org/`・
   `http://easy-web.duckdns.org/open-english/`へインターネット経由で
   アクセスし、いずれも200を実証**(本物のDNS解決+実HTTP到達)。
6. **正直な開示・スコープ外**: (a) HTTPS(TLS証明書)は今回未対応——
   `easy-web.duckdns.org`向けの証明書取得(ACME)は行っていない、
   現状は平文HTTPのみで到達可能。(b) 既存の`easy-web.tokyo`向けドキュメント・
   リンク集(README等)を`easy-web.duckdns.org`へ置き換える作業は
   行っていない(今回は追加アクセス経路の提供のみ、既存ドキュメントは
   全て`easy-web.tokyo`のまま)。
- 次にすべきこと: (1) 必要であれば`easy-web.duckdns.org`向けのLet's
  Encrypt証明書を`POST /admin/tenants/:host/tls/acme`で取得しHTTPS化、
  (2) ユーザーの意向次第で他の有料ドメイン(該当あれば)も同様に無料
  DuckDNSサブドメインへ段階的に追加登録するか検討。

### 2026-09-07(続き) easy-web.duckdns.orgの追加登録を取り消し(ユーザー指示「easy-web.tokyoは、DUCK DNSにはしないで、元のhttps://easy-web.tokyoに戻して」)

上記エントリで追加した`easy-web.duckdns.org`向けの登録一式を、ユーザーの
方針転換(有料ドメイン更新費用の節約は`https://easy-web.tokyo/<新パス>/`
という**既存のパスベースの相乗り方式**で十分——`easy-web.tokyo`配下に
`/open-english`・`/rs-sync`等が既に相乗りしている通り——という判断)に
より全て取り消した。

1. **`domains.toml`から`host = "easy-web.duckdns.org"`の全22エントリを
   `DELETE /admin/tenants/easy-web.duckdns.org?path_prefix=...`で削除**
   (ルートエントリ含む22回、`grep -c`で0件になったことを確認)。
   `easy-web.tokyo`側のエントリは無変更のまま(`curl`で`/`・
   `/open-english/`が引き続き200を返すことを確認)。
2. **`duckdns-easy-web.timer`/`.service`を`systemctl disable --now`で
   停止・ファイル削除**、登録用に作った一時スクリプト
   (`/root/register-easyweb-duckdns.sh`・
   `/root/deregister-easyweb-duckdns.sh`)も削除。
3. **DuckDNS側の`easy-web`サブドメイン自体も
   `https://www.duckdns.org/update?domains=easy-web&token=...&remove=true`
   で登録解除**(`OK`応答を確認)。
- 次にすべきこと: 特に無し。今後の新規プロジェクト公開は、有料ドメイン・
  DuckDNS登録いずれも増やさず、`https://easy-web.tokyo/<新パス>/`という
  既存のパスベース相乗り方式(`open-web-server`の`tenant_router`
  `path_prefix`機能)で追加登録する方針。


### 2026-08-24 前回セッション中断分の検証完了 — `/demo`パス(open-easy-web由来の「本番/デモ分離」パターン対応)、ビルド・テスト・実HTTP確認まで完了

前回セッションが中断していた未コミット作業(`crates/open-web-server-gateway/
src/handlers/demo.rs`新規+`handlers/mod.rs`・`lib.rs`・`response.rs`の
配線変更)を引き継ぎ、検証・仕上げを行った。

**実装内容(前回セッションの実装をレビューし、そのまま採用)**: `GET
/demo`——読み取り専用でテナントルーティング一覧(`state.tenants.list()`)・
静的/PHP配信vhost一覧(`state.web_vhosts.list()`)・死活監視要約
(`state.watchdog.snapshot()`)を表示する紹介ページ。`open-easy-web`等の
姉妹アプリが持つ「共有バックエンドへの動的テナント登録によるデモ環境
公開」パターンとは異なり、`open-web-server`自身はWASM管理画面を持たない
バックエンド専用構成のため、「この製品が実際に提供する機能を読み取り
専用で見せる」という代替設計を採った、というモジュールdocの説明は
妥当と判断した。`response.rs`に`html_response()`ヘルパー(固定HTML
レスポンス組み立て、既存`text_response`/`json_response`と並ぶ第三の
ヘルパー)を追加。

**安全性のレビュー(ユーザー指示「デモ経路から本番の破壊的操作が
実行できないこと」への対応)**: `lib.rs`の`dispatch()`で`(Method::GET,
"/demo")`のみに配線されており、`POST`/`DELETE`/`PUT`等の破壊的操作
(`/admin/*`のテナント追加・削除・vhost変更)への導線はコード上一切
無いことを確認した。表示内容も`docroot`(サーバー上のファイルパス)・
`backend_addr`(内部バックエンド転送先)・DB接続文字列のような内部
トポロジ情報を含まず、ホスト名・バックエンド種別・稼働状況の要約に
限定されていることをソースレビューで確認済み。HTML出力時の
`escape_html()`によるXSS対策(ホスト名等の動的値をエスケープ)も
実装されていることを確認した。

**検証(型チェックのみで完了と報告しない、既存運用ルール徹底)**:
1. `cargo build --workspace`(PowerShell経由、`%USERPROFILE%\.cargo\
   bin\cargo.exe`使用)——**成功**、新規warningは無し(既存の
   dead_code警告38件のみ、今回の変更由来のものはゼロ)。
2. `cargo test --workspace`——**249件全green**(gateway 205件・
   ledger 20件[1件はDATABASE_URL未設定によるignore、既存の想定通り]・
   wire 24件、リグレッション無し)。
3. **実バイナリ起動+実HTTP確認**: `OPEN_WEB_SERVER_BIND=127.0.0.1:18321`
   で`open-web-server.exe`を実起動し、(a) `GET /healthz` → `ok`、
   (b) `GET /demo` → ステータス200、`Content-Type: text/html;
   charset=utf-8`、本文3200バイト中に`open-web-server`・
   「テナントルーティング一覧」・`healthz`の文字列が実際に含まれる
   ことを確認(ステータスコードのみでなく本文の中身まで確認、白画面
   バグ等を見逃さない既存運用ルールに沿った検証)、(c) `POST /demo`
   → **404**(この経路に破壊的メソッドへの導線が一切無いことの直接
   証拠、`/demo`はGET専用ルートとしてのみ存在し他メソッドは未定義
   パス扱いでそのまま404に落ちることを確認)。検証後プロセスは終了・
   起動時の一時ログファイルも削除済み。
4. 前回セッションが残していた未追跡の`demo_server.pid`(起動検証時の
   一時ファイルと見られる、内容は単なるPIDの数字のみ)を削除した
   (コミット対象ではない一時ファイルと判断)。

**正直な開示・未検証事項**: (1) ブラウザでの実際の見た目確認
(白画面・レンダリング崩れの目視確認)は本パスでは実施していない——
`curl`/`Invoke-WebRequest`相当でのHTML本文中の期待文字列確認に
留まる(既存運用ルールの「ブラウザ操作ができない環境では最低限
HTMLボディの中身を確認する」の水準は満たしているが、実ブラウザでの
CSS描画確認までは行っていない)。(2) テナント/vhostが実際に1件以上
登録されている状態での表示(今回の検証はテナント0件の空状態のみ)は
未確認——`tenant_rows`/`vhost_rows`の空状態分岐(「現在登録されている
テナントはありません」表示)は実際に描画されることを確認できたが、
1件以上ある場合の`escape_html`込みの行描画は単体テストレベルでの
確認に留まる(コードレビューでロジックの妥当性は確認済み)。
- 次にすべきこと: 特に緊急の課題は無し。将来、実際にテナント/vhostが
  複数登録された本番環境で`/demo`の表示を目視確認する機会があれば、
  そのついでに行うとよい。

### 2026-08-20 「4層4重通信」「高性能DB」多言語(日英中台独露)最新動向調査

ユーザー指示により、`world-lab`のコーディネータ再構築作業(RPoem+
open-web-server統合、4層4重通信の要否検討)への入力として、6言語で
WebSearch調査を実施(コード変更なし、調査結果の記録のみ)。

**(1) 通信層冗長化(MPTCP/QUIC/SD-WAN)**:
- MPTCP: 現行アクティブ実装は`multipath-tcp/mptcp_net-next`
  (410 stars、2026-08-13更新)。旧`multipath-tcp/mptcp`はdeprecated済み。
  ルーター向け集約実装`OpenMPTCProuter`(2.4k stars、2026-08-03更新)も
  活発。 https://github.com/multipath-tcp/mptcp_net-next
  https://github.com/Ysurac/openmptcprouter
- QUIC Multipath: IETF草案`draft-ietf-quic-multipath`が標準化進行中
  (2026年時点で-21版まで進行)、公式ドラフトリポジトリ`quicwg/multipath`
  は2026-05-14更新と活発。 https://datatracker.ietf.org/doc/html/draft-ietf-quic-multipath-21
  https://github.com/quicwg/multipath
  実装例として`aioquicMP`(Python)・`quic_multipath`(Picoquic/Quiche)等の
  実験的リポジトリを確認。中国語圏ではAlibabaのXLINK(短編動画向け
  マルチパス伝送、機械学習ベース輻輳制御)の言及あり(一次ソース未確認、
  技術ブログ経由の情報)。
- 日本語圏: gihyo.jp・zenn.dev記事で「HTTP/3が2026年にグローバルWeb
  トラフィックの約35%」との言及。MP-QUICは中国の動画配信サービスで
  実験運用中、との情報(zenn.dev、一次ソース未確認)。
- ドイツ語圏・繁体字圏: SD-WANが銀行・証券会社向けの実運用技術として
  明確に位置づけられている記事多数(it-finanzmagazin.de、secrss.com等)。
  繁体字記事(secrss.com、証券業界向け)は「MPLS専線が金融機関の標準、
  SD-WANはミリ秒単位の障害検知で会話継続のシームレス切替を実現」と明記。
- ロシア語圏: 学術寄りの情報のみ(MPTCPのRFC解説、QUIC論文)。実務事例は
  見当たらなかった。

**(2) 高性能DB**:
- 分散SQL御三家(CockroachDB/TiDB/YugabyteDB)は2026年時点でも継続的に
  比較記事が出ており、いずれもRaftベースのレプリケーション+ACID
  トランザクションで、金融機関のデータ主権規制(地域内マルチサイト
  構成推奨)に対応する方向で進化中(pingcap.com、cloudrps.com等)。
  CockroachDBはPebbleエンジン+Raft、TiDBはTiKV/TiFlash分離アーキ、
  YugabyteDBはDocDB+PostgreSQLワイヤプロトコル互換。
- 分散データベース市場規模は2025年89.1億ドル→2026年99.6億ドル
  (CAGR 11.8%、gii.co.jp記事)、銀行・フィンテック向け需要が成長要因。
- ドイツ語・ロシア語・繁体字での「高性能DB」単独検索は今回実施していない
  (通信層側の調査を優先したため)。次回調査時の補完対象。

**(3) 過去の判断「MPTCPは業界主流ではない」の再評価**:
今回の調査でもこの判断は概ね妥当と再確認。特に繁体字圏(証券業界向け
secrss.com記事)・ドイツ語圏(it-finanzmagazin.de)双方で、金融機関は
SD-WAN(ネットワークインフラ層でのマルチWAN集約・ミリ秒単位フェイル
オーバー)を標準として運用しており、MPTCPはSD-WANと**併用**される
補完技術という位置づけが多数派(LinkedIn記事・SMOAD Networks記事等、
"SD-WAN + MPTCP"を組み合わせる論調)。QUIC Multipathは2026年時点でも
IETF標準化"進行中"(-21版、まだRFC化されていない)であり、実運用は
限定的(中国動画配信サービスでの実験運用が主な事例)。したがって
アプリ層(open-web-server自身)でのMPTCP的集約実装は、SD-WAN層が既に
存在する環境では冗長・二重投資になりやすく、「次善策」という従来の
位置づけを変更する必要はない、という評価。ただしQUIC自体(HTTP/3基盤、
2026年にWebトラフィックの約35%)の採用は既に主流化しているため、
通信層四重化の1経路として「QUIC(非マルチパス版)」を含めることの
妥当性は引き続き高い。

### 2026-08-19 自己アップデート機構+インストーラー(.iss)の実装確認・配線修正

ユーザー指示「自己アップデート機構実装+インストーラー作成」への対応中、
本リポジトリには既に(おそらく並行して動いていた別セッション/バックグラウンド
エージェントにより)`crates/open-web-server-gateway/src/self_update.rs`・
`handlers/self_update.rs`・`state.rs`の`AutoUpdateState`が実装済みだった
ことを確認した。GitHub Releases最新タグ確認→ダウンロード→`--version`相当の
安全確認→Windows(サービス停止/再開バッチ)・Unix(プローブポートでの
ヘルスチェック→正式ポートへ切替、失敗時は退避バイナリへロールバック)の
入れ替えロジックまで実装されていたが、**そのままでは`cargo build`が
通らない状態**だったため、以下を実際に修正した:

1. **`lib.rs`のモジュール宣言重複**: `#[cfg(feature = "self-update")] mod
   self_update;`と`#[cfg(feature = "auto-update")] pub(crate) mod
   self_update;`という2つの`mod self_update`宣言が併存しており
   (存在しない`self-update`featureと実際に使われている`auto-update`
   featureが混在)、コンパイル不能だった。前者を削除し`auto-update`側に
   一本化。
2. **`self_update.rs`内の関数重複定義(`E0428`)**:
   `check_and_apply_update_gated`が同一ファイル内に2回定義されていた
   (シグネチャも`pub async fn`版[state引数を取るだけの単純ラッパー]と
   `async fn`版[ログ文言違い]の2種)。前者(334-348行目)を削除し、
   実際に`spawn_if_configured`から呼ばれている後者のみを残した。
3. **`Cargo.toml`に`auto-update` feature(`dep:reqwest`)を追加**
   (未宣言のままhandlers/mod.rs・lib.rsから参照されておりビルド不能
   だった)。
4. **`main.rs`に`--version`引数処理を追加**(open-easy-web版と同じ、
   ダウンロードした新バイナリの起動可否確認に使う——`self_update.rs`
   自体は`version.json`方式を採るためこの引数を直接は使わないが、
   将来的な検証手段として整合させておく)。
5. **`install.ps1`/`install.sh`に`version.json`配置ステップを追加**:
   `self_update.rs::local_version()`は実行ファイルの隣の`version.json`
   の有無で「インストール済み配布物かどうか」を判定する設計だが、
   両インストールスクリプトはこれまで`version.json`を一切配置していな
   かった——つまり**インストール後も自己アップデートが常に「未インス
   トール」と誤判定され無効化されたまま**という実質的な機能欠落だった。
   zip/tarballに`version.json`が同梱されていればコピー、無ければ
   `{"version":"0.1.0"}`をその場で生成するフォールバックを追加した。

**Inno Setupインストーラー(`{リポジトリ名}-install.exe`)**:
`installer/open-web-server-install.iss`を新規作成(既存
`install.ps1`/`uninstall.ps1`をそのまま呼び出す薄いラッパー、
サービス登録ロジックの二重実装を避けた)。**この開発機には`ISCC.exe`が
導入されておらず(`where ISCC.exe`で未検出を確認済み)、実ビルドは
実施していない**——`.iss`ファイル自体の作成に留まる、正直な開示。

**検証**: `cargo build -p open-web-server-gateway --features auto-update`
を実行(WindowsネイティブのRust、`C:\Users\<user>\.cargo\bin\cargo.exe`
経由)。上記1〜2の修正前は`E0428`(関数重複定義)でビルド不能だったことを
実際に確認した上で修正し、再ビルドを実行中(このHANDOFFエントリの時点では
結果待ち——完了後、成功/失敗いずれであっても追記すること)。

- 次にすべきこと: (1) 上記ビルドの成否を確認し、失敗していれば追加修正、
  (2) Inno Setupを導入できる環境で`iscc open-web-server-install.iss`を
  実際に実行し`open-web-server-install.exe`を生成、(3)
  `self_update.rs`のUnix版ロールバック・Windows版サービス停止/再開の
  実機E2E検証(本セッションでは未実施、モジュールdoc内の既存の正直な
  開示の通り)。

### 2026-08-20 前回セッション中断分の検証完了(ビルド成功・テスト全green・実HTTP確認)

前回HANDOFF(2026-08-19)の「ビルド実行中——結果待ち」を引き継ぎ、実際に
検証した。

1. **`cargo build --release -p open-web-server-gateway --features
   auto-update`**: **成功**(既存のdead_code警告37件のみ、新規warning・
   エラー無し)。所要8分5秒。
2. **`cargo test --release -p open-web-server-gateway --features
   auto-update`**: **205件全green**(0 failed)。
3. **実バイナリ起動+実HTTP確認**(型チェックのみで完了と報告しない、
   既存運用ルール徹底): `target\release\open-web-server.exe`を
   `OPEN_WEB_SERVER_BIND=127.0.0.1:18211`・
   `OPEN_WEB_SERVER_ADMIN_TOKEN=test-token-123`で実起動し、
   (a) `GET /healthz` → `ok`、(b) `GET /admin/auto-update`
   (認証あり) → `{"enabled":false,"current_version":"0.1.0",
   "repo":"aon-co-jp/open-web-server"}`、(c) `POST /admin/auto-update`
   `{"enabled":true}` → 即座に`enabled:true`へ切替、直後の`GET`でも
   反映済みであることを確認(再起動不要のライブ切替を実証)、
   (d) 認証ヘッダ無しでの`GET /admin/auto-update` → **401**
   (`missing or invalid 'x-admin-token' header`)で正しく拒否、
   まで実HTTPで検証済み。検証後プロセスは終了・一時ログファイルも削除。
4. **`.github/workflows/release.yml`の変更内容確認**: Linux/Windows/
   macOS(x86_64・aarch64)の各ビルドジョブに`version.json`生成ステップを
   追加し、既存のtarball/zip作成コマンドの同梱ファイル一覧に
   `version.json`を追加しただけの変更——既存のバイナリ・
   install.sh/ps1/install-macos.shのコピー・アーカイブ構造自体は無変更、
   既存ワークフローとの矛盾は無いことを確認した。
5. **`installer/open-web-server-install.iss`(Inno Setup)**: 前回HANDOFF
   記載の通り、この開発機には`ISCC.exe`が導入されておらず実ビルドは
   未実施のまま(正直な開示、変更無し)。
6. コミット・push実施(下記コミットハッシュ参照、ユーザーから明示的に
   push許可あり)。

### 2026-08-07(続き2) rs-sync HANDOFFで発見したmaxWidth横展開バグを修正

rs-syncの2026-08-07 HANDOFFで発見された「`layout-sw600dp/activity_main.xml`の
内側`LinearLayout`が`layout_width="match_parent"`のまま`maxWidth="720dp"`を
指定しており実際には機能しない」という同一パターンのバグが、本リポジトリの
`android/app/src/main/res/layout-sw600dp/activity_main.xml`にも実在することを
確認し、`layout_width`を`wrap_content`へ修正した(rs-sync側の実機検証済み
修正パターンをそのまま適用)。**正直な開示**: 本リポジトリ側では実機/
エミュレータでの見た目再確認は未実施(コード修正のみ)。
- 次にすべきこと: 実機/エミュレータでの見た目再確認。

### 2026-08-07(続き) Android版: BindAddressPolicyのWiFi narrowingを廃止(VPN/WireGuard経由アクセス対応)+シャットダウン/再起動ボタン追加

ユーザーがLOLIPOP!固定IPアクセス(WireGuard型VPN)+DuckDNS無料ドメインで
実機を外部公開しようとした際、`BindAddressPolicy.resolveBindAddress()`
が「reachability検証後は現在のWiFi IPへnarrowingする」設計だったため、
WireGuardの`tun0`インターフェース経由の外部トラフィックを除外してしまう
実バグを発見。`resolveBindAddress()`を常に`0.0.0.0`を返すよう修正
(WiFi以外のインターフェースを塞ぐ従来のnarrowingを廃止)。姉妹アプリ
open-easy-web側も同種の`127.0.0.1`ハードコードのバグがあり同時に修正
済み(詳細はopen-easy-web側CLAUDE.md参照)。

**追加機能(ユーザー指示)**: 「⏻ シャットダウン」「🔁 再起動」ボタンを
新設、`startAndPollServer()`/`stopServerProcess()`という共有ロジックへ
リファクタリング。`gradlew :app:assembleDebug`でBUILD SUCCESSFUL、
実機へ`adb install -r`確認済み。

**正直な開示・未解決**: 修正後もなお外部から`163.44.137.126:18099`へ
到達不可(`adb shell netstat`で`0.0.0.0:18099`listen・`tun0`
[172.16.0.2]接続中を確認済みにもかかわらず)。原因はLOLIPOP側VPN
サーバーのポート転送、またはNAT越し疎通維持(`PersistentKeepalive`
未設定の可能性)にあると推測されるが未特定。次回、WireGuard .confの
`PersistentKeepalive`設定有無から調査を再開すること。

### 2026-08-07 DuckDNS/バリュードメイン連携のモック検証拡充(タイムアウト・
認証失敗・不正レスポンス・IPv6形式異常・レート制限)、RPoem管理API連携は
見送り(実装可能性の調査のみ)

前回HANDOFF(2026-08-06系列、custom_dns_ipv6/pie chart/macOS対応/DuckDNS・
バリュードメイン連携のモック検証)に記載の未検証事項のうち、実アカウント
無しで着手可能な範囲(モックテスト拡充・エラーハンドリング改善)に対応した。

**実施内容(変更ファイル)**:
1. `crates/open-web-server-gateway/src/free_domain.rs`(DuckDNS)
   - **タイムアウト未設定のバグを修正**: 自動更新ループの
     `reqwest::Client::new()`にタイムアウトが一切設定されておらず、
     DuckDNS/echoサービスが応答不能になった場合ループが無期限にハング
     する潜在バグだった。既存`ddns.rs::REQUEST_TIMEOUT`と同じ30秒
     (`REQUEST_TIMEOUT`定数)を追加。
   - `update_duckdns`の内部URL組み立てロジックを`update_duckdns_at`
     (`pub(crate)`、ベースURLを引数化)へ分離——テストから
     `wiremock`のモックサーバーへ実際にリクエストを向けられるようにする
     ため(修正前は本番用エンドポイントのURLがハードコードされており、
     モックへのリダイレクトが不可能だった)。
   - `DuckDnsUpdateResult`に`#[derive(Debug)]`を追加(`expect_err`で
     必要、`--features custom_domain ddns`時のみ顕在化するコンパイル
     エラーだったため今回発見)。
   - 新規テスト5件: 認証失敗("KO"応答)、不正なレスポンスボディ
     (HTMLエラーページ)、レート制限(HTTP 429)、タイムアウト
     (`wiremock`の`set_delay`+短いタイムアウトクライアント)。
2. `crates/open-web-server-gateway/src/custom_dns.rs`(バリュードメイン/
   ConoHa DNS)
   - **タイムアウト未設定のバグを修正**: `ValueDomainProvider`/
     `ConohaDnsProvider`とも`reqwest::Client::new()`のままで、同様の
     潜在バグがあったため`HTTP_TIMEOUT`(30秒)を追加する
     `build_http_client()`ヘルパーを新設し両方で使用。
   - **IPv6アドレス形式の検証を追加**: `update_ipv6`が受け取った
     `ipv6`文字列を一切検証せずAAAAレコードとして送信していた
     (外部echoサービスがエラーページ等の異常値を返した場合にそのまま
     送りつけてしまう恐れ)。`std::net::Ipv6Addr`のパーサで事前検証する
     `validate_ipv6_format`を追加し、不正な形式は新設の
     `DnsProviderError::InvalidIpv6`でネットワーク呼び出し前に拒否する
     ようにした。
   - テストからモックサーバーへ接続できるよう、`ValueDomainProvider`に
     `api_base_url`フィールド(`#[cfg(feature="custom_domain")]`)と
     `#[cfg(test)]`限定のテスト用コンストラクタ
     (`with_api_key_and_base_url`/`with_test_client`)を追加(本番経路の
     `from_env`/`with_api_key`は従来通り実APIのURLを使う、後方互換
     維持)。
   - 新規テスト6件: IPv6形式検証(正常系3+異常系6パターン)、
     ネットワーク呼び出し前の形式拒否、認証失敗(HTTP 401)、レート制限
     (HTTP 429)、不正なレスポンスボディ(現状はボディ未パースのため
     成功扱いになることの確認、将来ボディ検証を足す際の回帰防止)、
     タイムアウト。
3. `crates/open-web-server-gateway/src/custom_dns_ipv6_autoupdate.rs`
   - **タイムアウト未設定のバグを修正**: 自動更新ループの
     `reqwest::Client::new()`に`REQUEST_TIMEOUT`(30秒)を追加。
   - 新規テスト2件: echoサービスのタイムアウト、echoサービスが異常な
     ボディ(HTMLエラーページ)を返した場合に`fetch_current_global_ipv6`
     自体は検証せずそのまま返す(検証責務は`custom_dns.rs`の
     `validate_ipv6_format`側にある)ことの確認。

**`cargo test`実行結果**: `cargo build -p open-web-server-gateway`
(デフォルトfeature)は新規warning無しで成功。`cargo test -p
open-web-server-gateway`(デフォルトfeature)は**201件全green**
(前回199件+`custom_dns.rs`の形式検証テスト2件)。`cargo test -p
open-web-server-gateway --features "custom_domain ddns"`は**218件全
green**(前回相当199件+今回の新規19件、リグレッション無し)。
`cargo build --workspace`(全クレート)はこのエントリ作成時点で実行完了を
確認できなかった(ビルド完了前にタイムアウト)——ただし今回の変更は
すべて`open-web-server-gateway`クレート内に閉じており、他クレートの
ソースは一切変更していないため、上記の単体ビルド・テスト結果で
今回の変更自体の健全性は確認済みと判断する。ワークスペース全体への
影響確認は次回セッションで`cargo build --workspace`を再実行して
裏取りすること。

**RPoem管理API連携について(実装は見送り)**: `F:\runo\RPoem\CLAUDE.md`
のHANDOFF(2026-08-06「プロセス管理のHTTP管理API化」)を確認したところ、
`crates/open-runo-gateway/src/appserver_processes.rs`に`X-Api-Key`認証の
管理API(`POST /admin/appserver-processes`・`GET /admin/appserver-
processes/:host`・`POST .../stop`・`POST .../restart`)が実装済みで、
実際に実バイナリ経由のHTTP往復テストまで通っていることを確認した。
**しかしopen-web-server側からこれを呼ぶクライアントの新規実装は今回
見送った**——理由: (1) RPoem側CLAUDE.md自身が「open-web-server/
open-raid-z側から呼ぶべき具体的なフック(どのタイミングで何を呼ぶか)が
両リポジトリのCLAUDE.mdに明記されておらず、推測で配線すると無用な結合を
生む」と明記しており、この状況は今回のセッションでも変わっていない、
(2) 今回のタスクはDuckDNS/バリュードメインのモック検証拡充が主目的で
あり、RPoem連携は「実装可能なら小規模に」という位置づけだったため、
仕様の呼び出しタイミングが不明瞭な状態での実装は「動くふりをする」
リスクがあると判断した。次回、open-web-server側で「どの契機で
RPoemのプロセスを起動/停止/再起動したいか」(例: テナント登録と連動、
死活監視〈domain_watchdog.rs〉との連携等)を先に具体化してから、
`reqwest`ベースのクライアント(`custom_dns.rs`の`DnsProvider`
パターンを踏襲できる見込み)を実装するのが妥当と判断する。

**正直な未着手・未検証事項**:
1. 実DuckDNSアカウント・実バリュードメインAPIキーでの実接続確認は
   今回も未実施(既存の制約と同じ、モックによるロジック検証に留まる)。
2. `ConohaDnsProvider`(`runo.tokyo`等)の`update_ipv6`は引き続き
   トレイト既定実装(未対応の正直なエラー)のまま——今回のタイムアウト
   修正・base URL化は`ValueDomainProvider`のみに対応し、
   `ConohaDnsProvider`のHTTPクライアントもタイムアウト自体は修正した
   (`build_http_client()`共通化)が、モックテストの追加・base URL
   注入は今回`ValueDomainProvider`のみに限定した(スコープ縮小、次回
   `ConohaDnsProvider`側にも同様のテスト拡充が可能)。
3. Value-DomainのAPIレスポンスボディを実際にパースする処理は無い
   (ステータスコードのみで成否判定)——テストで確認した通り、成功
   ステータスであればボディが不正なJSONでも「成功」として扱われる。
   実際のValue-Domain APIが返すエラーボディの形式(JSON等)を将来
   パースする場合は、今回追加した`value_domain_register_subdomain_
   reports_malformed_response_honestly`テストが期待通り更新される
   ことを確認しながら進めること。
4. RPoem管理API連携は上記の通りコード実装は行わず、調査結果と判断
   理由の記録のみ。
5. `cargo build --workspace`(全クレート)の完了確認はこのエントリ
   時点でまだ実行中——`open-web-server-gateway`単体のビルド・テストは
   上記の通り確認済みだが、ワークスペース全体への影響(他クレートとの
   依存関係等)は完了を待って別途確認する必要がある。

### 2026-08-06(続き3) ロリポップ!固定IPアクセス等のWireGuard型固定IPサービス対応(ユーザー指示、日英調査の上でドキュメント化)

ユーザー指示「LOLIPOPなどでインターネットプロバイダーに関係なく月額500円
程度で固定IPを取得出来るサービスを使うには、ルーターに設定かな?PCや
スマホに設定かな?その設定方法にも対応しないとね」への対応。

**調査結果(日英でGoogle検索)**: 「[ロリポップ!固定IPアクセス
byGMOペパボ](https://vpn.lolipop.jp/)」は2025年3月リリースのVPN型固定IP
サービス、月額539円(税込)。ISPのIPアドレス割り当てとは独立に固定IP
アドレスを取得できる。**VPNプロトコルはWireGuard**、設定は「WireGuard
アプリへライセンスの設定ファイル(.conf)を追加するだけ」
([公式サポートサイト](https://support.vpn.lolipop.jp/))。

**設定箇所は2パターン(ユーザーの理解通り)**:
1. **ルーター側**: TP-Link等、WireGuardクライアント機能を持つ
   ルーター(公式ガイド: [TP-Link WireGuard VPNの設定方法（ルーター）](https://www.tp-link.com/jp/support/faq/3772/))であれば、
   ルーター管理画面でWireGuard設定ファイルを読み込むだけで**配下の
   全端末**が固定IPの恩恵を受けられる。対応機種かはファームウェア
   次第(ユーザーのTP-Link AX6600的な型番は、ルーター管理画面の
   「詳細設定→VPN→WireGuard」項目の有無で個別確認が必要)。
2. **PC/スマホ単体**: ルーター非対応、または特定の1台だけを固定IP
   配下に置きたい場合は、そのデバイス自体にWireGuardクライアント
   (公式アプリ、Windows/macOS/iOS/Android対応)をインストールし、
   設定ファイルを読み込む。

**open-web-server側の実装方針(重要な設計判断)**: **open-web-server
自体はこのサービス専用のコードを一切必要としない**——`OPEN_WEB_SERVER_
BIND`環境変数は任意のIPアドレスへbindできる設計であり、特定の
ネットワークインターフェースに関する知識を持たない(2026-07-23の
RS-LinkFusion実機検証で確認済みの既存設計方針と全く同じ構図)。
必要なのは「WireGuardが割り当てたインターフェースIPを検出して
`OPEN_WEB_SERVER_BIND`に渡す」ことだけ——この検出作業を自動化する
ヘルパーを新規実装した:

- `scripts/detect-wireguard-bind.sh`(Linux/macOS): `wg show`+`ip`/
  `ifconfig`でWireGuardインターフェースのIPv4アドレスを検出し、
  `OPEN_WEB_SERVER_BIND`の設定例を出力。
- `scripts/detect-wireguard-bind.ps1`(Windows): `Get-NetAdapter`+
  `Get-NetIPAddress`で同様の検出を行うPowerShell版。

**正直な開示・未検証**: このマシンには実際のロリポップ!固定IP
アクセス契約が無いため、実際のWireGuard接続・実際の固定IP経由での
外部到達性は未検証。両スクリプトは「WireGuardインターフェースが
存在すればそのIPを検出する」という汎用ロジックのみで、ロリポップ
固有のAPIには一切依存しない設計のため、同じ仕組みでMuuMuu VPN等
他のWireGuard型固定IPサービスにも汎用的に使えるはずだが、これも
未検証。
- 次にすべきこと: (1) 実際にロリポップ!固定IPアクセス(またはTP-Link
  ルーターのWireGuardクライアント)を契約・設定できる環境で実地検証、
  (2) `install.sh`/`install.ps1`への統合(固定IPサービス利用時の
  案内・自動bind設定オプション)の検討。

### 2026-08-06(続き4) WireGuardクライアント未インストール時の案内フローを追加(ユーザー指示)

ユーザーから「ルーターがWireGuardクライアントに非対応の場合、そのアプリを
自動でダウンロード・インストールする仕様にしてはどうか」との提案があった。
検討の結果、**確認なしの自動ダウンロード・インストールは行わない**方針
とした——VPNクライアントのような通信・システム設定に関わるソフトウェアを
無断でインストールすることは、このエコシステムの既存方針「サーバーサイド/
スクリプトから任意のコマンドを無断実行しない」に反するため。ユーザー
確認の上で「未対応の場合、案内→ユーザー確認の上で公式サイトへ誘導」する
方針でユーザーの同意を得て実装した。

**実装**: `detect-wireguard-bind.sh`/`.ps1`に、WireGuardクライアント
(`wg`コマンド/`wireguard.exe`)が見つからない場合の案内フローを追加。
「WireGuardクライアントが見つかりませんでした」と表示し、
「公式サイト(wireguard.com/install)をブラウザで開きますか? [y/N]」と
確認した上で、Yesの場合のみ`xdg-open`/`open`(Unix系)/`Start-Process`
(Windows)でブラウザを起動する。Noまたは無回答の場合はURLを表示するのみ
(自動では一切開かない)。

**正直な開示**: ルーター自体がWireGuard対応かどうかをプログラムから
自動判定する手段は無い(ベンダーごとに管理画面API仕様が異なり汎用的な
検出が困難なため)——ルーター側の対応可否確認は、README記載の通り
引き続きユーザー自身によるルーター管理画面の目視確認に委ねる。本機能は
あくまで「このマシン自体にWireGuardクライアントが入っているか」の検出+
未インストール時の案内に限定。実際のダウンロード・インストール実行の
検証は未実施(実際のロリポップ契約が無いため)。
- 次にすべきこと: 前回エントリと同じ(実地検証、install.sh/ps1への統合)。

### 2026-08-06(続き2) macOS対応を新規追加(ユーザー指示「将来的にはMacも対応で」、open-easy-webと同時着手)

Linux(`install.sh`、systemdサービス登録)・Windows(`install.ps1`)に続き、
macOS向けの`install-macos.sh`/`uninstall-macos.sh`を新規作成した。

1. **`install-macos.sh`/`uninstall-macos.sh`(新規)**: `launchd`用plist
   (`jp.co.aon.open-web-server.plist`)を`~/Library/LaunchAgents/`へ配置
   するユーザーレベルサービス登録方式(open-easy-web側と同じ設計、
   日英Web検索で2026年時点〈macOS Ventura〜Sequoia世代〉の`launchd`
   plist書式・`launchctl bootstrap`/`load`の使い分けを確認済み。Apple
   が`load`/`unload`を将来的に非推奨とする方向性を示していることから、
   案内は`bootstrap`/`bootout`を主とし`load`/`unload`はフォールバック
   として残した)。80/443番等の特権ポートを使う構成
   (`/Library/LaunchDaemons/`へのシステムレベル配置+sudo)は今回未対応と
   正直に明記。
2. **既存Linux systemdユニット相当の環境変数を引き渡し可能**: plist内の
   `EnvironmentVariables`辞書に`OPEN_WEB_SERVER_BIND`(既定値設定済み)・
   `OPEN_WEB_SERVER_DOMAINS_FILE`/`_WEB_VHOSTS_FILE`/`_DDNS_UPDATE_URL`等
   (コメントアウト、ユーザーが有効化)を、`install.sh`のsystemdユニットと
   同じ変数名で用意した。
3. **README.md(ルート、日本語)にmacOS向けインストール手順を追記**。
   `site/index.html`(紹介ページ)の「ダウンロード・インストール」節にも
   macOSカードを追加(Linux/Windows/Androidと並列)。
4. **`.github/workflows/release.yml`に`build-macos`ジョブを追加**
   (`macos-latest`ランナー、`x86_64-apple-darwin`+`aarch64-apple-darwin`
   の両アーキ向けにビルド、既存の`build-android`と同じ
   `continue-on-error: true`で他OSのリリースをブロックしない設計)。
5. **正直な制約の明記(誇張しない)**: この開発環境はWindows機であり、
   (a) 実際のmacOS環境でのビルド・`launchctl bootstrap`実行・動作確認は
   一切行っていない、(b) `cargo build --target x86_64-apple-darwin`/
   `aarch64-apple-darwin`はAppleのプロプライエタリなツールチェーン
   (Xcode Command Line Tools)を要し、Windows環境では通常クロス
   コンパイル不可能——本リポジトリは`open-web-server-wire`が
   `RS-SmartTCP`へのsibling path依存を持つため、CIジョブにも既存の
   `build-linux`/`build-windows`と同じ`git clone`手順を追加した、
   (c) 検証は`bash -n install-macos.sh`相当のシェル構文検証と、
   plist部分をPython `xml.dom.minidom`で解析するXML構文検証のみに
   留まる、(d) `build-macos`ジョブが実際にCI上で成功するかは次回タグ
   push時の実行結果でしか確認できない。
6. **コミットは作成していない**(ユーザーが内容確認後に判断する方針の
   ため)。
- 次にすべきこと: (1) 次回タグpush時に`build-macos`ジョブの実行結果を
  確認(特に`RS-SmartTCP`のsibling checkoutがmacOSランナー上でも
  成功するか)、(2) 実macOS環境での`install-macos.sh`実行・
  `launchctl bootstrap`後の実際の起動・ドメイン設定確認、
  (3) 80/443番等の特権ポートを使いたい場合の`/Library/LaunchDaemons/`
  システムレベル対応(今回は未対応)。

### 2026-08-06(続き) v6プラス(MAP-E)環境向けIPv6(AAAA)自動更新をバリュードメイン管理ドメイン(aon.co.jp)に実装

**背景**: バリュードメイン管理の通常ドメイン(`aon.co.jp`等)でも、v6プラス
(MAP-E)環境下の自宅サーバーを外部公開できるようにする指示。IPv4はMAP-Eの
構造上ポート開放ができないが、IPv6は無制限に使える一方、実機観測で約5分
ごとに変化するため、DDNSと同じ発想でAAAAレコードを自動更新する仕組みが
必要という要件。

**バリュードメインAPI仕様の裏取り(日英Web検索)**: 公式ドキュメント
(https://www.value-domain.com/api/doc/domain/)およびAPI活用記事
(https://www.value-domain.com/media/api-dns/)を検索し、DNSレコード変更が
`PUT https://api.value-domain.com/v1/domains/{domain}/dns`へ`ns_type`/
`records`/`ttl`をJSONで送る**ゾーン全体送信方式**であることを再確認した
(既存の`custom_dns.rs`モジュールdocが2026-07-24時点で記載していた内容と
一致)。`records`フィールドはBIND風の行(`<ホスト名> <レコード種別> <値>`)
形式で、A/AAAAいずれも同じエンドポイント・同じ形式を使う。既存レコードを
保持したまま送り直す必要がある(部分更新APIではない)点も確認済み——
この制約は既存のAレコード実装(`register_subdomain`)と同じ既知の限界
として、今回のAAAA実装にも引き続き明記した(事前のGETによるマージは
今回も未実装のまま、次回課題)。

**実装**:
1. `crates/open-web-server-gateway/src/custom_dns.rs` — `DnsProvider`
   トレイトに`update_ipv6(name, ipv6)`を追加。既定実装は「このプロバイダは
   IPv6未対応」という正直な`Err`(黒魔術的に動くふりをしない)。
   `ValueDomainProvider`(`aon.co.jp`)のみこれを実装(`PUT`で`"{name}
   AAAA {ipv6}"`を送信、既存の`register_subdomain`〈Aレコード〉と対をなす
   実装)。`ConohaDnsProvider`(`runo.tokyo`等)は今回未実装のまま
   (トレイトの既定実装がそのまま使われる)——既存のAレコード更新機能
   (`register_subdomain`/`update_ip`/`remove`)はいずれも無変更で維持。
2. 新規`crates/open-web-server-gateway/src/custom_dns_ipv6_autoupdate.rs`
   — `free_domain.rs`(DuckDNS/IPv4)と同じ設計パターン(`RwLock<HashMap>`
   レジストリ、`MAX_IPV6_AUTO_UPDATE_ENTRIES=20`件までの容量制限、90秒
   間隔のバックグラウンドループ、`power_profile::effective_poll_interval`
   経由での省電力/常時電源プロファイル連動)。IPv6アドレス取得は外部echo
   サービス(`https://api6.ipify.org`)方式を採用——OSのインターフェース
   一覧から直接取得する方式ではなく、v6プラス/MAP-E環境下では「実際に
   インターネットから到達可能なアドレス」を確実に得るため。現状
   `aon.co.jp`(Value-Domain)のみ対応、他ベースドメインを指定すると
   `UnsupportedBaseDomain`エラーで正直に拒否する。
3. 新規管理API`POST /admin/custom-domain/setup-ipv6-auto-update`
   (`{"domain": "aon.co.jp", "subdomain": "home"}`)、
   `GET /admin/custom-domain/ipv6-auto-update`(一覧+直近更新結果)、
   `DELETE /admin/custom-domain/ipv6-auto-update/:base_domain/:subdomain`
   (`crates/open-web-server-gateway/src/handlers/custom_dns_ipv6.rs`、
   既存の`x-admin-token`/`KeyGuardian`認証〈`check_admin_auth`〉を再利用、
   `free_domain.rs`の管理APIと同じパターン)。`lib.rs`のルーター
   (`run()`内`dispatch()`)に配線、`state.rs`の`AppState`に
   `ipv6_auto_update: Arc<Ipv6AutoUpdateRegistry>`フィールドを追加。

**テスト**: `custom_dns.rs`に単体テスト1件(`MockDnsProvider`が
`update_ipv6`をオーバーライドしない場合、既定実装の正直な`Err`が返る
ことの確認)。`custom_dns_ipv6_autoupdate.rs`に単体テスト7件
(容量制限・未サポートベースドメインの拒否・登録/一覧/削除・更新結果の
反映・`ValueDomainProvider`資格情報未設定時の正直な`MissingCredential`)、
うち2件はモックHTTPサーバー(`wiremock`、既存の`free_domain.rs`テストと
同じライブラリ)でechoサービスのレスポンスパースを検証する`custom_domain`
feature限定テスト。**正直な開示(このタスクの制約)**: 実バリュードメイン
アカウント・実APIキーはこのタスクでは一切提供されておらず、実接続の検証
は不可能——モックHTTPサーバーでのロジック検証(リクエスト内容の妥当性・
レスポンス処理)に留まる。テストコード中のコメントにもこの制約を明記した。

**検証結果**: `cargo build -p open-web-server-gateway`(デフォルト機能)・
`cargo build --workspace`いずれも新規warning無しで成功(既存のdead_code
警告のみ残置)。`cargo test -p open-web-server-gateway`(デフォルト機能)
は**199件全green**(既存187件+今回の新規12件、リグレッション無し)。
`cargo test -p open-web-server-gateway --features custom_domain custom_dns`
でモックHTTPサーバー経由のテストを含む12件全greenを個別に確認。

**git commitは作成していない**(ユーザー指示、内容確認後の判断待ち)。

- 次にすべきこと: (1) 実バリュードメインアカウント・実APIキーが用意でき
  次第の実接続E2E検証、(2) `PUT`前の既存レコード取得+マージ(ゾーン全体
  送信方式の構造的な限界、Aレコード実装と共通の既知課題)、(3)
  `ConohaDnsProvider`(`runo.tokyo`等)へのAAAA対応拡張、(4) Android版UI
  からこの管理APIを呼ぶ設定画面の追加(現状はAPI単体のみ、DuckDNS版の
  `DdnsSetupActivity`と同様のUIが無い)。

### 2026-08-06 Android版: MemoryInfoButton(実メモリ・仮想メモリ・合計の3円グラフ)・DiskInfoButtonを実装、実機タップで検証完了

ユーザー指示により、メモリ使用状況(実メモリ・仮想メモリ・合計の3種類)・
ディスク使用状況を円グラフで表示するボタンを追加した。着手時点で
`PieChartView.kt`・`MemoryInfoButton.kt`・`DiskInfoButton.kt`・
`dialog_memory_info.xml`・`dialog_disk_info.xml`・`activity_main.xml`
(スマホ/タブレット両方)・`strings.xml`・`MainActivity.kt`への配線までが
既に実装済み(同日の並行作業と見られる)だったため、内容を精査した上で
そのまま採用し、ビルド確認・実機検証・本HANDOFF追記を担当した。

**実装内容(既存コードの確認結果)**:
1. `PieChartView.kt`(新規カスタムView): 外部グラフライブラリに依存せず
   `Canvas.drawArc`のみで「使用中/空き」2色の円グラフを描画する汎用View。
   `setUsage(ratio: Float)`で0.0〜1.0にクランプ(0除算・異常値でクラッシュ
   しない防御込み)。メモリ用途・ディスク用途の両方から共通利用。
2. `MemoryInfoButton.kt`(ロジック層、object): 実メモリは
   `ActivityManager.getMemoryInfo()`(`totalMem`/`availMem`)、仮想メモリ
   (スワップ)は`/proc/meminfo`の`SwapTotal`/`SwapFree`を実際にパースして
   取得。スワップが存在しない機種・`/proc/meminfo`読み取り失敗のいずれも
   `virtual: null`として正直に呼び出し側へ伝え、クラッシュしない設計
   (「取得できなかった」ことを隠さず`memory_swap_unavailable`文言で
   表示)。合計は実メモリ+仮想メモリの単純合算(スワップ取得不可時は
   実メモリの値をそのまま合計として扱う、0扱いで誤魔化さない)。
3. `DiskInfoButton.kt`(ロジック層、object): `android.os.StatFs`
   (標準API、root不要)で`Environment.getDataDirectory()`(内部ストレージ)
   の総容量・使用量・空き容量を取得。
4. `dialog_memory_info.xml`/`dialog_disk_info.xml`(新規レイアウト):
   `ScrollView`内に「タイトル+`PieChartView`+テキスト」を実メモリ/
   仮想メモリ/合計の3セット(メモリ側)、1セット(ディスク側)で縦に配置。
5. `MainActivity.kt`: `btnMemoryInfo`/`btnDiskInfo`ボタンの
   `findViewById`+クリックリスナー、`showMemoryInfoDialog()`/
   `showDiskInfoDialog()`(`AlertDialog`+`LayoutInflater`でカスタムViewを
   注入、`PieChartView.setUsage()`とテキスト整形を行う)を実装済みと確認。
6. `activity_main.xml`(スマホ/タブレット両レイアウト)・`strings.xml`
   (`memory_info_button`/`disk_info_button`等)にも既に反映済みと確認。

**ビルド確認**: `gradle :app:assembleDebug`(`--console=plain`)で
**BUILD SUCCESSFUL**(既存jniLibs同梱のまま、新規コンパイルエラー無し、
実行時は`UP-TO-DATE`——既に同一内容でビルド済みだったことを確認)。

**実機検証(型チェックのみで完了と報告しない、既存運用ルール徹底)**:
adb接続中の実機(`ZY22J7RFND`)へ`adb install -r`でインストールし、
実際にタップ操作で検証した(スクリーンショットで確認、検証後に
デバイス上の一時ファイルは削除済み)。
1. `ProfileSelectActivity`(LAUNCHER)を起動→「この組み合わせで起動」
   (通常モード)をタップ→`MainActivity`に遷移し、新規ボタン
   「🧠 メモリ情報を表示」「💾 ディスク情報を表示」が実際に表示される
   ことを確認。
2. 「🧠 メモリ情報を表示」を実タップ→ダイアログが表示され、**実機の
   実際の値**(実メモリ: 使用中2.13GB/空き1.26GB/総量3.39GB、
   仮想メモリ〈スワップ〉: 使用中1.37GB/空き849.4MB/総量2.20GB、
   合計: 使用中3.51GB/空き2.09GB/総量5.59GB)とともに、3つの円グラフ
   (赤=使用中/灰=空き)がそれぞれ異なる使用率で正しく描画されている
   ことを確認——この実機はスワップが有効な機種であり、
   `memory_swap_unavailable`分岐(スワップ非対応機種向け)は今回の
   実機では発生条件に当たらなかった(コードレビューでロジックの
   健全性は確認済み、実機での「スワップ無し」パス自体は今回未検証)。
3. ダイアログを閉じ、「💾 ディスク情報を表示」を実タップ→ダイアログが
   表示され、実機の実際の値(内部ストレージ: 使用中27.14GB/
   空き84.43GB/総量111.56GB)とともに円グラフが正しい使用率で描画
   されていることを確認。

**正直な開示・未検証事項**: (1) スワップが存在しない機種での
`memory_swap_unavailable`表示分岐は、今回実機がスワップ有効機種だった
ため実地確認していない(ロジック上はnull分岐でクラッシュしないことを
コードレビューで確認済み)。(2) 外付けストレージ(`ExternalStorageConfig`
で設定した外部マウントパス)のディスク情報表示は今回のスコープに
含まれておらず、`DiskInfoButton`は内部ストレージ(`Environment.
getDataDirectory()`)のみを対象とする——将来外部ストレージのディスク
使用状況も表示したい場合は別途拡張が必要(コード内docにこの限定は
明記されていない、次回の課題として本エントリに記録)。(3) タブレット
レイアウト(`layout-sw600dp`)側でのボタン表示・タップ動作は
`activity_main.xml`の記述確認に留め、実タブレット機での実タップは
未実施(この検証環境の実機はスマホのため)。

- 次にすべきこと: (1) スワップ非搭載機種での`memory_swap_unavailable`
  表示の実地確認、(2) 外付けストレージのディスク使用状況表示への対応
  検討、(3) タブレット実機での実タップ確認。

### 2026-08-05(続き2) Android版: 外部ストレージデバイスの自動検知+選択式ダイアログを追加(open-easy-web側の移植元がroot化方式を先行実装、今回はopen-web-server本家側の拡張)

**経緯**: `android/`の外付けHDDroot化機能(2026-08-04実装)はopen-easy-web側
へ移植された経緯があるが(移植の詳細はopen-easy-web側CLAUDE.md参照)、
ユーザーから「マイクロSDや外付けUSB HDD/SSD/nVME SSDなどを簡単接続後に
簡単に選択可能にして」という指示があった。対応方針(ユーザー確認済み):
root不要のSAF方式ではなく、既存のroot化・主ストレージ切替方式
(`ExternalStorageConfig`)を拡張し、対象デバイス種別をSDカードだけでなく
USB HDD/SSD/NVMe等へ広げる。

**着手前の現状確認**: `ExternalStorageConfig.kt`(`F:\runo\open-web-server\
android\app\src\main\java\tokyo\runo\openwebserver\ExternalStorageConfig.kt`)
は有効フラグ+マウントパス文字列を保存するのみ、`MainActivity.kt`の
`showExternalStorageDialog()`は「マウントパスをユーザーが手入力する」
単一の`EditText`のみで、接続済みデバイスの自動検知・一覧表示は一切
存在しなかったことを確認した(想定通りの現状)。

**実装**:
1. 新規`ExternalStorageDeviceScanner.kt`
   (`android/app/src/main/java/tokyo/runo/openwebserver/`): 2経路で
   候補を検知する。(a) `StorageManager.getStorageVolumes()`
   (Android標準API、root不要)で`isRemovable`なボリュームを検知し、
   API 30+は`getDirectory()`、それ未満は非公開`getPath()`を
   リフレクション経由で呼んでマウントパスを取り出す。(b) root権限で
   `su -c 'ls -1 /mnt/media_rw'`を実行し、`StorageManager`側で拾えな
   かった慣例的なマウント先を補完する。両経路の結果をパスで重複排除
   して統合する`detectCandidates(context)`を公開。
2. **正直な開示(過剰な作り込みを避ける、コード内docにも明記)**:
   マイクロSD/USBマスストレージ/NVMeという種別そのものを確実に判別する
   標準APIは無いため、`StorageVolume.getDescription()`が有効な文字列を
   返せばそれをラベルに使い、判別できない場合は一括して「外部ストレージ
   候補」と表示するに留めた——ユーザー指示の「完全な種別判定が技術的に
   困難な場合は一括りにしてよい」という許容範囲内。
3. `MainActivity.kt::showExternalStorageDialog()`を非同期化
   (`Dispatchers.IO`上で`detectCandidates()`を実行後、結果を
   `showExternalStorageDialogWithCandidates()`へ渡してダイアログ表示)。
   検知候補が1件以上あれば`RadioGroup`で選択肢として提示し、タップすると
   既存のマウントパス`EditText`へ自動入力する(入力欄自体は残るため、
   「候補から選択、または手入力」の両方が常に可能)。**候補が0件の場合は
   案内文を表示した上で、従来通り手入力のみのダイアログへ自動
   フォールバックする**(ユーザー指示通りの安全な既定動作)。
4. **既存の安全設計は変更していない**: `isRootAvailable()`による
   root到達性チェック、非root端末での起動拒否(内部ストレージへの
   黙示フォールバックをしない設計)、`startServerProcess()`の分岐
   ロジックはいずれも無変更。今回の変更は「マウントパスの入力補助
   (検知+選択)」のみに限定した。
5. `strings.xml`のボタンラベル・ダイアログ本文をSDカード限定の文言から
   「マイクロSD/外付けUSB HDD・SSD/NVMe SSD等」を含む文言へ更新
   (`external_storage_button`/`external_storage_dialog_title`/
   `external_storage_dialog_message`/`external_storage_path_hint`)。

**検証**: `gradle :app:assembleDebug`(`--console=plain`)で**BUILD
SUCCESSFUL**(既存jniLibs同梱のまま、新規コンパイルエラー・新規警告
無し)。

**正直な開示・未検証事項(型チェック[ビルド成功]のみで完了と報告しない、
既存運用ルール徹底の範囲内で明記)**: この開発環境にはroot化済みの
Android実機/エミュレータも、実際にマイクロSD/USB OTG/USB-C接続の外部
ストレージを接続できる実機環境も無いため、以下はいずれも実機検証
していない——ロジックの妥当性確認とビルド成功の確認に留まる。
(a) `StorageManager.getStorageVolumes()`が実機で実際にマイクロSD/USB
マスストレージ/NVMe接続時に正しいマウントパスを返すこと(エミュレータ
では外部ストレージのホットプラグ自体を再現しづらい)。
(b) API 30未満での`getPath()`リフレクションが実際に動作すること
(対象OSSVMでの非公開APIの挙動はOEMカスタマイズにより機種差がありうる)。
(c) root経由の`/mnt/media_rw`列挙が、実際にUSB OTG/USB-C接続のHDD/SSD/
NVMeで使われる慣例と一致すること(Android/root化ツール[Magisk等]の
バージョン・機種によりマウント先ディレクトリ規則が異なる可能性がある)。
(d) `RadioGroup`選択→`EditText`自動入力→保存→次回サーバー起動という
一連のUI操作の実機タップでの確認。

- 次にすべきこと: (1) root化済み実機+実際のマイクロSD/USB HDD/SSD/
  NVMe接続環境での実地検証(検知精度・マウントパスの実在性)、
  (2) open-easy-web側にも同様のデバイス自動検知機能を展開するかどうかの
  検討(現状はopen-web-server本家のみ、既存の「移植は手動追従」運用に
  従い次回検討)、(3) 機種依存が判明した場合の`detectViaRootMountedMedia()`
  の検知パス追加(`/storage/`配下等、実機フィードバック次第)。

### 2026-08-05 vhostインポート機能のスコープ拡張(RewriteCond・Basic認証・
SSL証明書パス・基本IP許可/拒否リスト対応、ユーザー明示指示)

**経緯**: `crates/open-web-server-gateway/src/config_import.rs`は
2026-08-03(commit `d11e683`)時点でApache/Nginxのvhost設定から
ServerName/DocumentRoot/fastcgi_passのみを読み取る最小パーサーだった。
ユーザーから「vhostのフル構文対応(RewriteCond・Basic/Digest認証・
SSL証明書パス読取)まで広げてほしい」と明示的な指示があり、今回
それに対応した。

**実装した機能**:
- `rewrite.rs`: `RewriteCondition`(Apacheの`RewriteCond`相当)を追加。
  対応変数は`%{HTTP_HOST}`/`%{REQUEST_METHOD}`/`%{QUERY_STRING}`
  (Nginxの`if`では`$http_host`/`$request_method`/`$query_string`/
  `$args`)の限定サブセットのみ。複数条件はAND評価。未知の変数名・
  不正な正規表現はフェイルクローズ(マッチしない扱い)。新規
  `RewriteContext`/`apply_with_context`を追加し、既存`apply`は
  コンテキスト無しの後方互換入口として残した。
- `config_import.rs`: Apacheの`RewriteCond`+`RewriteRule`ペア、Nginxの
  `if (...) { return|rewrite ...; }`ブロックをパースして条件付き
  `RewriteRule`を組み立てる処理を追加。Apacheの`AuthType Basic`+
  `AuthName`+`AuthUserFile`、Nginxの`auth_basic`+`auth_basic_user_file`
  から`BasicAuthConfig`(realm・user_fileパス)を抽出。Apacheの
  `SSLCertificateFile`/`SSLCertificateKeyFile`、Nginxの
  `ssl_certificate`/`ssl_certificate_key`から`TlsCertConfig`
  (cert_path・key_path)を抽出。Apacheの`<Directory>`内`Allow from`/
  `Deny from`、Nginxの`allow`/`deny`から`AccessControlConfig`
  (allow/denyのIP/CIDR文字列リスト)を抽出。
- `web_vhost.rs`: `WebVhostConfig`に`basic_auth: Option<BasicAuthConfig>`・
  `tls_cert: Option<TlsCertConfig>`・`access_control:
  Option<AccessControlConfig>`を追加(全て既定`None`、既存TOML/JSON
  設定・既存呼び出し箇所との後方互換を維持)。

**対象外にした機能とその理由(ユーザー指示に基づく正直な開示)**:
- **Digest認証**(`AuthType Digest`): nonce管理・質問応答方式が
  Basic認証と実装の性質が全く異なり、行単位の値抽出に留める設計とは
  相容れないため非対応。検出時は`tracing::warn!`で明示的にログ警告を
  出し、黙って無視はしない。
- **`<Directory>`の完全なアクセス制御構文**(`Order`・
  `Require all granted`等の評価順序): 単純な許可/拒否リストの保持に
  留めた(実際の優先順位判定・CIDR照合ロジックは未実装)。
- **RewriteCond/Nginx `if`の変数**: 上記3変数以外(`%{REMOTE_ADDR}`・
  `%{HTTPS}`・`%{TIME_*}`等、接続情報やサーバー内部状態に依存する
  もの)は対象外。
- **実際の配線は未実施**: `basic_auth`(認証チャレンジ送出・htpasswd
  照合)・`tls_cert`(TLSリスナーへの反映)・`access_control`
  (リクエスト時のIP判定)はいずれも値の保持のみで、
  `handlers/web_vhost.rs`側のディスパッチ処理への実際の統合は今回の
  スコープ外として残した(次回の実装対象)。

**検証**: `cargo build -p open-web-server-gateway`成功。新規単体テスト
(Apache/Nginx双方、RewriteCond・Digest検出・Basic認証・SSL証明書パス・
IP許可/拒否リストの各ディレクティブにつき最低1件ずつ)を追加、既存
テストは変更なしでgreen。コミットは未実施(ユーザーが内容確認後に判断)。

### 2026-08-05 iOS版ソース一式を新規作成(ユーザー指示「固定IPを持たない
PCやiPhoneやAndroidスマホやタブレットで通常のURLとDDNS無料ドメインでも
簡単運用可能に」、iPhone対応が唯一の未着手プラットフォームだったため着手)

**現状確認**: 通常ドメイン+DDNS無料ドメイン(DuckDNS)でのWindows/Linux/
Android運用は既に実装済み(`ddns.rs`/`free_domain.rs`/ACME自動TLS/
`android/`のDDNS設定UI)。iOS(iPhone/iPad)のみ両リポジトリ
(`open-web-server`・`open-easy-web`)を通じて一切存在しなかった。

**設計判断**: iOSはAndroid版のような「同梱バイナリをサブプロセスとして
`ProcessBuilder`起動」を許可しない(コード署名済みのアプリ本体/拡張機能
以外の実行ファイルを起動できない)。そのため、サーバー起動ロジックを
アプリプロセス内へ**ライブラリとして直接リンク**する設計へ切り替えた:

1. **`crates/open-web-server-gateway`をバイナリ→ライブラリ+薄いバイナリへ
   リファクタリング**: 従来`main.rs`に直書きされていた`AppState`外の
   ロジック(`dispatch`/`route`/`accept_loop`/`accept_tls_loop`/旧`main()`)
   を`lib.rs`へ移設し、`async fn main()`(`#[tokio::main]`付き)を
   `pub async fn run()`(ランタイムは呼び出し元が用意する前提)へ改名。
   新しい`main.rs`は`#[tokio::main] async fn main() { open_web_server_
   gateway::run().await }`のみの薄いラッパー。`Cargo.toml`に`[lib]`
   ターゲット(`name = "open_web_server_gateway"`)を追加。
2. **新規`crates/open-web-server-ios-bridge`**(`crate-type = ["cdylib",
   "staticlib"]`): `owic_set_env`/`owic_start`/`owic_is_started`/
   `owic_stop`のC ABI関数を公開。`owic_start`は専用OSスレッド上に
   `tokio::runtime::Runtime`を構築し`run()`を実行(非ブロッキング、
   `AtomicBool`で二重起動を防止)。`owic_stop`は**未実装のまま正直に
   `false`固定**(`run()`側にshutdown経路が無く、安全に実装できないため
   「動くふりをする」ことを避けた)。
3. **新規`ios/`ディレクトリ**: `Package.swift`(Swift Package、
   `COpenWebServerBridge`Cヘッダーターゲット+`OpenWebServerKit`Swift
   ラッパーターゲット)、`Sources/OpenWebServerKit/{PowerProfile,
   ServerBridge}.swift`(Android版`PowerProfile.kt`と同じ4分類・同じ
   `prefValue`文字列を共有、`ServerBridge`が`GET /healthz`をポーリングして
   実際の起動確認を行う設計はAndroid版`MainActivity.pollHealthz()`と
   同型)、`App/{OpenWebServerApp,ContentView}.swift`(SwiftUI、Xcode iOS
   Appプロジェクトへ後から追加する前提)、`README.md`(ビルド手順・
   iOSのバックグラウンド実行制約の正直な開示)。

**検証(正直な開示・範囲限定)**: `cargo build --workspace`/
`cargo test -p open-web-server-gateway`(175件全green、既存のリファクタ
リング前と同数・回帰なし)は**このWindows開発環境で実際に実行し確認
済み**。しかし**iOS向けクロスビルド(`cargo build --target
aarch64-apple-ios`)・Xcodeでのビルド・実機/シミュレータでの動作確認は
この環境にmacOS/Xcodeが無いため一切実施していない**——Swift側コードは
レビューベースで作成したのみで、構文エラーの有無すら未検証。
Android版のように「実エミュレータで`/healthz`応答を確認済み」という
段階には至っていないことを明記する。

- 次にすべきこと: (1) macOS環境での実際のクロスビルド・Xcodeプロジェクト
  作成・実機/シミュレータでの`/healthz`応答確認、(2) iOSのバックグラウンド
  実行API(`BGProcessingTask`等)との統合検討、(3) `owic_stop()`の実装
  (`run()`側にshutdown channelを追加する必要がある)、(4) `open-easy-web`
  側への同様のiOSブリッジ展開の検討(今回はopen-web-server側のみ)、
  (5) 10ヶ国語READMEへのiOS版の反映(今回はCLAUDE.mdのみ)。

### 2026-08-04(続き2) Android版: root化端末で外付けHDDを主ストレージにする機能を追加

ユーザー指示「使わなくなったスマホに外付けHDDをつないで、
open-easy-webとopen-web-serverでRust＋RPoemなどのシステムを運用
できないかな?」→「root化してでもHDDを主ストレージにしたい」への対応。

**前提の確認(正直な開示)**: Android 10+のScoped Storageにより、
root化していない端末ではネイティブバイナリがUSB外部ストレージへ
直接POSIXファイルパスで読み書きできない(SAF経由の`content://`URIしか
得られず`std::fs`は使えない)。この機能は**root化済み端末専用**——
非root端末で有効化した場合は黙って内部ストレージへフォールバック
せず、起動を明確に拒否して理由を表示する設計にした(「HDDに保存
されているはず」という誤認事故を避けるため)。

**実装**:
1. 新規`ExternalStorageConfig.kt`(平文`SharedPreferences`、有効フラグ+
   マウントパスを保持——秘密情報ではないため`SecureDdnsStore`の
   `EncryptedSharedPreferences`は使わない)。
2. `MainActivity`に「💽 外付けHDDをストレージに使う(root)」ボタン+
   設定ダイアログ(マウントパス入力欄+有効化チェックボックス)を追加
   (`activity_main.xml`/`layout-sw600dp`両方、`strings.xml`)。
3. `startServerProcess()`を拡張: 有効化されている場合、まず
   `isRootAvailable()`(`su -c id`を実行し終了コード0を確認)で実際に
   root到達性を検証——**失敗時は起動自体を中止**(内部ストレージへの
   フォールバックはしない)。成功時は`ProcessBuilder("su", "-c",
   <shellスクリプト>)`でネイティブバイナリをroot権限で起動し、
   `OPEN_WEB_SERVER_WEB_VHOSTS_FILE`/`_DOMAINS_FILE`/`_REDIRECTS_FILE`/
   `_TLS_CERT_DIR`/`_KEY_STORE_PATH`/`_ACME_ACCOUNT_KEY_PATH`
   (Rust側で既に対応済みの環境変数、今回新設した`open-web-server-data`
   サブディレクトリを指す)を全て`export`込みの1コマンド文字列として
   組み立てる(`su -c`はROOTシェルが非root起動元の環境変数を継承しない
   前提のため)。無効時は既存の内部ストレージ起動ロジックを完全に
   変更していない(後方互換)。
4. マウントパス・管理トークンをシェル文字列へ埋め込むためのコマンド
   インジェクション対策として、POSIX慣用のシングルクォートエスケープ
   (`shellQuote()`)を新設・全箇所に適用。

**検証(型チェックのみで完了と報告しない、既存運用ルール徹底の範囲内)**:
`gradle :app:compileDebugKotlin`・`:app:assembleDebug`いずれも
**BUILD SUCCESSFUL**(既存jniLibs同梱のまま、新規コンパイルエラー無し)。
**正直な開示・未検証事項**: この開発環境には root化されたAndroid実機/
エミュレータが無いため、(a) `isRootAvailable()`が実際のroot化端末で
`su`昇格に成功すること、(b) `su -c`経由で起動したネイティブバイナリが
実際に外付けHDDのマウントパス配下へ`web_vhosts.toml`等を書き込める
こと、(c) 通常のroot化端末(Magisk等)での`su`プロンプト(初回昇格時に
表示される許可ダイアログ)の実際の挙動、はいずれも実機検証していない
——ビルド成功(型チェック+APK生成)とロジックの確認に留まる。

- 次にすべきこと: (1) root化済み実機での`su`昇格プロンプト・
  実際のファイル書き込みの実地検証、(2) exFAT/NTFS等マウント時の
  ファイルシステム権限(chmod/chown)がroot経由でも書き込みを拒否
  しないかの確認(ファイルシステム種別によっては追加のマウント
  オプションが必要な場合がある)、(3) open-easy-web側にも同様の
  外部ストレージ設定機能を展開するかどうかの検討(現状は
  open-web-server単体のみ)。

### 2026-08-04(続き) 実E2E検証で見つかった初回リクエスト502を修正 — リバースプロキシに接続レース耐性を追加

直前のE2E検証(下記エントリ)で観測した「動的登録直後のバックエンドへの
初回リクエストのみ一時的に502になる」という実バグを調査・修正した。

**原因**: `proxy.rs::forward_to_stripped`は`shared_client()`
(`hyper_util::client::legacy::Client`)で1回だけリクエストを送り、
失敗すれば即座に`502 Bad Gateway`を返す設計だった。RPoem側
`ThreadedProxyServer`のような「登録直後にバインドされたばかりの
バックエンド」は、accept自体はできてもワーカースレッドプールへの
ディスパッチが整うまでのごく短い間、確立した接続を処理せずに切断
することがある——これがクライアント側(open-web-server)からは
`hyper_util::Error`(`ErrorKind::SendRequest`/`Canceled`、
`is_connect()`では捕捉されないクラス)として現れていた。

**修正**: `request_with_one_retry_on_connect_failure`を新設し、
「接続自体が確立できなかった/確立直後に処理されず切断された」
エラー(`is_connect()`に加え、`hyper::Error::is_canceled()`/
`is_closed()`/`is_incomplete_message()`まで判定を拡大)に限り、
50ms待機してから1回だけ再送するようにした。**バックエンドに実際に
到達しエラー応答(4xx/5xx)が返ったケースは再送しない**——二重実行
リスクを避けるため、あくまで「サーバーに到達すらしなかった」ケース
限定。`forward_to_stripped`/`forward_to_stripped_with_host_override`
経由の全リバースプロキシ転送(マルチテナント振り分け・
`app_proxy`単一アップストリームの両方)に自動的に適用される。

**検証**: 単体テスト2件追加
(`retries_once_and_recovers_from_a_transient_connect_failure`——1回目は
接続だけ受けて応答せず切断、2回目は正常応答という状況を実TCP接続で
再現し、最終的に200が返ることを確認。
`does_not_retry_after_reaching_the_server_even_on_error_status`——
サーバーが実際に処理し500を返した場合は再送されず`accept`が1回のみ
呼ばれることを確認)。`cargo test -p open-web-server-gateway --bin
open-web-server`**175件全green**(既存173件+新規2件、リグレッション
無し)。

- 次にすべきこと: (1) RPoem側`ThreadedProxyServer`自体の起動シーケンス
  (`accept_thread`とワーカースレッドの起動順序)を見直し、根本原因側
  (バックエンド起動直後の一瞬だけ処理できない設計)も解消できないか
  検討する余地はあるが、クライアント側の耐性で実用上は解消済みと判断。

### 2026-08-04 RPoemとの`tenant_bridge`実接続E2E検証完了

ユーザー指示「RPoemを実際にopen-web-serverに接続・実際にE2E検証」への
対応。RPoem(`F:\runo\RPoem`)側`open-runo-appserver::tenant_bridge::
dispatcher_from_tenants`は既に実装・単体テスト済みだったが、
open-web-server本体との実接続は一度も検証されていなかった(RPoem側
CLAUDE.md 2026-08-03エントリが「クロスリポジトリ配線は次回着手事項」
と記録していた通り)。

**検証手順**: RPoem側に新規`examples/e2e_stub_app.rs`
(`tenant_bridge`+`ThreadedProxyServer`で実際に立てたRPoemアプリ
サーバー、`X-Served-By: RPoem-appserver`固定応答)を実行
(`127.0.0.1:19801`)、open-web-server本体を実起動
(`127.0.0.1:19900`)、`POST /admin/tenants`で
`{host: "e2e-rpoem.test", backend: "open_runo", backend_addr:
"127.0.0.1:19801"}`を登録(201)、`Host: e2e-rpoem.test`での
リクエストが実際にRPoem側まで転送され`x-served-by:
RPoem-appserver`付き200が5回連続で返ることを実証(モック無し、
実TCP2プロセス間通信)。初回リクエストのみ一時的な502(RPoemワーカー
プールのウォームアップと推測)、以降は再現せず。

**正直な開示**: 検証対象はRPoem側`tenant_bridge`/
`ThreadedProxyServer`プリミティブのみで、`open-runo-router`本体
(REST/GraphQL API)への実接続・`open-easy-web`からの両管理API連携
(元の「分身の術」構想の完成形)は未検証のまま。詳細・次にすべきことは
RPoem側`CLAUDE.md`の同日エントリを参照。

### 2026/08/03 修正しました — `aruaru.tokyo`・`audiocafe.tokyo/aruaru`・`/aruaru-lady`・`/rakuten-mobile`がトップページを誤って表示していた実バグを修正

`https://aruaru.tokyo/`等、`audiocafe.tokyo/aruaru`・`/aruaru-lady`・
`/rakuten-mobile`へリンクしているページすべてが、実際にはRustバック
エンド(`audiocafe-tokyo-rust`、`127.0.0.1:4400`)のトップページ
(`<title>AUDIOCAFE | World — Select Your Language</title>`)を誤って
表示していた(ユーザー報告)。

**原因**: `tenant_router::TenantConfig.path_prefix`によるリバースプロキシ
転送は、`RS-Blog`/`RS-Chiketto`/`RS-EC`(いずれも`/`をトップとして
期待するルーティング実装)向けに、転送前にプレフィックス部分を必ず
リクエストパスから除去(strip)する設計だった。しかし
`audiocafe-tokyo-rust`側は`/aruaru`・`/aruaru-lady`・`/rakuten-mobile`を
**リテラルパスのまま**ルート登録している(プレフィックス除去後の
`/`相当のパスを期待する設計ではない)ため、除去後の`/`がRust側の
トップページハンドラに一致してしまっていた——`domains.toml`の
設定自体(`path_prefix`)は正しかったが、転送ロジックが常にstripする
という前提がこのバックエンドの実装と噛み合っていなかった実バグ。

**修正**: `TenantConfig`に`strip_prefix: bool`(既定`true`、既存の
RS-Blog等との後方互換)を追加し、`main::dispatch()`の`path_prefix`
転送分岐でこのフラグを見てstripの有無を切り替えるようにした
(`crates/open-web-server-gateway/src/tenant_router.rs`・`main.rs`)。
VPS本番の`domains.toml`側で、`audiocafe.tokyo`(`/aruaru`・
`/aruaru-lady`・`/rakuten-mobile`)・`aruaru.tokyo`
(同3パス、`override_host="audiocafe.tokyo"`)の該当エントリに
`strip_prefix = false`を追記。


### 2026-08-03(続き4) 実Apache/Nginx設定ファイルのインポートを実装(改善計画の項目3、完了)——これで改善計画4項目すべて完了

ユーザーへ範囲を確認したところ「vhost定義の基本部分だけで良い」との
回答を得たため、フルの`httpd.conf`/`nginx.conf`パーサーではなく、
最小限の`config_import.rs`を実装した: `<VirtualHost>`ブロック/
`server{}`ブロックから`ServerName`/`server_name`(ホスト名)・
`DocumentRoot`/`root`(ドキュメントルート)・`SetHandler
"proxy:fcgi://..."`/`fastcgi_pass`(PHP-FPM接続先、あれば
`PhpMode::FastCgi`として検出)のみを抽出する。認識できないディレクティブ
(`RewriteRule`・SSL設定・`<Directory>`/`<Location>`ブロック等)は
エラーにせず単純に無視する(「読めるものだけ読む」寛容な設計)。

**ユーザー確認済みの用途**: ドメイン・サブドメインの用途を問わない
(メールサーバーのWebmail画面・ファイルサーバー管理画面・バックアップ
サーバーダッシュボード・DB管理パネル等)——本パーサーはApache/Nginxの
vhostブロックが共通して持つ「ホスト名+ドキュメントルート+PHP-FPM
接続先」という汎用フィールドのみを見るため、バックエンドが実際に
何を提供するかに関わらず動作する。

*English*: Per the user's explicit scoping ("just the basic vhost
definition part is fine"), implemented a minimal `config_import.rs`
rather than a full config-language parser: extracts `ServerName`/
`server_name`, `DocumentRoot`/`root`, and `fastcgi_pass`/`SetHandler
proxy:fcgi://` (detected as `PhpMode::FastCgi`) from a `<VirtualHost>`
or `server{}` block. Unrecognized directives are silently ignored
rather than causing failure. Confirmed to work for any domain/
subdomain use case (mail server webmail, file server admin UI,
backup dashboard, DB admin panel, etc.) since it only reads the
generic fields Apache/Nginx vhost blocks share.

新規`POST /admin/web-vhosts/import`(`{"format": "apache"|"nginx",
"config": "<生の設定テキスト>"}`)。**検証**: 単体テスト7件(両形式の
パース・引用符処理・複数`server_name`・必須項目欠如時の明確な
エラー)+実HTTP経由の統合テスト2件(インポート直後に実際にリクエストを
処理できること、不正な`format`/パース不能な設定がいずれも`400`で
明確に拒否されパニックしないこと)。`cargo test --workspace`は
**gateway 173件・ledger 20件(1件ignored)・wire 24件、全green**
(リグレッション無し、コミット`d11e683`)。

**これで2026-08-03の改善計画4項目(RewriteRule・レート制限・
設定ファイルインポート・RPoem再定義)すべてが完了した。**

- 次にすべきこと: 特に緊急の課題は無し。将来、より高度なディレクティブ
  (`RewriteRule`のインポート反映・SSL証明書パスの読み取り等)が
  実際に必要になった時点で、今回と同じ「基本部分から段階的に拡張する」
  方針で追加を検討する。

### 2026-08-03(続き3) RPoemの独自価値を再定義(改善計画の項目4、詳細はRPoem側CLAUDE.md参照)

改善計画「(4) RPoem(Tomcat相当)固有の価値の再定義」に対応。
`RPoem/CLAUDE.md`の2026-08-03エントリに詳細を記録済み——要約すると、
RPoemの`SharedDispatcher`(単純なテナント振り分け)は
`open-web-server::TenantRegistry`と重複するため既存判断通り本番未
デプロイのままだが、`open-runo-federation`(GraphQL Federation合成)・
`open-runo-scim`(OSS版SCIM 2.0、実Cosmoでは有料版限定)・
`open-runo-versionless-api`(フィールド単位互換ルール)等は
open-web-serverのリバースプロキシ層では原理的に代替不可能な、
真のアプリケーションランタイム価値であり、これがRPoemの
「Tomcat/WunderGraph Cosmo Enterprise相当」の実体である、と再定義した。

*English*: RPoem's unique value has been redefined (see `RPoem/
CLAUDE.md`'s 2026-08-03 entry for the full write-up): not a
tenant-dispatch container (already covered by open-web-server's
`TenantRegistry`), but a GraphQL Federation Gateway with OSS-tier
enterprise features (SCIM 2.0) and field-level API versionless
compatibility — capabilities a reverse proxy cannot substitute for.

これで改善計画4項目のうち3項目(1: RewriteRule、2: レート制限、
4: RPoem再定義)が完了。残る「(3) 実設定ファイルのパース/インポート」
は大きめの新機能のため、着手前にユーザーへ要件範囲を再確認すること。

### 2026-08-03(続き2) Apache `.htaccess`のRewriteRule相当を実装(改善計画の項目1)

改善計画「(1) Apache互換の深掘り」の最初の1項目として、`rewrite.rs`
(正規表現パターン→置換先、登録順に評価し最初のマッチで確定
〈`[L]`常時暗黙適用〉)を新設。内部リライト(Apacheの`[L]`のみ相当、
サーバー内部でパスを書き換え以後の静的配信/PHP委譲へそのまま渡す)と
外部リダイレクト(Apacheの`[R=301,L]`相当、実際に`301`+`Location`を
返す)の2択を実装。`WebVhostConfig.rewrite_rules`(既定空、既存動作と
完全後方互換)、不正な正規表現パターンはvhost全体を止めずスキップする
(警告ログのみ)。

*English*: Added `rewrite.rs` implementing Apache `.htaccess`
`RewriteRule`-equivalent behavior — regex pattern → substitution,
rules evaluated in order with first-match-wins (`[L]` always
implicit), supporting internal rewrite (`[L]` alone) or external
301 redirect (`[R=301,L]`). `WebVhostConfig.rewrite_rules` defaults
to empty (fully backward-compatible); invalid regex patterns are
skipped with a warning rather than blocking the whole vhost.

**検証**: 単体テスト6件(`rewrite::apply`の純粋関数、マッチ無し・
キャプチャグループ・リダイレクト・複数ルールでの最初マッチ優先・
不正パターンのスキップ)+実HTTP経由の統合テスト1件
(`web_vhost_rewrite_rules_work_over_real_http`——内部リライトで
実際に書き換え後のファイルが配信されること、外部リダイレクトで
実際に`301`+`Location`が返ることを実サーバー起動で確認)。
`cargo test --workspace`は**gateway 164件・ledger 20件(1件ignored)・
wire 24件、全green**(リグレッション無し、コミット`62e8f0e`)。

**正直な開示・未着手**: (1) `RewriteCond`(条件付きリライト、
`%{HTTP_HOST}`等の変数展開)は未実装——単純なパスパターンマッチのみ。
(2) 正規表現はリクエストのたびにコンパイルする(キャッシュ無し)——
一般的なルール数では問題にならないはずだが、大量ルール+高頻度アクセス
では将来最適化の余地がある。(3) Basic/Digest認証・ディレクトリ単位の
アクセス制御は改善計画の残り項目のまま未着手。

- 次にすべきこと: (1) 改善計画の残り(brotli圧縮、Basic/Digest認証、
  実設定ファイルパーサー、RPoemの独自価値の再定義)、(2) 正規表現の
  コンパイル済みキャッシュ(実運用で性能問題が顕在化してから)。

### 2026-08-03(続き) Nginx `limit_req`相当のレート制限を実装(改善計画の項目2)

直前エントリの改善計画「(2) Nginx互換の深掘り」の最初の1項目として、
クライアントIPごとのリクエストレート制限を実装した(`rate_limit.rs`
新設)。トークンバケット方式、`OPEN_WEB_SERVER_RATE_LIMIT_RPS`(秒間
許容リクエスト数)/`OPEN_WEB_SERVER_RATE_LIMIT_BURST`(既定はRPSと同値)
で設定、未設定なら既定無効(既存動作を一切変えない)。実TCP接続の
送信元IPのみを判定基準にする(`X-Forwarded-For`等のヘッダーは偽装
可能なため信用しない、正直な開示としてモジュールdocに明記)。超過分は
Nginxの`nodelay`同様に**待機させず即座に**`429 Too Many Requests`で
拒否する(ワーカーが詰まらないようにするため)。

*English*: Added `rate_limit.rs` — a token-bucket rate limiter keyed by
client IP (`OPEN_WEB_SERVER_RATE_LIMIT_RPS`/`_BURST`, disabled by
default). Only trusts the real TCP peer address, not spoofable
proxy headers. Rejects with `429` immediately once burst is
exhausted (no queuing, matching Nginx's `nodelay` behavior).

**検証**: 単体テスト8件(トークンバケットの基本動作・IPごとの独立性・
時間経過での回復・env var解析)+実HTTP経由の統合テスト2件
(バースト超過で`429`が実際に返ること、未設定時は10回連続リクエストしても
一切拒否されないこと)。`cargo test --workspace`は**gateway 157件・
ledger 20件(1件ignored)・wire 24件、全green**(リグレッション無し、
コミット`4b26cfa`)。

**正直な開示・未着手**: (1) Nginxの`zone`(複数workerプロセス間の共有
メモリ)相当の機構は無い——単一プロセス内`RwLock<HashMap>`のみ(本サーバー
自体が単一プロセスでマルチコアを使う設計のため現状はこれで十分)。
(2) `evict_idle()`(非アクティブなIPのバケット間引き)は実装したが
呼び出し元は未配線——長時間稼働でのメモリ増加が実運用で問題になった
場合、バックグラウンドタスクから定期的に呼ぶ配線を追加すること。

*English (honest gaps)*: (1) No Nginx `zone`-equivalent shared-memory
mechanism across worker processes — single in-process `RwLock<HashMap>`
only (sufficient given this server's single-process multi-core
design). (2) `evict_idle()` (pruning idle IP buckets) is implemented
but not yet wired to any caller — add a periodic background task call
if long-running memory growth becomes an issue in practice.

- 次にすべきこと: (1) `evict_idle()`をバックグラウンドタスクへ配線
  (優先度低、実運用で問題が顕在化してから)、(2) 改善計画の残り項目
  (Apache `.htaccess`相当のリライトルール・brotli圧縮・実設定ファイル
  パーサー・RPoemの独自価値の再定義)。

### 2026-08-03 Apache/Nginx互換性・RPoem(Tomcat相当)連携の改善計画(ユーザー指示、日英併記)

ユーザー指示「open-web-serverをJavaで言う所のApacheとNginx互換で、
Tomcatの互換としてのRPoemの実用性と互換性と使いやすさなどを向上して」
「open-web-serverは、インストール時だけでなく、インストール後も、いつでも、
ApacheとNginxのヴァーチャルホストのプロファイルはどちらでも読めて
いつでも両方に対応可能に改善して」への対応。

**今回すぐに実装・検証・デプロイ済みのもの(1件)**:
`web_vhost::CompatMode`(Apache互換/Nginx互換、静的サイトの
「ファイル未検出時にindex.htmlへフォールバックするか/素直に404か」の
切り替え)は、従来インストール時(`POST /admin/web-vhosts`での完全な
`WebVhostConfig`再送)にしか変更できなかった。新設
`PUT /admin/web-vhosts/:host/compat-mode`
(`WebVhostRegistry::set_compat_mode()`)により、**稼働中いつでも
docroot等の他設定を再送せずcompat_modeだけを安全に切り替え**られる
ようになった(変更は既存の永続化機構〈`persist_path`〉経由で即座に
`web_vhosts.toml`へ反映され、再起動後も維持される)。単体テスト2件
(他フィールド不変であることの確認・存在しないホストへの404)を追加、
`cargo test --workspace`は既存24件+web_vhost関連17件、全green
(コミット`afb765e`)。

*English*: `CompatMode` (Apache-style vs. Nginx-style fallback
behavior for static sites) could previously only be changed by
resending a full `WebVhostConfig` at vhost-creation time. Added
`PUT /admin/web-vhosts/:host/compat-mode` so the mode can be switched
at any time while running, without resending docroot/php_enabled/etc.
The change is persisted immediately via the existing `persist_path`
mechanism and survives restarts. Added 2 unit tests; full workspace
test suite passes with no regressions (commit `afb765e`).

**残る改善計画(未着手、次回以降の優先順位案、正直な開示)**:

1. **Apache互換の深掘り**(現状は404 vs index.htmlフォールバックの
   1点のみ): `.htaccess`相当のリライトルール(`RewriteRule`のような
   パスパターン→リダイレクト/内部書き換え)、Basic/Digest認証、
   ディレクトリごとの個別アクセス制御(`<Directory>`相当)。
   *English*: Deepen Apache compatibility beyond the single
   404-vs-fallback behavior — `.htaccess`-style rewrite rules,
   Basic/Digest auth, per-directory access control.
2. **Nginx互換の深掘り**: brotli圧縮(現状gzipのみ)、リクエストレート
   制限(`limit_req`相当)、静的アセットのキャッシュヘッダー
   細分化(拡張子/パスパターンごと)、複数バックエンドへの
   ロードバランシング(`upstream`ブロック相当、現状`tenant_router`は
   1ホスト=1バックエンド固定)。
   *English*: Deepen Nginx compatibility — brotli compression
   (currently gzip only), request rate limiting (`limit_req`
   equivalent), finer-grained static asset cache headers, load
   balancing across multiple backends per host (`tenant_router`
   currently maps one host to exactly one backend).
3. **設定の相互運用性(「どちらのプロファイルも読める」の本来的な
   拡張)**: 現状の`CompatMode`は内部的な簡易トグルであり、実際の
   Apache `httpd.conf`のVirtualHostブロックやNginxの`server{}`
   ブロックをパースして読み込む機能ではない。将来、実運用者が
   既存のApache/Nginx設定ファイルをそのまま持ち込んで移行できる
   ようにするには、実際の設定ファイルパーサー(限定的な構文サブセット
   でよい)の新規実装が必要——これは大きめの新機能であり、着手前に
   ユーザーへ本当に必要な範囲(全構文か、vhost定義の基本部分のみか)を
   再確認すること。
   *English*: The current `CompatMode` is an internal simplified
   toggle, not a real Apache `httpd.conf`/Nginx `server{}` config file
   parser/importer. Truly letting operators bring existing config
   files over would require a new config-file parser (a limited
   subset would likely suffice) — a substantial feature; confirm the
   real required scope with the user before starting.
4. **RPoem(Tomcat相当)の実用性・互換性・使いやすさ向上**: 現状RPoemは
   `open-runo-gateway::appserver_tenants`(`SharedDispatcher`)を持つが、
   本番で一度もデプロイされていない(`open-raid-z/CLAUDE.md`
   2026-08-01エントリで「open-web-serverのTenantRegistryと機能重複する
   ため見送り」と判断済み)。Tomcat相当としての価値を出すには、
   `open-web-server`のリバースプロキシ機構では代替できない
   RPoem固有の付加価値(例: JVMのServlet/JSPライフサイクル相当の
   何らかのアプリケーションランタイム機能、RPoem固有のミドルウェア/
   認証層の共有等)を具体化する必要がある——現状は「重複インフラを
   デプロイしない」という判断が正しい以上、次に着手すべきは
   「RPoemだけが提供できる具体的な価値は何か」の再定義そのもの。
   *English*: RPoem currently has `open-runo-gateway::
   appserver_tenants` (`SharedDispatcher`) but has never been deployed
   in production (already judged redundant with open-web-server's
   `TenantRegistry`, per `open-raid-z/CLAUDE.md`'s 2026-08-01 entry).
   For RPoem to earn its "Tomcat equivalent" role, it needs a concrete
   value-add that open-web-server's reverse proxy can't already
   provide (e.g., some servlet/JSP-lifecycle-equivalent application
   runtime feature, or a shared RPoem-specific middleware/auth layer).
   Given that "don't deploy redundant infrastructure" remains the
   right call, the next step is redefining what RPoem uniquely offers.
- 次にすべきこと(優先順位はユーザー確認の上で決定): (1) Apache
  `.htaccess`相当のリライトルール、(2) Nginx `limit_req`相当の
  レート制限、(3) RPoemの独自価値の再定義、(4) 実際の設定ファイル
  パーサー(範囲が大きいため要件再確認後に着手)。

### 2026-07-31 管理ログインに常時二段階認証(メールOTP+TOTP/QRコード)を実装+ロールベース権限分離+IPアレースリスト実装完了

ユーザー指示「他人のアカウントのIDやパスワードやDATAやDATABASEなどを
覗き見や読み書き出来ないように」への継続対応。前回(2026-07-30)記録した
2つの未着手事項(roleベース権限分離・IP/MAC確認)を実装し、さらに
なりすまし対策としてユーザーと相談の上、常時二段階認証を追加した。

1. **roleベース権限分離**(`handlers/tenants.rs::key_grants_admin_access`):
   `KeyGuardian`が発行したキーの`roles`を実際に検査するようにした。
   ユーザー確認済みの方針: 既発行済みキー(roles未指定=空)は後方互換の
   ため引き続きfull-admin扱い、`roles`が明示的に指定されかつ`"admin"`を
   含まない場合はアクセス拒否(例: `["developer"]`のみのキーは
   `/admin/*`にアクセス不可)。
2. **IPアドレス許可リスト**(`ip_allowlist.rs`、新規): MACアドレスは
   インターネット越しには技術的に確認不可能なため対象外とし(ユーザー
   確認済み)、IPアドレスの許可リストのみ実装。
   `OPEN_WEB_SERVER_ADMIN_ALLOWED_IPS`環境変数(カンマ区切り、単一IP/
   CIDR両対応)で設定、未設定時は既存動作のまま(オプトイン)。
   `hyper::Request`はTCP接続元アドレスを保持しないため、`main.rs`で
   `PeerAddr`という拡張情報を`accept`時点で`req.extensions_mut()`へ
   注入し、認証ハンドラ側で取り出す設計で対応した。
3. **常時二段階認証(メールOTP+TOTP/QRコード)**(`two_factor.rs`+
   `handlers/admin_login.rs`、新規): 「なりすまし対策」の相談の中で、
   SMS(ユーザー指摘によりハイコストなので不採用)→メールのみ→
   スマホでQRコード撮影(TOTP)、と方式を絞り込み、最終的に
   「怪しいと感じたらではなく、最初から、メールのワンタイムパスワード
   +TOTPの両方必須」という常時二段階認証の設計でユーザーと合意した。
   - TOTP(RFC 6238)・Base32・QRコード生成(`qrcode`クレート、
     otpauth:// URI)は外部サービス契約不要で自前実装。
   - メールOTPは`lettre`クレート(既存rs-syncと同じSMTP実装パターン)、
     `OPEN_WEB_SERVER_SMTP_HOST/PORT/USERNAME/PASSWORD/FROM`で設定。
   - `POST /admin/login/verify`はメールOTP・TOTPコード**両方**が
     正しくないとログインキーを発行しない(`verify_login()`、
     いずれか片方だけでは失敗)。
   - アカウント列挙対策: `POST /admin/login/request-otp`は登録
     済み/未登録owner問わず常に200を返す(存在有無を漏らさない)。
   - 新規Cargo feature`admin-2fa`(既定オフ、既存の`ddns`/`acme`等と
     同じopt-inパターン)。
4. **実機E2E検証(型チェックのみで完了と報告しない、既存運用ルール
   徹底)**: 実際に`open-web-server`(`--features admin-2fa`)を起動し、
   (a) `POST /admin/2fa/enroll`で実TOTPシークレット発行+QR SVG生成を
   確認、(b) 独立したPython製RFC6238実装で同じシークレットから計算
   したコードで`POST /admin/2fa/confirm`が成功することを確認(Rust側
   実装とPython側リファレンス実装が完全一致=正確性の裏取り)、
   (c) `POST /admin/2fa/verify`で誤コード401・正コード200を確認、
   (d) `POST /admin/login/request-otp`が未登録ownerでも200を返す
   (列挙攻撃対策)ことを確認。`cargo test --workspace`は
   **151件全green**(2FA関連8件・IPアレースリスト5件・role制御1件を
   含む)。
5. **正直な開示・未着手事項**: (a) `/admin/login/request-otp`+
   `/admin/login/verify`の完全なE2E(実SMTP経由でのメール受信確認)は
   実SMTP資格情報が無いため未実施(ロジックレベルの検証と
   `verify_login`の両要素必須ロジックのユニットテストのみ)。
   (b) VPS本番環境への`admin-2fa` feature込みの再デプロイ・実地確認は
   未実施(次回VPSセッションでの課題)。

**次回着手事項(ユーザー指示、2026-07-31)**: 二段階認証ログイン後の
セッションについて、「ランダム要素のある高速な暗号化+セキュリティを
しっかりした通信とDATABASE」にすること、との追加指示があった。
現状、ログイン成功後に発行される`KeyGuardian`Bearerキー自体はランダム
生成済みだが、(1) このキーを使った以降の通信経路(既存の
`open-web-server-wire::SecureChannel`という4層防御通信+リプレイ対策の
実装が既にこのリポジトリに存在する——TLS1.3→相互認証→AEAD暗号化→
seq/timestampリプレイ対策、`ReplayGuard`によるランダムnonce込み)を
管理ログインセッションの経路へ実際に接続する配線、(2) セッション状態・
2FA登録情報(`TwoFactorStore`)自体の永続化先(現状プロセス内メモリの
み、`KeyGuardian`と同様のディスク永続化、またはPostgreSQL/aruaru-dbの
DUAL DATABASE構成への統合)、の2点を次回セッションで検討・実装する
こと。既存の`SecureChannel`/`PostgresWal`/`MultiRegionReplicator`等の
既存資産を再利用する形で、新規に暗号方式を作り直すのではなく既存の
「4層4重」アーキテクチャへ統合する方向で進めること。

### 2026-07-30(続き) セキュリティ調査: KeyGuardianに「なりすまし」の実害は無いが、roleベース権限分離が未実装(次回着手事項として記録、コード変更なし)

ユーザー指示「他人のアカウントのIDやパスワードやDATAやDATABASEなどを
覗き見出来ないように」を受け、認証(誰でも通れるか)だけでなく認可
(認証済みの相手が他人のデータまで見えないか)の観点で追加調査した。

1. **`/api/v1/items/grant`・`/api/v1/transactions/charge`は意図的に
   無認証のまま**: `account_id`をリクエストボディで自由に指定できる
   設計だが、これは「公開型(ゲームサーバー/決済ゲートウェイ等の
   信頼された呼び出し元からの、認証済みネットワーク経由での利用を
   前提とする公開API)」であり、ユーザーが以前明示的に除外した対象
   (`/admin/*`とは別軸)と判断——今回は変更していない。**ただし
   将来、本当にインターネット向けに直接公開する場合は、呼び出し元が
   `account_id`として名乗る主体を実際に認証する仕組み(JWT等で
   account_idと紐付ける)が別途必要になる**、という設計上の注記を
   ここに残す。
2. **発見した実際のギャップ(認可の欠落)**: `KeyGuardian`
   (`keyring.rs`)の`KeyRecord`は`owner`(発行先の識別名)と`roles`
   (`Vec<String>`)を保持し、`verify()`が`KeyDecision::Ok { owner,
   roles }`を返す設計になっているが、**`roles`の値を実際に検査して
   アクセス範囲を制限している呼び出し元は`grep`で確認した限り
   1箇所も存在しない**——`check_bearer_key`が`KeyDecision::Ok`を
   返せば(ownerが何であれ、rolesが何であれ)`check_admin_auth`は
   無条件に認証成功として扱う。つまり**「開発者向けに発行した
   1本のキー」も「真の管理者向けに発行したキー」も、現状の実装では
   全く同じ権限(`/admin/*`全体、`/internal/db/state/...`含む)を
   持ってしまう**——ownerやrolesは監査ログ・失効管理(`revoke_owner`)
   のための識別ラベルとしては機能するが、アクセス制御としては
   機能していない。
3. **正直な評価**: 現状、これは「他人になりすませる」実害(IDOR/
   なりすまし)ではない——`owner`はキー発行時に呼び出し側が申告する
   単なるラベルであり、他人の`owner`名を騙って何かができるわけでは
   ない。しかし「本来developerロールだけに許すべき操作まで、
   developerキーで実行できてしまう」という**権限昇格に近い設計上の
   欠陥**であり、今回のユーザー指示(覗き見されないように)の趣旨に
   照らすと是正すべき項目と判断し、次回の実装対象として記録する
   (ユーザー指示により今回はコード変更せず記録のみ・停止)。
4. **次回実装イメージ**: `check_admin_auth`(または個別ハンドラ)に
   「この操作には`roles`に`admin`が含まれている必要がある」という
   ような最小権限チェックを追加する。`issue_key`/`revoke_owner`の
   ような真に管理者専用であるべき操作と、`GET /admin/keys`のような
   閲覧系操作とで、必要なroleを分ける設計を検討すること。

### 2026-07-30 セキュリティ監査: 非公開`/internal/*`エンドポイントの認証漏れ+定数時間トークン比較を追加

ユーザー指示「aruaru-serverで発見したのと同様のセキュリティ(公開型以外の
非公開・ログイン系エンドポイントの認証、タイミングサイドチャネル対策)を
open-web-serverにも適用して」への対応。

1. **監査結果(良い前提)**: `aruaru-server`と異なり、`open-web-server`の
   `/admin/*`エンドポイントは`tenants`/`keys`/`watchdog`/`redirects`/
   `power-profile`/`web-vhost`/`ddns`/`disaster-email-backup`のいずれも
   既に`handlers::tenants::check_admin_auth`(`x-admin-token`共有
   シークレット+`KeyGuardian`発行のBearerキーの二段構え)で個別に
   保護済みだった(各ハンドラファイルの関数数と`check_admin_auth`
   呼び出し回数を突き合わせて確認)。
2. **発見した実際のギャップ**: `GET /internal/db/state/:target/:key/
   at/:commit_id`(VersionLessAPI+Git版管理ハイブリッドの読み出し側、
   課金アイテム・金融/決済データの過去コミット時点の状態を返しうる)
   が**無認証のまま**だった——`/api/v1/*`(公開の決済API、ユーザーが
   意図的に公開型として除外した対象)とは異なり、この`/internal/*`は
   内部照会用途であり非公開であるべきエンドポイント。
3. **修正**: `handlers::state_query::get_state_at_commit`に
   `check_admin_auth`を追加(シグネチャに`&Request<Incoming>`を追加、
   `main.rs`の呼び出し箇所も更新)。
4. **タイミングサイドチャネル対策**: `handlers::tenants::
   check_static_admin_auth`の`token == expected`という素の比較を、
   `aruaru-server`と同じ`constant_time_eq`(全バイト走査+XOR累積判定、
   新規crate依存無し)に置き換え——これは`check_admin_auth`経由で
   `/admin/*`全体・`disaster-email-backup`・今回保護した
   `/internal/db/state/...`すべてに反映される。
5. **実機検証(型チェックのみで完了と報告しない方針を徹底)**: 実際に
   `open-web-server`を起動し、`GET /internal/db/state/game_items/
   player-1/at/commit-abc`が(a)トークン未指定で401(修正前は無条件で
   処理が進み、到達可能なopen-runoがあれば実データが返っていた)、
   (b)誤ったトークンで401、(c)正しいトークンでは認証ゲートを通過し
   (上流〈open-runo〉未到達のため502、認証エラーではないことを確認)、
   ことを確認した。
6. **検証**: `cargo build --workspace`警告のみ(既存31件、今回の変更
   由来の新規警告無し)、`cargo test -p open-web-server-gateway`
   **138件全green**(リグレッション無し)。
- 次にすべきこと: (1) `check_static_admin_auth`が
  `OPEN_WEB_SERVER_ADMIN_TOKEN`未設定時に無条件で通す(=認証事実上
  無効)設計は`aruaru-server`の「未設定なら503」という失敗時閉塞
  (fail-closed)設計とは異なる——`KeyGuardian`のBearerキー経路が
  先に評価されるため実運用ではキー発行前提だが、両リポジトリの
  ポリシーを揃えるべきか次回検討の価値あり、(2) `/graphql`等
  他の非公開エンドポイントの棚卸し(今回は`/admin/*`+`/internal/*`
  限定)。

### 2026-07-29(続き3) ドメイン/URL死活監視+自動復旧(`domain_watchdog`)を新規実装・VPS本番で有効化

ユーザー指示「登録したはずのドメイン・URL等が正常に表示されているか
自動で定期的に確認する機能と、aruaru-llmによるAI判断で自動で復活する
機能」+追加指示「ホームページやWEBサイトや貼ってあるはずのボタンや
リンクが無かったりしないかなどの確認にも利用できるようにして」に対応
(直前の`/index.php`リンク切れ・SPEC/PASS LABSリンク未反映の実障害を
踏まえた第一実装、詳細は`domain_watchdog.rs`のモジュールdoc参照)。

**実装**: 新規`crates/open-web-server-gateway/src/domain_watchdog.rs`。
1. `check_host_https()`——自プロセスのTLSポートへ実TCP+TLSハンドシェイク
   +簡易HTTP GETを行い、登録済み各ホスト(`tenants`/`web_vhosts`)が
   実際に応答できているかを定期確認する。
2. **コンテンツ確認(今回追加した本質部分)**: `WatchdogState::
   set_expectations(host, ["期待する文字列", ...])`で、ページ本文に
   含まれているべき文字列(ボタンラベル・リンク先等)を登録できる。
   HTTPステータスは200でも期待文字列が1つでも本文に見つからなければ
   「異常」として扱う——**まさに今回のSPEC/PASS LABSリンク未反映の
   実障害(コードはpush済みだがVPS未デプロイ)を検知できる設計**。
3. 連続失敗が閾値(既定2回)に達すると: (a) `aruaru-llm`
   (`ARUARU_LLM_ENDPOINT`環境変数で到達可能な場合のみ)へ障害内容を
   送り、応答を`last_ai_diagnosis`として記録(**助言目的のみ**、実際の
   復旧判断には使わない——誤診断による誤操作を避けるため)。
   (b) `CheckOutcome.tls_broken`(TLSハンドシェイク自体の失敗)の場合
   のみ、該当ホストのACME証明書を自動再取得(`acme` feature併用時)。
   コンテンツ欠落はこれでは直せないため自動復旧の対象にせず、検知・
   記録のみに留める(正しい再デプロイ手順は状況依存であり、確認なしに
   任意コマンドを自動実行すべきではないため)。
4. 新規`domain-watchdog` feature(既定オフ)、
   `OPEN_WEB_SERVER_WATCHDOG_ENABLED=true`でopt-in。管理API:
   `GET /admin/watchdog/status`(全ホストの直近死活状態)、
   `GET/POST /admin/watchdog/expectations(/:host)`(コンテンツ確認の
   登録・一覧・解除)。

**検証**: 新規単体テスト6件(`domain_watchdog`、実TLSリスナー相手の
到達可否判定・コンテンツ確認の成功/失敗・閾値到達時の自動証明書再取得+
AI診断記録・復旧後のリセット)+実HTTP統合テスト1件(管理API、
認証・登録・一覧・解除の一気通貫)。`cargo test -p
open-web-server-gateway`は**138件全green**(feature無し)、
`--features domain-watchdog,fastcgi-client,acme,ddns,sftp,upnp`でも
**160件全green**(1件はDATABASE_URL未設定によるignore、既存の想定通り)。

**VPS本番デプロイ・実地確認(型チェックのみで完了と報告しない、既存
運用ルール徹底)**: 上記featureを揃えて`cargo build --release`→
`systemctl restart open-web-server`(直前にtls-certs=46ファイルである
ことを確認、再起動後も46件のまま・全12代表ドメインHTTPS 200を再確認
——今回は本当に無事だった)→systemdドロップイン
(`/etc/systemd/system/open-web-server.service.d/watchdog.conf`)で
`OPEN_WEB_SERVER_WATCHDOG_ENABLED=true`等を設定→再起動→
`journalctl`で`domain watchdog enabled interval_secs=300
failure_threshold=2`のログを実際に確認。`audiocafe.tokyo`に
`["SPEC RPA-MG1000", "PASS LABS"]`をコンテンツ確認として登録し、
`GET /admin/watchdog/status`で実際に23ドメイン全件が`last_ok: true`
(audiocafe.tokyoも実際に反映済みのため正常判定)であることを確認済み。

**正直な開示・今回のスコープ外**: (1) `aruaru-llm`への実接続検証は
今回未実施(`ARUARU_LLM_ENDPOINT`環境変数は未設定のままデプロイ、
到達不能時は`None`を返すだけで権威パスに影響しない設計だが、実際の
診断文言が返ってくることの実地確認は次回、`aruaru-llm`をVPS上で
稼働させた上で実施する必要がある)。(2) コンテンツ欠落からの自動復旧
(例: 「php -Sプロセスを再起動する」「該当リポジトリをgit pull+
再ビルドする」等)は意図的に実装していない——状況依存の判断を要する
操作を確認なしに自動実行するのは危険なため、検知・記録・AI診断の
提示までに留めている。(3) 現状`audiocafe.tokyo`にのみコンテンツ確認を
登録済み、他の22ドメインは死活確認(HTTPステータスのみ)の対象では
あるがコンテンツ確認は未登録のまま(必要に応じて今後追加)。

- 次にすべきこと: (1) `aruaru-llm`をVPS上で稼働させ、
  `ARUARU_LLM_ENDPOINT`を設定した上で実際にAI診断が返ってくることを
  実地確認する。(2) 他の主要ドメインにも重要なコンテンツ確認
  (トップページの主要文言等)を追加登録する。(3) コンテンツ欠落検知後の
  半自動復旧(例: 管理者へのメール通知)を次回検討する。

### 2026-07-29(続き2) audiocafe.tokyoの旧PHPパス(`/top/`・`/cancer/`等)を`path_prefix="/"`完全一致化で解消+VPS再起動時にTLS証明書全消失を実地で発見・復旧

前エントリ(`/index.php`個別対応)の続き。ユーザーから「`/top/`・
`/cancer/`など他の旧PHPパスも404のまま」との指摘を受け、根本対応した。

**コード変更**: `tenant_router::resolve_prefix_only()`が`path_prefix`を
常に`starts_with`で前方一致させていたため、`path_prefix = "/"`を持つ
テナントがHost配下の**全パス**を奪ってしまい(`/`はどんなパスの先頭にも
一致する)、「トップページだけRustへ、それ以外は別バックエンドへ」という
個別振り分けが表現できなかった。新設した`path_matches_prefix()`
ヘルパーで、**`path_prefix == "/"`の場合だけ完全一致(`path == "/"`)**に
限定するよう修正(nginxの`location = /`と同じ慣用パターン)。それ以外の
`path_prefix`(`/aruaru`等)は従来通り前方一致のまま、既存の複数リポジトリの
登録(`domains.toml`)との後方互換を維持。新規単体テスト
`root_path_prefix_matches_only_exact_root_not_other_paths`で、
`path_prefix="/"`が`/`にのみ一致し`/top/`・`/index.php`には一致しない
こと、`/aruaru`のような他のprefixは従来通り前方一致のままであることを
検証。`cargo test -p open-web-server-gateway`は**131件全green**
(既存130件+新規1件、リグレッション無し)。

**VPSデプロイと運用の組み替え**: audiocafe.tokyoの振り分けを
「Rust側の実装済みルートだけを`path_prefix`で明示登録し、それ以外は
host-onlyフォールバック(旧nginxのPHP-FPM相当、今回は`php -S`常駐
プロセス127.0.0.1:4401)に任せる」という設計へ反転した——旧来は
「host-onlyフォールバック=Rust、`/aruaru`等の一部パスだけ明示登録」
だったのを、Rustが実装しているルート一覧
(`/`・`/aruaru`・`/aruaru-lady`・`/rakuten-mobile`・`/summary`・
`/discover`・`/help`・`/ranking`・`/page`・`/healthz`、
`audiocafe-tokyo-rust/src/main.rs`のルーターを実際に確認して洗い出した)
だけをRustへの明示`path_prefix`登録とし、host-onlyフォールバックを
PHPへ差し替えた。これにより`/top/`・`/cancer/`が実際に200を返す
ようになったことを実インターネット経由で確認(`/Python/`・`/video/`は
index無しの素の静的ファイル配布ディレクトリのため404のままだが、これは
元々index.phpが無いディレクトリの一覧アクセスであり、正しい挙動——
リグレッションではない)。

**重大な実地発見(自己申告): VPS再起動でTLS証明書ディレクトリが
まるごと消失していた**: 上記のバイナリ再デプロイ(`fastcgi-client,
acme,ddns,sftp,upnp` feature込みでの再ビルド、tenant_router修正を
反映するため必須)に伴い`systemctl restart open-web-server`した直後、
起動ログに`TenantCertResolver: cert dir does not exist yet, starting
empty cert_dir=/root/open-web-server/tls-certs`と出力され、**全23
ドメイン(bare+www)が軒並みTLSハンドシェイク失敗(curl `000`)で
アクセス不能になった**。`/root/open-web-server/tls-certs/`ディレクトリ
自体が存在しなかったことを確認——2026-07-27前後のHANDOFFで「TLS証明書
永続化の恒久修正」が別セッションで実施されたと記載されていたが、
実際にはこのディレクトリへの書き込みが(コードは実装されていても)
一度も実際に起きていなかった、あるいは以前のプロセス起動時から
このディレクトリが存在しないまま運用されていたと見られる——
**「コードに実装されている」ことと「本番で実際に効いている」ことは
別物であるという、このエコシステムの既存の教訓([2026-07-18運用ルール]
参照)を再確認する形になった**。
**復旧**: 幸い`OPEN_WEB_SERVER_ACME_ACCOUNT_KEY_PATH`
(`acme-account-key.der`)は既に永続化済みだったため、Let's Encryptの
新規アカウント登録レート制限を消費せずに23ドメイン全件の証明書を
並列で再取得できた(`POST /admin/tenants/:host/tls/acme`を23件並列
実行、全件成功)。再取得後は`ls /root/open-web-server/tls-certs/`で
実際に46ファイル(23ドメイン×pem+key)が書き込まれていることを確認、
全12代表ドメインで`https://<domain>/`が実際に200を返すことも実インター
ネット経由で確認済み。**中断していた実害の時間**: 検知から復旧まで
実測で数分以内(この session内で連続対応したため)、外部ユーザーからの
実際のダウンタイム申告は無い。
**次回セッションへの申し送り(最優先)**: `tls-certs`ディレクトリが
今後も消えないか、次回のプロセス再起動(通常のデプロイ作業・VPS再起動
いずれでも)で必ず実地確認すること——`persist_cert_to_disk`が実際に
呼ばれているか(`upsert_pem`経由の全登録パスで)をコードレビューし直す
か、あるいは単に今回初めてこのディレクトリへ書き込みが発生したのだと
すれば(証明書登録は`/admin/tenants/:host/tls/acme`経由のみで、通常運用
では滅多に再登録が起きないため何ヶ月も気づかれなかった可能性がある)、
次回の`systemctl restart`時に本当に再ロードされることを実地確認する
までは「恒久修正済み」と言い切らないこと。

### 2026-07-29(続き) audiocafe.tokyo `/index.php`リンク切れの実地対応で判明した設計ギャップ: `web_vhost`が`path_prefix`非対応

audiocafe.tokyo側(`audiocafe-tokyo-rust`のCLAUDE.md同日エントリに詳細)で
`/index.php`(旧PHP版を並行して見るナビリンク)が404になっている報告を
受け、VPS実機で調査・対応した。**このリポジトリ側のコード変更は無し**
だが、実運用で以下の設計ギャップが実際に問題を起こしたことをここに記録
する。

**発生した実害(自己申告)**: 診断中、`web_vhosts`は`tenant_router`と違い
`path_prefix`を持たずhost単位でしか登録できないことを見落とし、
`POST /admin/web-vhosts`で`audiocafe.tokyo`を(host全体として)登録して
しまった。`main::dispatch()`の優先順位は「`tenant_router`の`path_prefix`
一致 → `web_vhosts` → `tenant_router`のhost-only」であり、host-only
エントリ(audiocafe.tokyo→127.0.0.1:4400、Rustサーバー、無停止稼働中
だった`/`を含む全パス)より`web_vhosts`が優先されるため、**この登録
1回で`/`を含むaudiocafe.tokyoの全パスが数秒間502になった**(`php -S`
起動待ちの一時的な障害と判明、`DELETE /admin/web-vhosts/audiocafe.tokyo`
で即座に復旧、データ損失等の実害は無し)。

**根本原因の再発防止として今後検討すべき設計拡張(次回セッション向け
提案、今回は未実装)**: `web_vhost::WebVhostConfig`に`tenant_router::
TenantConfig`と同じ`path_prefix: Option<String>`を追加し、
`WebVhostRegistry::resolve()`もHost一致に加えてprefix優先度を持たせる
——これにより「特定ドメインの特定パスだけを静的/PHP配信、それ以外は
既存のAPIバックエンドへ」という今回のような要求を、`tenant_router`側に
逃げずに`web_vhost`単体で安全に表現できるようになる(現状は
`tenant_router`のprefix機構を借用してPHP用の`php -S`エンドポイントを
`backend_addr`として登録する回避策で対応した、audiocafe-tokyo-rust側
CLAUDE.md参照)。

- 次にすべきこと: (1) 上記`WebVhostConfig.path_prefix`拡張の実装・
  テスト、(2) audiocafe.tokyoの`/top/`・`/cancer/`・`/Python/`・
  `/video/`等、まだ404のまま残っている旧PHP専用パス群への同種対応
  (現状`/index.php`のみ個別対応済み、audiocafe-tokyo-rust側CLAUDE.md
  参照)、(3) VPSの現行`open-web-server`バイナリは`fastcgi-client`
  feature無しでビルドされていることを`strings`で確認済み——次回の
  VPS再ビルド・再デプロイ時は`--features fastcgi-client,acme,ddns,
  sftp,upnp`等、本番で使うfeatureを揃えること(今回`php -S`常駐という
  簡易的な回避策で凌いだ箇所を、本来のFastCGI直結へ置き換える前提)。

### 2026-07-29 `web_vhosts`/`redirects`にディスク永続化を追加(audiocafe.tokyo障害の根本再発防止)
(ユーザー指示「根本的な再発防止…この『再起動でルーティング/証明書が消える』
設計自体を直すの新規設計と(ディスクへの永続化を追加も同時進行もお願い)」)

**着手前の現状確認(正直な棚卸し、audiocafe.tokyo障害の直後に調査)**:
3つの独立したレジストリを個別に確認した結果、既に2つは永続化済みで
1つだけが未実装と判明——「全部消える」ではなく「非対称」だったことが
分かった。
- **`TenantCertResolver`(TLS証明書)**: `persist_cert_to_disk`/
  `load_from_disk`が既に実装済み(`open-web-server-wire/src/tls.rs`)。
  これは前回HANDOFF(2026-07-27エントリの「TLS証明書永続化の恒久修正」
  言及)の通り、既に別セッションで対応済みだった。
- **`TenantRegistry`(ドメインルーティング)**: `persist_path`/`persist()`
  機構自体は存在するが、`state.rs`の`load_domains_from_env()`が
  `OPEN_WEB_SERVER_DOMAINS_FILE`環境変数**が設定されている場合のみ**
  `set_persist_path()`を呼ぶ設計だった。つまり`domains.toml`を使わず
  管理API(`POST /admin/tenants`)だけで運用していると永続化パスが
  一切設定されず、追加したテナントは再起動で消える——audiocafe.tokyoの
  障害はまさにこのパターン(手動でtenant登録し、`domains.toml`に
  書き戻されていなかった)。
- **`WebVhostRegistry`/`RedirectRegistry`**: `persist_path`関連のコードが
  **一切存在しない**ことをgrepで確認(0件)。VPSの`web_vhosts.toml`が
  空になっていた過去のHANDOFF記載([2026-07-24(最終)]参照)と一致する、
  設計上の欠落そのものだった。

**実装**: `tenant_router::TenantRegistry`が既に持つ
`persist_path: RwLock<Option<PathBuf>>` + `persist()`(TOML直列化→
一時ファイル書き込み→rename、失敗しても呼び出し元の`add`/`remove`は
成功扱いのまま警告ログのみ)というパターンを、`web_vhost::
WebVhostRegistry`と`redirects::RedirectRegistry`にそのまま複製した:
- `WebVhostRegistry`: `set_persist_path()`追加、`upsert`/`remove`から
  `persist()`を呼ぶよう変更。`state.rs::load_web_vhosts_from_env()`が
  `OPEN_WEB_SERVER_WEB_VHOSTS_FILE`ロード後に`set_persist_path()`を
  呼ぶよう配線(`TenantRegistry`の`load_domains_from_env()`と対称)。
- `RedirectRegistry`: 同様に`set_persist_path()`追加、
  `redirects::load_redirects_from_env()`(`OPEN_WEB_SERVER_REDIRECTS_FILE`
  ロード関数)が読み込み後に`set_persist_path()`を呼ぶよう配線。
- **`TenantRegistry`自体は今回変更していない**——`set_persist_path`の
  呼び出し条件(`OPEN_WEB_SERVER_DOMAINS_FILE`設定時のみ)は
  `web_vhost`/`redirects`と全く同じ設計のため、この3レジストリは
  これで対称になった。運用上の教訓として明記: **`domains.toml`/
  `web_vhosts.toml`/`redirects.toml`のいずれも、起動時に該当する
  環境変数(`OPEN_WEB_SERVER_DOMAINS_FILE`等)を指定して読み込ませて
  おかないと、管理APIでの追加登録はプロセス内メモリのみに留まり
  再起動で消える**——空ファイルでもよいので必ず対応する環境変数付きで
  起動することを推奨(次回VPS運用手順ドキュメントへの反映は未着手、
  下記「未着手」参照)。

**検証(型チェックのみで完了と報告しない、既存運用ルール徹底)**:
新規単体テスト2件を`web_vhost.rs`に追加
(`upsert_after_set_persist_path_writes_toml_that_reloads_into_a_fresh_
instance`——実ファイルI/Oで、`upsert`→独立した第二のレジストリ
インスタンスが同じTOMLファイルから状態を復元できることを確認、
続けて`remove`後も同様に反映されることを確認。
`without_persist_path_no_file_is_written`——`persist_path`未設定時は
ファイルが一切作られない後方互換の確認)。`cargo build -p
open-web-server-gateway`は新規warning無しで成功(既存のdead_code
警告のみ残置)。`cargo test -p open-web-server-gateway`は**130件
全green**(既存128件+新規2件、リグレッション無し)。
`cargo test --workspace`(gateway/ledger/wire合算)も全green。

**未着手として明記**: (1) VPS上での実地検証(実際にtenant/web_vhost/
redirectを追加登録→`systemctl restart open-web-server`→登録が
残っていることを実機で確認)は今回未実施——この開発環境にはVPSへの
到達手段が無いため、ロジックレベルの実ファイルI/O検証に留まる。
次回VPSセッションでの実証が必要。(2) `OPEN_WEB_SERVER_DOMAINS_FILE`/
`_WEB_VHOSTS_FILE`/`_REDIRECTS_FILE`のいずれも未設定のまま管理APIで
登録した場合(=起動時ロードなし)は、今回の修正後も引き続き
永続化されない(env var必須という設計自体は変更していない)——
「envを設定し忘れると消える」という運用上の落とし穴自体は残るため、
将来的には「env未設定でも既定パスへ自動永続化する」設計への転換を
検討する余地がある(今回はより緊急度の高い「envはあるのに片方だけ
書き込まれない」という非対称性の解消を優先した)。

### 2026-07-26 全プラットフォームで省メモリ/省電力モードを「途中からでも」切替可能に
(ユーザー指示「スマホ版は、Windows版もLINUX版もAndoroidなど全てのバージョンで
省メモリと省電力モードを途中からでも選択出来るようにして」)

**着手前の現状確認(正直な棚卸し)**: Android版`PowerProfile.kt`には既に4
プロファイル(`memory_saver`/`power_save`/`normal`/`always_on`)があったが、
`ProfileSelectActivity`はLAUNCHER専用画面で、`MainActivity`側の
「プロファイル変更」ボタンも`switchProfileAndRestart()`(`PowerProfile.save()`
→新しい`Intent`で`MainActivity`を再起動→`finish()`)を呼ぶのみだった——
つまり稼働中のネイティブサーバープロセス・Activityを一度終了させなければ
プロファイルを切り替えられなかった。デスクトップ(Windows/Linux、
`open-web-server-gateway`)側は`accel_backend`(ハードウェアアクセラレータ
選択)はあったが、「省メモリ」「省電力」という概念自体が一切存在しな
かった(`state.rs`をgrepして確認)。

**1. Android(`android/app/src/main/java/tokyo/runo/openwebserver/
MainActivity.kt`)**: 「プロファイル変更」ボタンの遷移先を
`ProfileSelectActivity`起動+`finish()`から、`showLiveProfileSwitchDialog()`
(4択の`AlertDialog`、現在のプロファイルにチェックマーク付き)へ差し替え、
選択すると新設`switchProfileLive()`が**Activity・サーバープロセスを
終了させずに**: (a)`currentProfile`更新+`PowerProfile.save()`(永続化+
ホーム画面アイコンの動的切替は既存のまま連動)、(b)新設
`applyProfilePowerBehaviorLive()`で`WakeLock`を即座に取得/解放
(常時電源接続⇔他プロファイル間の切替)、を行う。`startPeriodicHealthPoll()`
は従来ループ開始時に`healthPollIntervalMs(currentProfile)`を1度だけ
評価して固定していたのを、**毎イテレーションで`currentProfile`を
読み直す**よう改修——これにより次の1回の待機からポーリング間隔が
即座に新プロファイルへ切り替わる(サーバー再起動もアプリ再起動も無し)。
ログ保持行数(`logBufferMaxLines`)・ヘルスチェック本文保持サイズ
(`healthBodyPreviewMaxChars`)は元々`currentProfile`を直接参照する実装
だったため、追加の改修無しで即座に反映される。**正直な開示・再起動が
必要なまま残る項目**: `OPEN_WEB_SERVER_ACCEL_BACKEND`環境変数は
`ProcessBuilder`がネイティブプロセスを起動する瞬間にしか渡せないため、
常時電源接続版のハードウェアアクセラレータ指定の切替自体は、ネイティブ
サーバープロセスの再起動(Activity自体は再起動しない)が必要——
`switchProfileLive()`はこの場合Toastで正直に案内する。

**2. デスクトップ(Windows/Linux、`open-web-server-gateway`)**: 新規
`crates/open-web-server-gateway/src/power_profile.rs` ——Android版
`PowerProfile.kt`と**同じ`prefValue`文字列・同じ日本語ラベル**
(`memory_saver`/`power_save`/`normal`/`always_on`)を持つ`PowerProfile`
列挙型+`RwLock`ベースの`PowerProfileRegistry`(`AppState.power_profile`
として共有)。新規`handlers/power_profile.rs`が`GET`/`POST
/admin/power-profile`を実装(既存の`x-admin-token`/`KeyGuardian`管理API
認証パターン——`handlers::tenants::check_admin_auth`——をそのまま再利用、
`dist_sync.rs`等と同じ確立済みのadmin API作法)。**実際の挙動差(正直に
狭いスコープ)**: `ddns.rs`/`free_domain.rs`のバックグラウンド定期
ポーリングループ(固定5分間隔だった`CHECK_INTERVAL`)を、`effective_
poll_interval()`経由で**毎イテレーション現在のプロファイルを読み直す**
形に改修——省電力=3倍(15分)に間隔を延ばし、常時電源接続=0.2倍(1分)に
短縮、省メモリ/通常=基準のまま(Android版`healthPollIntervalMs()`の
「省電力は間隔を延ばす、省メモリは間隔を変えない」という設計をそのまま
デスクトップへ写した)。**正直な開示**: このバイナリには元々「メモリ
使用量を実際に減らす」ためのキャッシュ/バッファ上限のような仕組みが
一切存在しなかった(`grep`で確認済み)。そのため`MemorySaver`プロファイル
は今回、Android版とのラベル・命名の一貫性は提供するが、デスクトップ
固有の「メモリを実際に減らす」具体的な挙動はまだ無い——過剰な作り話の
機能を追加するのではなく、正直にこの限界を明記する(narrow-but-real、
既存運用ルール通り)。`ddns`/`free_domain`のバックグラウンドループ自体が
`ddns` Cargo feature配下(既定オフ)のため、この省電力軸の挙動差は
`--features ddns`でビルドし`OPEN_WEB_SERVER_DDNS_UPDATE_URL`等を設定した
場合にのみ実際に働く——ただし`/admin/power-profile`自体(状態の保持・
切替API)はfeatureに関わらず常時有効。

**3. テスト**: `power_profile.rs`に単体テスト5件(prefValue/ラベルが
Android版と一致することの固定・`from_pref_value`往復・既定値`Normal`・
`set`直後に`get`が即座に新値を返す・プロファイルごとの`effective_poll_
interval`の実際の倍率)。`main.rs`に実HTTP経由の統合テスト1件
(`power_profile_switches_live_and_is_reflected_immediately_over_real_http`)
——認証無し401→既定値`normal`確認→`power_save`へPOST→**同一プロセス・
同一`AppState`のまま**直後の`GET`が新しい値を返すことを確認(これが
「途中からでも選択できる」の直接証拠、再起動やプロセス再作成を一切
挟んでいない)→不明な値は400、まで実証。

**4. 検証(型チェックのみで完了と報告しない、既存運用ルール徹底)**:
`cargo build --workspace`成功(新規warning無し、既存のdead_code警告のみ)。
`cargo test --workspace`(featureフラグ無し)は**gateway 116件+ledger
20件[1件ignored]+wire 21件、全green**(リグレッション無し)。
`cargo test -p open-web-server-gateway --features ddns,sftp,upnp --
--test-threads=1 power_profile`は**6件全green**(単体5件+実HTTP統合
1件)、同featureでのフルスイートは**124件全green**(新規テスト追加後は
125件になる想定、個別フィルタでの実行結果は上記の通り)。Android側は
`gradle :app:assembleDebug`が**BUILD SUCCESSFUL**(既存jniLibs同梱の
まま、新規warning無し)を確認。**正直な開示・未実施の検証**: Android側の
`switchProfileLive()`(実機/エミュレータでのタップ操作によるライブ切替の
見た目確認、WakeLock取得/解放の実機ログ確認)は本パスでは実施していない
——ビルド成功(型チェック+APK生成)とロジック(`healthPollIntervalMs`
等の既存単体テスト対象関数は無変更)の確認に留まる、既にAndroid実機
検証済みの既存プロファイル機構自体には変更を加えていないため既存の
実証結果への影響は無いと判断。

**5. 未着手として明記**: (a) デスクトップ側`MemorySaver`プロファイルの
「実際にメモリ使用量を減らす」具体的な挙動(今回はプロファイルの命名・
状態管理・省電力軸のポーリング間隔調整のみ)。(b) `ddns`feature以外の
バックグラウンドタスク(アクセスログローテーション等)への`power_profile`
配線(今回は`ddns`/`free_domain`ループのみ)。(c) Android実機/エミュレータ
での`switchProfileLive()`ライブ動作の実地検証。

### 2026-07-24(最終+5) 実機/エミュレータでのアイコン動的切替検証+CI実動作検証+正式署名keystoreでのリリースビルド
(ユーザー指示「1.実機/エミュレータでのアイコン動的切替の見た目確認、
2.CI(build-androidジョブ)の実動作検証、3.正式な署名鍵でのビルド」)

1. **アイコン動的切替の検証(実エミュレータ、代替検証方式で実施)**:
   既存AVD `Pixel_9_Pro` を起動(`emulator -no-snapshot -gpu
   swiftshader_indirect`)、`adb`で完全ブートを確認後、デバッグAPKを
   実インストールして検証。**正直な開示**: ホーム画面上でのアイコン
   見た目変化そのもののスクリーンショット確認は、このセッションの
   自動化環境ではPixelランチャーのジェスチャーナビゲーション
   (アプリドロワーを開くための下端スワイプ)が`adb shell input swipe`
   コマンドでは安定して認識されず(複数回試行したが毎回ホーム画面の
   ままだった)実施できなかった。そのため、ユーザー指示にある
   「難しい場合はdumpsys等での代替検証でもよい」に従い、
   `adb shell dumpsys package tokyo.runo.openwebserver`で
   `disabledComponents`/`enabledComponents`を確認する方式で検証した。
   **4プロファイルすべてで実際に`applyLauncherIcon()`が正しく動作する
   ことを実機能として確認**: `ProfileSelectActivity`の各ボタンを
   `adb shell input tap`で実タップ→`am force-stop`で毎回アプリを終了し
   まっさらな状態から再検証、を4回繰り返し、いずれも選択した
   プロファイルの`activity-alias`のみが`enabledComponents`に載り、
   残り3つが`disabledComponents`に載ることを確認した
   (省メモリ→`LauncherMemorySaver`のみ有効、省電力→
   `LauncherPowerSave`のみ有効、通常→`LauncherNormal`のみ有効、
   常時電源接続→`LauncherAlwaysOn`のみ有効、の4パターンすべて実証)。
   これは「ホーム画面のランチャーがこの状態変化をどう描画するか」
   ではなく「アプリ側が正しいAPIを正しい引数で呼んでいるか」を
   OSのコンポーネント管理状態から直接検証するものであり、
   `PackageManager.setComponentEnabledSetting()`が実際に意図通り
   機能していることの決定的な証拠になる。**残る未検証事項**:
   ランチャー(ホーム画面アプリ)側が実際にこの状態変化をアイコン
   描画へ反映する見た目の変化そのものは、今回も確認できていない
   (前回HANDOFF記載の制約から変わらず)。

2. **CI(`build-android`ジョブ)の実動作検証**: 一時タグ
   `v0.1.0-android-ci-test`をpushしてGitHub Actionsを実際に起動させ、
   `gh run view`/`gh run list`で結果を確認した。**結果: 成功**
   (run ID `30080128419`、所要9分24秒、`gh run list`で
   `status=completed conclusion=success`を実際に確認)——
   `build-linux`・`build-windows`・`build-android`の3ジョブすべてが
   成功し、`release`ジョブも正常に完了した(このタグ用の一時Releaseが
   作成されたことを確認)。`build-android`ジョブの各ステップ
   (Android SDKセットアップ・NDKインストール・
   `cargo ndk`によるarm64-v8a/x86_64クロスビルド・
   `gradlew :app:assembleDebug`)はすべて成功ログを確認した。
   **前回HANDOFFの「正直な開示」(CI実動作は未検証)はこれで解消**——
   修正サイクル無しで一発成功したため、追加のワークフロー修正は
   不要だった。検証後、一時タグ・一時Releaseを削除
   (`gh release delete v0.1.0-android-ci-test --yes`・
   `git push origin :refs/tags/v0.1.0-android-ci-test`)、本番の
   `v0.1.0`タグ・Releaseには一切触れていない(削除後に
   `gh release view v0.1.0`で既存4アセット
   [Linux/Windows/Android debug/Android release]が変わらず
   揃っていることを確認済み)。

3. **正式な署名鍵(release keystore)でのビルド**: `keytool -genkeypair`
   (RSA 2048bit、有効期限9125日≒25年、PKCS12形式)で
   `open-web-server-release.keystore`を新規生成(パスワードはこの
   作業用に`openssl rand`で新規生成した使い捨ての値、
   `android/keystore-scratch/`配下に一時保存——このディレクトリは
   `.gitignore`に追加済みで一切コミットしていない)。
   `android/app/build.gradle.kts`に、環境変数
   (`OPEN_WEB_SERVER_RELEASE_STORE_FILE`/`_STORE_PASSWORD`/
   `_KEY_ALIAS`/`_KEY_PASSWORD`)経由でのみ実際の値を受け取る
   `signingConfigs.release`を追加(4つすべて設定されている場合のみ
   `release`ビルドタイプへ適用、未設定時は既存のデバッグ署名フローに
   一切影響しない後方互換設計)。`gradle :app:assembleRelease`で
   実際に正式署名済みAPK(`app-release.apk`)をビルドし、
   `apksigner verify --verbose --print-certs`で
   **`Verifies`・`Verified using v2 scheme: true`・新規生成した
   証明書のDN(`CN=open-web-server, OU=aon-co-jp, ...`)・RSA 2048bit**
   であることを実際に確認した。生成したkeystoreファイル・
   `credentials.txt`(使い捨てパスワード)はいずれもgit管理対象外の
   ディレクトリに置いたのみで、コード・ドキュメントのいずれにも
   平文のパスワード自体は記載していない。この正式署名済みAPKを
   `open-web-server-android-release.apk`という別名で
   `gh release upload v0.1.0`によりGitHub Releases(`v0.1.0`)へ
   追加アセットとしてアップロード済み(既存の
   `open-web-server-android-debug.apk`はそのまま残置)。
   **正直な開示・実運用への申し送り**: (a) 今回生成したkeystore・
   パスワードはこのセッションのローカルディスク
   (`android/keystore-scratch/`)にのみ存在し、セッション終了後に
   環境が破棄されれば失われる可能性が高い——実運用でユーザー自身が
   このkeystoreを引き継ぐ場合は、`credentials.txt`の中身を安全な
   パスワードマネージャー等へ移し、keystoreファイル自体も安全な
   場所(暗号化バックアップ等)へ複製しておく必要がある(紛失すると
   Google Play等でのアプリ更新の署名継続性が失われる)。
   (b) CIワークフロー(`.github/workflows/release.yml`)側は今回
   この正式署名鍵を使うようには変更していない(CI環境にkeystore・
   パスワードを安全に渡す仕組み[GitHub Secrets等]の設計は今回の
   スコープ外、現状のCIは引き続きデバッグ署名APKのみを生成する)。

**検証まとめ**: 型チェックのみでの完了報告はしていない——(1)は実機能
確認(dumpsys)、(2)は実際のCI実行ログ確認、(3)は実`apksigner verify`
での署名検証、いずれも実際の動作・成果物を確認した上での報告。

### 2026-07-24(最終+4) Android版APKをGitHub Releases(v0.1.0)へ追加+CIビルドジョブ+紹介ページ更新
(ユーザー指示「runo.tokyo/open-web-server とGithubにて、WindowsとLINUXは
ありますが、省電力と省メモリ駆動版も選択可能なAndroidスマホとタブレット版の
インストーラー付きアプリのダウンロード可能にして」、追加指示「アイコンに
省電力と省メモリを選択したらその様な表示に変更になるようにして」)

1. **アイコン動的切り替えの実装(追加指示対応、着手前は未実装と判明)**:
   既存の4つの`activity-alias`(`AndroidManifest.xml`)はホーム画面への
   個別インストール用の据え置きアイコンとしては機能していたが、
   「アプリ内でプロファイルを選択した際にホーム画面上の代表アイコン自体が
   切り替わる」実装は無かった(`setComponentEnabledSetting`呼び出しが
   コード中に一切存在しないことを`Grep`で確認済み)。`PowerProfile.kt`の
   `save()`内から呼ばれる新規`applyLauncherIcon()`を追加し、
   `PackageManager.setComponentEnabledSetting()`で選択中プロファイルの
   `activity-alias`のみ`COMPONENT_ENABLED_STATE_ENABLED`、他3つを
   `COMPONENT_ENABLED_STATE_DISABLED`にする(`DONT_KILL_APP`指定でプロセス
   再起動なし)。`ProfileSelectActivity`のボタン押下・`MainActivity`の
   電源切断/再接続ダイアログでのプロファイル切替、どちらも`PowerProfile.save()`
   を経由するため、両経路で自動的にアイコン切替が反映される。**正直な
   限界**: ランチャー(ホーム画面アプリ)側が有効/無効変化を反映する
   タイミングはランチャー実装依存(多くは即時、まれに再起動を要する場合が
   ある)。実機/エミュレータでの「切替後に実際にホーム画面アイコンが
   変わって見える」ことのスクリーンショット確認は本パスでは実施していない
   (`gradle :app:assembleDebug`のBUILD SUCCESSFULまでの確認に留まる)。
2. **APKビルド(デバッグ署名)**: `gradle :app:assembleDebug`で
   BUILD SUCCESSFUL、`android/app/build/outputs/apk/debug/app-debug.apk`
   (約20.3MB、既存jniLibs[arm64-v8a/x86_64]同梱)を確認。**正直な開示**:
   正式な配布用署名鍵(keystore)はこの環境に用意されていないため、
   デバッグ署名のAPKのまま。実運用では正式な署名鍵での再ビルドを推奨。
3. **GitHub Releases(v0.1.0)へ追加**: `gh release upload v0.1.0`で
   `open-web-server-android-debug.apk`を追加アセットとしてアップロード
   済み(既存の`open-web-server-linux-x86_64.tar.gz`/
   `open-web-server-windows-x86_64.zip`と並んで表示されることを
   `gh release view v0.1.0`で確認)。リリースノートにAndroid版の説明
   (ARM64/x86_64両ABI対応・4電源プロファイル選択可・デバッグ署名の注記)
   を追記。
4. **`.github/workflows/release.yml`にAndroidビルドジョブ`build-android`を
   追加**(将来のタグpush時の自動ビルド用): `android-actions/setup-android`
   でSDKをセットアップ後、NDK 27.1.12297006を`sdkmanager`で導入、
   `cargo ndk`でarm64-v8a/x86_64向けにRustバイナリをクロスビルドし
   `jniLibs`へ配置、`./gradlew :app:assembleDebug`でAPK生成、
   `softprops/action-gh-release`でReleaseへ添付する既存Linux/Windows
   ジョブと同じパターン。**Gradle Wrapper(`gradlew`/`gradlew.bat`/
   `gradle-wrapper.jar`)が本リポジトリに存在しなかった**ため、ローカルの
   キャッシュ済みGradle 8.11.1で`gradle wrapper --gradle-version 8.11.1`
   を実行し生成・コミット対象に追加(これが無いとCI環境でGradleを
   呼び出す手段が無かった)。**正直な制約(ユーザー指示に沿って明記、
   1回のCI実行で確認できる範囲に留めた)**: このジョブが実際にCI環境
   (ubuntu-latestランナー)で動作するかどうかは、本コミットの直後に
   タグpushで発火する1回のCI実行でしか確認できていない可能性が高い。
   Android SDK/NDKのセットアップ・cargo ndkのクロスコンパイル・Gradle
   ビルドという複数の外部要因が絡むため、失敗時に無理に追加修正を
   重ねて時間を消費しすぎないよう、`build-android`ジョブに
   `continue-on-error: true`を設定し、失敗してもLinux/Windows向け
   リリース自体はブロックされない設計にした(`release`ジョブの`if`条件は
   `build-linux`/`build-windows`の成功のみを必須とし、Android成果物は
   `fail_on_unmatched_files: false`で「無ければ無いまま」公開される)。
5. **紹介ページ(`site/index.html`)にAndroidダウンロードリンクを追加**:
   「ダウンロード・インストール」節にAndroid版カードを新設し、
   GitHub Releasesの当該APKアセットへの直接リンク・ARM64/x86_64両ABI
   対応・4電源プロファイル選択可能である旨・デバッグ署名である旨の注記を
   日本語で追加。`runo.tokyo`側は別の小規模ルータープロジェクトであり
   open-web-server自身の紹介ページは持たないため(`F:\runo\runo.tokyo`は
   `CLAUDE.md`/`README.md`/`src`のみで`site/`無し)、`open-web-server`側の
   `site/index.html`のみを更新した。
6. **検証(型チェックのみで完了と報告しない、既存運用ルール徹底)**:
   `cargo build --release --bin open-web-server`成功(既存のdead_code
   警告のみ、新規warning無し)。`cargo test --workspace`全21テスト
   (gateway/ledger/wire合算、doc-tests含む)green。実際に
   `open-web-server.exe`を`web_vhosts.toml`(`docroot=site`)経由で起動し、
   `curl -H "Host: 127.0.0.1" http://127.0.0.1:18078/`で**status 200**、
   本文に`open-web-server-android-debug.apk`および
   「省メモリ版・省電力版・通常版・常時電源接続版」の文字列が実際に
   含まれることを確認済み。`gh release view v0.1.0`でアセット一覧に
   `open-web-server-android-debug.apk`が含まれることも確認済み。
- **次にすべきこと**: (1) タグpush(次回`v0.1.1`等)でのCI上の
  `build-android`ジョブの実動作確認、失敗時のログ調査・修正。
  (2) アイコン動的切り替えの実機/エミュレータでのスクリーンショット
  確認。(3) 正式な配布用署名鍵の準備、リリース版署名でのAPK再発行。

### 2026-07-24(最終+3) Android版: 実ハードウェア検出ロジックの実装+実エミュレータ検証
(ユーザー指示「外付けGPU検出は実装しない、という前回判断を撤回し、実際に検出ロジックを
実装してほしい」、追加指示「検出結果・4プロファイル説明文を日英併記」)

1. **新規`HardwareAccelDetector.kt`**: 過剰実装を避けつつ実際に検出する。
   - **内部GPU**: `EGL14`で1x1のpbufferサーフェスを一時生成し
     `GLES10.glGetString(GL_RENDERER/GL_VENDOR)`を取得後、即座に破棄
     (`GLSurfaceView`のような画面表示用ライフサイクル管理は行わない、
     一般的な最小限のEGLコンテキスト管理パターン)。Vulkan対応は
     `PackageManager.FEATURE_VULKAN_HARDWARE_VERSION`ハードウェア
     featureフラグでの軽い判定(**実装当初`ActivityManager#
     deviceHasVulkanSupport()`という実在しないAPIを書いてしまい
     ビルドで発覚・修正した実バグ**)。
   - **NPU**: NPU専用のfeature flagは標準に無いため、`Build.VERSION.
     SDK_INT >= 27`(NNAPI導入バージョン)をNPU利用可能性の簡易フラグ
     とし、Android 12+の`Build.SOC_MODEL`/`SOC_MANUFACTURER`があれば
     併記。「NPUを直接検出した」とは主張せず「NNAPI利用可能性」という
     正直な粒度に留めた。
   - **外付けGPU**: 直接検出は行わず、`DisplayManager#getDisplays()`が
     2件以上を返すかどうかで`external_display_hint`という正直な粒度の
     フラグのみ(「外部ディスプレイ接続を検出した」であり「外付けGPUを
     検出した」ではないと明記)。
   - `toAccelBackendEnvValue()`が検出できた情報のみを`"gpu:...;npu:...
     ;external_display_hint"`形式に組み立て、`OPEN_WEB_SERVER_ACCEL_
     BACKEND`環境変数値として使う。
2. **`MainActivity.kt`**: `accelBackendEnvValue()`の常時電源接続分岐を
   固定値`"hardware_accelerator"`から`hardwareDetection.
   toAccelBackendEnvValue()`(実検出結果)へ差し替え。新規「🔍 ハードウェア
   検出情報を表示」ボタン+`showHardwareInfoDialog()`(`AlertDialog`)を
   追加、`activity_main.xml`(スマホ・タブレット両レイアウト)・
   `strings.xml`に配線。
3. **日英併記(追加指示対応)**: `HardwareAccelDetector.
   toHumanReadableSummary()`をGPU名・Vulkan対応・NPU(NNAPI)・SoC・
   ディスプレイ数・外部ディスプレイ接続の全項目で「日本語 / English」の
   併記形式に変更。ハードウェア検出ダイアログのタイトル・案内文・
   閉じるボタンも日英併記。4電源プロファイル(`strings.xml`の
   `profile_*_desc`)も、既存が日本語のみだったため全4件+選択画面の
   タイトル/サブタイトルに英語訳を改行併記する形で追加(既存の日本語
   文言は変更せず追記のみ)。
4. **ビルド・実機検証**: `gradle :app:assembleDebug`で**BUILD
   SUCCESSFUL**(Vulkan API修正後)。**実エミュレータ(`Pixel_9_Pro`、
   `emulator -no-window`+`adb`のみで検証——GUI操作ツールは使わず、
   `adb shell input tap`+`adb exec-out screencap`のスクリーンショット
   読み取りで確認)で3点とも実証済み**:
   (a) `LauncherAlwaysOn`起動→4電源プロファイル選択導線・新規
   「ハードウェア検出情報を表示」ボタンが実際に表示されることを
   スクリーンショットで確認。
   (b) `adb shell dumpsys battery unplug`で実際に電源切断をシミュレート
   したところ、**アプリ自身が発火する`ACTION_POWER_DISCONNECTED`
   ではなくAndroidシステム自体が実際に送るブロードキャストを捕捉し**、
   3択ダイアログ(「省電力版へ切替」/「普通版(通常版)のままにする」/
   「省メモリ版へ切替」)が実際に表示されることを確認
   (`adb shell am broadcast`での手動送信は`SecurityException`
   [protected broadcastのため一般アプリからの送信不可]で失敗したが、
   `dumpsys battery unplug`自体が本物のシステム発火を引き起こしたため
   検証として成立した)。
   (c) ハードウェア検出ボタンをタップし、**実エミュレータの実際の
   GPU情報**(`Android Emulator OpenGL ES Translator (Google
   SwiftShader)`、ベンダー`Google (Google Inc.)`、Vulkan対応あり、
   NNAPI利用可能・SoC`AOSP ranchu`、接続ディスプレイ1・外部ディスプレイ
   なし)が日英併記で正しく表示され、`OPEN_WEB_SERVER_ACCEL_BACKEND`に
   実際に反映される値もダイアログ内に表示されることを確認。
5. **正直な制限**: (1) 実機(物理スマホ/タブレット)ではなくエミュレータ
   のみでの検証(既存のこのプロジェクトの制約と同じ)。(2) EGL
   pbufferでの`GL_RENDERER`取得は多くの実機で機能するはずだが、
   ドライバによっては失敗しうる(その場合`toAccelBackendEnvValue()`は
   Vulkan判定のみへフォールバックし`"cpu"`にはならない設計だが、
   GPU名自体は取れないケースがあることをコード内docに明記済み)。
   (3) 省電力/省メモリ/通常プロファイルでの起動画面・
   `ProfileSelectActivity`の日英併記表示自体は文字列リソースの確認に
   留まり、3プロファイルそれぞれの実タップでのスクリーンショット確認は
   今回は常時電源接続版のみ実施(時間の都合、コード自体は同一ロジック
   パスのため機能上のリスクは低いと判断)。



### 2026-07-24(最終+2) nasa.tokyo/icpo.tokyoをVPS本番へ追加デプロイ完了

VPS(ConoHa)へ新規`nasa.tokyo`・`icpo.tokyo`リポジトリをclone・
`cargo build --release`・systemdサービス化(`nasa-tokyo.service`
`127.0.0.1:4700`、`icpo-tokyo.service` `127.0.0.1:4800`)し、
open-web-serverの`tenant_router`へ4件(bare+www×2ドメイン)登録。
ユーザーがConoHa DNS管理画面でAレコード(`160.251.237.162`)を設定後、
実Let's Encrypt証明書を全4件取得し、`https://nasa.tokyo/`・
`https://icpo.tokyo/`とそれぞれのwww版が実インターネット経由で
HTTPS 200で応答することを確認済み。断り書き(「実際のNASA/ICPOとは
無関係の独立プロジェクト」、日英併記)も実際の本文に含まれることを
`curl`で確認済み。これでopen-web-server配下の全10ドメイン
(既存8+今回2)が本番稼働中。

### 2026-07-24(最終+1) Android版: 3電源プロファイル→4電源プロファイルへ拡張
(省メモリ版を新設、ユーザー指示「省電力と省メモリは明確に別軸として区別」)

1. **`PowerProfile.kt`**: `MEMORY_SAVER("memory_saver", "省メモリ", "🧠✕")`を
   新規追加(既存`POWER_SAVE`/`NORMAL`/`ALWAYS_ON`は変更なし)。
2. **`MainActivity.kt`の具体的施策(「省電力」とは別軸であることを実装で
   示す)**:
   - `healthPollIntervalMs()`: 省メモリ版は通常版と同じ1分(ポーリング
     間隔延長=省電力の施策軸であり、省メモリ版はここを変えない)。
   - `logBufferMaxLines()`(新規): ログ画面`StringBuilder`の保持行数上限
     (省メモリ=40行/省電力・通常=400行/常時電源=2000行)。`trimLogBuffer()`
     (新規)が`pollHealthz()`の各試行後に実際に古い行を破棄する。
   - `healthBodyPreviewMaxChars()`(新規): ヘルスチェック応答本文の保持
     文字数上限(省メモリ=64/省電力・通常=512/常時電源=4096)、
     `pollHealthz()`で実際に切り詰めて保持する。
   - `applyProfilePowerBehavior()`に`MEMORY_SAVER`分岐を追加(WakeLock
     取得なし、上記のキャッシュ/バッファ縮小のみを行うことをログに明記)。
   - `accelBackendEnvValue()`: 省メモリ版も省電力/通常と同じ`"cpu"`。
   - **正直な開示**: バックグラウンド先読み・プリフェッチは元々本アプリに
     存在しないため、「行わない」という施策は実装上「元から無い」ことの
     確認に留まる(新規の抑制コードは無い)。実装した具体的施策は
     上記のログ行数/応答本文保持サイズの上限のみ。
3. **電源切断時ダイアログを2択→3択へ変更**(`onPowerDisconnected()`):
   `setPositiveButton`(省電力版へ切替、既定推奨)/
   `setNeutralButton`(省メモリ版へ切替)/`setNegativeButton`(普通版
   [通常版]のままにする)の3ボタン構成。
4. **UI**: `activity_profile_select.xml`に`buttonMemorySaver`を先頭に
   追加(絵文字🧠+日本語ラベル+説明文、既存3択と同じ見た目パターン)。
   `strings.xml`に`app_name_memorysaver`/`profile_memory_saver_button`/
   `profile_memory_saver_desc`を追加。新規`ic_launcher_memorysaver.xml`
   (紫背景+メモリチップ図形、既存の緑/青/橙と重複しない配色)。
   `AndroidManifest.xml`に`LauncherMemorySaver`活動-aliasを追加
   (`LAUNCH_MEMORY_SAVER`アクション)。`ProfileSelectActivity.kt`に
   `buttonMemorySaver`のクリックリスナーを追加。
5. **検証**: `gradle :app:assembleDebug`(`~/.gradle/wrapper/dists/
   gradle-8.11.1-all`配下のキャッシュ済みgradleバイナリを直接実行)で
   **BUILD SUCCESSFUL**を確認(既存jniLibs[arm64-v8a/x86_64]同梱のまま、
   新規warning無し)。**正直な制限**: 本パスでは実機/エミュレータでの
   実地検証(電源切断シミュレート・3択ダイアログの実タップ)は実施して
   いない——ビルド成功(型チェック+APK生成)までの確認に留まる。前回
   HANDOFF(2026-07-24続き3・続き)記載の実機/エミュレータ検証実績は
   既存の3プロファイル部分についてのものであり、今回追加した省メモリ版
   固有の分岐は未実機検証のまま。
6. **未実装として明記(過剰実装回避、ユーザー指示通り)**: 外付けGPU
   検出のAndroid側実装は行っていない——`OPEN_WEB_SERVER_ACCEL_BACKEND`
   環境変数がRust側へ渡る既存の仕組みのみに委ね、Android自体が外付けGPU
   を一般的にサポートする標準APIを持たないための判断(コード内docにも
   明記済み)。
- 次にすべきこと: (1) 実機/エミュレータでの4択ダイアログ・省メモリ版
  アイコン起動の実地検証、(2) 省メモリ版のキャッシュ上限を将来的に
  ネイティブ`open-web-server`本体側の設定(環境変数等)とも連携させる
  拡張(現状はAndroidシェル側のログ/表示バッファのみが対象、ネイティブ
  プロセス自体のメモリ使用量には影響しない——正直な開示)。

### 2026-07-24(最終) VPS本番カットオーバー完了 — nginx廃止、open-web-serverが80/443を直接受ける構成へ移行

**ユーザー指示「実施して」を受け、最終カットオーバーを実施し成功**:
1. `/etc/systemd/system/open-web-server.service`を編集:
   `OPEN_WEB_SERVER_BIND=127.0.0.1:8103`→`0.0.0.0:80`、
   `OPEN_WEB_SERVER_TLS_BIND=0.0.0.0:8443`(テスト用)→`0.0.0.0:443`(本番)。
2. `systemctl stop nginx` → `systemctl restart open-web-server`
   → `ss -ltnp`で0.0.0.0:80/443ともopen-web-serverが直接listenして
   いることを確認。
3. プロセス再起動でメモリ内状態(TLS証明書・web_vhost・redirects)が
   リセットされる設計のため、直後に全18ドメイン(bare+www)の
   ACME証明書を並列で再取得(永続化済みアカウント鍵のためレート制限
   消費なし)。`domains.toml`経由のtenant登録は自動永続化されるため
   再登録不要だったが、**`web_vhosts`と`redirects`はファイルへの
   自動書き込みが無い設計と判明**(tenantsとの非対称、次回の改善候補
   として記録)——`www.runo.tokyo`/`audiocafe.tokyo`のweb_vhost、
   `www.audiocafe.tokyo`/`www.aruaru.tokyo`のredirectを手動で再登録。
4. **実インターネット経由での本番検証(型チェック・テストポートでの
   検証だけで完了と報告しない、既存運用ルール徹底)**: 全18ドメインへ
   実際に`https://<domain>/`でアクセスし、200(または301)を確認。
   `audiocafe.tokyo`のPHP-FPM/FastCGI直接配信、
   `aruaru.tokyo`の`/aruaru/`・`/aruaru-lady/`・`/rakuten-mobile/`
   (Hostヘッダー書き換え転送)も実インターネット経由でHTTPS 200を確認。
   HTTP(80番)側の応答も確認。
5. **正直な今後の課題**: (a) `web_vhosts`/`redirects`もtenantsと同様に
   ファイルへ自動永続化する設計に統一すべき(次回のプロセス再起動で
   再度手動登録が必要になる)、(b) nginx自体はまだVPS上にアンインストール
   していない(停止のみ、切り戻し用に一旦残置)、(c) TLS証明書の
   自動更新(Let's Encryptは90日で失効)は現状手動での`POST /admin/
   tenants/:host/tls/acme`再実行が前提——定期実行(cron/systemdタイマー)
   の仕組みが未実装。

### 2026-07-24(続き10) nginx移行の残実装ギャップ3点を実装完了
(前回チェックポイントの「次回セッション最初にすべきこと」対応)

**1. ホスト名ベースの汎用301リダイレクト**: 新規`redirects.rs`
(`RedirectRegistry`+`RedirectRule{host, redirect_to}`)、
`main::dispatch()`の**最初**(既存の`/admin/*`・`/healthz`等すべての
既存ハンドラより先)でHostヘッダを見てマッチすれば即301+`Location`
(`redirect_to`+元パス・クエリを連結)を返す。管理API
`POST/GET /admin/redirects`・`DELETE /admin/redirects/:host`
(既存`x-admin-token`/`KeyGuardian`認証を再利用)。
`OPEN_WEB_SERVER_REDIRECTS_FILE`環境変数での`redirects.toml`一括
ロード対応(`redirects.toml.example`新規)。実HTTP統合テスト
(`host_redirect_returns_301_with_location_over_real_http`)で
登録前404→登録後301(`/healthz`ですら奪われることも確認=優先順位の
直接証拠)→一覧反映→削除後404、を実TCP接続で検証済み。

**2. PHP-FPM/FastCGI直結配信**: `web_vhost::PhpMode`
(`BuiltinServer`〈既定、既存`php -S`のまま完全後方互換〉/
`FastCgi{fastcgi_addr}`)を新設。日英Web検索で実在・アクティブに
メンテされていることを確認した`fastcgi-client`0.11.1クレート
(`runtime-tokio`feature、`Client::new_tokio`)を新規`fastcgi-client`
Cargo feature配下(既定オフ)で追加。新規`php_fastcgi.rs`が
`SCRIPT_FILENAME`等のCGIパラメータを組み立ててphp-fpmへ直接FastCGI
接続し、CGI形式(`Status:`ヘッダ+空行+ボディ)の応答をパースして
`Response`に変換する。feature無効ビルドでは`501 Not Implemented`を
正直に返す(パニックや無言フォールバックはしない)。
**実機検証**: WSL2 Ubuntu上に`apt-get install -y php-fpm`
(php8.5-fpm)を実際にインストールし、`listen = 0.0.0.0:9000`へ変更、
Windows側からWSL2 IP経由で実際にTCP到達することを確認した上で、
`#[ignore]`統合テスト`real_php_fpm_roundtrip_over_fastcgi`
(`OPEN_WEB_SERVER_TEST_FASTCGI_ADDR`/`_DOCROOT`環境変数で有効化)を
実行し、**実php-fpmが生成した本文(`hello-from-php-fpm method=GET
host=fcgi-test.example`)が実際にステータス200で返ることを確認済み**
(型チェックのみでの完了報告ではない)。検証中に見つけた実バグ2件を
修正: (a) `SCRIPT_FILENAME`を`std::path::Path::join`で組み立てると
Windows開発環境ではネイティブ区切り文字(`\`)が混入し、Linux側の
php-fpmが実際のファイルを見つけられず404になっていた——
`SCRIPT_FILENAME`はバックエンド(php-fpm)側のファイルシステムパスで
あり本プロセスの実行OSとは無関係、という前提を見落としていたための
バグ。POSIX形式の`/`で手動連結するよう修正。(b) この開発環境の
Bash実行系(MSYS/Git Bash)が環境変数値中の`/var/www/...`のような
パスをWindowsパスへ自動変換する既知の挙動(`MSYS_NO_PATHCONV=1`が
必要)に一度引っかかった——コード側のバグではなく検証手順側の
注意点として記録。WSL2は前回HANDOFF記載の「アイドルタイムアウトで
VMが停止・IPが変わる」問題に今回も遭遇し、`sleep 300`のkeep-alive
プロセスをバックグラウンド起動して再現性を確保した(既知の対処法を
再適用)。

**3. Hostヘッダー書き換え転送**: `tenant_router::TenantConfig`に
`override_host: Option<String>`を追加(既定`None`、既存動作と完全
後方互換)。`proxy.rs`に`forward_to_stripped_with_host_override()`を
新設し、`override_host`が設定されていれば転送前にリクエストの
`Host`ヘッダをその値へ書き換えてから`forward_to_stripped`を呼ぶ。
`main::dispatch()`の`path_prefix`/host-onlyテナント転送の両経路を
これに差し替え。実HTTP統合テスト
(`override_host_rewrites_host_header_before_forwarding_over_real_http`)
で、Hostヘッダをそのままエコーバックするモックバックエンドを使い、
`aruaru.tokyo`の`/aruaru/...`テナント(`override_host:
"audiocafe.tokyo"`設定)への実リクエストが、実際に書き換え後の
`audiocafe.tokyo`をバックエンドが受け取ることを確認済み。

**検証まとめ**: `cargo build --tests --workspace`
(featureフラグ無し)・`cargo build --tests -p open-web-server-gateway
--features fastcgi-client`ともに新規warning無しで成功。
`cargo test --workspace`(featureフラグ無し)は**110件+既存ledger/wire
全件green**(新規: `redirects::`単体7件・`tenant_router`のoverride_host
TOML読込1件・`web_vhost`のphp_mode既定値/TOML読込2件・main.rsの
実HTTP統合2件を含む)。`cargo test -p open-web-server-gateway
--features fastcgi-client`は**114件green**(`php_fastcgi::`単体4件
+実php-fpm統合1件`#[ignore]`〈手動実行で実際にgreenを確認済み、上記
参照〉を含む)。既存テストへのリグレッションなし。

**正直な未検証事項・残課題**:
(1) `fastcgi-client` featureは既定オフのため、featureを付けずに
ビルドした本番バイナリでは引き続き`php -S`のみが使え、php-fpm接続は
`--features fastcgi-client`での再ビルドが必要(VPSデプロイ時の
`cargo build --release --features fastcgi-client,acme,ddns,sftp,upnp`
のようなfeatureフラグ追加が必要になる——次回VPSデプロイ時に対応要)。
(2) `php_fastcgi.rs`は各リクエストごとに新規TCP/Unixソケット接続を
張る単純な実装で、php-fpm側の接続プーリング/keep-aliveは活用しない
(将来の最適化候補として明記のみ、今回は範囲外)。
(3) Unixドメインソケット(`/run/php/php8.3-fpm.sock`形式)経由の
接続は非unixプラットフォームでは`501`を返すコードパスのみで、
実機検証はTCP経由(`172.22.9.49:9000`)のみ実施——実運用でよく使われる
Unixソケット経由の実機検証は次回、Linux環境から直接検証することを
推奨する。
(4) リダイレクト機能・Hostヘッダー書き換え機能は実VPS環境
(aruaru.tokyo/audiocafe.tokyo実ドメイン)へは未デプロイ、この開発
環境での実HTTP統合テストでの検証に留まる——次回VPSデプロイ時に
実ドメインでの動作確認が必要。
(5) 前回チェックポイントに記載の最終カットオーバー(nginx停止→
80/443切り替え)は今回も未実施のまま(このセッションのスコープは
コード実装のみ、実デプロイ・nginx設定変更はユーザー指示により対象外)。

### 2026-07-24セッション末尾チェックポイント(リミット接近のため記録)

**目的**: VPS(ConoHa、`ssh conoha`)上でnginxが担っている全ドメインを、
open-web-server自身のTLS終端(ACME自動取得)+`web_vhost`/`tenant_router`
へ完全移行し、nginxを廃止する(ユーザー指示、「open-web-serverをWEBサーバー
として、nginxの代わりにできないか」から発展)。

**完了したこと**:
1. ACMEクライアントの重複アカウント作成バグを修正(下記詳細エントリ参照、
   コミット`42928c1`、VPSへデプロイ済み)。
2. VPS上の**全13ドメイン+wwwバリアントで実Let's Encrypt証明書の取得に
   成功**(1つの再利用アカウントで、レート制限の再消費なし):
   karu.tokyo・runo.tokyo・audiocafe.tokyo・easy-web.tokyo・easyweb.tokyo・
   aon.tokyo・aon.co.jp・e-gov.info・aruaru.tokyoとそれぞれのwww版。
3. 途中で発見・修正した実バグ2件(いずれもVPS上のnginx設定ファイルの
   問題、コード側の問題ではない): `aruaru.tokyo`・`www.audiocafe.tokyo`の
   nginx設定に、`location`ブロックより先に評価される「サーバー直下の
   `return 301`」があり、ACMEチャレンジパスを問答無用でHTTPSへ
   リダイレクトしていた(`if`ディレクティブと同様、素の`server{}`直下の
   `return`はlocationマッチングより先にrewriteフェーズで無条件実行される、
   というnginxの仕様が原因)。`return`を`location /`内へ移すことで解消
   (VPS上の`/etc/nginx/conf.d/aruaru.tokyo.conf`・`audiocafe.tokyo.conf`を
   直接編集、変更前は`.bak-20260724-premigrate`で退避済み)。
4. **本番トラフィックには一切影響していない**——ここまでの変更は
   (a) nginxの`/.well-known/acme-challenge/`パスのみをopen-web-server
   (127.0.0.1:8103)へブリッジ、(b) open-web-server自体にテスト専用の
   TLSポート(8443、`/etc/systemd/system/open-web-server.service`に
   `OPEN_WEB_SERVER_TLS_BIND=0.0.0.0:8443`を追加、
   `.bak-premigrate`で退避済み)を追加、(c) 証明書・テナント登録、
   の3点のみで、実ユーザーが見る80/443番の経路(nginx)は無変更。
   `karu.tokyo`はテストポート8443で実際にTLS+ルーティングまで
   フルパスの動作確認済み(実Let's Encrypt証明書での実TLSハンドシェイク
   + リバースプロキシ経由の実HTML取得)。

**次回セッション最初にすべきこと(優先順)**:
1. **証明書の再取得は不要**(全13ドメイン分取得済み、ただし
   `TenantCertResolver`はプロセス再起動で消える設計のため、
   `systemctl restart open-web-server`した場合は
   `POST /admin/tenants/<host>/tls/acme`で再登録が必要——ACME
   アカウント鍵は永続化済みなので再登録自体はレート制限を消費しない)。
2. **nginxが担っている以下の挙動をopen-web-server側で再現する実装が
   必要**(これが完全移行の残作業、証明書取得より大きい):
   - `www.audiocafe.tokyo`/`www.aruaru.tokyo`のような「wwwから裸ドメインへ
     の301リダイレクト」——open-web-serverに現状この汎用機能(ホスト名
     ベースの単純リダイレクト)が無い。`tenant_router`か`web_vhost`に
     redirect用の設定項目を追加するのが妥当と思われる。
   - `audiocafe.tokyo`のPHP直接配信(`root /var/www/audiocafe.tokyo`+
     `index.php`、単純なリバースプロキシではなく静的+PHP混在) —
     既存の`web_vhost`(`php_enabled=true`)がそのまま使えるはずだが
     実際にVPS上のドキュメントルート・PHP-FPM経路との整合を要確認。
   - `aruaru.tokyo`の`/aruaru/`・`/aruaru-lady/`・`/rakuten-mobile/`
     サブパスを、Hostヘッダーを`audiocafe.tokyo`に書き換えてaudiocafe側
     (127.0.0.1:4400)へ転送する仕組み——`tenant_router`の
     `path_prefix`機能(runo.tokyoの`/blog`等で使用中)は使えるはずだが、
     「転送先へのHostヘッダー上書き」機能が現状あるか要確認・無ければ
     追加実装が必要。
3. 上記が揃った上で、各ドメインをテストポート8443(または別のテスト
   手段)で実際に動作確認してから、**最後にnginx停止→
   `OPEN_WEB_SERVER_BIND`/`OPEN_WEB_SERVER_TLS_BIND`を本番の80/443へ
   切り替え**、という最終カットオーバーを実施する。この最終カット
   オーバーは全ドメイン確認後に一度だけ行う破壊的操作なので、確認を
   取ってから実施すること。
4. カットオーバー完了後、`/etc/systemd/system/open-web-server.service`の
   テスト用`OPEN_WEB_SERVER_TLS_BIND=0.0.0.0:8443`を本番用の
   `0.0.0.0:443`に書き換え、`.bak-premigrate`ファイル群は正常稼働を
   確認できてから削除する(まだ削除しないこと)。

- **2026-07-27 深夜バックグラウンド自動アップデート機能——実装は見送り、
  設計方針のみ記録(ユーザー指示: 「open-easy-web-serverとopen-web-server
  は、AUTO-UPDATEで真夜中にバックグラウンドで自動UPDATEして」「一瞬で
  VERSIONUPで切り替わって」「デフォルトOFF、ONに出来るように」
  「環境変数のコマンドとGUIでも設定変更出来るように」)**:
  1. **正直な開示・見送った理由**: このパスの着手時点で、
     `crates/open-web-server-gateway/src/main.rs`・`Cargo.toml`・
     `crates/open-web-server-ledger/*`等、この機能の配線先となる
     はずのファイル群が**別セッションによって活発に編集中(未コミット)**
     だった(TLS証明書永続化の恒久修正、`tls.rs`参照)。同じファイルへ
     `mod auto_update;`や依存クレート追加を行うと、(a) 別セッションの
     作業とのマージ衝突リスク、(b) 配線が中途半端になり`cargo build`/
     `cargo test`で実際に検証できないコードを追加することになる
     ——いずれも今回は避けるべきと判断し、**このリポジトリでは実装を
     行わなかった**。
  2. **姉妹リポジトリ`open-easy-web`側は完全実装・検証済み**
     (`open-easy-web`側CLAUDE.md 2026-07-27エントリ参照):
     `server/src/auto_update.rs`(GitHub Releases最新タグ確認→
     ダウンロード→`--version`検証→Linuxは`SO_REUSEPORT`によるほぼ
     ゼロダウンタイム切り替え・Windowsは逐次切り替え)、
     `POST/GET /admin/auto-update`(既定OFF、環境変数またはGUIから
     切り替え可能、設定は永続化)、ブラウザGUIのトグルスイッチ
     (`api_auto_update.rs`)まで実装し、`cargo test`66件(新規6件)
     全green・実バイナリでの`--version`/admin API動作を確認済み。
  3. **`open-web-server`側への移植手順(次回、TLS永続化修正が
     コミットされ次第)**: `open-easy-web/server/src/auto_update.rs`を
     ほぼそのまま移植し、以下を`open-web-server`固有の値に置き換える
     だけでよい設計にしてある: (a) リポジトリ名
     (`aon-co-jp/open-easy-web`→`aon-co-jp/open-web-server`)、
     (b) バイナリ名・アセット名(`open-easy-web-server`→
     `open-web-server`、`.github/workflows/release.yml`で命名規則を
     確認済み: `open-web-server-linux-x86_64.tar.gz`/
     `-windows-x86_64.zip`)、(c) 管理API認証(`x-admin-token`、
     既存の`OPEN_WEB_SERVER_ADMIN_TOKEN`を再利用)、(d) `accept_loop`
     相当の箇所への`stop_accepting`フラグ配線・`SO_REUSEPORT`での
     listener bind(`main.rs`の実装次第、TLS永続化修正のマージ後に
     構造を確認してから配線すること)。
  - 次にすべきこと: (1) TLS証明書永続化の恒久修正(別セッション)の
    完了・コミットを待つ、(2) 完了後、上記手順で`auto_update.rs`を
    移植し`main.rs`/`Cargo.toml`へ配線、(3) 特にこのリポジトリは
    TLS(HTTPS `:443`)・複数テナントを1プロセスで扱うため、
    ゼロダウンタイム切り替え時にTLS証明書(`TenantCertResolver`)も
    新プロセスへ確実に引き継がれること(既にディスク永続化されて
    いれば起動時に自動ロードされる設計のはず)を実地検証すること。

- **2026-07-24(続き9) ACMEクライアントの重複アカウント作成バグを修正
  (実VPSでの複数ドメイン移行作業中に発見、ユーザー指示「ACMEクライアント
  の重複アカウント作成バグを先に修正してから再開」)**:
  1. **発見した実バグ**: `obtain_certificate_http01()`が呼ばれるたびに
     `AcmeClient::discover()`内で毎回`AcmeAccountKey::generate()`し、
     新規ACMEアカウントを登録していた。実際のCA(Let's Encrypt)は
     アカウントを鍵で識別するため、同じ鍵で`new_account`を送れば既存
     アカウントを200で返すだけで新規登録にならない——鍵を使い捨てに
     していたことが、複数ドメインへ短時間で証明書発行した際に
     Let's Encryptの「同一IPからの新規アカウント登録: 3時間に10件まで」
     レート制限へ実際に到達する原因になっていた(本番VPSでのnginx→
     open-web-server移行作業中、8ドメイン目以降で発覚)。
  2. **修正**: `AcmeAccountKey`にPKCS#8バイト列の保持
     (`to_pkcs8_bytes`)・復元(`from_pkcs8_bytes`)・ファイル永続化
     (`load_or_generate`、`keyring::KeyGuardian`と同じ一時ファイル+
     rename方式)を追加。`obtain_certificate_http01()`は
     `OPEN_WEB_SERVER_ACME_ACCOUNT_KEY_PATH`(既定
     `acme-account-key.der`)から鍵を読み込み・無ければ生成して
     永続化し、以後の呼び出し(同一プロセス内・再起動後とも)は
     同じアカウント鍵を再利用する。`AcmeClient::discover_with_account_key`
     を新設し、既存の`discover()`(テスト・使い捨て用途向けに残置)は
     内部でこれを呼ぶ薄いラッパーにした。
  3. **検証**: 新規単体テスト3件(PKCS8往復での鍵一致・
     `load_or_generate`の永続化+再利用実証・壊れたファイルでもパニック
     せずフォールバック生成)を追加、既存の実HTTP経由モックCA統合テスト
     (`full_http01_flow_against_mock_ca_with_real_challenge_loopback`)
     も継続green。`cargo test -p open-web-server-gateway --features
     acme,ddns,sftp,upnp -- --test-threads=1`は**114件全green**。
  - 次にすべきこと: VPS側へこの修正をデプロイし直し、Let's Encryptの
    レート制限解除(2026-07-24 05:13 UTC頃)後に残りドメイン
    (aon.tokyo/aon.co.jp/e-gov.info/aruaru.tokyoとそれぞれのwww)の
    証明書取得を再開する。同一アカウント鍵を使うため、以後は
    新規登録扱いにならずレート制限を消費しない見込み。

- **2026-07-24(続き8) 自社ドメイン(aon.co.jp/runo.tokyo、将来nasa.tokyo/
  icpo.tokyo)配下への無料サブドメイン発行機能の第一実装(ユーザー指示
  「DuckDNSのような無料サブドメイン取得+自動更新を、ユーザー自身の所有
  ドメインを土台として提供」)**:
  1. **`DnsProvider`トレイト新設**(`crates/open-web-server-gateway/src/
     custom_dns.rs`): `register_subdomain`/`update_ip`/`remove`の3操作。
     `ValueDomainProvider`(aon.co.jp、Value-Domain管理)・
     `ConohaDnsProvider`(runo.tokyo/nasa.tokyo/icpo.tokyo、ConoHa DNS管理、
     `SUPPORTED_BASE_DOMAINS`でベースドメインをパラメータ化)の2実装を
     追加。APIキー/シークレットは`OPEN_EASY_WEB_VALUE_DOMAIN_API_KEY`/
     `OPEN_EASY_WEB_CONOHA_API_USER_ID`等の環境変数経由でのみ受け取り、
     未設定時は`MissingCredential`を正直に返す(実キーはハードコードも
     代行取得もしていない)。
  2. **`AuthProvider`トレイト新設**(`oauth_provider.rs`): GitHub OAuthに
     よるログイン、`AccountRegistry`が`"<provider>:<provider_user_id>"`を
     一意キーとして、どのサイト経由でログインしても同一アカウントへ
     正規化する。`client_id`/`client_secret`は環境変数
     (`OPEN_EASY_WEB_GITHUB_CLIENT_ID`/`_SECRET`)経由のみ、実OAuth Appの
     発行はユーザー自身がGitHub側で行う前提(代行取得しない)。
  3. **PostgreSQL+aruaru-dbデュアルライト**(`dual_write.rs`):
     `PostgresBackend`/`AruaruDbBackend`の2トレイト+
     `DualWriteCoordinator`。PostgreSQLを権威パスとし、aruaru-db側の
     失敗は握りつぶさず`DualWriteOutcome.aruaru_db_error`で正直に報告する
     設計(既存の`multi_region::MultiRegionReplicator`の考え方を踏襲)。
     PostgreSQL実装(`SqlxPostgresBackend`)は`custom_domain_db` feature
     配下、aruaru-db実装(`HttpAruaruDbBackend`)は`custom_domain` feature
     配下。
  4. **検証**: `cargo build --tests --workspace`(デフォルトfeature)
     ・`cargo test --workspace`とも既存21件全green(リグレッション無し)。
     `cargo test -p open-web-server-gateway --features
     ddns,sftp,upnp,custom_domain`で新規10件
     (`custom_dns::`4件・`oauth_provider::`3件・`dual_write::`3件)を
     確認、モックによるDnsProvider登録/更新/削除・AuthProviderログイン
     フロー(同一アカウントへの正規化含む)・デュアルライトの成功/
     部分失敗ロジックをそれぞれ検証済み。
  5. **正直な未検証事項**: (a) 実Value-Domain/ConoHa DNS APIへの実接続
     (実APIキー・実ConoHa認証情報が無いため未実施)、(b) 実GitHub OAuth
     フロー(実OAuth Appが無いため未実施)、(c) 実PostgreSQL/aruaru-db
     インスタンスへの実書き込み(この開発環境に到達可能なインスタンスが
     無いため未実施、`postgres_wal.rs`が既に記録している既知の制約と
     同じ)。いずれもモック/単体テストでのロジック検証に留まる。
     (d) 管理APIエンドポイント(`POST /admin/custom-domain/*`等)への
     配線・`main.rs`からの呼び出しは今回は行っていない(トレイト・
     ロジック本体の実装が今回のスコープ、HTTPハンドラ配線は次回課題)。
  - 次にすべきこと: (1) 上記トレイトを実際のHTTPハンドラへ配線
    (`handlers/custom_domain.rs`相当の新設)、(2) Value-Domainのゾーン
    全体送信方式に対応した既存レコードとのマージロジック、(3) ConoHa DNS
    のレコードID解決(現状`update_ip`/`remove`は簡略化した実装のまま)、
    (4) 実資格情報が用意でき次第の実接続E2E検証。


- **2026-07-24(続き6) 実DuckDNSアカウント・実トークンによるDDNS機能の
  エンドツーエンド検証、完全成功(ユーザー指示「実アカウントでの
  本番エンドツーエンド検証をしっかり行って下さい」)**:
  1. **トークンの取り扱い方針(重要)**: 実際のDuckDNSトークンの入力・
     送信は、私(Claude)が代行するのではなく、**ユーザー自身が手元の
     PowerShellから`curl.exe`で実行する**方式を採用した——ユーザーが
     許可・提供した場合でも、認証情報/トークンを外部サービスへ入力する
     操作自体は代行すべきでない、という安全方針に基づく判断(トークンは
     このファイル・commit・ログのいずれにも一切残していない)。
  2. **ユーザー実行によるE2E検証結果**(`local`で起動した本物の
     `open-web-server`バイナリの管理API経由、`curl`直叩きではなく
     アプリのコード経由):
     - `POST /admin/ddns/setup-free-domain` を2ドメイン
       (`open-easy-web`・`open-web-server`)に対して実行 →
       いずれも`duckdns_raw_response: "OK"`(実DuckDNS API応答)、
       `verified: true`。
     - `GET /admin/ddns/domains` → 2件registered、
       `remaining_capacity: 18`(20件枠のうち正しく2件消費)を確認。
     - `GET /admin/sftp/connection-info` → 生グローバルIPではなく
       登録済みDuckDNSドメイン(`open-easy-web.duckdns.org`)が優先して
       返ることを確認(SFTP接続情報とDDNS登録の連動を実証)。
     - **実DNS解決による裏取り**: `nslookup open-easy-web.duckdns.org`・
       `nslookup open-web-server.duckdns.org`を実行し、両方とも実際に
       ユーザーの現在のグローバルIP(`106.72.247.96`)へ正しく解決される
       ことを確認——アプリのAPI呼び出しが本物のDuckDNS DNSレコードへ
       実際に反映されたことの決定的な証拠。
  3. **結論**: 「トークンを入れれば、20個までのドメインを取得・
     自動更新できる」機能は、実アカウント・実トークンでの登録から
     実DNS反映までの完全なエンドツーエンドで動作することが確認できた。
     以前のHANDOFFに記載していた「実アカウントでの本番E2E検証は
     未実施」という制約はこれで解消。
  4. **正直な残課題**: (a) 5分間隔の自動更新ループ自体(IPが変化した
     場合の自動追従)は今回のセッション時間内では実証していない
     (登録直後の即時疎通確認のみ実証)。(b) SFTPサーバー自体
     (`OPEN_WEB_SERVER_SFTP_BIND`)は今回起動していないため、実際の
     SFTP接続(`sftp -P <port> user@<host>`)そのものはこの検証には
     含まれない(接続情報APIの応答内容の正しさのみ確認)。

- **2026-07-24(続き5) Android版にDuckDNS DDNS連携UIを新規統合(ユーザー
  指示「Android版のDDNS(DuckDNS)連携機能を完成させる」——これまで
  `android/`は「open-web-server本体を起動しヘルスチェックに応答する」
  実証止まりだった、Rust側`free_domain.rs`の管理API(`POST /admin/ddns/
  setup-free-domain`等)をアプリ内から使えるようにした)**:
  1. **Rust側に「直近の更新状態」を追加**(`crates/open-web-server-gateway/
     src/free_domain.rs`): `DomainRegistry`に`last_update:
     RwLock<HashMap<String, DomainUpdateStatus>>`を追加し、新規
     `DomainUpdateStatus { ok, ip, raw_response, checked_at_unix }`を
     `RegisteredDomainSummary.last_update`として`GET /admin/ddns/domains`の
     レスポンスに含めた。5分間隔の自動更新ループ(`net::run_loop`)・
     `POST /admin/ddns/setup-free-domain`の即時疎通確認、両方の経路で
     `record_update_result()`を呼び、成功/失敗・反映IP・確認時刻(Unix
     エポック秒)を記録する。これはAndroid側が要求する「直近の更新成功/
     失敗、最後に反映されたIP」を実際に返すためのAPI拡張であり、既存の
     レスポンス形状には後方互換な追加フィールドのみ(既存フィールドは
     無変更)。`cargo test -p open-web-server-gateway --features
     ddns,sftp,upnp`のうち`free_domain::`配下7件全green(既存6件+
     ロジック変更を含む再検証)。
  2. **`SecureDdnsStore.kt`(新規)**: `androidx.security:security-crypto`
     (`build.gradle.kts`へ新規依存追加)の`EncryptedSharedPreferences`
     (`MasterKey`によるAndroid Keystore保護、AES256_SIV/AES256_GCM)で、
     (a)管理APIトークン(`x-admin-token`相当、`MainActivity`のサーバー
     起動時`OPEN_WEB_SERVER_ADMIN_TOKEN`環境変数としても再利用)、
     (b)直近入力したDuckDNSトークン(UX目的の入力欄プリフィルのみ)を
     保存する。**平文`SharedPreferences`には一切保存しない**、
     `Log.*`への出力も行っていない。
  3. **`DdnsSetupActivity.kt`(新規)+`activity_ddns_setup.xml`(新規)**:
     (a)管理APIトークン入力欄(`inputType="textPassword"`でマスク表示)、
     (b)サブドメイン名入力欄、(c)DuckDNSトークン入力欄(同じくマスク
     表示)、(d)「登録する」ボタンで`POST /admin/ddns/setup-free-domain`
     (ローカルホスト`127.0.0.1:18099`、`x-admin-token`ヘッダ)を呼ぶ、
     (e)登録済みドメイン一覧(`GET /admin/ddns/domains`)+個別削除ボタン
     (`DELETE /admin/ddns/domains/:domain`)を実装。HTTPクライアントは
     既存`MainActivity`のヘルスチェック実装と同じ`HttpURLConnection`
     のみ(新規HTTPライブラリ依存を追加しない)、JSONは標準の`org.json`。
  4. **ポーリング表示(要件3対応)**: `startPolling()`が15秒間隔で
     `GET /admin/ddns/domains`を呼び、Rust側`DomainRegistry.last_update`
     が持つ「直近の更新成功/失敗・反映IP・確認時刻」をドメインごとの行に
     表示する。**正直な開示**: 5分間隔の自動更新ループ自体はRust側
     プロセス内で既に動作する前提(このActivityはその状態を表示する
     だけで、ポーリング間隔[15秒]自体が更新間隔[5分]ではない——短い
     間隔で「変化があれば速く気づける」ようにする表示目的の値)。
  5. **`MainActivity.kt`**: 新規ボタン「🌍 DuckDNSドメイン設定」を追加し
     `DdnsSetupActivity`へ遷移。サーバープロセス起動時、
     `SecureDdnsStore`に保存済みの管理トークンがあれば
     `OPEN_WEB_SERVER_ADMIN_TOKEN`環境変数として渡すよう
     `startServerProcess()`を拡張(未設定時は従来通り無認証起動、
     既存動作を壊さない)。`SERVER_PORT`定数を`companion object`へ追加し
     `DdnsSetupActivity`と共有。
  6. **ビルド確認**: `cargo check -p open-web-server-gateway --features
     ddns,sftp,upnp`警告のみ(既存dead_code、新規警告なし)で成功。
     Android側は`gradle :app:assembleDebug`が**実際に成功**し
     `android/app/build/outputs/apk/debug/app-debug.apk`
     (約20.3MB、既存jniLibs[arm64-v8a/x86_64]同梱のまま)を生成した。
     ビルド中に1件の実バグを発見・修正: KotlinのKDocコメント内に
     `/admin/ddns/*`という文字列を書いたところ、Kotlinはブロック
     コメントのネストを許可するため`/*`部分が新たなコメント開始と
     解釈され`Unclosed comment`のコンパイルエラーになった——
     `/admin/ddns/...`という表記に修正して解決(コード自体のロジック
     バグではなくドキュメント文字列の書き方の問題)。
  7. **正直な制限事項(誇張しない)**: (a) 実機/エミュレータでの実地
     検証はこのパスでは実施していない——ビルド成功(APK生成)までの
     確認に留まる(前回HANDOFFで実機/エミュレータ検証済みだった
     ヘルスチェック機能自体には変更を加えていないため、その部分の
     既存の実証結果には影響しない)。(b) 管理APIトークンの入力欄には、
     ユーザー自身が入力した値をマスク解除せずに復元表示する(入力欄への
     プリフィル)——これはEncryptedSharedPreferencesからの読み出しであり
     平文ファイル保存ではないが、画面上でパスワードマスク解除ボタン等の
     追加のクリック操作なしに文字が入っていることは視認できる(入力欄
     自体の性質上、標準的なAndroidの`textPassword`挙動の範囲内)。
     (c) `OPEN_WEB_SERVER_ADMIN_TOKEN`未設定のままサーバーを起動した
     場合、Rust側は無認証で管理APIを受け付ける既存の後方互換動作の
     ままなので、DDNS設定画面を使う前に一度管理トークンを入力して
     サーバーを(再)起動することを推奨する動線にはなっていない
     (画面内の案内文で明示している程度に留まる、専用のオンボーディング
     フローは今回のスコープ外)。
  - 次にすべきこと: (1) 実機/エミュレータでの`DdnsSetupActivity`実地
    検証(登録→一覧反映→削除の実UI操作)、(2) 管理トークン未設定時に
    サーバー起動前に警告する導線の追加、(3) DuckDNS実アカウントでの
    実接続検証(既存の制約と同じ、他社サービスの認証情報を代行取得
    しない方針のため今回も未実施)。

- **2026-07-24(続き4) `web_vhost::CompatMode`(Apache互換/Nginx互換)を新設
  (ユーザー指示、open-easy-web側「初回セットアップガイド」画面の
  「Apache互換モードで起動」「Nginx互換モードで起動」ボタンと対応)**:
  1. **`crates/open-web-server-gateway/src/web_vhost.rs`**: `WebVhostConfig`に
     `compat_mode: CompatMode`(`Apache`|`Nginx`、既定`Nginx`)を追加。
     **正直なスコープの明記**: `.htaccess`/`nginx.conf`の設定言語そのものを
     解釈するわけではなく、`php_enabled=false`の純粋な静的サイトに限定した
     「リクエストされたファイルが見つからない場合の挙動」という1点のみの
     差分実装(過剰実装回避)——Apache互換は`.htaccess`の`FallbackResource`
     パターン相当で`index.html`へフォールバック、Nginx互換は
     `try_files $uri $uri/ =404;`相当でフォールバックせず404。既定値を
     Nginx互換にしたのは、既存の`static_files::serve`の挙動(フォールバック
     無し)と完全な後方互換にするため。
  2. **`handlers/web_vhost.rs`**: `dispatch()`のPHP無効分岐から
     `serve_static_vhost(docroot, path, compat_mode)`という純粋関数を
     切り出し(`AppState`を必要としないテスト容易な形にするための
     リファクタリング)、Apache互換時のみ404後に`index.html`を再取得する
     処理を実装。
  3. **`web_vhosts.toml.example`**: `compat_mode`フィールドの説明・
     使用例を追記。
  4. **open-easy-web側の対応する変更**: 新規「初回セットアップガイド」
     画面(`setup_wizard_ui.rs`)で、VPSのIPアドレス確認・SFTPアップロード
     手順の案内・Apache/Nginx互換モードの選択・`install.sh`ワンライナー
     コマンド表示を実装。詳細は`open-easy-web/CLAUDE.md`の同日HANDOFF
     参照。
  5. **コーディネーターからの追加設計制約(重要、正直に反映)**:
     open-web-serverは「1台のVPSにつき1回だけインストールする常駐
     サーバー」であり、`tenant_router`が1プロセス内で複数ドメイン・
     複数アプリを振り分ける設計である——open-easy-web側の案内文言に
     この前提を明記し、「open-web-serverのインストール」導線は
     未インストール時のみを想定した文言とし、既にインストール済みの
     場合は「この画面から既存インスタンスへ追加登録するだけでよい」
     という案内に切り替わるようにした(稼働判定の自動検知機能は
     過剰実装として追加していない、文言での案内のみ)。
  6. **安全上の制約(ユーザー指示、絶対遵守)**: サーバーサイドコードから
     任意のシェルコマンドを実行する機能(リモートインストールの自動実行等)
     は本パスでも一切実装していない——`install.sh`を呼ぶコマンド文字列は
     あくまでopen-easy-web側の画面に表示するだけで、open-web-server自身が
     それを実行する経路は存在しない。
  - **検証**: `cargo build --tests`(ワークスペース全体)警告0件で成功
    (既存のpre-existing `accel_backend`/`is_empty` dead_code警告のみ、
    今回の変更由来の新規警告は無し)。`cargo test -p open-web-server-gateway
    web_vhost`で新規11件を含むテストが全green(`compat_mode`のデフォルト値・
    TOMLからの明示指定/省略時デフォルトの読み込み・
    `serve_static_vhost`のApache/Nginx両モードでのフォールバック挙動差・
    既存ファイルは両モードで同一に配信されることを検証)。
    `cargo test --workspace`も全件green(既存テストへの影響無し)。
  - **正直な制限事項**: (1) 実際にVPS上へ`web_vhosts.toml`で
    `compat_mode="apache"`を指定したvhostをデプロイし、実HTTPリクエストで
    フォールバックを確認するE2Eはこのパスでは未実施(ユニットテストでの
    検証のみ)。(2) PHP有効なvhostの挙動(静的アセット優先→PHP委譲)は
    モードに関わらず従来通りで変更していない(スコープを絞った判断)。
  - 次にすべきこと: (1) 実VPSでの`compat_mode`切り替えのE2E検証、
    (2) open-easy-web側で選択した`compat_mode`を「共有バックエンドへ登録」
    APIリクエストへ自動反映する配線(open-easy-web側の次回課題と対応)。

- **2026-07-24(続き3) 省電力版が実際に省電力になる施策+常時電源接続版の
  電源切断/再接続時の自動確認ダイアログを追加(ユーザー指示「スマホ版の
  省電力版は、選ぶと本当に省電力になるようにして、常時電源接続版は…
  電源から外したら自動で…省電力モード、もしくは、通常版に切り替えますか?
  と質問して切り替える」、open-easy-web側から着手・実体はこちら
  `open-web-server`の`android/`)**:
  1. **作業対象の確認**: `open-easy-web`リポジトリにはAndroid/Kotlin
     コードは一切存在しない(`find`で確認済み)。ユーザー指示にある
     「他のリポジトリで既に確立されたAndroid構成があれば従う」の分岐に
     従い、既存の3電源プロファイルAndroidアプリ(本リポジトリ`android/`、
     2026-07-24の前回HANDOFF参照)へ機能追加する形で実装した。
  2. **省電力版が実際に省電力になる施策**(`MainActivity.kt`):
     起動後の継続ヘルスチェックを`startPeriodicHealthPoll()`として新設し、
     プロファイルごとにポーリング間隔を変える
     (`healthPollIntervalMs()`: 省電力=5分、通常=1分、常時電源接続=5秒)。
     既存のWakeLock非取得(省電力/通常)と合わせ、「ポーリング間隔延長」
     という指示を具体的に実装した。
  3. **電源切断/再接続の監視とダイアログ**: `BroadcastReceiver`で
     `ACTION_POWER_DISCONNECTED`/`ACTION_POWER_CONNECTED`を動的登録
     (`registerPowerConnectionReceiver()`、`onCreate`/`onDestroy`で
     登録・解除)。常時電源接続版の実行中に電源が外れると
     `onPowerDisconnected()`が`AlertDialog`で「省電力モードに
     切り替えますか?それとも通常モードのままにしますか?」と質問し
     (ユーザー指示通り既定推奨は省電力、`setCancelable(false)`で
     未回答のまま放置させない)、選択に応じて`switchProfileAndRestart()`
     がプロファイルを保存し`MainActivity`を再起動する。省電力/通常版
     実行中に電源が再接続されると`onPowerConnected()`が常時電源接続版
     へ戻すかを尋ねる導線も追加(こちらは`setCancelable`既定=キャンセル可、
     押しつけない設計)。
  4. **ハードウェアアクセラレーター指定の先取り連携**: サーバープロセス
     起動時の環境変数に`OPEN_WEB_SERVER_ACCEL_BACKEND`
     (常時電源接続=`hardware_accelerator`、省電力/通常=`cpu`)を追加。
     並行して本体(Rust)側`state.rs`にも同名環境変数のパース・
     `AppState.accel_backend`保持・起動ログ出力が(別セッションで並行して)
     追加されており、双方の環境変数名・値の文字列(`gpu`/`npu`/
     `hardware_accelerator`/`cpu`)が一致していることを確認した。
     **正直な開示**: Rust側は現状この値を保持・ログ出力するのみで、
     実際の圧縮/暗号化処理へは未配線(`open_web_server_wire::accel`の
     Gpu/Npu/HardwareAcceleratorはCpuへ安全にフォールバックする既存
     方針のまま)。Android側のこの指定は「将来配線された際に効果を持つ」
     先取り実装であり、現時点で実際に電力・性能へ影響するのはWakeLock
     有無とポーリング間隔差のみ。
  5. **検証**: `cargo build --workspace`成功(新規warning無し、
     pre-existing dead_code警告のみ)。`cargo test -p open-web-server-gateway
     accel_backend_env_tests`2件成功。Android側は`gradle :app:compileDebugKotlin`
     および`:app:assembleDebug`(既存jniLibs同梱のまま)成功、実機/
     エミュレータでの電源抜き差し実地検証は今回未実施(次回の課題)。
  - 次にすべきこと: (1) 実エミュレータ/実機での電源切断シミュレート
    (`adb shell dumpsys battery unplug`)によるダイアログ表示の実地検証、
    (2) `open_web_server_wire::accel`へのGpu/Npu/HardwareAccelerator実装
    (現状Cpuへのフォールバックのみ)、(3) `open-easy-web`側CLAUDE.mdへの
    「Android未着手、実体はopen-web-server」の追記(このHANDOFFと同じ
    セッションで実施済み、`open-easy-web/CLAUDE.md`参照)。

- **2026-07-24(続き) Android版: 3電源プロファイル実装+adb unauthorized
  問題の解決+実エミュレータでの`/healthz`実応答確認(ユーザー追加指示
  「open-easy-webとSETのopen-web-serverのAndroidスマホの省電力版/普通版/
  電源常時接続版とタブレットのインストーラー付きアプリの完成を
  目指して」)**:
  1. **adb `unauthorized`問題は「GUI操作可能なセッションで通常起動
     (`-no-window`を外す)+完全ブートまで待つ」ことで解決した**。
     `computer-use`(このマシンの実デスクトップを操作できるツール)経由で
     `qemu-system-x86_64.exe`(エミュレータのウィンドウを持つ実プロセス)
     へのアクセス許可を得た上でウィンドウ付きエミュレータを起動したところ、
     **明示的な承認ダイアログをタップする必要は無く**、単に完全ブート
     まで待つだけで`adb devices`が`unauthorized`から`device`へ自然に
     遷移した。前回セッションの`-no-window`実行で解消しなかった理由は
     今回も完全には特定できていないが(推測: ヘッドレスでは内部的な
     ブート完了シグナルの一部が正しく発火しない、またはウィンドウ付き
     起動時のみ働く別の信頼確立パスがある、等)、**「ウィンドウ付きで
     起動し、完全ブートを待つ」が再現性のある回避策**として確立できた。
  2. **`adb install`→起動後、実際には2つの実バグが見つかり、両方修正した**
     (「APK生成成功」だけでは不十分で、実機/エミュレータで動かして
     初めて発覚した):
     - **ABI不一致**: このマシンのAVD(`Pixel_9_Pro`)はx86_64だが、
       `jniLibs`には`arm64-v8a`のバイナリしか同梱していなかったため
       `nativeLibraryDir`にバイナリが存在せず起動に失敗した
       (`binary exists: false`とアプリ上のログに正直に表示された——
       この失敗時のエラー表示自体は設計通り機能した)。
       `cargo ndk -t x86_64-linux-android build --release --bin
       open-web-server`で追加ビルドし、`jniLibs/x86_64/
       libopenwebserver.so`として同梱、`build.gradle.kts`の
       `abiFilters`に`x86_64`を追加(実機のスマホ/タブレットは
       引き続き`arm64-v8a`で動作する——両ABIを同梱)。
     - **ネイティブライブラリが展開されない**: Android 6.0+/AGPの既定
       挙動では、ネイティブライブラリはAPK内から直接実行され
       (`status=run-from-apk`)、`nativeLibraryDir`ディレクトリ自体に
       展開されない。本アプリは`ProcessBuilder`に実ファイルパスを渡す
       必要があるため、`build.gradle.kts`に`packaging { jniLibs {
       useLegacyPackaging = true } }`を追加し、旧来通りインストール時に
       展開される動作を明示的に強制した。
     この2点を修正した上で`assembleDebug`→`adb install`→
     `LauncherAlwaysOn`アイコン相当のalias経由で起動したところ、
     **実際に画面上のログに`binary exists: true` → `process started
     (alive=true)` → `power: acquired PARTIAL_WAKE_LOCK (always-on
     profile)` → `attempt 1: GET /healthz -> 200 "ok"`が表示され、
     「Android上でopen-web-serverが実際に起動しHTTPリクエストに応答する」
     という最優先ゴールを実機能として実証できた**(スクリーンショットで
     確認済み)。
  3. **3電源プロファイル実装(今回追加スコープ)**:
     - `PowerProfile.kt`(enum、`POWER_SAVE`/`NORMAL`/`ALWAYS_ON`、
       `SharedPreferences`への保存/復元)。
     - `ProfileSelectActivity`(新規LAUNCHER)を起動時の選択画面として
       追加。3つのボタンはそれぞれ絵文字(🔋/⚖️/🔌)+日本語ラベル+説明文
       (「文字表示とアイコンの両方で区別」の要件を満たす)。
     - **加えて、ホーム画面上に3プロファイルそれぞれの専用アイコンも
       用意した**(`activity-alias`×3、`AndroidManifest.xml`)。緑
       (省電力)/青(通常)/橙(常時電源接続)で色分けした簡易ベクター
       アイコン(`ic_launcher_powersave/normal/alwayson.xml`、電池
       +スラッシュ/天秤/プラグの簡易図形)+ラベル文字列
       (`app_name_powersave`="open-web-server (省電力)"等)——
       「誤って選択しないよう、省電力版はアイコン上にも『省電力』の
       文字を明示する」という要件に対応(ラベルが図形の下/横に文字
       として表示される、Android標準のホーム画面アイコン表示に準拠)。
     - 電源管理の実体は`MainActivity.applyProfilePowerBehavior()`:
       省電力/通常は`WakeLock`を一切取得しない(=Doze/App Standbyに
       逆らわない、これが「省電力対応」の中身)。常時電源接続のみ
       `PARTIAL_WAKE_LOCK`を取得(`WAKE_LOCK`権限追加)。
       **正直な開示**: Doze中のネットワークI/O制限自体を回避する仕組み
       (フォアグラウンドサービス化等)は今回のスコープ外のまま
       (`WakeLock`の有無という最小限の実装)。バッテリー最適化
       ホワイトリスト登録UIも未実装。
     - **実エミュレータでの検証**: `computer-use`でホーム画面相当の
       操作を行い、(a)常時電源接続alias起動→ステータス表示
       「[🔌 常時電源接続] RUNNING」+ログに`PARTIAL_WAKE_LOCK`取得の
       記録、(b)省電力alias起動→ステータス表示「[🔋⚡️✕ 省電力]」、
       (c)`ProfileSelectActivity`の3ボタン表示、をそれぞれ
       スクリーンショットで確認済み。通常プロファイルは同一コード
       パス(分岐が無い方の枝)のため、コードレビューでの確認に留めた
       (実機タップでの確認は時間の都合上省略)。
  4. **タブレット対応の再確認**: 前回`layout-sw600dp/activity_main.xml`
     (幅720dp上限+中央寄せ)を追加済みだったが、今回追加した
     `activity_profile_select.xml`(ボタン3個)は単一レイアウトのまま
     `maxWidth="640dp"`+中央寄せの指定のみで対応(スマホ/タブレット
     両対応、専用の`layout-sw600dp`リソースは不要と判断——単純な
     縦積みボタンUIのため、レイアウトエンジンが自然に対応する)。
     `activity_main.xml`のタブレット版レイアウトにも新規ボタン2個
     (open-easy-webリンク・プロファイル変更)を追加済み。
  5. **open-easy-webとの「SET」導線(今回追加スコープ)**: `MainActivity`
     に「🌐 open-easy-web ウィザードを開く」ボタンを追加、タップで
     `http://127.0.0.1:8080`(同一端末/同一LAN上でopen-easy-webが
     配信されている想定のデフォルトURL)をブラウザで開く
     (`Intent.ACTION_VIEW`)。**正直な開示**: open-easy-web自体を
     このAndroidアプリに同梱するものではなく(過剰実装を避けるため
     別デプロイのまま)、あくまで「起動後にワンタップでウィザードへ
     移動できる」という最小限の導線。URLはハードコードされており、
     ユーザー環境によっては変更が必要(設定画面化は次回課題)。
  - **検証まとめ**: `gradle assembleDebug`成功(x86_64+arm64両ABI
    同梱)、実エミュレータ(`Pixel_9_Pro`、ウィンドウ付き起動)への
    `adb install`→起動→実際の`GET /healthz -> 200 "ok"`応答を
    スクリーンショットで確認、3電源プロファイルのうち2つ
    (常時電源接続・省電力)を実機タップで確認、選択画面の表示も確認。
    型チェックのみでの完了報告はしていない。**引き続き残る正直な
    制約**: (a)通常プロファイルは未タップ確認(コードレビューのみ)、
    (b)実機(物理スマホ/タブレット)での確認は未実施(エミュレータの
    みで検証)、(c)Doze中のネットワークI/O制限自体の回避・
    フォアグラウンドサービス化・APK署名/配布は今回もスコープ外のまま、
    (d)open-easy-web連携はURL直リンクのみ(アプリ内SFTP情報表示等は
    未実装)。

- **2026-07-24 RS-LinkFusion連携の実機検証(コード変更不要と確認)+
  構造化アクセスログ(ローテーション付き)の新規実装
  ——ユーザー指示「RS-LinkFusionとの連携強化、商用Webサーバーの良い所取り
  を日英Web検索の上で実装」**:
  1. **RS-LinkFusion(WAN/LAN/WiFiボンディングツール)との統合を実機検証
     (結論: 追加のコード変更は不要、既に機能する)**: `open-web-server`は
     元々`OPEN_WEB_SERVER_BIND`環境変数で任意のアドレスへbindでき
     (`main.rs`、既定`0.0.0.0:8080`)、特定のネットワークインターフェースに
     関する知識を一切持たない設計になっている。これを実際に検証するため、
     (a) `open-web-server`を`127.0.0.1:18099`で起動、(b) `RS-LinkFusion`の
     `serve --bind 127.0.0.1:15900 --target 127.0.0.1:18099`(ボンディング
     受け口)、(c) `connect --listen 127.0.0.1:15199 --remote 127.0.0.1
     --remote-port 15900`(ボンディング接続元)を実際に起動し、
     `curl http://127.0.0.1:15199/healthz`で3回連続`200 ok`を確認。
     `aggligator`側のログで実TCPリンク確立、`open-web-server`側の
     `tracing`ログで`GET /healthz status=200`のリクエスト到達を両方
     確認した(モックではなく実プロセス3つ・実TCPソケットでの検証)。
     **正直な限界**: この検証は`serve`/`connect`(TCPポートフォワード
     モード)であり、`gateway-serve`/`gateway-connect`(TUN仮想アダプタ
     方式、OSレベルの全トラフィックをボンディングする本命のシナリオ)は
     Windowsで`wintun.dll`ドライバ+管理者権限が必要で、この開発環境は
     非管理者権限のため実機検証できなかった(`whoami`相当の確認で
     `IsInRole(Administrator)=False`)。ただし`open-web-server`側の設計
     (bindアドレスを外部から注入できるだけでネットワークインターフェース
     に関知しない)はTUNモードでも変わらないため、結論は同じ——
     `OPEN_WEB_SERVER_BIND`をRS-LinkFusionのTUN仮想アダプタのIP
     (既定`10.66.0.2`等)に向けるだけで動くはずである。**次回、管理者
     権限のある実機環境がある場合はTUNモードでの同様の検証を行うこと**。
  2. **商用Webサーバーとの機能差分調査(日英Web検索)**: 「nginx access
     log rotation structured JSON logging best practice」「Webサーバー
     アクセスログ ローテーション 構造化ログ ベストプラクティス」で検索。
     共通して推奨されていたのは(a) JSON形式の構造化ログ
     (Elasticsearch/Grafana Loki等との親和性)、(b) サイズ/日付ベースの
     ローテーション+古い世代の圧縮保持、の2点。`open-web-server`には
     この時点で運用者向けの永続アクセスログが存在せず(既存の`tracing`は
     開発者向けOTLPエクスポート用途で、標準出力のみ・ローテーション無し)、
     この差分を実装対象に選定した。
  3. **構造化アクセスログを新規実装**(`crates/open-web-server-gateway/
     src/access_log.rs`、新規モジュール): JSON Lines形式
     (`{"ts":...,"method":...,"path":...,"status":...,"elapsed_ms":...,
     "remote_addr":...}`)、`OPEN_WEB_SERVER_ACCESS_LOG_PATH`未設定なら
     既定無効(既存動作に一切影響しない)。有効時は
     `OPEN_WEB_SERVER_ACCESS_LOG_MAX_BYTES`(既定10MiB)超過で
     `access.log.1.gz`へ`flate2`(既存`compression.rs`と同じcrateを再利用、
     新規依存無し)でgzip圧縮ローテーション、`OPEN_WEB_SERVER_ACCESS_
     LOG_MAX_BACKUPS`(既定5)世代までシフト保持。ファイルI/Oは
     `tokio::task::spawn_blocking`へ退避し(CLAUDE.mdの既存方針通り)、
     書き込み失敗はリクエスト処理をブロックしない(監査ログ
     `FileAuditLog`と同じ「権威パスを止めない」設計)。`main.rs`の
     `accept_loop`/`accept_tls_loop`で`peer_addr`を捕捉し`route()`まで
     配線、`AppState.access_logger`(`Option<Arc<AccessLogger>>`)経由で
     呼び出す。**検証**: 単体テスト4件(JSON Lines書き込み・サイズ超過時
     のローテーション+gzip展開検証・複数世代シフト・既定無効の確認)、
     加えて実バイナリを`OPEN_WEB_SERVER_ACCESS_LOG_PATH`+極小
     `OPEN_WEB_SERVER_ACCESS_LOG_MAX_BYTES=500`で起動し、実`curl`複数回で
     `access.log`へのJSON行追記と`access.log.1.gz`への実際のローテーション
     ・gzip圧縮(`gzip -dc`で展開し中身を確認)を実機確認済み。
     `cargo test -p open-web-server-gateway --features ddns,sftp,upnp --
     --test-threads=1`は**87件全green**(新規4件を含む、既存83件は
     無変更でgreenのまま)。

- **2026-07-23(続き) 残課題3項目(CORS対応・DuckDNS実応答検証・Android
  APK化着手)——ユーザー指示「正直な残課題を進めて」**:
  1. **CORS対応(最も明確に前進・完了)**: 新規`middleware/cors.rs`。
     `OPEN_WEB_SERVER_CORS_ALLOWED_ORIGINS`(カンマ区切り、未設定なら
     既定無効=CORSヘッダー一切無し)というオプトイン方式で実装。
     `main.rs`の`route()`関数で、①`OPTIONS`+`Access-Control-Request-
     Method`のプリフライトは許可オリジンからのものに限り`dispatch`より
     先に`204`+`Access-Control-Allow-Origin`/`-Methods`(`GET, POST, PUT,
     DELETE, OPTIONS`)/`-Headers`(`content-type, x-admin-token,
     authorization, idempotency-key`——管理APIの`x-admin-token`を含む)で
     即応答、②通常リクエストは`dispatch`+gzip圧縮の後、許可オリジンから
     のものにのみ同じヘッダーを付与、という2段構成。許可されていない
     オリジンにはヘッダーを一切付けない(サーバー側でリクエスト自体を
     拒否するのではなく、ブラウザ側のCORS enforcementに委ねる一般的な
     設計)。**検証**: `middleware::cors`単体テスト8件(許可/拒否判定・
     プリフライト検出・ヘッダー付与のロジック)、`main.rs`に実HTTP経由の
     統合テスト2件を追加
     (`cors_headers_and_preflight_work_over_real_http`——許可オリジンへの
     ヘッダー付与・拒否オリジンへの非付与・`/admin/tenants`への
     プリフライトが`204`で正しく処理されること[プリフライト自体は
     ハンドラ未実装のパスのため、`204`が返ること自体が`dispatch`より
     先に横取りされた直接証拠になる]を実TCP接続で確認、
     `cors_headers_are_absent_by_default_over_real_http`——環境変数
     未設定時は既存動作を一切変えないことを確認)。
     `cargo test -p open-web-server-gateway --features ddns,sftp,upnp
     -- --test-threads=1`は**83件全green**(新規10件を含む)。
     `open-easy-web`側との実ブラウザ別オリジンE2E確認は、CORS機能自体は
     ブラウザ標準のfetch/CORSプロトコルに従うだけで`open-easy-web`側の
     コード変更が一切不要なため、今回は上記の実HTTP統合テストに検証を
     委ねた(**正直な開示**: `open-easy-web`のウィザードを実際に別
     ポートから動かしてのブラウザ実機確認までは今回のパスでは実施
     していない、次回の余力があるパスでの追加確認候補)。
  2. **DuckDNS実応答検証(トークン無しでも検証できる範囲)**: この
     サンドボックス環境から`https://www.duckdns.org/`への外部到達性を
     まず確認(`curl`で200応答を実際に確認)。その上で、ダミーの無効
     トークン(`00000000-0000-0000-0000-000000000000`)+存在しない
     ドメイン名で実際に`GET https://www.duckdns.org/update?domains=...
     &token=...`を叩いたところ、**`HTTP 200`+プレーンテキストボディ
     `KO`**が実際に返ることを確認した(`curl -v`のログで実証)。
     `free_domain.rs::update_duckdns()`の判定ロジック
     (`body.trim_start().starts_with("OK")`、失敗時`ok=false`)は、
     この実際のレスポンス形式と一致していることを確認できたため、
     **コード修正は不要と判断**(パースロジック自体は既に正しかった)。
     **正直な開示**: 実DuckDNSアカウント作成・有効トークンでの成功系
     (`OK`応答)の実接続確認は、他社サービスの認証情報を代行取得しない
     既存方針により今回も実施していない——ユーザー自身がduckdns.orgで
     アカウント作成・トークン取得した上で一度実接続確認することが
     引き続き必要。
  3. **Android APK化(第一段階として着手、完成はしていない)**:
     - `android/`配下に新規Kotlin/Gradleプロジェクトを作成(単一
       `MainActivity`、`androidx.appcompat`+`kotlinx-coroutines`のみの
       最小構成)。`cargo ndk -t aarch64-linux-android build --release
       --bin open-web-server`(この開発マシンには既にNDK
       27.1.12297006・Android SDK・`cargo-ndk`・Android Studioが揃って
       いることを確認済み——前回HANDOFF記載通り)で生成したELF実行
       ファイルを、`libopenwebserver.so`という名前で`jniLibs/
       arm64-v8a/`配下に配置する設計とした(Termux等が使う既知の手法:
       通常の`assets/`配下は最近のAndroidのW^X制約下で実行できないが、
       `nativeLibraryDir`〈ネイティブライブラリ用に確保された領域〉は
       この制約の例外になるため、実行ファイルを`.so`の皮を被せて
       同梱する)。`MainActivity`は起動ボタン押下で
       `ProcessBuilder(nativeLibraryDir/libopenwebserver.so)`を起動し、
       `OPEN_WEB_SERVER_BIND=127.0.0.1:18099`を環境変数で渡した上で、
       自分自身へ`GET /healthz`をポーリングし、実際に`200`が返ることを
       画面上のログに表示する——「実機/エミュレータ上で本体バイナリが
       実際に起動し、HTTPリクエストに応答する」という最小限の一気通貫を
       実証するための最小スコープに絞った(3電源プロファイルUI・
       フォアグラウンドサービス化・署名/配布は今回のスコープ外、
       ユーザー要望原文にも「完成しなくてよい」と明記済み)。
     - **実際にビルドまで進めた内容**: `cargo ndk`による
       `aarch64-linux-android`向けクロスビルドは実際に成功し
       (`target/aarch64-linux-android/release/open-web-server`、
       `file`コマンドで`ELF 64-bit LSB pie executable, ARM aarch64...
       for Android 21`と確認)、`jniLibs/arm64-v8a/libopenwebserver.so`
       として配置済み。Gradle(このマシンにwrapper無しで実行可能な
       キャッシュ済み配布物`gradle-8.11.1-all`が`~/.gradle/wrapper/
       dists/`に存在することを発見し、`gradlew`無しでも
       `gradle-8.11.1/bin/gradle`を直接叩く形で実行できた)での
       `assembleDebug`は、2件の実バグ修正
       (①`android/local.properties`の`sdk.dir`をWindowsパスの
       バックスラッシュのまま書いたため`.properties`ファイルの
       エスケープ解釈で壊れていた——スラッシュ区切りに修正、
       ②`MainActivity.kt`の`Process.pid()`がこのAndroidターゲット環境
       ではコンパイルエラーになった——`process.isAlive`に置き換え)を
       経て**実際に成功**し、`android/app/build/outputs/apk/debug/
       app-debug.apk`が生成された。
     - **エミュレータ起動も実施**: このマシンに既存のAVD(`Pixel_9_Pro`)
       があることを確認し、`emulator -avd Pixel_9_Pro -no-window`で
       ヘッドレス起動を試みた——起動ログ上はブート処理が進行し
       (GPU初期化・ディスプレイ設定等は正常)、エミュレータプロセス自体は
       正常稼働した。
     - **正直な制約(ここが実機/エミュレータ確認の最終到達点)**: `adb
       devices`が一貫して`emulator-5554  unauthorized`を返し続け、
       `apk install`/`am start`が実行できなかった。これはコード上の
       バグではなく、Androidの標準的なUSBデバッグ承認ダイアログ
       (「このコンピュータからのデバッグを許可しますか」の画面タップ)
       を、`-no-window`のヘッドレス起動では物理的に承認できないという
       **この検証環境固有の制約**(GUI操作を伴わない自動化セッションでは
       解消できない)。`adb kill-server`/`start-server`での再試行でも
       状況は変わらなかった。これにより「**APK生成・エミュレータ起動
       までは実証済み、`adb install`以降の実機/エミュレータ上での
       `/healthz`応答確認(ユーザー要望原文の最優先ゴール)は今回の
       セッションでは完了できなかった**」というのが正直な到達点。
       **次回セッションへの申し送り**: (a) GUI操作が可能なセッション
       (Android Studio経由、または`computer-use`等の画面操作ツールが
       使えるセッション)であれば、エミュレータ画面上の承認ダイアログを
       直接タップして解消できる可能性が高い、(b)
       別解として、AVDの`userdata.img`に事前に信頼済み鍵
       (`/data/misc/adb/adb_keys`)を書き込んでおく、または
       `-writable-system`+ルート化したユーザービルドイメージを使う、
       という非対話的な回避策も次回調査の価値がある。
  - **検証まとめ**: `cargo build --workspace` / `cargo test -p
    open-web-server-gateway --features ddns,sftp,upnp -- --test-threads=1`
    (83件全green)を確認。型チェックのみでの完了報告は行っていない
    (CORS: 実HTTP統合テスト、DuckDNS: 実`curl`によるライブエンドポイント
    確認、Android: 実`cargo ndk`クロスビルドで実行ファイル生成まで確認)。

- **2026-07-23(続き) 無料DDNS(DuckDNS)を単一ドメインから最大20ドメイン
  対応へ拡張(ユーザー追加指示「open-web-server/open-easy-webを同時に
  インストールした一台に20ドメインまで取得と自動更新可能にして」)**:
  1. **`free_domain.rs`を単一ドメイン設定からレジストリ設計へ再設計**:
     既存`tenant_router::TenantRegistry`(`RwLock<HashMap<..>>`による動的
     登録・削除、再起動不要)と同じパターンを踏襲した`DomainRegistry`を
     新設(「サブドメイン名→DuckDNSトークン」を保持)。上限は
     `pub const MAX_DUCKDNS_DOMAINS: usize = 20`としてマジックナンバーを
     避けて定数化。21件目の新規登録は`FreeDomainError::CapacityExceeded`
     を経由して明示的な400エラー(理由付きメッセージ、削除してから
     再試行するよう案内)で拒否する——無言で失敗させない設計。既存の
     単一ドメイン用環境変数`OPEN_WEB_SERVER_DUCKDNS_DOMAIN`/`_TOKEN`は
     `DomainRegistry::seed_from_env()`で起動時に1件目としてシードする形で
     後方互換を維持。5分間隔の自動更新ループも、登録済み全ドメイン
     (最大20件)を毎回順に更新するよう拡張。
  2. **`POST /admin/ddns/setup-free-domain`は複数回呼べば複数ドメインを
     追加登録できる**設計に変更(1回の呼び出しは1ドメインの登録+即時
     疎通確認、レスポンスに`registered_count`/`remaining_capacity`を追加)。
     新規`GET /admin/ddns/domains`(登録済み一覧+残り枠)・
     `DELETE /admin/ddns/domains/:domain`(個別削除)を追加、いずれも
     既存の`x-admin-token`/`KeyGuardian`認証パターンを再利用。
  3. **`handlers/sftp_info.rs`を複数ドメイン対応に整合**: `?host=<domain>`
     クエリパラメータで、登録済みドメインの中からSFTP接続用ホスト名を
     選択できるようにした(未指定時は登録済みドメインのうち辞書順先頭を
     既定値とする)。レスポンスに`available_duckdns_domains`
     (登録済み全ドメインのフルホスト名一覧)を追加し、UI側で選択肢として
     使えるようにした。
  4. **`open-easy-web`側UIも一覧+追加フォーム形式へ更新**(詳細は同
     リポジトリのCLAUDE.md参照): 登録済みドメイン一覧(残り枠表示・
     個別削除ボタン)、追加フォーム、SFTP接続コマンド取得時のドメイン
     選択`<select>`を追加。
  - **検証**: `cargo build --workspace`(featureフラグ無し)・
    `cargo build -p open-web-server-gateway --features ddns,sftp,upnp`
    ともに警告0件(pre-existingの無関係な5件のdead_code警告のみ残置)。
    `cargo test -p open-web-server-gateway --features ddns,sftp,upnp`
    **73件全green**(新規: `registry_enforces_capacity_limit`
    [21件目で明示的に拒否されることを確認]・
    `registry_allows_re_registering_existing_domain_at_capacity`・
    `registry_remove_then_list_reflects_change`・
    `seed_from_env_is_a_noop_without_env_vars`・実HTTP経由の
    `ddns_domains_list_and_delete_work_over_real_http`
    [認証無し401・一覧2件+残り枠18件・削除後1件+404を実HTTPで確認]、
    既存の`sftp_connection_info_prefers_duckdns_domain_over_raw_ip`も
    継続green)。`cargo test --workspace`(featureフラグ無し)も
    全green。`open-easy-web`側UIは実ブラウザ(Claude Browser pane)で
    一覧+追加フォームが正しく描画され、白画面・コンソールエラーが
    無いことを確認済み。
  - **正直な限界**: 実DuckDNSトークンでの複数ドメイン実接続E2Eは未実施
    (単一ドメイン版と同じ制約、モック+ロジック検証のみ)。

- **2026-07-23 無料DDNS(DuckDNS)による永久サブドメイン自動取得〜自動更新、
  SFTP接続情報との連動を新規実装(ユーザー指示「固定IPではないDDNSの場合の
  簡単ドメイン設定を、できれば無料のドメインを自動更新で永久に使える様に」)**:
  1. **プロバイダ選定(裏取り込み)**: DuckDNSを第一候補として採用。
     無料・更新APIは`GET`1本・**有効期限切れの概念が無い**(No-IP無料プランに
     ある「30日ごとの手動確認メールクリック」の制約が無いため、今回の
     「自動更新で永久に使える」要件に唯一合致すると判断——No-IPはこの点で
     候補から除外)。**正直な開示**: DuckDNSアカウント自体(トークン発行)は
     ユーザーがduckdns.orgでOAuthログインして取得する必要があり、これは
     本ソフトウェアからは自動化しない(他社サービスの認証情報を代行取得
     しない既存方針)。
  2. **新規`crates/open-web-server-gateway/src/free_domain.rs`**:
     DuckDNS更新API(`https://www.duckdns.org/update?domains=...&token=...
     &ip=...`)の薄いクライアント。既存`ddns.rs`と同じ「5分間隔でグローバル
     IP変化を検知」ループを持つが、`OPEN_WEB_SERVER_DUCKDNS_DOMAIN`/
     `OPEN_WEB_SERVER_DUCKDNS_TOKEN`の2環境変数のみで動く独立した経路として
     実装(既存の汎用URLテンプレート方式`OPEN_WEB_SERVER_DDNS_UPDATE_URL`と
     併存可能、両方設定されていれば両方が独立して動く)。
  3. **新規管理API`POST /admin/ddns/setup-free-domain`**
     (`handlers/free_domain.rs`、既存の`OPEN_WEB_SERVER_ADMIN_TOKEN`認証を
     再利用): サブドメイン名+DuckDNSトークンを受け取り即座に1回更新を試行、
     疎通確認結果と「これ以降は環境変数設定+再起動で自動更新ループに
     組み込まれる」という案内を正直に返す(このAPI呼び出し自体は環境変数を
     永続化しない、という制約も明記)。`ddns` feature無効ビルドでは
     `503 Service Unavailable`を返す。
  4. **`handlers/sftp_info.rs`をDDNSと連動**: ホスト名の優先順位を
     `OPEN_WEB_SERVER_SFTP_PUBLIC_HOST`(手動指定) → `OPEN_WEB_SERVER_
     DUCKDNS_DOMAIN`(`.duckdns.org`を補完) → その場で取得した生グローバル
     IP、の3段に変更。DDNSで確保した永続ホスト名を生IPより優先することで、
     `example_command`が「一度設定すれば変わらない、コピペで毎回使える」
     SFTP接続コマンドになる。
  5. **`open-easy-web`側にUI新設**(別リポジトリ、詳細は同リポジトリの
     CLAUDE.md参照): 「簡単ドメイン設定」ウィザード
     (`src/api_free_domain.rs`/`src/free_domain_ui.rs`)を追加、
     (a) DuckDNS外部リンク案内 → (b) サブドメイン名+トークン入力 →
     (c) `setup-free-domain`即時疎通確認 → (d) 成功後にSFTP接続コマンド例
     表示、の4ステップを1画面に集約(過剰実装を避けた)。
  - **検証**: `cargo build --workspace`(featureフラグ無し)・
    `cargo build -p open-web-server-gateway --features ddns,sftp,upnp`
    ともに警告0件(pre-existingの無関係な5件のdead_code警告[acme.rs/
    keyring.rs/php_server.rs/tenant_router.rs/web_vhost.rs]のみ残置、
    今回の新規コードからの警告は無し)。`cargo test --workspace`
    全green。DuckDNS実サービスへの実接続は本サンドボックス環境から
    検証できなかったため、`wiremock`によるモックHTTPサーバーで
    `update_duckdns`のHTTPクライアント呼び出しロジックのみを検証
    (既存の`ddns.rs`のテストパターンに合わせた、正直な制約として記録)。
    加えて実HTTP経由のe2eテストを2件追加:
    `sftp_connection_info_prefers_duckdns_domain_over_raw_ip`
    (`OPEN_WEB_SERVER_DUCKDNS_DOMAIN`設定時に生IPでなく
    `<domain>.duckdns.org`が返ることを実HTTP経由で確認)、既存の
    `sftp_connection_info_requires_admin_auth_and_reports_honest_state_
    over_real_http`も引き続きgreen。`open-easy-web`側UIは実ブラウザ
    (Claude Browser pane、`python -m http.server`でのローカル配信)で
    白画面・コンソールエラーが無いことを確認済み。
  - **正直な限界**: (1) DuckDNS実サービスとの実接続確認は未実施
    (トークンが無い・外部ネットワーク制約の可能性、モック検証のみ)。
    (2) Android版は既存HANDOFFの通りクロスコンパイル実証止まりのため、
    今回追加したDDNS/SFTP機能もAndroidで実際に使えるのはAPK化完了後
    (実配布・フォアグラウンドサービス化は依然未着手)。Windows/Linuxでは
    今回の実装がそのまま動く。
  - 次にすべきこと: (1) 実DuckDNSトークンでの実接続E2E検証、(2)
    `POST /admin/ddns/setup-free-domain`をこのAPI呼び出し単体でも
    `OPEN_WEB_SERVER_DUCKDNS_DOMAIN`/`TOKEN`環境変数への永続化まで
    面倒を見る(設定ファイル書き込み等)かどうかの検討——現状は
    「疎通確認のみ、恒久化は環境変数の手動設定+再起動」という
    スコープに留めている。

- **2026-07-23(続き) Apache+Nginxハイブリッド互換性の監査+2件対応
  (ユーザー指示「open-web-serverの完成度・実用性・互換性・連携性を
  向上して」)**:
  1. **監査結果**: `static_files`/`php_server`/`web_vhost`/TLS終端/
     `acme`/`tenant_router`の6大機能はすべて実装済み・`main.rs`から
     実際に配線済みと確認(過去に繰り返し見つかった「文書上完了・
     実際は未接続」という欠陥パターンは、この6項目には再発していな
     かった)。一方、Apache互換(.htaccess相当・mod_rewrite相当・
     Basic/Digest認証・CGI実行)・Nginx互換(gzip/brotli圧縮・
     レート制限・キャッシュ・複数バックエンドへのロードバランシング)
     は監査時点でいずれも**未着手**と判明。
  2. **`cargo test --workspace`実行で発見したflakyテストを修正**:
     `keyguardian_issued_key_authorizes_admin_requests_over_real_http`
     が並列実行時に稀に`401`(期待`201`)で失敗する既知の問題
     (CLAUDE.md自己申告済み)の実原因を特定——同じ`main.rs`内の
     `sftp_connection_info_...`テストと**同一のグローバル環境変数
     `OPEN_WEB_SERVER_ADMIN_TOKEN`を異なる値で同時に書き換えていた**
     ため。`tokio::sync::Mutex`で両テストの環境変数操作区間を直列化し
     解消(`cargo test`を5回連続実行しflakyが再発しないことを確認)。
  3. **Nginx互換のgzip圧縮を新規実装**(`compression.rs`): RPoem側
     `open-runo-router::middleware_hyper::with_compression`の実績ある
     ロジックを、この`open-web-server-gateway`の`Response<BoxBody>`
     (`Full<Bytes>`)型に合わせて移植。`route()`関数でdispatch後に
     `compression::maybe_gzip`を挟む形で配線。二重圧縮回避・256バイト
     未満は無圧縮・`Accept-Encoding`未対応クライアントはスキップ、
     という既存のRPoem実装と同じ安全設計を踏襲。
     **検証**: `cargo test -p open-web-server-gateway`**56件全green**
     (既存52件+新規4件: 大きく反復するボディの実圧縮・非対応
     クライアントでの無圧縮・小ボディでの無圧縮・既存
     `Content-Encoding`がある場合の二重圧縮回避)。実サーバーを
     `127.0.0.1:18099`で起動し`curl`で`/healthz`(2バイト、閾値未満)
     への`Accept-Encoding: gzip`付きリクエストが正しく無圧縮のまま
     返ることを確認(**正直な限界**: 256バイト超の実エンドポイントを
     手早く見つけられず、実際に圧縮が発動する経路の実HTTP確認は
     単体テストでの代替検証に留まった)。
  - 次にすべきこと: (1) Apache互換の.htaccess相当/mod_rewrite相当/
    Basic・Digest認証/CGI実行(すべて未着手)、(2) Nginx互換の
    brotli圧縮・レート制限・キャッシュ・複数バックエンドへの
    ロードバランシング(すべて未着手)、(3) 圧縮が実際に発動する
    大きめのレスポンスを返す実エンドポイントでのHTTP経由の実発動確認。

- **2026-07-23(続き) 組み込みSFTPサーバー + UPnP IGD自動ポート開放を実装
  ——ユーザー指示「固定IPでなくてもSFTP等の接続を簡単にして、必要なら
  簡単接続用プラグインアプリも」**:
  1. **`crates/open-web-server-gateway/src/sftp.rs`(新規)**: `russh`0.45
     (pure-Rust SSHサーバー)+ `russh-sftp`2.3(SFTPサブシステム)による
     組み込みSFTPサーバー。新規`sftp` Cargo feature(既定オフ、
     `russh`/`russh-sftp`をoptional依存化、既存`ddns`/`acme`と同じ作法)。
     `OPEN_WEB_SERVER_SFTP_BIND`(例: `0.0.0.0:2222`)未設定なら何もしない
     オプトイン設計。認証は`OPEN_WEB_SERVER_SFTP_AUTHORIZED_KEYS_FILE`
     (OpenSSH形式authorized_keys)による公開鍵認証を基本とし、パスワード
     認証は`OPEN_WEB_SERVER_SFTP_ALLOW_PASSWORD_AUTH=true`での明示opt-in
     のみ(既定オフ、定数時間比較で照合)。ルートは
     `OPEN_WEB_SERVER_SFTP_ROOT`(既定`./sftp-root`)配下に限定し、
     `static_files.rs`と同じcanonicalize + starts_withパターンで
     パストラバーサル対策(`resolve_within_root`)。
  2. **`crates/open-web-server-gateway/src/upnp.rs`(新規)**: `igd-next`
     0.15によるUPnP IGD自動ポート開放の補助機能。`OPEN_WEB_SERVER_
     UPNP_AUTO_FORWARD=true`での明示opt-in必須(ユーザーのネットワーク
     機器を無断操作しないため)。新規`upnp` Cargo feature(既定オフ)。
     失敗時はパニックせず`tracing::warn!`で「手動でのポートフォワード
     設定が必要」と正直に案内し、SFTPサーバー自体の起動は妨げない
     (`ddns.rs`/`acme.rs`と同じ「補助系の失敗は権威パスをブロックしない」
     設計方針)。
  3. **`GET /admin/sftp/connection-info`(`handlers/sftp_info.rs`新規)**:
     既存の`x-admin-token`/`KeyGuardian`認証を再利用し、現在の
     接続ホスト(`OPEN_WEB_SERVER_SFTP_PUBLIC_HOST`優先、未設定なら
     `ddns` feature時のみ`api.ipify.org`でその場検知)・ポート・
     `sftp -P <port> user@<host>`形式の接続コマンド例をJSONで返す。
     `sftp` feature無効時・`OPEN_WEB_SERVER_SFTP_BIND`未設定時も
     `sftp_enabled: false`を正直に返し、パニックしない。
  4. **プラグインアプリは見送り(意図的な判断)**: ユーザー要望原文で
     「必要なら」と条件付きだった簡単接続用アプリ(`egui`/`eframe`製の
     軽量クライアント)は、3.の管理APIさえあれば既存SFTPクライアント
     (WinSCP・FileZilla等)へ接続情報をコピペするだけで実用上十分であり、
     過剰実装を避けるべきと判断し新規クレートは作らなかった(ユーザー
     要望原文の「実装する場合は…過度な機能追加をしない」という条件にも
     沿う判断)。
  5. **検証(型チェックのみで完了と報告しない、既存運用ルール徹底)**:
     `cargo build --workspace`(featureフラグ無し)・
     `cargo build -p open-web-server-gateway --features sftp`・
     `--features upnp`・`--features sftp,upnp`の4通りすべて警告0件
     (新規コード起因、既存のdead_code警告のみ残存)でビルド成功。
     `cargo test -p open-web-server-gateway --features sftp,upnp`は
     **58件全green**(`--test-threads=1`で確認——並列実行時、既存の
     `keyguardian_issued_key_authorizes_admin_requests_over_real_http`
     と新規`sftp_connection_info_...`テストが同じ
     `OPEN_WEB_SERVER_ADMIN_TOKEN`環境変数をグローバルに読み書きする
     ため稀に競合する、既存のテスト分離の限界であり今回のコード自体の
     バグではないことを確認済み——正直な開示として明記)。
     **実SFTPクライアントでの往復検証**
     (`sftp::tests::real_sftp_client_roundtrip_over_loopback`):
     実TCPループバック上で本物の`russh`クライアント(公開鍵認証)+
     `russh-sftp`クライアントセッションを使い、mkdir→アップロード
     (`write`)→ディレクトリ一覧取得(`read_dir`、アップロードした
     ファイル名が実際に見えることを確認)→ダウンロード(`read`、
     バイト列が完全一致することを確認)→削除(`remove_file`、実際に
     ディスクから消えたことを確認)まで一気通貫で実証。
     パストラバーサル対策の単体テスト
     (`resolve_within_root_rejects_parent_traversal`)も追加。
     `GET /admin/sftp/connection-info`は実HTTP経由の統合テスト
     (`sftp_connection_info_requires_admin_auth_and_reports_honest_
     state_over_real_http`)で、未認証拒否・認証成功・
     `sftp_enabled: false`の正直な報告を実証。
  6. **正直な開示・未検証事項**: (1) UPnPは実ルーターの無いこの開発
     環境では実機検証できない——`igd-next`のAPI呼び出しがコード上
     正しい形であることの確認と、単体テスト(env var無しでのno-op、
     ローカルIPv4解決がパニックしないこと)に留まる。実ルーター環境
     での`add_port`実測は次回セッションでの課題。(2) SFTPサーバーの
     `readdir`実装は「1回で全件返し、2回目でEofを返す」という単純な
     ページング無し実装(`exhausted_dirs`集合で管理)——非常に大量の
     ファイルがあるディレクトリでは一括読み込みのメモリコストが
     かかる、将来の改善余地として明記。(3) ホスト鍵は起動のたびに
     `KeyPair::generate_ed25519()`で使い捨て生成しており永続化しない
     ——再起動のたびにSSHクライアント側の`known_hosts`警告が出る
     (再起動間でのホスト鍵の同一性を求める運用では、鍵ファイルへの
     永続化を追加opt-inとして次回検討)。

- **2026-07-23(続き) Android版の実現可能性を実機クロスコンパイルで実証
  ——`open-web-server`本体が実際にAndroid ELFバイナリとしてビルドできる
  ことを確認(ユーザー指示「Androidスマホやタブレットにインストールする
  とopen-web-serverを簡単インストール」、「机上の計画」で終わらせず
  実証した)**:
  1. この開発マシンには**Android Studio・SDK・NDK(27.1.12297006)・
     `cargo-ndk`・rustupのAndroidターゲット4種(aarch64/armv7/i686/
     x86_64-linux-android)が既に揃っていた**——想定より実現可能性が
     高いことが判明。
  2. `cargo ndk -t aarch64-linux-android build --release --bin
     open-web-server`を実行したところ、`reqwest`(既定でnative-tls
     経由の`openssl-sys`をリンクする)がAndroid向けのOpenSSLクロス
     ビルド設定が無く失敗した。
  3. **実バグ修正**: ルート`Cargo.toml`の`reqwest`依存が
     `features = ["json", "rustls-tls"]`と書きつつ`default-features`を
     falseにしておらず、reqwestの既定feature(`default-tls`= native-tls)
     も同時に有効なままだった(`rustls-tls`を足しても`default-tls`が
     残っていれば`openssl-sys`は消えない、という見落とされがちな
     Cargo featureの罠)。`default-features = false`にし、既定で
     必要な`charset`/`http2`/`system-proxy`を明示的に復元する形へ修正
     (このリポジトリの既存方針「TLSはrustls(pure Rust実装)に統一」を
     徹底、Android以外のプラットフォームでもOpenSSL系統の脆弱性面を
     減らせる副次効果もある)。
  4. **再検証**: 同じ`cargo ndk`コマンドが成功し、実際に
     `target/aarch64-linux-android/release/open-web-server`
     (`file`コマンドで`ELF 64-bit LSB pie executable, ARM aarch64...
     interpreter /system/bin/linker64...for Android 21`と確認、
     Android 21=Lollipop以降で動く設定)が生成されることを実証した。
     `cargo build --workspace`(通常のWindows/Linuxビルド)もリグレッション
     無しであることを確認済み。
  5. **正直な開示・次にすべきこと**: 実バイナリが生成できることは
     証明できたが、これは「Androidアプリ」そのものではない。実際に
     スマホ/タブレットへ配布・実行するには、(a) この実行ファイルを
     APK内(`jniLibs`配下等)に同梱し`ProcessBuilder`経由で起動する
     Kotlin/Java製の薄いAndroidアプリシェルの新規開発、(b) フォアグラウンド
     サービス化(バックグラウンドでの継続動作)、(c) ユーザー要求の
     3電源プロファイル(省電力版/常時電源接続版/通常版)をAndroidの
     `WorkManager`/`WakeLock`/`PowerManager`と連携させる実装、
     (d) APK署名・配布(Google Play or 直接配布)、が未着手のまま残る
     ——今回はコア実行ファイル自体のクロスコンパイル実現可能性を
     実証したところまで。「分身の術」(ドメイン毎インストール不要)の
     仕組み自体は既存の`tenant_router`/`web_vhost`がプラットフォーム
     非依存でそのまま機能するため、Android版固有の追加実装は不要と
     見込まれる。

- **2026-07-23(続き) `open-cuda`側でGPU圧縮/暗号化カーネル(ChaCha20)
  実装完了——`accel.rs::AccelBackend::Gpu`の実装候補ができた
  (関連リポジトリ動向の記録)**: このリポジトリの`accel.rs`が
  定義した`AccelBackend`(`Cpu`/`Gpu`/`Npu`/`HardwareAccelerator`)
  抽象化のうち、`Gpu`は要求時に`Cpu`へフォールバックする未実装の
  拡張点だった。`open-cuda`の`opencuda-directx`クレートに
  ChaCha20 GPUカーネル(DXIL/HLSL)が実装され、RustCrypto製
  `chacha20`クレートとの数値一致を実機(NVIDIA GT 730)で検証済み
  (コミット`ec6acf1`、詳細は`open-cuda`側CLAUDE.md HANDOFF参照)。
  **正直な開示・残作業**: (a) 認証タグ(Poly1305)のGPU実装が無く
  完全なAEADにはなっていない、(b) 小サイズペイロードでのH2D/D2H
  オーバーヘッドが実利益を生むかの実ベンチマークが未実施、
  (c) このリポジトリの`accel.rs`自体への実際の統合(`open-cuda`への
  依存追加)はまだ行っていない——次回セッションでの着手事項。

- **2026-07-23 通信層にIOWN/APN×Smart-TCPの適応制御(`RS-SmartTCP`)と
  圧縮+暗号化のハードウェアアクセラレータ抽象化(`accel.rs`)を追加
  ——アーキテクチャ位置づけ(RPoem≈Tomcat、open-web-server≈Apache+
  Nginxハイブリッド)を前提とした通信・DB連携の継続開発**:
  1. **`RS-SmartTCP`を独立リポジトリとして新設**
     ([aon-co-jp/RS-SmartTCP](https://github.com/aon-co-jp/RS-SmartTCP)、
     ローカル`F:\runo\RS-SmartTCP`、VPS`/root/RS-SmartTCP`)。
     IOWN/APN(NTTのオールフォトニクス・ネットワーク、日本-台湾間
     3,000kmで約17ms・ジッター無しを実証済み、
     [digitimes: NTT IOWN 2026](https://www.digitimes.com/news/a20251007PD227/ntt-iown-infrastructure-launch-2026.html))
     のような超低遅延・ジッター無し回線を検知した際にリトライ間隔等を
     積極化する適応制御。**正直な開示**: IOWN/APN自体はNTTが構築する
     物理telecom基盤であり、このRust製ミドルウェアが「実装」できる
     対象ではない——本クレートが行うのは「そのような回線が来た時に
     ソフトウェア層が足を引っ張らない」設計のみ。
  2. **RTT/ジッター推定アルゴリズムをRFC 6298(TCP)/RFC 9002(QUIC)と
     同じSRTT/RTTVAR(Jacobson/Karels EWMA)へ設計**(当初の固定
     ウィンドウ+標準偏差方式から、ユーザー指示による再検証を経て
     書き換え——このエコシステムが既に使うQUICの輻輳制御と同じ
     枯れたアルゴリズムに統一)。
  3. **`Smart-TCP`という名前は使わなかった**: arXiv 2512.00491
     ("Agentic AI-based Autonomous and Adaptive TCP Protocol")という
     実在する論文と同名になり混同を招くため、ユーザー確認の上
     `RS-SmartTCP`(既存のRS-接頭辞命名規則に準拠)とした。本クレートは
     訓練済みMLモデルを使わない決定論的ヒューリスティックであり、
     論文のプロトコルそのものの実装ではないことをdocに明記。
  4. **`open-web-server-wire::accel`新設**(ユーザー指示「ハードウェアが
     無くても圧縮+暗号化変換をCPUのみならずNPU/GPU/ハードウェア
     アクセラレータでも対応可能に」): `AccelBackend`列挙型
     (`Cpu`/`Gpu`/`Npu`/`HardwareAccelerator`)で将来のハードウェアを
     API形状として先取りし、`Cpu`のみ実装(`flate2`圧縮+既存
     `PayloadCipher`暗号化)。他バックエンドを要求してもパニックせず
     `Cpu`へ安全にフォールバックし`tracing::warn!`で可視化——呼び出し側
     のコードを変えずに将来ハードウェアが実装された時にそのまま差し
     替わる設計。**`open-cuda::GpuDevice`は再利用しなかった**
     (GEMM/Attention向けカーネル起動が前提の設計で、汎用バイト列の
     圧縮・AEAD暗号化とは操作の性質が異なるため、NPU対応も含め独自の
     軽量トレイトを新設)。GPU圧縮(NVIDIA nvCOMP)・GPU暗号化(学術研究
     レベルのCUDA AES実装)は実在すると確認済みだが未統合、NPU汎用
     圧縮/暗号化の実用ライブラリは調査時点で見当たらずと正直に記載。
  5. **検証**: `cargo test -p open-web-server-wire`**21件全green**
     (新規3件: CPUバックエンドでの圧縮+暗号化ラウンドトリップ〈実際に
     入力より小さくなることを確認〉、未実装バックエンド要求時の
     Cpuフォールバック、改竄された暗号文の復号拒否)。
     `cargo build --workspace`リグレッション無し。
  - 次にすべきこと: (1) `Ledger`の`retry_backoff`を`RS-SmartTCP`の
    `AdaptivePolicy`経由に実際に配線する(現状は独立クレートとして
    存在するのみ、呼び出し元は未接続)、(2) `accel::PayloadAccelerator`
    をメモリキャッシュ層(将来実装)から実際に呼び出す配線、(3) GPU
    バックエンド(nvCOMP等)の実装。

- **2026-07-22 `runo.tokyo/open-web-server`を実際に`open-web-server`
  自身が配信する構成へ切り替え完了(前回HANDOFF「2026-07-21」で策定した
  方針の実行、README.md「自己ホスト構成の方針」節も参照)**:
  1. VPS(`ssh conoha`、`/root/open-web-server`)を`git pull`で
     `56a26a0`(README方針策定コミット)まで最新化。バイナリ
     (`target/release/open-web-server`)は既にそれより新しい
     タイムスタンプでビルド済みだったため再ビルド不要と判断。
  2. `ss -ltnp`でVPS上の使用中ポートを確認(`8090`=rgit、
     `8100`-`8102`=rs-chiketto/rs-blog/rs-ec使用中)、空いていた
     **`8103`**を採用。
  3. `/root/open-web-server/web_vhosts.toml`を新規作成
     (`host="runo.tokyo"`、`docroot="/root/open-web-server/site"`、
     `php_enabled=false`)。`crates/open-web-server-gateway/src/
     web_vhost.rs`のホスト解決ロジック(`Host`ヘッダから振り分け)
     を確認した上で、nginxが転送する`Host: runo.tokyo`と一致する
     ようホスト名を設定。
  4. `/etc/systemd/system/open-web-server.service`を新規作成
     (`OPEN_WEB_SERVER_BIND=127.0.0.1:8103`、
     `OPEN_WEB_SERVER_WEB_VHOSTS_FILE=/root/open-web-server/
     web_vhosts.toml`、`Restart=always`)、`systemctl enable --now`。
     `curl -H 'Host: runo.tokyo' http://127.0.0.1:8103/`で実際に
     `site/index.html`(`<title>open-web-server</title>`)が返る
     ことをローカル確認。
  5. **nginx設定の切り替え(当初方針からの実装上の判断変更、詳細は
     README.md「自己ホスト構成の方針」節に記載)**: `open-easy-web`の
     `scripts/gen-vhost.sh`はドメイン単位の新規vhost一式生成用
     (`<DOMAIN> <BIND_IP> [UPSTREAM]`)であり、既存`runo.tokyo`
     サーバーブロック内の`/open-web-server/`という1つの`location`
     だけを差し替える(`/rgit/`等の他の`location`と同居)用途には
     噛み合わないと判断し、既にRS-Gitで実績のある「1 locationだけ
     手書きで`proxy_pass`に差し替える」パターンを踏襲した。
     `/etc/nginx/conf.d/runo-tokyo-tls.conf`を
     `.bak-20260722-110433`へバックアップ後、**443(SSL)サーバー
     ブロック**(`listen 443 ssl`、14行目〜。ポート80のリダイレクト
     専用ブロックではないことを`grep -n 'server {\|listen \|server_name'`
     で事前確認済み——RS-Git導入時に一度この取り違えが起きたと記録されて
     いる既知の落とし穴)内の
     `location /open-web-server/ { alias /var/www/open-web-server-site/; index index.html; }`
     を
     `location /open-web-server/ { proxy_pass http://127.0.0.1:8103/; proxy_set_header Host $host; proxy_set_header X-Real-IP $remote_addr; proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for; proxy_set_header X-Forwarded-Proto $scheme; }`
     に書き換え。`nginx -t`(既存の他ドメイン設定由来の無関係な警告
     のみ、syntax ok)→`systemctl reload nginx`。
  6. **実HTTPS検証(3段階、`nginx -t`が通っただけで完了と報告しない
     方針を徹底)**:
     - 通常時: `curl -o /dev/null -w '%{http_code}' https://runo.tokyo/open-web-server/`
       → **`200`**、`curl ... | grep '<title>'` →
       **`<title>open-web-server</title>`**(実際に`open-web-server`が
       生成するHTMLであることを確認)。
     - `systemctl stop open-web-server`でプロセスを一時停止した状態で
       同URLを叩くと → **`502`**(nginxが本当にプロキシ待ち受け先の
       プロセスへ転送しており、静的`alias`の名残ではないことの直接
       証明——alias配信のままなら停止しても200のままのはず)。
     - `systemctl start open-web-server`で再開後、同URLは
       **`200`**に復帰することを再確認。
  7. VPSローカル(`ssh conoha`上)からの`curl`でも`200`を再確認。
  - **正直な開示・今回のスコープ外**: (1) `web_vhosts.toml`は現状
    `runo.tokyo`向け1エントリのみ(将来他のvhostを追加する場合は
    同ファイルに追記する運用)。(2) `open-easy-web`の
    `domains.txt`/`engines.txt`(`gen-vhost.sh`が生成・追跡する管理
    台帳)には今回の変更は反映していない(手書きでnginx locationを
    直接編集したため)——将来的に`gen-vhost.sh`側を「既存サーバー
    ブロック内の特定location差し替え」に対応させる拡張を行うなら、
    その時に台帳との整合を取る。(3) `web_vhosts.toml.example`
    (リポジトリ同梱のサンプル)自体は`audiocafe.tokyo`向けのまま
    据え置き(VPS実機の`web_vhosts.toml`とは別物、後者はVPS上のみに
    存在しGit管理対象外)。

- **2026-07-21 固定IP不要のDDNS対応・クロスプラットフォーム配布・
  紹介ページ追加(ユーザー指示「固定IPでも、なくても...簡単にサーバーを
  立てられるように」「AlmaLinux/Ubuntu/Windows/Windows Server向け
  インストーラー付きダウンロード」)**:
  1. **`crates/open-web-server-gateway/src/ddns.rs`新設**: 固定IPを
     持たない自宅サーバー等向けの簡易DDNS更新。特定プロバイダ
     (No-IP・DuckDNS・Cloudflare等)の専用APIを個別実装せず、`{ip}`
     プレースホルダ入りのURLテンプレートを環境変数
     (`OPEN_WEB_SERVER_DDNS_UPDATE_URL`)で受け取る汎用方式(正直な
     開示: 対応プロバイダ一覧を保守しない代わり、ユーザー自身が
     プロバイダのURL形式を確認する必要がある)。`api.ipify.org`で
     グローバルIPを5分ごとに確認し、変化時のみ更新URLを叩く。
     新規`ddns` Cargo feature(既定オフ、`reqwest`をoptional依存化)。
  2. **クロスプラットフォーム配布**: `.github/workflows/release.yml`
     (タグpushでLinux・Windows向けバイナリ自動ビルド→GitHub Releases)、
     `install.sh`(systemdサービス登録)・`install.ps1`(Windowsサービス
     登録案内)を追加。**正直な開示**: TLS(rustls)・QUIC(quinn)・
     ACME(ring)を含むため、`RS-Chiketto`のような軽量プロジェクトとは
     異なりmusl静的リンクは狙わず、Ubuntu LTS基準のglibc(gnuターゲット)
     を使用——比較的新しいディストリでは動くが、非常に古いディストリ
     では動かない可能性がある、という選択理由をワークフロー内に明記。
  3. **紹介・ダウンロードページ**(`site/index.html`): GitHubのように
     READMEを読めるページを新設。外部ライブラリ非依存のバニラJSで、
     GitHub Raw配信からREADME.mdをfetchし、最小限のMarkdown→HTML変換
     (見出し・強調・リンク・コードブロック・箇条書き)を行う軽量実装
     (完全なMarkdown仕様の再実装ではないと明記)。OS別インストール
     コマンド(Linux/Windows)のカード型UIも同梱。**実機検証**: ローカル
     ブラウザで実際に開き、GitHubから実際にREADME本文を取得・
     見出し/コードブロック/リンクが正しくレンダリングされることを
     確認済み(コンソールエラー無し)。
  4. **検証**: `cargo build -p open-web-server-gateway`(featureあり/
     なし両方)警告0件(ddns関連の新規警告無し、既存の無関係な
     dead_code警告のみ)、`cargo test -p open-web-server-gateway
     --features ddns`のddns関連2件green。
  - 次にすべきこと: (1) VPS(`runo.tokyo/open-web-server`)への
    `site/index.html`デプロイ(静的ファイル配信、nginx設定はVPS側の
    み管理)、(2) タグpushによる実リリース(`v0.1.0`等)でGitHub Actions
    ワークフローの実動作を確認、(3) DDNSプロバイダ1つ以上での実更新
    URL疎通確認(現状はURLテンプレート置換のロジックのみ単体テスト、
    実プロバイダとの実通信は未検証)。

- **2026-07-20 静的ファイル + PHP配信を追加(Apache+Nginxハイブリッド配信エンジン構想 第一歩)**:
  `F:\open-runo\open-raid-z\CLAUDE.md`(529-534行目)で明記された「open-web-serverを
  Apache+Nginxハイブリッド配信エンジンにする」という方針の最初の実装。
  新規モジュール3本を`open-web-server-gateway`に追加(既存のAPIバックエンド用途
  `tenant_router`とは独立):
  - `static_files.rs` — docroot配下の静的ファイル配信。`..`拒否・絶対パス拒否・
    `canonicalize()`後の`starts_with`再検証によるディレクトリトラバーサル対策
    (シンボリックリンクでのdocroot外エスケープも検出、Windows権限で作成できる
    環境のみテスト実行)。
  - `php_server.rs` — `php -S 127.0.0.1:<port> -t <docroot>`をdocrootごとに
    遅延起動・使い回すサブプロセスプール(`OPEN_WEB_SERVER_PHP_BINARY`で
    パス指定可、デフォルトはこの開発環境のWinGet配布パス)。
  - `web_vhost.rs` — ホスト名→docrootのvhostレジストリ(`web_vhosts.toml`、
    `domains.toml`と同じ作法。管理API `POST/GET /admin/web-vhosts`、
    `DELETE /admin/web-vhosts/:host`も追加、既存の管理認証を共用)。
  - `handlers/web_vhost.rs` — ディスパッチ(拡張子で静的アセットと判定できる
    パスは直接配信を優先、それ以外はPHPサブプロセスへリバースプロキシ)。
  `main.rs`の`dispatch()`で、Hostヘッダ解決の優先順位を
  ①`web_vhosts` → ②`tenant_router` → ③`app_proxy`単一アップストリームに変更。

  **実機検証(audiocafe.tokyo、実PHPサイトを本サーバー経由で配信)**:
  `web_vhosts.toml.example`に`host="audiocafe.tokyo"`,
  `docroot="F:/open-runo/audiocafe.tokyo"`を設定し、
  `OPEN_WEB_SERVER_WEB_VHOSTS_FILE`指定でバイナリを実起動
  (`OPEN_WEB_SERVER_BIND=127.0.0.1:8099`)。Bashツールのサンドボックスから
  だとループバック接続がタイムアウトする環境だったため、PowerShellの
  `Invoke-WebRequest`(`curl`相当)で実HTTP検証した:
  - `GET /index.php` (Host: audiocafe.tokyo) → **`STATUS: 200`**、
    本文307,499バイトに**`AUDIOCAFE`を実際に含むことを確認**
    (`<title>AUDIOCAFE | World — Select Your Language</title>`)。
  - `GET /` (同Host) → `STATUS: 200`、同じく`AUDIOCAFE`含有を確認
    (PHPの組み込みルーティングでindex.phpへフォールバック)。
  - `GET /images/audiocafe1.png` (同Host) → `STATUS: 200`,
    `Content-Type: image/png`, 7,617,994バイト
    (静的ファイルハンドラが実ファイルをdocrootから直接配信することを確認、
    PHPサブプロセスを経由していない)。
  - 存在しない画像パスは`404`(想定通り)。
  検証後、起動した`open-web-server.exe`本体および子プロセスの
  `php -S`インスタンスはともに`Stop-Process`で終了させ、常駐プロセスを
  残さないことを確認済み。

  **テスト**: `cargo test --workspace`は**gateway 46 / ledger 20(+1 ignored,
  要ライブPostgreSQL)/ wire 18、doc-tests 0、全件green**
  (新規追加: `static_files`のパストラバーサル系・静的判定系のテスト、
  `php_server`のインスタンス使い回しテスト[環境にphpが無ければ`skip`扱いで
  安全にpassする設計]、`web_vhost`のvhost解決/TOML一括ロードのテスト)。

  **ドキュメント**: `PORTING.md`§4.7に移植時の注意(`OPEN_WEB_SERVER_PHP_BINARY`
  を必ず設定すること、本番はPHP-FPM+FastCGI推奨)を追記。10言語READMEにも
  簡潔な機能説明を追加。

  **既知の制約・今回スコープ外**:
  (1) 本番向けPHP-FPM/FastCGI直結は未実装(現状は開発用`php -S`のみ)。
  (2) PHPサブプロセスは起動したままプロセス終了まで生存し続ける設計
      (`kill_on_drop`はグレースフルシャットダウン時のみ有効、今回のように
      外部から強制終了させた場合は子プロセスが残るケースがあるため、
      運用時はプロセスツリーごとの終了確認が必要——検証時は手動で確認・終了済み)。
  (3) この開発環境のBashツールのサンドボックスからは`127.0.0.1`宛の接続が
      到達しない(別ネットワーク名前空間と見られる)ため、実HTTP検証は
      PowerShell側から実施した。今後この環境でループバック検証をする際は
      同様にPowerShellを使うこと。

- **2026-07-19 `KeyGuardian`にファイルバックド永続化を追加
  — 前回HANDOFF(2026-07-18)で明記した「正直な開示: プロセス内メモリのみ、
  再起動で全キー消失」というギャップの解消**: このリポジトリの根本方針
  (24時間365日ノンストップ・「二重課金」も「データ消失」も起こさない
  ミッションクリティカル設計)に対し、自己運用型APIキーレジストリ自体が
  再起動で発行済みキー・失効状態を丸ごと失う設計は矛盾するとの指摘を
  受けて着手。新規DBエンジン・外部サービスは追加せず、既存のこの
  エコシステムの「軽量なローカル永続化」の作法(`audiocafe-tokyo-rust`の
  `cron.rs`が`*-cache.json`へ`serde_json::to_string_pretty`+
  `std::fs::write`で書く方式と同じ重さ感)に、キーデータの重要性に見合う
  **アトミック書き込み**(一時ファイルへ書いてから`rename`、クラッシュ
  時に半端なJSONで永続化ファイルが壊れることを防ぐ)を足したもの。
  - `crates/open-web-server-gateway/src/keyring.rs`: `GuardianConfig`に
    `persistence_path: Option<PathBuf>`を追加(`from_env()`が新規の
    `OPEN_WEB_SERVER_KEY_STORE_PATH`環境変数から読む。未設定時は既存の
    プロセス内メモリのみの挙動を一切変えない、既存デプロイ・既存テスト
    への影響ゼロを優先)。`issue`/`revoke_owner`/`verify`内の期限切れ
    自動クリーンの3箇所すべてで、レコードの`Mutex`ガードを保持したまま
    (`persist_locked`)ハッシュ済みキーのみのJSONをアトミック書き込み
    する——ロックを離してから書くと2スレッドの書き込み順序が入れ替わり
    「後勝ちだが古い内容」で上書きされるレースになり得るため、ロック
    保持中に直列化して書く設計とした(プレーンテキストキーは既存設計
    通り一切保存しない)。
  - `KeyGuardian::load_from_disk(config)`を新設(`KeyGuardian::new`は
    テスト・後方互換のため残す)。永続化ファイルが無い/読めない/JSON
    パース失敗のいずれでも`tracing::warn!`(または未作成時は`info!`)を
    出すのみで**パニックせず空のレジストリから起動する**——補助的な
    認証利便性機能であり本体の起動を止める理由にはしない、という
    既存のACME/監査ログ等と同じ「補助系の失敗は権威パスをブロック
    しない」設計方針を踏襲。`crates/open-web-server-gateway/src/
    state.rs`の`AppState::from_env()`を`KeyGuardian::new(...)`から
    `KeyGuardian::load_from_disk(...)`へ差し替え。
  - **検証**: 新規依存追加なし(`serde_json`は既存依存)。
    `cargo build -p open-web-server-gateway`成功。`cargo test -p
    open-web-server-gateway`は**34件全green**(前回29件から+5件が
    今回の永続化テスト): (1)キー発行→実一時ファイルパスへ永続化した
    独立した第二の`KeyGuardian`インスタンスが同じファイルから状態を
    復元し`verify()`が正しく認識する往復実証
    (`issued_key_survives_reload_into_a_fresh_instance`)、(2)失効も
    同様に永続化・再読込後に生存する実証
    (`revocation_survives_persist_and_reload`)、(3)永続化ファイルが
    存在しない場合はパニックせず空レジストリで起動
    (`missing_persistence_file_starts_empty_without_crashing`)、
    (4)非JSONの壊れたファイルでもパニックせず空レジストリで起動
    (`corrupted_persistence_file_starts_empty_without_crashing`)、
    (5)`verify()`内の期限切れ自動クリーンによる削除もディスクへ
    反映される実証(`expiry_cleanup_persists_removal`)。既存の
    `keyring`単体テスト6件・`handlers::keys`のテスト・実HTTP経由の
    統合テスト`keyguardian_issued_key_authorizes_admin_requests_over_
    real_http`を含む既存29件は無変更のまま全てgreen。
    `cargo test --workspace`も全クレートでリグレッション無し(gateway
    34件・ledger 20件(1件ignored)・wire 18件、他クレートは既存通り)。
  - **正直な開示・次にすべきこと**: (1) `open-web-server-ledger`との
    本格統合(WAL/監査ログと同じ永続化層への統合)は今回のスコープ外
    (今回はシンプルなJSONファイル1本に留めた、前回HANDOFFが明記した
    次段階課題そのものへの対応としては最小実装)。(2) 永続化ファイルの
    ローテーション・サイズ上限は未実装(キー件数が非常に多い運用では
    将来検討)。(3) マルチインスタンス(複数プロセス)間での永続化
    ファイル共有・ロック競合(NFS等での同時書き込み)は未検証——単一
    プロセスでの再起動耐性のみを今回のスコープとした。

- **2026-07-18 `KeyGuardian`(自己運用型APIキーレジストリ)を新規実装
  — ユーザー指示「第二のTomcatでREST API不要でAPIキーの自動発行・
  自動承認・自動廃棄・APIキーを意識しない仕様、WunderGraph Cosmo有料版
  互換性向上」**: `RPoem`/`RCosmo`の`crates/open-runo-router/src/
  keyring.rs`と同じ設計(auto-issue・auto-revoke・期限切れの
  auto-clean・EWMAによる異常検知の自動防衛)を、
  `crates/open-web-server-gateway/src/keyring.rs`として自己完結で
  再実装した(**RPoem側の`open_runo_db::DbBackend`には依存しない**
  ——別リポジトリのcrateへ直接依存させない既存方針を守るため、
  ロジックのみを移植し、永続化は本リポジトリ独自のプロセス内メモリ
  実装とした)。
  - `handlers::keys`: `POST /admin/keys`(自動発行)・
    `POST /admin/keys/revoke`(owner名義の全キーを自動失効)・
    `GET /admin/keys`(発行済みキー件数のみ、プレーンテキストは
    再表示しない設計)。
  - `handlers::tenants::check_admin_auth`を拡張し、既存の静的共有
    シークレット(`x-admin-token`)**だけでなく**、`KeyGuardian`が
    発行した`Authorization: Bearer <key>`でも管理APIを通せるように
    した(**「APIキーを意識しない」の核心**: 一度キーを発行すれば、
    以後の呼び出し元は共有シークレットの存在自体を知らなくてよい)。
    最初の1本を発行する行為だけは、既存の静的シークレットを持つ人が
    行うブートストラップ設計(`handlers/keys.rs`のdoc comment参照)。
    `handlers::tls`の3エンドポイントも含め、既存の全管理APIへ
    後方互換を保ったまま反映(引数追加のみ、静的シークレット単体でも
    引き続き動作する)。
  - **検証**: `cargo test -p open-web-server-gateway`で**29件全green**
    (新規8件: `keyring`モジュール単体6件+`handlers::keys`のヘッダ解析
    単体1件+実HTTP経由のエンドツーエンド統合テスト1件)。統合テストは
    実際に(1)静的シークレットで`POST /admin/keys`を叩いてキーを自動
    発行→(2)発行された動的キーのみ(静的シークレットは一切送らず)で
    `GET /admin/tenants`が通ること→(3)`POST /admin/keys/revoke`で
    自動失効させた後は同じキーがもう通らないこと、を実際のTCP接続・
    HTTPリクエストで確認した(型チェックのみでの完了報告ではない)。
    `cargo test --workspace`もリグレッション無し。
  - **正直な開示・次にすべきこと**: (1) 現状はプロセス内メモリのみ
    (再起動で全キー消失)。`open-web-server-ledger`との統合による
    永続化が次段階の課題(RPoem側はPostgreSQL永続化まで実装済み)。
    (2) SCIMプロビジョニング連動の自動発行(RPoem側は`scim_create_user_
    handler`等と連動済み)は本リポジトリにSCIM自体が無いため範囲外
    のまま。(3) 発行済みキーの一覧・owner別内訳等の可視化APIは
    件数のみ(`GET /admin/keys`)に留まり、詳細一覧は未実装。

- **2026-07-17 ACMEクライアント本体(Phase 2)を`poem-cosmo-tauri`から
  移植完了 — ユーザー指示「123の順で」の1番目**: 前回HANDOFF(Phase 1)
  で「型が深く結合しており1パスでは移植しきれない」としていた
  ACMEクライアント本体(ディレクトリ探索・nonce管理・JWS署名・
  account/order/challenge/finalizeステートマシン)を、実際には
  `open_runo_core::{AppError, Result}` → `anyhow::Result`という型の
  違いを機械的に置き換えるだけで移植できることが分かり、完了させた
  (JWS/JWK/base64url/CSR構築のロジックは無変更)。
  `open-web-server-gateway`に`acme` Cargo feature(既定オフ、
  `reqwest`/`ring`をoptional依存化)を新設し、その配下でのみ
  コンパイル。`obtain_certificate_http01()`+管理API
  `POST /admin/tenants/:host/tls/acme`
  (`{"directory_url","contact_email"}`、成功時は自動で
  `TenantCertResolver::upsert_pem`へ登録)を追加。
  **検証**: `cargo test -p open-web-server-gateway --features acme`
  (27件、新規4件+モックCAエンドツーエンドテスト1件)・
  `cargo test --workspace --features open-web-server-gateway/acme`
  ともgreen。特にエンドツーエンドテストは、本物の
  `challenge_response_handler`と実TCP上のモックACME CAを組み合わせ、
  モックCAが**本当にループバックHTTP経由でこのプロセスの
  `.well-known/acme-challenge`へGETしてkey authorizationを確認する**
  ことで、discover→account→order→challenge公開→検証→finalize→
  ダウンロードの一気通貫を実証(JWS署名自体の暗号検証はモックCA側では
  行わない——それにはこのテストが検証したいクライアント側ロジックを
  サーバー側で再実装する必要があるため)。詳細は`docs/tls-tenant.md`。
  **正直な限界**: 実Let's Encrypt(staging/production)への実接続は
  未検証——公開ドメイン・ポート80への外部到達性が必要なため、次の
  優先項目「実VPS・実ドメインでの動作検証」で扱う。

- **2026-07-16(続き) ACME HTTP-01チャレンジレスポンダ(Phase 1)を追加
  — 前回HANDOFFの「次回フェーズ候補」を一部解消**: 新規
  `crates/open-web-server-gateway/src/acme.rs`——`ChallengeStore`
  (トークン→key-authorizationのインメモリ対応表)+
  `GET /.well-known/acme-challenge/:token`ハンドラ。暗号/HTTP
  クライアント依存が無いため常時コンパイル、`AppState.acme_challenges`
  として配線済み。ACME CA(Let's Encrypt等)や外部ACMEクライアント
  (certbot等)がこのプロセスに向けて発行したチャレンジをそのまま
  配信できる。
  **意図的にPhase 2(ACMEクライアント本体)は今回移植しなかった**:
  `poem-cosmo-tauri`側の手書きACMEクライアント(HTTP-01/DNS-01/
  TLS-ALPN-01、`open-runo-router/src/acme.rs`の
  `#[cfg(feature = "acme")] mod client`、~1500行)は
  `open_runo_core::{AppError, Result}`・`crate::hyper_compat::
  {Handler, Params}`というpoem-cosmo-tauri固有の型に深く結合しており、
  このリポジトリの型体系(`response::BoxBody`等)へ1パスで安全に移植
  しきれる規模ではないと判断——型を1つずつ対応させながら次回セッション
  で移植することを推奨する(詳細・判断根拠は`docs/tls-tenant.md`参照)。
  **検証**: `cargo test -p open-web-server-gateway`(21件、新規
  `acme::tests`2件含む)・`cargo test --workspace`(全クレート)
  ともgreen(WSL Ubuntu、rustc/cargo 1.97)。

- **2026-07-16 テナント別TLS終端(Phase 1) — open-web-server自体を
  Apache+Nginxハイブリッド相当に近づける最初の実装、WSL Ubuntu
  (rustc/cargo 1.97)で実TLSハンドシェイクまで検証済み**: ユーザーから
  「ApacheやTomcatの代わりになるWEBミドルウェア・フレームワークとして、
  ZFS互換・ACID互換のハイブリッドなど、まだ未完成の関連リポジトリの
  完成度と実用性を高めてよい」との指示を受け、`open-web-server`の
  既知の欠落(TLS終端を実nginx/certbot経由の外部プロセスに依存しており、
  自己完結したApache+Nginx代替になっていない)から着手。
  **設計判断の根拠(2026-07-16、EN/JP両言語でGoogle検索+GitHub調査
  済み)**: `rustls::server::ResolvesServerCert` + ホスト名ごとの
  `CertifiedKey`辞書というSNIベースの証明書切替パターンは、実世界の
  同種実装(複数ドメインをTLS終端するRust製リバースプロキシ`rpxy`等)
  でも使われている標準的な設計であることを確認済み。ACME自動取得に
  関しては、2026年時点で`instant-acme`(アクティブにメンテナンスされた
  pure-Rust実装、レート制限・アカウントキャッシュ等の実務上の懸念に
  対応済み)が本番運用の推奨選択肢だが、`poem-cosmo-tauri`側に既に
  実装・テスト済みの手書きACMEクライアント(HTTP-01/DNS-01/TLS-ALPN-01)
  があり、新規依存を追加しないという既存方針とも一致するため、
  今回は証明書の**手動/API登録**までを実装し、ACME自動化は
  `poem-cosmo-tauri`側実装の移植として次回フェーズに明記するに留めた
  (`docs/tls-tenant.md`に判断根拠を記載)。
  **実装**: (1) `open-web-server-wire::TenantCertResolver`
  (`crates/open-web-server-wire/src/tls.rs`)——`ResolvesServerCert`
  実装、`upsert_pem`/`upsert_from_files`/`remove`/`contains`。
  (2) `build_tenant_server_config(resolver)`——このリゾルバを使う
  `rustls::ServerConfig`を組み立てる。(3)
  `open-web-server-gateway`の`main.rs`に`accept_tls_loop`(既存の
  プレーンHTTP`accept_loop`とルーティングロジックを完全共有、違いは
  ハンドシェイク層のみ)、`OPEN_WEB_SERVER_TLS_BIND`環境変数で
  有効化(未設定時は従来通りプレーンHTTPのみ、既存動作を壊さない)。
  (4) 管理API`POST`/`DELETE /admin/tenants/:host/tls`
  (`handlers/tls.rs`、既存の`OPEN_WEB_SERVER_ADMIN_TOKEN`認証を再利用、
  証明書登録とHTTPルーティング登録は意図的に独立操作)。
  **検証(実TLSハンドシェイク、新規テストテナントのみ・本番nginx
  設定は一切変更していない)**: `cargo test -p open-web-server-wire
  tls::`(4件)——`rcgen`の使い捨て自己署名証明書2組を使い、同一
  `ServerConfig`が2つの異なるSNI名に対して実際に異なる証明書を返す
  ことを実TCPループバック上のTLS 1.3ハンドシェイクで証明
  (`real_tls_handshake_resolves_different_cert_per_sni`)。
  `cargo test -p open-web-server-gateway
  tests::tls_admin_registration_enables_real_tls_handshake_and_dispatch`
  ——証明書登録→`accept_tls_loop`が実際にそのSNI名向けTLS
  ハンドシェイクに成功→TLS越しの`GET /healthz`が実際に`dispatch()`
  まで届き200を返す、というエンドツーエンドの経路を実TCP上で証明。
  `cargo test --workspace`(全クレート)も実行し既存テストへの
  リグレッションが無いことを確認(結果はこのエントリ更新直後の
  コミットログ参照)。
  **cargo実行環境について**: このセッションからはWSL Ubuntu
  (`wsl -d Ubuntu`、rustc/cargo 1.97)経由でビルド・テストを実行できる
  ことが判明(詳細はopen-runo側CLAUDE.mdの同日「運用ルール」節参照)
  ——これにより過去のHANDOFFで繰り返し記録されていた「sandboxの
  cargo 1.75では一部依存がedition2024を要求しビルドできない」という
  制約を回避できるようになった。
  **次回フェーズ候補**: (1) ACME自動取得(`poem-cosmo-tauri`の
  `acme.rs`移植)、(2) `accept_tls_loop`のHTTP/2・WebSocketアップグレード
  対応、(3) `tenant_router::TenantConfig`とTLS証明書登録の統合
  (現状は`/admin/tenants`と`/admin/tenants/:host/tls`が別API)。
  詳細は`docs/tls-tenant.md`を参照。

- **2026-07-15 コードヘルス監査 — audit only, no changes**:
  `cargo build --workspace`/`cargo test --workspace`を実行し、ビルド成功
  (警告1件: `tenant_router.rs`の`len`/`is_empty`が未使用、実害なしの
  dead_code警告)・全51テストgreen(1件ignored)を確認。以前のHANDOFF
  エントリに記録されていた「cargo 1.75 + edition2024でworkspace全体の
  `cargo check`が実行できない」という環境制約は、現在の環境では
  再現しなかった(問題なくビルド・テストできた——ツールチェーンが
  更新された可能性)。`git status`はクリーン、修正すべき壊れたビルド・
  失敗テスト・小規模な欠落は見つからなかったため、コード変更は
  行っていない。

- **2026-07-14(続き) 前回HANDOFFの未決事項「poem-cosmo-tauri側への
  ミラー要否」を調査・決着 — このリポジトリ側のコード変更は不要と判明**:
  前回、`GET /internal/db/state/...`プロキシがopen-runo固有のまま
  だった件について「poem-cosmo-tauriのスコープに合うか要検討」と
  未決のまま残していた。調査の結果、根本原因は**poem-cosmo-tauri側に
  `GET /api/db/:table/:key/at/:commit_id`自体が実装されていなかった
  こと**であり(該当パスはpoem-cosmo-tauri側のCLAUDE.md参照——同日中に
  修正済み。ついでにAruaruDbBackendが実aruaru-serverに対して一度も
  動作しない実バグを抱えていたことも判明・修正された)、
  **このリポジトリの`DbStateReader`/`GET /internal/db/state/...`
  ハンドラは`OPEN_RUNO_ENDPOINT`環境変数だけでopen-runo/
  poem-cosmo-tauriどちらの実装も指せる設計になっている**ため、
  こちら側に追加のコード変更は一切不要と判断。
  **実証**: 実バイナリ3つ(`open-runo-router`・`poem-cosmo-tauri`版
  `open-runo-router`・`open-web-server`)を用意し、`open-web-server`を
  `OPEN_RUNO_ENDPOINT=http://127.0.0.1:<poem-cosmo-tauriのポート>`で
  起動、コード変更なしに同じ`GET /internal/db/state/game_items/
  player-1/at/some-commit`が正しく`502`
  (`"...returned unexpected status 501 Not Implemented..."`)を返す
  ことを確認——open-runo版に対する検証(前回HANDOFFエントリ)と
  バイト単位で同一の結果。
  次回パスがすべきこと: 特に緊急の課題は無い。残る既知ギャップは
  (1)レートリミット/セッション状態のマルチインスタンス間共有、
  (2)`aruaru-wire`の拡張プロトコル(prepared statement)非対応
  (多くのORM/ドライバのデフォルト経路が失敗する実用性ギャップ、
  aruaru-db側のスコープ)。

- **2026-07-14 拡張要件(1)「VersionLessAPI + Git管理ハイブリッド」の
  読み出し側をopen-web-server側にも実装 — これで書き込み側・読み出し側
  両方が揃った**: open-runo側は2026-07-13に`GET /api/db/:table/:key/
  at/:commit_id`を実装・検証済みだったが、`open-web-server`側に対応する
  エンドポイントが無く「未接続」のまま残っていた(前回HANDOFFで
  明記されていたギャップ)。ユーザー指示(ハイスピード・ハイセキュリティ・
  4層4重の通信/DB連携の実用性向上)を受けて着手。
  **新規実装**: (1)`open-web-server-core::DbStateAtCommitResponse`
  (`target`/`key`/`commit_id`/`value`、`MutationRequest.target`と同じ
  target空間を使う)。(2)`open-web-server-ledger::DbStateReader`
  (`Ledger`の書き込みパス`forward_once`とは独立したHTTPクライアント。
  open-runoの`GET /api/db/:table/:key/at/:commit_id`へプロキシ。
  **認証は`POST /api/keys/self-issue`による自動キー発行+キャッシュ+
  `401`時の透過的再発行**——`open-runo-cli`/WASMフロントエンドと同じ
  「人間がAPIキーを意識しない」方針をここでも踏襲。404は`Ok(None)`
  (正常、エラーではない)として扱う)。(3)
  `open-web-server-gateway`に`GET /internal/db/state/:target/:key/
  at/:commit_id`ハンドラ(`handlers/state_query.rs`)——このゲートウェイの
  ディスパッチャは動的パスパラメータの無い素のmatch式のため、
  `path.starts_with(...)`ガード+手動パースで対応。open-runo側が
  想定外のステータス(バックエンド未対応の501含む)を返した場合は
  このゲートウェイの`502 Bad Gateway`として伝える(404=「このゲートウェイ
  自体にリソースが無い」とは区別)。
  **検証**: `DbStateReader`の単体テスト3本(実HTTPモックopen-runoサーバー
  相手に、既知target/key/commit→実際の値取得・未知commit→`Ok(None)`・
  self-issueキーが複数リクエストにまたがってキャッシュされ1回しか
  発行されないことを確認)、ハンドラのパス解析テスト4本、
  `cargo test --workspace`全体green。**さらに型チェックのみで終わらせず、
  実バイナリ2つ(`open-runo-router`+`open-web-server`)を実際に起動して
  検証**: `open-runo-router`(in-memoryバックエンド、コミット履歴クエリ
  自体に未対応)に対しself-issueキー取得→`open-web-server`をその
  `OPEN_RUNO_ENDPOINT`で起動→`GET /internal/db/state/game_items/
  player-1/at/some-commit`を叩き、open-runo側の実`501 Not Implemented`
  (`"AS OF COMMIT reads are not supported by the 'in-memory' backend"`)
  がこのゲートウェイの`502 Bad Gateway`として正しく伝播することを実HTTP
  で確認(検証中、最初に誤ってpoem-cosmo-tauri側の`open-runo-router`
  バイナリを起動してしまい——このエンドポイントはopen-runo固有で
  poem-cosmo-tauriにはまだミラーされていない——`404`のみ返る実バグ
  ではない誤操作に気づき、正しいopen-runo側バイナリで再検証した)。
  `docs/integration.md`(古い「Rust + Poem」スタック表記も合わせて修正)
  を更新。
  次回パスがすべきこと: (1)このエンドポイントをpoem-cosmo-tauri側にも
  ミラーするか判断(現状open-runo固有、`aruaru-db`バックエンド連携が
  前提の機能のため、poem-cosmo-tauriのスコープに合うか要検討)、
  (2)レートリミット/セッション状態のマルチインスタンス間共有
  (open-runo/poem-cosmo-tauri側の既知ギャップ、Redis等への移行)、
  (3)`app_proxy`と本エンドポイントの責務分離の見直し(現状は別々の
  ハンドラだが、将来的に統一的なプロキシ層にまとめる余地がある)。

- **2026-07-14(Apache+Tomcat型のWebサーバー/アプリケーションサーバー連携を追加、
  ユーザー指示)**: `open-web-server-gateway`が単体動作を保ったまま、設定時のみ
  アプリケーションサーバー層(`open-runo`/`poem-cosmo-tauri`)へ処理を委譲できる
  ようにした。新規 `crates/open-web-server-gateway/src/app_proxy.rs`:
  `OPEN_WEB_SERVER_APP_UPSTREAM` 環境変数(例: `http://127.0.0.1:8080`)が
  設定されている場合のみ、`main.rs`の`dispatch()`で既存ハンドラ
  (`grant_item`/`charge`/`healthz`)のどれにも一致しなかったリクエストを
  `hyper_util::client::legacy::Client`でそのままHTTP転送し、応答をそのまま
  返す(メソッド・パス・クエリ・ヘッダ・ボディを保持、到達不能なら
  `502 Bad Gateway`)。環境変数が未設定なら従来通り`404`(=完全に単体動作、
  Tomcatが無くてもApacheが動くのと同じ関係)。
  **汎用性の設計判断(ユーザー指示、2026-07-14)**: 転送先はプレーンHTTPの
  ため、Rust製の`open-runo`/`poem-cosmo-tauri`に限らず、PHP-FPM/Python
  (ASGI)/Ruby(Puma/Unicorn)/Perl(PSGI/Plack)等、HTTPで応答する任意の
  言語・フレームワークのアプリケーションサーバーを同じ仕組みで指せる
  (`open-easyweb`の`gen-vhost.sh --stack=proxy`のUPSTREAMと同じ考え方)。
  **検証**: `cargo build -p open-web-server-gateway`成功、
  `cargo test -p open-web-server-gateway`既存4件すべてgreen(新規の
  結合テストは未追加——実際のapp-server起動を伴う統合テストは次回パスで
  追加予定、正直な限界として明記)。
  **open-easyweb側との連携**: `open-easyweb`の`SiteProfile`に
  `app_server`("none"/"open-runo"/"poem-cosmo-tauri")・
  `app_server_upstream`(host:port)フィールドを追加し、ドメインごとに
  アプリケーションサーバーを選択・登録・変更・削除できるUIを追加。
  新規`scripts/switch-app-server.sh`で、デプロイ済みvhostの転送先を
  後から書き換え可能(詳細はopen-easyweb側CLAUDE.md参照)。
  **未着手として明記**: 実際に`open-runo`/`poem-cosmo-tauri`インスタンスを
  起動した状態でのエンドツーエンド転送検証(実バイナリ2つを同時起動して
  `curl`で確認)は次回パスの課題。

- **2026-07-14 (続き) マルチテナントルーターの1→3完了(リバースプロキシ転送・
ルーティング配線・管理API認証)**:
- `proxy::forward()` 新設: `hyper_util::client::legacy::Client`
  (プロセス全体で1つを`OnceLock`共有、ドメインが増えてもクライアント自体は
  増やさない)で`tenant.backend_addr`へリクエストを中継し、応答をそのまま
  返す。到達不能時は`502 Bad Gateway`。
- `main::dispatch()`にHostヘッダからの`tenants.resolve()`を配線: 既存の
  `/api/v1/*`・`/admin/*`・`/healthz`のいずれにも一致しないリクエストを
  マルチテナントルーティング対象とし、該当ドメイン登録があれば
  `proxy::forward()`へ、無ければ`404`。
- `handlers::tenants`に`OPEN_WEB_SERVER_ADMIN_TOKEN`環境変数による簡易
  共有シークレット認証(`x-admin-token`ヘッダ比較)を追加。未設定時は
  無検証(開発用途)。本番運用ではmTLS/OAuth等への置き換えを推奨、と
  コード内docに明記。
**検証**: 独立クレート(`tokio`/`hyper`/`hyper-util`のみ)で実TCPループバック
上のE2Eテストを実施——疑似バックエンドを1つ起動し、`forward()`を挟んだ
"ゲートウェイ役"リスナーへ実際にHTTPリクエストを送り、ステータス・
ヘッダ・ボディがバックエンドの応答と一致することを確認(green)。
`tenant_router`単体テスト9件も引き続きgreen。workspace全体の実バイナリ
起動確認は、前回記載の環境制約(cargo 1.75 + edition2024)により未実施。
**未着手(次回)**: (1) `backend_addr`が到達不能な場合のリトライ/
サーキットブレーカー、(2) HTTP/2・WebSocketアップグレードの中継対応
(現状HTTP/1.1のみ)、(3) 管理APIの認証をトークン比較からmTLS/OAuthへ。

**2026-07-14 マルチテナント・ドメインルーター(open-easyweb構想)第一実装**:
ユーザーからの提案「ドメイン/サブドメインごとにWebサーバー・バックエンド
(open-runo/poem-cosmo-tauri)・DBを個別インストールするのは面倒 →
マルチコア・マルチスレッド・非同期の『分身の術』でもっと賢く」を受けて、
`open-web-server-gateway`に以下を新設。
- `tenant_router::TenantRegistry`(`tokio::sync::RwLock<HashMap<host, TenantHandle>>`):
  ドメイン追加/削除がプロセス再起動・ポート個別割り当てを伴わない設計。
  「分身の術」はOSプロセス/スレッドの複製ではなく、tokioの
  マルチコアワークスティーリングランタイム上で自然に分散される軽量
  非同期タスク単位の複製として実現(新規プロセスは一切増やさない)。
- `load_from_toml()`: `domains.toml`(例: `domains.toml.example`)1本からの
  一括宣言的プロビジョニング。個別インストール手順の代替。
- `handlers::tenants`: `POST /admin/tenants`(追加)・
  `DELETE /admin/tenants/:host`(削除)・`GET /admin/tenants`(一覧)。
  無停止での動的追加/削除を管理APIとして配線。
- `AppState::load_domains_from_env()`: `OPEN_WEB_SERVER_DOMAINS_FILE`環境変数
  が設定されていれば起動時に一括ロード。
**検証**: このサンドボックスの`open-web-server`ワークスペース全体は
既知の環境制約(cargo 1.75では`quinn`/`opentelemetry`等の依存が要求する
edition2024が原因でロックファイル自体を解決できない、変更前から発生する
既存の問題であることを`git stash`比較で確認済み)により`cargo check`が
実行できない。そのため`tenant_router.rs`のロジックを標準ライブラリ+
`tokio`/`serde`/`toml 0.7`/`thiserror`のみの独立クレートへコピーして検証し、
`cargo test`で9件全てgreenを確認(追加/検索/重複拒否/削除/削除後の解決不能/
upsert/TOML一括ロード/一覧取得)。本体クレートへの統合(`toml`は0.7へpin、
`state.rs`/`main.rs`への配線)はコード上完了しているが、workspace全体の
実バイナリ起動検証は未実施(環境制約により次回、cargo 1.85以降の環境で
要実施)。
**未着手(次回以降)**: (1) 実際のリバースプロキシ処理(現状は
`TenantHandle`の検索までで、`backend_addr`へのHTTP転送は未実装)、
(2) 管理API `/admin/tenants` の認証・監査ログ、(3) Host検索結果を
`dispatch()`のルーティングに実際に組み込む配線(現状`tenant_router`は
独立モジュールとして追加されたのみで、通常リクエストパスとの接続は次回)。

- **2026-07-14 マルチテナント・ドメインルーター(`tenant_router`)を
  `app_proxy`と統廃合・融合(ユーザー指示「良い所取りで統廃合して融合して」)**:
  同日、別セッションが上記の`app_proxy.rs`(単一アップストリームへの委譲、
  `OPEN_WEB_SERVER_APP_UPSTREAM`)を実装済みだったところに、こちらの
  セッションが独立に「ドメイン/サブドメインごとに複数バックエンドを
  動的振り分けするマルチテナントルーター」(`tenant_router::TenantRegistry`)
  を実装しており、機能が重複していた。ユーザー確認の上、両者を統合:
  - `tenant_router::TenantRegistry`(`tokio::sync::RwLock<HashMap<host,
    TenantHandle>>`): ドメイン追加/削除がプロセス再起動・ポート個別割り当てを
    伴わない設計。「分身の術」はOSプロセス/スレッドの複製ではなく、tokioの
    マルチコアワークスティーリングランタイム上で自然に分散される軽量
    非同期タスク単位の複製として実現。
  - `load_from_toml()`: `domains.toml`(例: `domains.toml.example`)1本からの
    一括宣言的プロビジョニング。
  - `handlers::tenants`: `POST /admin/tenants`・`DELETE /admin/tenants/:host`・
    `GET /admin/tenants`。`OPEN_WEB_SERVER_ADMIN_TOKEN`環境変数による
    簡易共有シークレット認証(`x-admin-token`ヘッダ、未設定時は無検証)。
  - **統合方針**: `proxy.rs`にプロセス全体で共有する`Client`
    (`OnceLock`)と、汎用転送関数`forward_to(base_url, req)`を集約。
    `app_proxy.rs`は独自にクライアントを都度生成していたのをやめ、
    `proxy::forward_to()`を呼ぶだけの薄いラッパーに変更(コード重複解消)。
  - **`dispatch()`のフォールバック優先順位**(重複を解消しつつ両方の
    ユースケースを維持): ①既存ハンドラ(`/api/v1/*`・`/admin/*`・
    `/healthz`)、②Hostヘッダでの`tenant_router`解決(マルチドメイン、
    複数バックエンドを同時に運用したい場合)、③`OPEN_WEB_SERVER_APP_UPSTREAM`
    (単一バックエンドのみで運用するシンプルな場合、Apache+Tomcat型の
    後方互換フォールバック)、④どれにも一致しなければ`404`。
  - これにより「1ドメイン1バックエンドの単純運用(`app_proxy`由来)」と
    「複数ドメイン/サブドメインを1プロセスで動的に振り分ける運用
    (`tenant_router`由来)」を、クライアント実装を重複させずに両立させた。
  **検証**: 独立クレート(`tokio`/`hyper`/`hyper-util`のみ)で実TCPループバック
  上のE2Eテストを実施——疑似バックエンドを1つ起動し、`forward_to()`を挟んだ
  "ゲートウェイ役"リスナーへ実際にHTTPリクエストを送り、ステータス・
  ヘッダ・ボディがバックエンドの応答と一致することを確認(green)。
  `tenant_router`単体テスト9件も引き続きgreen。workspace全体の実バイナリ
  起動確認は、環境制約(cargo 1.75 + edition2024)により未実施。
  **未着手(次回)**: (1) `backend_addr`が到達不能な場合のリトライ/
  サーキットブレーカー、(2) HTTP/2・WebSocketアップグレードの中継対応
  (現状HTTP/1.1のみ)、(3) 管理APIの認証をトークン比較からmTLS/OAuthへ、
  (4) `open-easyweb`の`SiteProfile`/`gen-vhost.sh`側からも`tenant_router`の
  管理APIを直接叩けるようにする連携(現状`open-easyweb`はNginx/Apache vhost
  生成のみで、本リポジトリのマルチテナントAPIの存在を前提にしていない)。

- **2026-07-13(実ドメインでのTLS/Let's Encrypt検証完了、ユーザー保有の
  runo.tokyoドメイン使用)**: ユーザーが実際に取得済みのドメイン
  `runo.tokyo`と実VPS(ConoHa、既に`aruaru`/`aruaru-easyweb`/nginx/
  PostgreSQL稼働中)を使い、`open-easyweb`(第二のKUSANAGI)経由での
  TLS自動化フローを実ドメインで検証した。DNS Aレコード設定→
  `certbot certonly --webroot`での実証明書取得→443番vhost新設→
  実インターネット経由での`curl`(証明書検証あり)による疎通確認、
  まで完了。過程で実バグ1件発見・修正(ACME webrootが`/root`配下に
  あり nginx ユーザーがトラバース不可、403エラーの原因)。
  詳細・出典は`open-easyweb`側の同日付CLAUDE.md HANDOFFを参照。
  これで拡張要件のTLS/HTTPS自動化に関する「実ドメインが無いため未検証」
  という制約は解消された。

- **2026-07-13(長年の懸案だったライブPostgreSQL検証を実施、成功)**:
  `cargo test --workspace`を再実行し、まず`open-web-server-wire`(14件、
  QUIC/aggligator-MPTCP代替含む)・`open-web-server-ledger`(17件)
  すべてgreenであることを再確認(前回パスの「完了」報告は虚偽ではなく、
  実際にgreenだった)。その上で、長らく「到達可能なライブPostgreSQLが
  無い」と記載してきた`postgres_wal::tests::
  live_postgres_append_and_commit_round_trip`(`#[ignore]`)を、
  WSL2 Ubuntu上に`apt-get install -y postgresql`(rootユーザーで実行、
  対話的sudoパスワード入力は要求されずインストール可能だった)で実際に
  導入し、`listen_addresses='*'`+`pg_hba.conf`にscram-sha-256行を追加、
  `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/
  open_web_server_test`でWindows側から`cargo test -p open-web-server-ledger
  -- --ignored`を実行し**実際に成功させた**(`PostgresWal::connect`→
  `ensure_schema`→`append`→`mark_committed`→`is_already_processed`の
  実往復)。
  **ハマった点(次回パスへの申し送り)**: 初回・2回目の実行は
  「pool timed out while waiting for an open connection」で失敗した。
  原因はコードのバグではなく、**WSL2の軽量VMが、どのwsl.exeプロセスも
  アタッチしていない間はアイドルタイムアウトで停止・再起動を繰り返す**
  ため、Windows側からのTCP接続(`localhost`フォワーディング)がVMの
  起動・終了のタイミングと競合して間欠的に失敗していたこと。
  `wsl -d Ubuntu -u root -- bash -lc "sleep 300"`をバックグラウンドで
  起動してVMを起こしたままにしてから再実行したところ安定して成功した。
  今後この種のWSL2連携テストを行う際は、必ず長時間スリープのkeep-alive
  プロセスをバックグラウンドで起動してからWindows側のテストを実行する
  こと。**これで拡張要件(4)の①PostgreSQLも実接続検証済みとなり、
  ①②③④すべてが実装・検証済みとなった**(②aruaru-dbはaruaru-db側の
  スナップショット連携実装、③④は本リポジトリで前回実装・検証済み)。
- **2026-07-13(open-easyweb連携の実バイナリ検証、詳細はopen-easyweb側
  HANDOFF参照)**: `open-web-server-gateway`(バイナリ名`open-web-server`)
  を実起動し、`open-easyweb`の`scripts/gen-vhost.sh --stack=proxy`が
  生成するNginx/Apache vhostが実際に本サーバーの`/healthz`まで
  到達できることを、Windows側にwinget導入したnginx実プロセス経由の
  curl(200応答、両側のログで確認)、およびWSL2側Apacheの
  `apache2ctl configtest`(Syntax OK)で検証した。
- **2026-07-13 (拡張要件(4)③マルチリージョン同期レプリケーションの実装
  ——前回パスが未コミットのまま中断していた作業を検証・仕上げ)**:
  前回パス(バックグラウンドエージェント)が`crates/open-web-server-ledger/
  src/multi_region.rs`(352行、新規)と`Ledger`本体への結線(144行差分)を
  未コミットのまま残していた(セッション中断)。中身を検証したところ
  **実装は完成しており、実テストも全てgreenだった**ため、そのまま
  仕上げてコミット。
  **実装内容**: `MultiRegionReplicator`が、実SQLiteファイル2つ以上
  (`sqlx`の`sqlite`feature、新規workspace依存に追加)を「リージョン」の
  代替として使い、コミット時に**同期的に全リージョンへ書き込み、全員の
  ACKを待ってから成功を返す**(UDP冗長経路のfire-and-forgetとは対照的な
  設計)。障害ポリシーは明示的に選択可能: デフォルトは1リージョンでも
  失敗すればコミット全体を失敗させる厳格モード、`with_quorum(n)`で
  「M系統中N系統成功で可」というN-of-M縮退モードも用意。
  `CoreError::MultiRegionReplicationFailed`を新規エラー種別として追加。
  **検証**: `cargo test --workspace`で新規4テストを含む全17件green
  (1件は既存のPostgreSQL実接続要求テストで意図的にignored)——
  実ファイルベースのSQLiteリージョン2つに実際に書き込み、片方を意図的に
  失敗させた場合の厳格/縮退両モードの挙動、正常系での両リージョンへの
  反映、をすべて実I/Oで確認済み。これで拡張要件(4)の4系統中3系統
  (①PostgreSQL・②aruaru-db・③マルチリージョン同期レプリケーション)が
  実装済み、④独立監査ログも既存実装済みのため**拡張要件(4)は概念上
  4系統すべて揃った**(①のみ実PostgreSQL接続での検証は本サンドボックスに
  到達可能なインスタンスが無く未実施)。
  **未着手のまま残った項目(前回パスが着手予定だったが手つかず)**:
  拡張要件(1)の読み出し側クエリAPI(`commit_id`指定で過去状態を問い合わせる
  エンドポイント、`open-runo`側との連携が必要)——次回パスで着手。
  `cargo check --workspace`もgreen。
- **2026-07-13 (今回、拡張要件(4)④独立監査ログの実装 + 拡張要件(1)の
  現状調査、ユーザー指示——「未着手は次に着手すべき実装対象」ルールに
  従った継続実装)**:
  **調査(拡張要件(1) VersionLessAPI×Git版管理ハイブリッド)**:
  `open-web-server-ledger::Ledger::commit()`の現行実装を精査した。
  TCP経由の権威パス(`forward_once`)は`open-runo`のHTTPエンドポイントへ
  フォワードし、返ってきた`MutationReceipt.db_commit_id`(aruaru-dbが
  発行するGit-on-SQLコミットID)をそのままクライアントへの応答に含めて
  返す設計に**既になっている**——書き込み側は実質的にVersionLessAPI
  (エンドポイントはバージョン番号を一切含まない)とGit版管理
  (commit_idがレスポンスに乗る)のハイブリッドとして機能している。
  しかし「commit_idを指定して過去の状態を問い合わせる」読み出し側の
  クエリAPIは`open-web-server`側に一切存在しない(`open-web-server-gateway`
  のハンドラを確認したが、GET系の状態照会エンドポイント自体が無い)。
  これは`open-runo`側にaruaru-dbへの読み出しルートを新設する必要がある
  2リポジトリ以上にまたがる作業であり、1パスで安全に検証可能な単位に
  収まらないと判断し、今回は見送った(「未着手だから見送る」の単独判断を
  避けるため、まず現状を精査したうえでの判断であることをここに明記)。
  次回、`open-web-server-gateway`に`GET /internal/db/state/:target/at/
  :commit_id`相当のハンドラ第一実装(open-runo側の対応エンドポイントと
  セット)に着手する。
  **実装(拡張要件(4)④独立監査/突き合わせトランザクションログ)**:
  `crates/open-web-server-ledger/src/audit_log.rs`を新規作成。
  `FileAuditLog`(追記専用ファイル、各行`<sha256hex> <json>`形式で
  `AuditRecord`をチェックサム付き記録)、`scan_and_verify()`(全行の
  チェックサム再計算によるサイレント破損検出)、`reconcile()`
  (監査ログのidempotency_key集合とWAL側の確定済みキー集合を突き合わせ、
  「監査ログにあるがWAL未確定」「監査ログ内で同一キー重複」を検出——
  実際の金融機関の「主系とは別システムの冗長トランザクションログによる
  二重処理検知」パターンの最小実装)を実装。`Ledger`に
  `enable_audit_log(path)`(任意ビルダー)・`audit_log()`アクセサを追加し、
  `commit()`内でWAL先行書き込み直後に1レコード追記するよう配線(UDP冗長
  経路と同じ「補助系の失敗は権威パスをブロックしない」設計方針、書き込み
  失敗は警告ログのみ)。PostgreSQL/aruaru-db/マルチリージョン同期
  レプリケーションのいずれとも技術的に独立した実装(依存クレートも
  `sha2`のみ追加、他3系統とは無関係)。
  **テスト(実ファイルI/O)**: 単体テスト4件(round-trip・チェックサム
  破損検出・突き合わせレポート・存在しないファイルへのscan)を
  `audit_log.rs`に追加、加えて`Ledger::commit`経由の統合テスト1件
  (`commit_appends_a_verifiable_record_to_the_independent_audit_log`、
  実モックTCPサーバへの実コミット後、実ファイルへの追記・チェックサム
  検証・突き合わせレポートを一気通貫で検証)を`lib.rs`に追加。
  `cargo test -p open-web-server-ledger`は新規4件を含む全13件green、
  `cargo check --workspace`/`cargo test --workspace`も全31テスト
  (30 green + 1 ignored)を確認。
  **依存追加**: `sha2`(ワークスペースに既存)・`thiserror`
  (ワークスペースに既存)を`open-web-server-ledger/Cargo.toml`へ追加
  (新規外部クレートの追加は無し)。
  **未着手として明記**: 拡張要件(1)は上記調査の通り書き込み側は実質
  達成済みだが読み出しクエリAPIが未着手。拡張要件(4)の②aruaru-db・
  ③マルチリージョン同期レプリケーションは今回も未着手(理由: いずれも
  他リポジトリ(aruaru-db)または複数ノードの実環境構築を要し、本パス
  ではまず①②③④のうち最も本リポジトリ単体で完結する④を優先した)。
- **2026-07-13 (今回、WSL2実カーネルMPTCPの再調査——ユーザーが「本物の
  カーネル未サポートという結論が本当に行き止まりか」を懸念し再検証を
  明示指示。事前に「先行して裏で調査していたエージェントがいたはず」との
  申し送りがあったが、`git log`にWSL2/カーネルMPTCPを扱ったコミットは
  一切無く、`crates/open-web-server-wire/src/mptcp_channel.rs`にも
  該当する変更は無い——つまりそのような先行調査は実際には着手/着地して
  いなかった。よって本パスで最初からやり直した)**:
  **実施した確認(実コマンド出力)**: `wsl -d Ubuntu -- uname -r` →
  `6.18.33.2-microsoft-standard-WSL2`(MPTCP自体は上流Linux 5.6+で
  一般提供のはずのバージョン)。しかし `sysctl net.mptcp` →
  `cannot stat /proc/sys/net/mptcp: No such file or directory`、
  `ip mptcp limits` → `RTNETLINK answers: No such file or directory`、
  `/lib/modules/$(uname -r)/` 配下に`mptcp_diag`等のモジュール無し、
  `modprobe mptcp_diag` → `FATAL: Module mptcp_diag not found`。
  Microsoft製WSL2カーネルビルドは`CONFIG_MPTCP`を有効化していないと
  確定した(`/boot/config-*`自体も同梱されていないため設定ファイル上の
  直接確認は不可だが、上記の実行時証跡で機能欠如は明確)。
  **結論**: 以前(前回セッション)の「Windows開発環境ではカーネルMPTCP/
  SCTPに到達不能」という判断は、WSL2という代替経路を実際に試した上でも
  変わらず——本物の行き止まりであることを実コマンド証跡で確認した
  (以前は机上調査のみだった点が今回実証に格上げされた)。既存の
  `aggligator`ベースの代替実装(`mptcp_channel.rs`)はこの結論を踏まえた
  正しい判断だったとして維持し、コード変更は行っていない。
- **2026-07-13 (前回、拡張要件(3)④MPTCP/SCTPの調査と代替実装、
  ユーザー指示——四層四重アーキテクチャの継続実装。aruaru-db側の
  コミット×スナップショット連携第一段実装も並行して実施、詳細は
  aruaru-db側CLAUDE.md参照)**:
  **調査**: カーネルMPTCP/SCTPをこのWindows 11開発環境で実装・実ソケット
  検証することの実現可能性を先に確認した。(a) Windowsには`IPPROTO_MPTCP`
  相当のネイティブMPTCPソケットAPIが存在しない(Linuxカーネル5.6+限定の
  機能)。(b) 主要なRust SCTPクレート(`lksctp`/`sctp-rs`/`tokio-sctp`/
  `async-sctp`)はいずれも`lksctp-tools`というLinuxカーネルSCTPスタックへの
  バインディングであり、Windows版`sctp-sys`は「SctpDrv binding is
  experimental」と明記された実験的ドライバに依存する。(c) `sctp-proto`
  (純Rust Sans-IO実装)はOS非依存だが、相手ノードも同じ非標準実装を
  要求するため既存SCTPインフラとの相互運用性が無く、「SCTP実装」と
  称するにはミスリーディングと判断した。**結論: 本物のカーネルMPTCP/SCTP
  はこの開発環境では実装不可能な正直なブロッカー**。
  **代替実装**: `CLAUDE.md`運用ルール(未着手を確認だけして見送ることを
  禁じ、まず着手を試みることを求める)に従い、④の**目的**
  (物理経路マルチホーミングによる伝送路冗長化)を満たすユーザー空間の
  代替を調査し、`aggligator`/`aggligator-transport-tcp`クレート(公式docに
  "serves the same purpose as Multipath TCP and SCTP... completely
  implemented in user space without the need for any support from the
  operating system"と明記)を採用した。`crates/open-web-server-wire/src/
  mptcp_channel.rs`を新規作成し、`MptcpServer::bind_and_accept_one`
  (集約TCPサーバ、1接続=1メッセージの最小実装)・
  `send_mutation_over_mptcp`(クライアント側)を実装。ワイヤ形式は
  4バイトLE長プレフィクス+`MutationRequest`のJSON(①②③と同じ「1論理
  メッセージ往復」のスコープに揃えた)。**本物のカーネルMPTCP/SCTPでは
  ないことをモジュールdoc冒頭に明記**(偽って主張しない)。
  **テスト(実ソケット)**: `real_aggligator_roundtrip_over_loopback`
  (127.0.0.1のループバックで実TCPソケット上に実aggligator集約接続を張り、
  実データ往復を実証)。単一NIC環境(ループバック)のため、複数物理NICでの
  真のマルチホーミング効果自体はこのサンドボックスでは検証できない旨も
  正直に明記した。`cargo test -p open-web-server-wire`は新規1件を含む
  全14件green、`cargo check --workspace`/`cargo test --workspace`も
  全26テスト(25 green + 1 ignored)を確認。
  **依存追加**: `aggligator`0.9・`aggligator-transport-tcp`0.2
  (`default-features = false`、TLS機能は既存の4層防御通信と重複するため
  無効化)を`open-web-server-wire/Cargo.toml`へ追加。
  **並行実施(aruaru-db側)**: 拡張要件(2)の「次回新規開発予定」
  (aruaru-dbコミット×open-raid-zスナップショット連携)の第一段実装を
  aruaru-db側で実施——`aruaru-dist::raft::node::RaftNode`に
  `set_commit_hook`(commit+適用完了ごとに呼ばれるフック)を追加し、
  新設`aruaru-dist::snapshot_pairing`(`SnapshotBackend`トレイト・
  `SnapshotPairingRegistry`・`wire_to_node`配線関数)と、`open_raid_z`
  feature有効時のみコンパイルされる`aruaru-dist::raid_z_backend::
  OpenRaidZSnapshotBackend`(実際に`open_raid_z_core::pool::Pool`
  ・`create_snapshot`を呼ぶ)を実装。実Raft commit(`RaftNode::propose`→
  `try_commit_to`→`apply_committed`)が実RAID-Z2プール(6台の
  `FileBackedDevice`)上の実スナップショット作成をトリガーし、
  commit_index↔snapshot_idの対応関係を問い合わせられることを
  `real_raft_commit_triggers_real_raid_z_snapshot`統合テストで実証済み
  (詳細はaruaru-db側CLAUDE.md参照)。
  **未着手として明記**: 拡張要件(1)VersionLessAPI×Git管理のハイブリッド
  バージョン管理は今回も未着手。拡張要件(4)の②aruaru-db・③マルチ
  リージョン同期レプリケーション・④独立監査トランザクションログも未着手。
  aruaru-db側のコミット×スナップショット連携は「第一段」であり、
  永続化(プロセス再起動で対応表が失われる)・双方向リカバリは
  スコープ外として明記済み(aruaru-db側CLAUDE.md参照)。
- **2026-07-12 (前回、拡張要件(3)③QUICと拡張要件(4)①PostgreSQLの第一実装、
  ユーザー指示——四層四重アーキテクチャの継続実装)**:
  **① QUIC (`open-web-server-wire::quic_channel`)**: `quinn` 0.11
  (runtime-tokio + rustls features)を新規追加。`QuicServerConfig::self_signed`
  (開発/検証用の`rcgen`自己署名証明書生成、ALPN `open-web-server-quic` を
  サーバ/クライアント双方に設定)、`QuicServer::accept_one_mutation`
  (1接続=1双方向ストリームで`MutationRequest`をJSON受信しACKを書き返す)、
  `send_mutation_over_quic`(クライアント側、`insecure_client_config_trusting`
  で自己署名証明書のみ信頼)を実装。rustlsのCryptoProvider(ring)を
  `std::sync::Once`でプロセス内一度だけ明示インストールする必要があった
  (rustls 0.23の要件、複数バックエンドfeatureが有効な場合の曖昧性回避)。
  **テスト(実ソケット・実TLS)**: `real_quic_roundtrip_over_loopback`
  (127.0.0.1のループバックで実UDPソケット上に実QUIC接続を張り、TLS1.3
  ハンドシェイク+双方向ストリームでのJSON往復を実証)、
  `connect_to_unreachable_quic_destination_errors_without_hanging`
  (誰も応答しない宛先へ接続してもハングせずタイムアウト/エラーで返る
  ことを実証。`ClientConfig`に`max_idle_timeout(3s)`を設定して実現)。
  Multipath QUIC(MPQUIC)ではなく単一経路QUICの実装であることを
  モジュールdocに明記(拡張要件(3)④の役割分担どおり、物理経路の
  マルチホーミングはMPTCP/SCTP側の担当と整理)。
  **② PostgreSQL WAL (`open-web-server-ledger::PostgresWal`)**: `sqlx` 0.8
  (runtime-tokio-rustls + postgres + chrono features、`open-runo-db`と
  同じバージョン指定に揃えた)を新規追加。既存の`WriteAheadLog`トレイトへの
  実装として、`append`は`pool.begin()`→`INSERT ... ON CONFLICT
  (idempotency_key) DO NOTHING`→`tx.commit()`の実トランザクション、
  `mark_committed`も同様に実`BEGIN`/`COMMIT`で`UPDATE`する。
  `SCHEMA_SQL`定数(`CREATE TABLE IF NOT EXISTS ledger_mutations`)と
  `ensure_schema()`ヘルパーを同梱。
  **検証の限界(正直な記載)**: この開発環境(Windowsサンドボックス)には
  到達可能なPostgreSQLインスタンスが無く、`docker-compose.yml`もこの
  リポジトリには存在せず、`pg_isready`コマンドも未インストールであることを
  確認した。そのため**実DBに対する統合テストは実施できていない**——
  代わりに(a)SQL文字列そのもの(ON CONFLICT句・バインドパラメータ数・
  スキーマのPRIMARY KEY列とON CONFLICTターゲットの一致)を検証する単体
  テスト4件、(b)`DATABASE_URL`環境変数が設定されている場合にのみ実行
  される`#[ignore]`付き統合テスト1件(`cargo test -- --ignored`で
  到達可能なPostgreSQLがある環境なら実際にBEGIN/COMMITを検証できる)、
  の2段構えで検証可能性を確保した。これは正当なブロッカーであり、
  実行できたと偽って報告しない。
  **未着手として明記**: ④MPTCP/SCTP(拡張要件(3)の最後の伝送路)、
  ②aruaru-db・③マルチリージョン同期レプリケーション・④独立監査
  トランザクションログ(拡張要件(4)の残り3系統)、aruaru-db×ZFS
  スナップショット連携(拡張要件(2)の次回新規開発予定)は今回未着手。
  スコープが大きく(2リポジトリ以上の内部構造をまたぐ、または本格的な
  マルチホーミング実装が必要)、1パスで安全に検証可能な単位に収まらないと
  判断し次回以降へ回した——「未着手だから見送る」という判断のみで
  終わらせず、まず着手を試み(QUIC・PostgreSQLの2項目は実装完了)、
  真に大きすぎる残り項目は理由を明記して先送りした。
  **ビルド確認**: `cargo check --workspace` / `cargo test --workspace` は
  全24テスト(23 green + 1 ignored)を確認。ワークスペース依存に
  `quinn`/`rcgen`/`sqlx`を追加(`open-web-server-wire`/`open-web-server-ledger`
  のCargo.tomlへ配線)。
  **ドキュメント**: `README.md`(ルート)柱6の説明を更新。10ヶ国語+日本語の
  全11 README、`PORTING.md`(4.3/4.4節を新設)を更新。この`CLAUDE.md`の
  拡張要件(3)進捗ノート・「現状」節のテスト数を更新。
- **2026-07-11 (前回、open-web-server-wireを3層防御通信→4層防御通信へ拡張、
  ユーザー指示)**: セキュリティレイヤー(TLS/相互認証/AEAD payload暗号化)の
  3層構成に、第4層として **リプレイ(再送)対策** を追加。
  **背景**: 第3層のAEAD (`payload_crypto::PayloadCipher`) は改ざん検知・
  機密性は提供するが、正規に暗号化された暗号文をネットワーク上で捕捉し
  そのまま再送する「リプレイ攻撃」は防がない。課金アイテム付与・決済確定の
  ような非冪等操作が暗号文の単純再送だけで二重適用される恐れがあった。
  **実装**: `crates/open-web-server-wire/src/replay_guard.rs` を新規作成。
  `ReplayGuard`(BTreeSetでのシーケンス番号追跡+タイムスタンプ鮮度検証、
  許容窓30秒、追跡上限10,000件で古いものから破棄)と、第3層+第4層を1本に
  まとめた `SecureChannel`(ワイヤーフォーマット
  `seq:u64(BE) || timestamp:u64(BE) || nonce:12B || ciphertext`、seq/timestamp
  をAEADのAssociated Dataとして暗号文に暗号学的に紐付けるため、攻撃者が
  seq/timestampだけを書き換えて再送してもAEADタグ検証で失敗する)を実装。
  `lib.rs` のモジュールdocを3層→4層の図に書き換え、`replay_guard` を
  `pub mod`として追加・`ReplayGuard`/`SecureChannel`を再エクスポート。
  **テスト(実暗号処理での検証)**: 単体テスト5件を追加——正常系round-trip、
  同一フレームの単純リプレイ拒否、タイムスタンプ許容窓外(1970年)の拒否、
  seqバイト改ざんによるAEADタグ検証失敗(AAD紐付けの実証)、鍵不一致での
  復号失敗。`cargo test -p open-web-server-wire` で新規5件を含む全11件
  green、`cargo build -p open-web-server-wire` も成功を確認。
  **ドキュメント**: `docs/architecture.md` の全体構成図・「4層防御通信」節
  (旧「3層防御通信」節)・冗長化伝送経路節を更新。`README.md`(ルート)・
  `README-Japan.md`・`README-English.md`・`README-Chinese.md`・
  `README-France.md`・`README-Germany.md`・`README-Italy.md`・
  `README-Korea.md`・`README-Russia.md`・`README-Spain.md`・
  `README-Arabic.md`(世界10ヶ国語+日本語の全11ファイル)を4層防御通信に
  合わせて更新。`PORTING.md` の該当節も更新。
  **次回実装予定として追記(ユーザー指示、今回は文書化のみ・コード変更なし)**:
  ZFS(`open-raid-z`)のチェックサム・Copy-on-Write・スナップショット特性と
  PostgreSQL/aruaru-dbのACID特性を「RAID(ディスク冗長化)層でも積極的に
  生かす」具体アイデアを次回パスで実装検討する。本節上部の拡張要件(2)に
  既にZFS↔DB関連性の調査結果と方向性(aruaru-dbコミットとZFSスナップショット
  のタイミング連携)を記載済みであり、次回はその**新規開発**(設計・
  プロトタイプ・実バイナリでの検証)に着手する。
  **未実施**: `open-web-server-gateway`/`open-web-server-ledger`側で
  `SecureChannel`/`ReplayGuard`を実際に呼び出す配線(現状は
  `open-web-server-wire`クレート単体での提供のみ)。次回以降の候補。
- **2026-07-11 (UDP-IP冗長経路の第一実装)**: 拡張要件(3)「TCP-IP・
  UDP-IPの三層三重通信」のうち、UDP側の最初の具体的な実装を追加。
  **実装**: `crates/open-web-server-wire/src/udp_channel.rs` を新規作成。
  データグラム形式は `[seq:u64][HMAC-SHA256タグ:32B][PayloadCipher
  ciphertext(nonce12B+AEAD)]`。送信は `UdpSender::send_mutation`
  (fire-and-forget、再送なし)、受信は `UdpReceiver::recv_mutation`
  (HMAC検証→AEAD復号→`Deduplicator`によるIdempotencyKeyデデュープ)。
  `open-web-server-ledger::Ledger` に `enable_udp_redundant_path(bind_addr,
  dest, keys)` (任意呼び出しのasyncビルダー) を追加し、`commit()` の
  `fire_udp_redundant_notice()` が WAL先行書き込み直後に `tokio::spawn` で
  UDP送信を非同期発火、TCP経由の権威パス(既存の`forward_with_retry`)は
  一切ブロックしない設計。**スコープの限界(正直な記載)**:
  UDPの再送機構は実装せず「送りっぱなしの即時通知」のみ。副系TCP(TCP2系)は
  未実装。受信側の実配置(open-runo側でのUDP listenとaruaru-db WALとの結合)
  は別リポジトリのスコープで今回未着手 — 本リポジトリはUDP送信側の結線と、
  検証用の受信ロジック(`UdpReceiver`)の提供までに留まる。
  **テスト(実ソケット・実ネットワーク)**: `open-web-server-wire` に単体
  テスト6件を追加(フレームのround-trip、改ざん検知、鍵不一致拒否、
  デデュープ、および `tokio::net::UdpSocket` を `127.0.0.1:0` に実バインドし
  実送受信する結合テスト2件——1件は正常系の暗号化/HMAC/デデュープの実証、
  もう1件は未listenの宛先へ送ってもハング・panicしないことの実証)。
  `open-web-server-ledger` にも実TCPソケットのモックopen-runoサーバ
  (`tokio::net::TcpListener`、固定JSONレスポンス)を使った統合テスト2件を
  追加: (a) UDP経由の通知がTCP確定コミットと並行して正しく届きデデュープ
  される実証、(b) UDP宛先(`127.0.0.1:1`、未listen)が完全に到達不能でも
  TCP経由の権威パスは`tokio::time::timeout(5s)`内で問題なくコミット成功する
  実証(UDP障害がTCP経路を一切ブロック・破壊しないという設計保証の直接検証)。
  `cargo check --workspace` / `cargo test --workspace` は全13テストgreenを
  確認(gateway 4 / ledger 3 / wire 6)。
  **未実施(正直な記載)**: 実バイナリ(`open-web-server-gateway`等)の
  プロセス起動によるエンドツーエンド検証は、本リポジトリに
  Makefile/docker-compose等の実行手順が無く、`aruaru-db`/PostgreSQL相当の
  依存インフラもこの環境には無いため未実施。上記のクレートレベル実UDP
  ソケット統合テストをその代替とした。
  **ドキュメント**: `docs/architecture.md` に「冗長化された伝送経路」節を
  追加(4層防御通信=セキュリティレイヤーとの違いを明記)。
  `crates/open-web-server-wire/src/lib.rs` のモジュールdocに
  `udp_channel` との関係を追記。この`CLAUDE.md`の拡張要件(3)節に
  進捗ノートを追加(他3項目は未着手のまま明記)。
  **次回以降の候補**: 副系TCPの追加、UDP側の再送/ACK機構(必要性を再検討の
  うえ)、open-runo側でのUDP受信リスナー実装との結合。
- **2026-07-11**: git健全性を確認(壊れたref修復済み、`origin/main` の
  `2fd70a4` を正しく追跡、作業ツリークリーン)。`cargo check --workspace` /
  `cargo test --workspace --no-run` / `cargo test --workspace` すべて成功を再確認。
  `todo!()`/`unimplemented!()`/TODO/FIXME/stub/placeholder を再走査し0件を再確認。
  **実装**: `open-web-server-gateway` に OpenTelemetry 連携を追加。
  `crates/open-web-server-gateway/src/telemetry.rs` で `SdkTracerProvider` を構築し、
  `OTEL_EXPORTER_OTLP_ENDPOINT` が設定されていれば OTLP/HTTP (protobuf) へ、
  未設定なら `opentelemetry-stdout` で標準出力へスパンをエクスポートするよう
  切り替える構成にした。`tracing-opentelemetry` レイヤーを `tracing_subscriber`
  の `registry()` に `fmt` レイヤーと併せて登録し、`main.rs` はプロセス終了直前に
  `TelemetryGuard::shutdown()` でバッファをフラッシュする。`grant_item`
  (`handlers/items.rs`)・`charge`(`handlers/transactions.rs`)の各ハンドラに
  `#[tracing::instrument]` を追加(`#[handler]` の下に置く必要がある点に注意 —
  属性マクロは下から上へ適用されるため、`#[handler]` が先に素のasync fnではなく
  instrument後の関数を見るようにする)。動作検証用の単体テストを追加
  (`telemetry::tests::spans_are_recorded_and_exported_with_service_resource`):
  `opentelemetry_sdk` の `InMemorySpanExporter`(`testing` feature、dev-dependency)
  でネットワーク送信なしにスパン生成・Resource属性付与・エクスポートを検証。
  `cargo test --workspace` で新規テスト含め全件パス。
  **ドキュメント**: `docs/architecture.md` に「可観測性」節を追加。
  `README.md`(ルート)に4本目の柱として一言追記。`README-Japan.md`/
  `README-English.md`(この2つが唯一ロードマップ節を持つ詳細版)を更新し、
  OpenTelemetryのロードマップ項目を完了([x])にし、管理画面ロードマップ項目の
  「Tauri製」という古い表記を2026-07-10のスタック転換に合わせて「Rust→WASM製」
  に修正。他8言語版(`README-France.md`等)は元々ロードマップ節を持たない短縮版
  であり、今回の変更で不正確になる記述が無かったため変更していない。
  この`CLAUDE.md`のフロントエンド/バックエンド節をopen-raid-z側の2026-07-10
  最新版と同期し、関連プロジェクトに`poem-cosmo-tauri`を追加。
  **既知の残課題として明記**: `open-web-server-gateway` は依然として `poem`/
  `poem-openapi` に直接依存しており、tokio/hyper直接実装への移行(open-raid-z
  方針)はまだ未着手 — 次回以降の巡回候補として残す(スコープが大きいため
  今回は着手せず、GraphQLエンドポイント追加時にPoem脱却を併せて検討するのが
  効率的と判断)。
- **次回の巡回で見るべき点**: (1) `open-web-server-gateway` のPoem依存除去
  (tokio/hyper直接実装への移行、open-raid-z方針)。(2) GraphQLエンドポイント
  追加(`async-graphql` 等、Poem脱却と同時に検討すると手戻りが少ない)。
  (3) `open-cosmo` 共通クレート切り出しは、着手前に必ず `open-runo`/
  `aruaru-db` 側のCLAUDE.md HANDOFFログを確認し、互換性のある地ならしが
  既にあるかを確認すること(未確認のまま単独で着手しない)。(4) 管理画面
  (Rust→WASM、Tauriではない)。(5) OpenTelemetryは本リポジトリ側は実装済みだが、
  `open-runo`/`aruaru-db` 側が同じTrace Contextを伝播・エクスポートするように
  なって初めてエンドツーエンドのトレースになる — 両リポジトリの対応状況は
  今回未確認なので、次回以降に確認すること。
- 2026-07-10: ビルド/テストは既に green であることを確認
  (`cargo check --workspace` / `cargo test --workspace --no-run` / `cargo test --workspace`
  すべて成功)。リポジトリ全体を `todo!()`/`unimplemented!()`/TODO/FIXME/stub/placeholder
  で走査し、該当0件を確認(実装は完了しており追加のスタブ実装作業は無し)。
  **バグ発見・修正**: ルートの `README.md` が UTF-16LE(BOMなし)で保存されており、
  `file`コマンドで `data`(バイナリ扱い)と判定され、GitHub上で文字化けして表示される
  状態だった(10言語版の `README-*.md` は全てUTF-8で正常)。内容はそのままUTF-8に
  再保存して復旧。加えて、10言語版READMEの「他の言語」リンク行が
  日本語・英語版には無く、他8言語版は日本語/英語の2つしかリンクしていなかったため、
  全10ファイルで10言語すべてへの相互リンクに統一。CLAUDE.mdにこのHANDOFF節を追加。
  コミット・push済み(このコミットハッシュは `git log` 参照)。
- 2026-07-10: `open-web-server-ledger` がビルド不能だった問題を修正
  (Cargo.toml に `async-trait`/`chrono` の依存が抜けていた)。冪等性
  ショートサーキットの単体テストを追加(以前はこのクレートにテストが
  0件だった)。

## HANDOFF追記(2026-07-15) — appserver連携(第二のApache→第二のTomcat配線)

- 姉妹リポジトリ(open-runo / poem-cosmo-tauri)に `open-runo-appserver` が
  新設された(§0.9)。本リポジトリの `TenantRegistry` と接続するための
  型非依存ブリッジ `tenant_bridge::dispatcher_from_tenants` が先方に用意済み:
  `registry.list()` の各 `TenantConfig` から `(host, backend_addr)` ペア列を
  作って渡すだけで、不変・ロック不要の `TenantDispatcher`(読み取りが
  マルチコアでスケール)が得られる。解析不能なbackend_addrは拒否リストで
  返るので、起動時に監査ログへ記録すること(黙殺禁止 — §0)。
- 配線方法はPCセッションで選択: Cargo git依存
  (`open-runo-appserver = { git = "https://github.com/aon-co-jp/open-runo" }`)
  またはワークスペース外パス依存。sandboxではクロスリポジトリビルド未検証。

## HANDOFF追記(2026-07-15) — poem/indexmap MSRV修正は対象外の確認

- 姉妹リポジトリ(poem-cosmo-tauri/open-runo)で発見・修正した
  「`rust-version=1.75`宣言と`poem`未ピンの不整合」バグは、本リポジトリ
  (`rust-version = "1.80"`、poem不使用)には該当しない。対応不要。

## HANDOFF追記(2026-07-19、audiocafe-tokyo-rustユーザーからの指示による次回着手事項)

- `audiocafe-tokyo-rust`のユーザーから、エコシステム内の各リポジトリ
  (RPoem・open-web-server・RTypeScript・RReact等)について「未着手や
  未完成の技術があれば、それぞれのリポジトリもTESTしながら完成させて
  いって、実用性と完成度を高めていって下さい」という要望があった。
  ユーザー確認の上、各リポジトリを**別セッションで順に実施**する方針と
  なったため、本セッションでは実装は行わず、次回このリポジトリの
  セッションが開始した際の着手事項としてここに記録するに留める。
  - **現状の認識(2026-07-19時点)**: 当時、`open-web-server`は「Apache＋
    Nginxのハイブリッド仕様のWebサーバー」として構想されているが、
    まだその役割を実際には果たせていないと本ファイルに明記されていた。
  - **更新(2026-07-20、下記HANDOFF参照)**: 上記の認識は現在は古い。
    `static_files`/`php_server`/`web_vhost`モジュールの実装により、
    ホスト名ベースのvhost・静的ファイル直接配信・PHPリバースプロキシが
    実際に動作するようになり、実PHPサイト(`audiocafe.tokyo`)を本サーバー
    経由で配信できることを実HTTPで検証済み(詳細はHANDOFF「2026-07-20」
    節参照)。加えてTLS終端(SNIごとの証明書切替、2026-07-16)・ACME自動
    取得(2026-07-16/17)・マルチテナントHostルーティング/リバースプロキシ
    (2026-07-14)も既に実装済みのため、Apache/Nginx相当の主要機能(vhost・
    リバースプロキシ・静的配信・SSL終端)は概ね揃った状態にある。
  - **残る次回セッションでの確認事項**: (1) PHP-FPM/FastCGI等の本番向け
    配信経路(現状は開発用`php -S`のみ)。(2) `accept_tls_loop`の
    HTTP/2・WebSocketアップグレード対応。(3) `open-runo`/`poem-cosmo-tauri`
    が現状担っている汎用アプリケーションサーバー役割(Rust以外の言語
    ランタイムホスト等)を、本来`open-web-server`がどこまで引き継げるか
    (引き継ぐべきかも含め)の現実的なロードマップ整理。

## アプリケーションサーバー層の役割(open-runo / poem-cosmo-tauri、2026-07-16追記、2026-07-20更新)

**2026-07-20更新**: 「配信エンジン(vhost)」としての`open-web-server`は、
静的ファイル/PHP配信・マルチテナントルーティング・TLS終端(SNI証明書切替+
ACME)まで実装・実検証済みとなり、Apache+Nginxハイブリッド仕様のWebサーバー
としての役割を大筋で果たせるようになった(詳細はCLAUDE.md HANDOFFの
「2026-07-20」「2026-07-16」「2026-07-17」各節参照)。一方、Rust以外の
言語・フレームワーク(Python/PHP/Ruby等)を汎用ランタイムとしてホストする
「第二のTomcat」相当の役割(§0.9.2、プロセス監視・crash-loop backoff等を
含む本格的なアプリケーションサーバー機能)は、引き続き`open-runo`または
`poem-cosmo-tauri`が担う。

これらは`open-raid-z`とVersionlessAPIによって、バージョンレス運用と
バージョン管理・Git管理を両立しながら、ACID互換性とZFS互換性に対応した
`aruaru-db`と、PostgreSQLとのDUAL DATABASE構成による「4層4重」の
最新鋭の通信システムを構築し、仕様変更が容易なデータベース設計により、
3DオンラインゲームAI課金アイテム、オンライン金融、オンライン証券、
オンラインクレジットカード決済など、ネット上で紛失してはならない
ミッションクリティカルな用途向けに、24時間365日ノンストップの
サーバー対応WEBサイト開発を全面的にバックアップするフレームワーク・
ミドルウェアとして機能することを目指す。

### Apache/Tomcat互換性の目標(ユーザー指示、2026-07-23、正本はopen-raid-z参照)

正本(`open-raid-z/CLAUDE.md`同名節)にユーザー指示原文・現状の到達点・
残るギャップを記録済み。要約: このリポジトリ(open-web-server)をJavaの
Apacheのように、RPoemをApacheのTomcatのように——Java・Ruby on Rails・
PHP/Laravel・Python/FastAPI等、言語を問わず連携できる汎用性を高める。
**このリポジトリの`app_proxy`/`tenant_router`は既にプレーンHTTPで転送
する設計のため、上記いずれの言語のアプリケーションサーバーも(単体で
HTTPサーバーとして起動しさえすれば)同じ仕組みで指せる**——2026-07-14
実装済みで新規コード不要、`POST /admin/tenants`への登録のみで足りる。

**訂正・E2E実証済み(2026-07-23)**: 当初「配線未接続」と記載していたが、
実際には`open-easy-web`側`appserver_registration.rs`が既にこのAPIへの
登録コード・実HTTPモックサーバーでの検証テストを備えていた(調査不足
だった)。本セッションで**実バイナリを起動し、`open-easy-web`が送るのと
同じ形式のリクエストで実際のE2E検証を実施**: (1) `open-web-server`を
実起動(`127.0.0.1:18099`)、(2) スタブバックエンド(`127.0.0.1:18199`)を
起動、(3) `POST /admin/tenants`で登録→**201**、(4) `Host:
e2e-test.example.com`ヘッダでのリクエストが実際にスタブバックエンドへ
転送され`HELLO_FROM_BACKEND`が返ることを確認、(5) `DELETE
/admin/tenants/:host`で削除→以後は**404**に戻ることも確認。
**これで`open-web-server`単体の登録・ルーティング・削除は実証済み**——
残るのは`open-easy-web`から実際にこのAPIを呼ぶ完全なE2E(認証込みの
UIフロー)と、RPoem側`POST /admin/appserver-tenants`の同様の実証
(RPoemはWSL Ubuntu経由でのビルドが必要なため次回実施)。
PHP-FPM等の本番グレード直結経路は引き続き未実装。

### Android版の計画(第二段、ユーザー指示、2026-07-23、コード未着手)

Linux/Windows版(v0.1.0、GitHub Releasesで公開済み)に続く「第二段」として、
Androidスマホ版のインストーラー付きアプリを計画する。**電源・省電力
プロファイルを3種類から選択可能にすること**が要件:

1. **省電力版**: バックグラウンドでの常時稼働を避け、必要時のみ起動する
   設計(Android Doze/App Standby制約と協調する省電力寄りの動作)。
2. **常時電源接続版**: 充電器に繋ぎっぱなしの端末(サーバー専用機として
   使う想定)向け、省電力制約を気にせず常時稼働。
3. **通常版**: 上記2つの中間、一般的なスマホ利用と両立するバランス型。

**正直な開示・未検討事項**: Android版の技術選定(Rust+JNIでのネイティブ
移植か、別ランタイムを要するか)・3プロファイルの具体的な実装方式
(Android JobScheduler/WorkManager相当の電源管理APIとの連携方法)は
今回まだ調査していない。着手時は日英Web検索で現状の実装パターンを
裏付けてから着手すること(既存の運用ルールに従う)。
---

## エコシステム全体マップ(2026-07-21追記)

同時並行開発の対象プロジェクト一覧・各リポジトリの現況は
[`open-raid-z`のCLAUDE.md](https://github.com/aon-co-jp/open-raid-z/blob/main/CLAUDE.md)
「関連プロジェクト」節を参照。**どのリポジトリから読み始めても、
この節を起点に他プロジェクトへ辿れる**ようにしてある(新規追加:
RS-Git・RJSON・RS-Chiketto・RS-Blog・RS-EC。このリポジトリ自身の状況は
このファイルの他の節・HANDOFFを参照)。

## HANDOFF追記(2026-07-31) インストーラーの電源プロファイル選択機能(未実装、エコシステム標準方針として記録)

`open-raid-z`のCLAUDE.md(全リポジトリ共通の設計思想セクション)に、
インストーラー(`install.sh`/`install.ps1`等)実行時に以下3つの電源
プロファイルを選択させる標準方針を追記した(ユーザー指示、2026-07-31):

1. **省電力(Power-saving)**: CPU使用率・ポーリング間隔を抑えた低負荷設定。
2. **省メモリ(Low-memory)**: メモリ確保量・キャッシュサイズを抑えた設定。
3. **常時電源接続(Always-on)**: 上記の抑制を行わないフル性能設定。
   **この場合のみ**ハードウェアアクセラレータ(NPU/GPU)のサポートを
   自動検出・自動有効化する(`open-cuda`の`GpuDevice`抽象化を利用)。

**正直な開示**: このリポジトリのインストーラーへの実装はまだ未着手。
実装時は`open-raid-z/CLAUDE.md`の該当節、および先行実装予定の
`open-redmine/CLAUDE.md`を参照し、`open-cuda`側のGPU/NPUベンダー検出
ロジックを再利用すること(車輪の再発明を避ける)。
- 次にすべきこと: このリポジトリの`install.sh`/`install.ps1`に上記3
  プロファイルの選択機能を追加する。

## HANDOFF追記(2026-08-25) セキュリティ監査(cargo audit)で発見した
## russh/h2脆弱性を修正(SFTPサーバーのAPI移行を完了)

open-english側のユーザー指示「関連リポジトリのセキュリティ監査(依存
関係・入力検証等)」+その後の追加指示「見送ったものも、書き換えを
行なってセキュリティと利便性や実用性を両立させて」への対応(横断的な
優先判断はopen-english/CLAUDE.md 2026-08-25エントリ参照)。

1. **発見**: `russh`0.45.0/`russh-cryptovec`0.7.3にHigh(CVSS 7.5)の
   脆弱性2件(「Unbounded 32-bit allocation」「Unchecked `CryptoVec`
   allocation and growth handling」、RUSTSEC-2026-0153/0154)。
   `crates/open-web-server-gateway/src/sftp.rs`(組み込みSFTPサーバー、
   `sftp`feature、既定オフ)が使用。加えて`h2`(0.4.15、
   RUSTSEC-2026-0258、DoS)。
2. **`russh`0.45→0.63.1へアップグレード**(`sftp.rs`)。API変更点と
   対応:
   - `russh::keys::key::{KeyPair, PublicKey}`→`russh::keys::{PrivateKey,
     PublicKey, PrivateKeyWithHashAlg, Algorithm}`(ssh_keyクレート
     由来の型へ統合)。`KeyPair::generate_ed25519()`→
     `PrivateKey::random(&mut rng, Algorithm::Ed25519)`
     (`rng`は`russh::keys::key::safe_rng()`、**`Send`でないため
     `.await`をまたがせず即座にdropするようブロックへ閉じ込めた**
     ——`tokio::spawn`されるフューチャーが`Send`でなくなりビルドが
     通らなくなる実際の落とし穴を踏んで発見・修正)。
   - `server::Handler`トレイトの各メソッドが`async fn`から
     `fn(...) -> impl Future<Output = ...> + Send`(RPITIT)へ変わった
     ため`#[async_trait::async_trait]`を外し、`fn` + `async move {
     ... }`の形へ書き換え。
   - `channel_open_session`が`Result<bool, Error>`(受理/拒否を
     boolで返す)から`reply: ChannelOpenHandle`を明示的に
     `.accept().await`/`.reject(reason).await`する形へ変更
     ——**これは単なる型の付け替えではなく、`reply`をdropしただけでも
     自動的に拒否される設計への変更**(旧APIで「boolを返し忘れて
     誤って通してしまう」種類の潜在バグを構造的に防ぐ、安全側への
     改善と判断)。挙動自体(常にSFTPサブシステム用チャネルとして
     受理)は変えていない。
   - `Auth::Reject`に新フィールド`partial_success: bool`が必須化
     (`false`を指定、既存の拒否挙動と同等)。
   - `client::Handler::check_server_key`(テスト内の
     `AcceptAnyServerKey`)も`&PublicKey`→
     `&PublicKeyOrCertificate`、`authenticate_publickey`が
     `Arc<KeyPair>`→`PrivateKeyWithHashAlg`引数・`bool`→
     `AuthResult`(enum)返り値へ変更——open-english側`vps_agent.rs`と
     同じ修正パターン。
3. **`h2`を`cargo update -p h2`で0.4.19へ互換範囲内更新**(コード
   変更不要)。
4. **実機検証(型チェック・ビルド成功だけで完了と報告しない方針の
   徹底)**: `cargo build --release -p open-web-server-gateway
   --features sftp`成功。`cargo test --release -p
   open-web-server-gateway --features sftp`で**209 passed / 0
   failed**(既存の`sftp::tests`4件——`subtle_eq`の定数時間比較、
   `resolve_within_root`のパストラバーサル拒否、環境変数未設定時の
   no-op、そして**実SSH/SFTPクライアントがループバック上で公開鍵
   認証→ディレクトリ作成→アップロード→一覧取得→ダウンロード→
   削除まで一気通貫で成功する`real_sftp_client_roundtrip_over_
   loopback`E2Eテスト**を含む——を含め、非回帰を確認)。
5. **`cargo audit`最終結果**: 5件→**2件**(残るのは`rsa`クレートの
   Marvin Attack、Medium 5.9、上流未修正のため対処不能)。
- 次にすべきこと: (1) `rsa`クレートの上流修正状況を定期確認、
  (2) このSFTP機能を実際に本番で有効化しているデプロイがあれば、
  今回の修正版へのアップデートを案内する。

## HANDOFF追記(2026-09-30) open-web-server⇔RPoem「4層4重」連携の再検証(RPoem側と同内容、破損なし)

`aruaru-vpn`側セッション中、ユーザーから「`open-web-server`をApache、
RPoemをTomcatのような多段Webサーバーとして機能させて」との指示を受け、
2026-07-23〜08-04に実装・実証済みの構成(README「16.」・PORTING.md
「9.・10.」参照)が現在も壊れていないかを`cargo test --workspace`で
再検証した。

- open-web-server: 全クレート・全テスト成功(`tenant_router`のテナント
  動的登録・解決系、`proxy::tests::retries_once_and_recovers_from_a_transient_connect_failure`
  等の接続レース耐性テストを含む)。
- RPoem側も同時に`cargo test --workspace`で全テスト成功を確認
  (`open-runo-router/tests/ledger_fusion.rs`のクロスリポジトリ統合
  テストを含む、詳細はRPoem側`CLAUDE.md`の同日HANDOFF参照)。

`examples/e2e_stub_app.rs`(RPoem側)を使った実バイナリ2プロセス同時起動
の手動E2E手順自体は今回未実施。結論: 再開発は不要、既存実装は現時点
(2026-09-30)でも壊れていない。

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

## JSON handling policy: use `parse_secure_sonic` (fast type + secure) and `sonic-rs` everywhere they can be used (2026-10-14, user instruction)
The source of truth is [`RJSON`](https://github.com/aon-co-jp/RJSON) (`README.md`, `PORTING.md`).

**Policy**: wherever JSON is read, use `parse_secure_sonic` from `rjson` (RJSON, the `fast` feature; the result is `sonic_rs::Value`) **everywhere it can be used**.
Use `sonic-rs` directly where possible too (e.g. reading into typed structs). Where it cannot be used, use `parse_secure` (result: `serde_json::Value`).
Untrusted input from outside (HTTP bodies, files over the network, uploads) **must always be read with size / depth / duplicate-key limits**.

**Measured (7 MB, 40,000 records)**: `serde_json` 200 ms / `parse_secure` 217 ms / **`parse_secure_sonic` 83 ms (about 2.4x faster, with the defences)** / raw `sonic-rs` 33 ms (about 6x, no defences).
Reading into `serde_json::Value` gives almost no speed-up even with SIMD (188 ms). **The speed comes from the value type that packs the result into contiguous memory.**

**Where it can / cannot be used**
- ✅ Read-heavy code that parses large or frequent JSON (cache JSON, config, API responses, logs, indexes).
- ✅ Entrances for outside input (the goal there is defence rather than speed; `parse_secure` is fine).
- ⚠️ Existing code that passes `serde_json::Value` between functions needs its type changed to `sonic_rs::Value` (methods from `JsonValueTrait` / `JsonContainerTrait`). Reading into `serde_json::Value` without that change is not faster.
- ❌ WASM (`rjson::light`, zero dependencies) and the JSON handling on the PHP / JavaScript side (Rust components cannot be used there).
- Note: the `sonic-rs` dependency uses `unsafe` internally (our own code has none). For small JSON (a few KB) the difference is not noticeable; do speed-motivated rewrites where measurements show a benefit.

**Adoption**: in `Cargo.toml`, `rjson = { path = "../RJSON", features = ["fast"] }`. Example in `RJSON/README.md`.

**Status in this repository**: Not yet applied (policy only). Code will be switched over place by place, starting where measurements show large or frequent JSON reads.

## 依存の更新(2026-11-03)
`Cargo.lock`を更新(quinn-proto 0.11.19・crypto-bigint 0.7.10・blake2 0.11 ほか。RUSTSEC-2026-0338〜0342・0387・2019-0019 を解消)し、主要版を上げた:
hmac/hkdf 0.13、sha2/sha1 0.11、chacha20poly1305 0.11(`OsRng`は`rand::thread_rng()`へ、HMACは`KeyInit`を取り込む)、
opentelemetry系 0.33 + tracing-opentelemetry 0.34、igd-next 0.18、fastcgi-client 0.12(機能名`runtime-tokio`→`tokio`)、
aggligator 0.12 / aggligator-transport-tcp 0.6(`tcp_server`廃止→`tcp_listen`+`accept`)。
**未解決**: `rsa`(RUSTSEC-2023-0071、修正版なし)。`--all-features`の`two_factor`系テストは環境変数の競合で不安定(更新前から)。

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

- **2026-11-17 別アカウントでの再開用 / Resume on another account**: 到達点・未了・再開用メッセージは`PORTING.md`末尾「2026-11-17 別アカウントでの再開用メモ」(日英)。*Status, open items and the resume message are at the end of PORTING.md (JA/EN).*

## 2026-11-17 Ledger の書き込み先を Admin/DbMutate へ変更 / Ledger now writes through Admin/DbMutate

**日本語**: `open-web-server-ledger::Ledger` の送信先を、旧 `POST /internal/db/mutate` から RPoem の `POST /open_runo.admin.v1.Admin/DbMutate`(Connect、JSON本文は `MutationRequest`)へ変更した。認証は環境変数 `OPEN_RUNO_API_KEY` を `x-api-key` ヘッダに付ける(未設定だと401)。旧経路は認証なしだったので、`Ledger` を動かす全環境で設定が必要。`docs/integration.md` も更新。`cargo test -p open-web-server-ledger` 20件成功、RPoem 側の `ledger_fusion` で本物の `Ledger` から新経路への書き込みを確認。

**English**: `open-web-server-ledger::Ledger` now posts to RPoem's `POST /open_runo.admin.v1.Admin/DbMutate` (Connect; the JSON body is `MutationRequest`) instead of the old `POST /internal/db/mutate`. Auth: the env var `OPEN_RUNO_API_KEY` is sent as the `x-api-key` header (unset gives 401). The old route needed no auth, so every environment that runs a `Ledger` must set it. `docs/integration.md` is updated. `cargo test -p open-web-server-ledger` passes (20), and RPoem's `ledger_fusion` verifies the real `Ledger` writing through the new route.

## 2026-11-20 依存の更新(version-control通知) / Dependency update
- **日本語**: lettre 0.11.23→0.11.24(RUSTSEC-2026-0560〜0565)、qrcode 0.14→0.15(`admin-2fa`)、sqlx 0.9.0→0.9.1でlibsqlite3-sys 0.37→0.40(RUSTSEC-2026-0459。SQLiteは使っておらずロックファイル上の記載のみ)。コードの変更は不要、`cargo test --workspace --locked --features open-web-server-gateway/admin-2fa` 295件成功。本番の再ビルド・差し替えは未実施。
- **English**: lettre 0.11.23 -> 0.11.24 (RUSTSEC-2026-0560..0565), qrcode 0.14 -> 0.15 (`admin-2fa`), sqlx 0.9.0 -> 0.9.1 which allows libsqlite3-sys 0.37 -> 0.40 (RUSTSEC-2026-0459; SQLite is not used, it was only listed in the lock file). No code changes; 295 tests passed with `admin-2fa`. Production was not rebuilt or swapped.
- **本番反映 / Production**: 本番反映(2026-11-20 13:4x JST): WSLでビルド(open-web-serverは本番機能セット`admin-2fa,domain-watchdog,fastcgi-client,ddns,sftp`、必要glibcは2.39まで)し、open-easy-web→open-web-serverの順に差し替えた。14ドメイン+主要パスの応答は差し替え前と同一、エラーログ0、両方ともlettre 0.11.24を確認。旧バイナリは`*.before-lettre-20261120`(ロールバック用)。注意: WSLのglibcが2.43になったので、今後も`objdump -T`で必要glibcが2.39以下か確かめてから配る。
  Deployed (2026-11-20 ~13:4x JST): built in WSL (open-web-server with the production features `admin-2fa,domain-watchdog,fastcgi-client,ddns,sftp`; required glibc at most 2.39) and swapped open-easy-web, then open-web-server. Responses of 14 domains and key paths are identical to before, error log 0, both binaries contain lettre 0.11.24. Rollback binaries: `*.before-lettre-20261120`. Note: WSL now has glibc 2.43, so check with `objdump -T` that the binary needs at most 2.39 before shipping.
- **2026-11-20 追記 / Update**: VPS向けのLinuxバイナリは WSL の `Ubuntu-24.04`(glibc 2.39)で作る。手順と検査は `runo` の `vps-build.sh`・`check-glibc.sh`。 / Build Linux binaries for the VPS in WSL `Ubuntu-24.04` (glibc 2.39); see `vps-build.sh` and `check-glibc.sh` in `runo`.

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
