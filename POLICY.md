{"message":"Not Found","documentation_url":"https://docs.github.com/rest/repos/contents#get-repository-content","status":"404"}
## Versionless API の方針 / Versionless API policy (2026-11-25)
**日本語**: このリポジトリのAPIは **Versionless**(URL・パッケージ名に `v1` 等を付けず、互換性を壊さず足すだけで進化させる)。欄は足すだけ・足す欄は省略可能・知らない欄は無視・名前変更は新名を足して旧を非推奨に(期限は既定で6か月以上、使用0を確認してから削除)・enumは未知の値を許容・安全上の緊急修正は例外。既存の `.v1` は呼び出し側を壊さないよう当面残し、版なしの別名を追加して段階的に畳む。詳細・出典は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md) 末尾。適用はこれから順に行う。
**English**: This repository's APIs are **Versionless**: no `v1` in URLs or package names; evolve by adding only, without breaking compatibility. Only add fields, new fields are optional, ignore unknown fields, rename by adding the new name and deprecating the old (default deadline 6 months or more, remove only after confirming zero use), tolerate unknown enum values, emergency security fixes are the exception. Existing `.v1` names stay for now so callers do not break; a versionless alias is added and `.v1` is retired in stages. Details and sources: the end of [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md). Rollout is step by step.

## API 方針: REST 全廃・gRPC / Connect へ
**日本語**: このリポジトリでは **REST API を新規に作らない**。ブラウザ・`curl` から呼ぶ API は **Connect の単純呼び出し**(`POST /<パッケージ>.<Service>/<Method>`、`content-type: application/json`)、サービス間は **gRPC / gRPC-web**。GraphQL は読み取り専用。既存の REST は触るときに移し、移したら旧経路は消す。JSON は RJSON(`from_str_secure` / `parse_secure`)で読む。例外は相手の規格が形を決めるもの(ACME、OAuth/OIDC のコールバック、第三者の Webhook、ヘルスチェック、静的ファイル、OTLP)のみ。迷ったら Connect。正本は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md)。
**English**: This repository **does not add new REST APIs**. APIs called from browsers or `curl` use **Connect unary calls** (`POST /<package>.<Service>/<Method>`, `content-type: application/json`); service-to-service calls use **gRPC / gRPC-web**. GraphQL is read-only. Existing REST is migrated when touched and the old route is removed. Read JSON with RJSON (`from_str_secure` / `parse_secure`). Exceptions are only shapes dictated by someone else's standard (ACME, OAuth/OIDC callbacks, third-party webhooks, health checks, static files, OTLP). When in doubt, use Connect. Source of truth: the link above.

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

## VersionLessAPI / Versionless API contract

### 日本語
このリポジトリの新しい通信契約に URL や操作名の版番号を追加しません。後方互換な追加を優先し、削除候補は非推奨化して利用状況を確認します。既存の版付き経路・識別子は現在の利用者を壊さず、互換名や移行アダプターを通じて段階的に整理します。ライブラリの SemVer は配布物の互換性を表し、通信契約を版別に分ける理由にはしません。REST は導入せず、対象に応じて許可済み GraphQL 操作、ConnectRPC/gRPC、またはライブラリの型付き API を使います。

### English
Do not add version numbers to new routes or operation names in this repository. Prefer backward-compatible additions and deprecate removal candidates while collecting usage data. Keep existing versioned routes and identifiers working for current consumers; migrate them gradually through compatibility names or adapters. Library SemVer describes package compatibility and does not justify versioning the wire contract. Do not introduce REST; use trusted GraphQL operations, ConnectRPC/gRPC, or typed library APIs as appropriate.
