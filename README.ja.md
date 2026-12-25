<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  <strong>100% Pure Rust + GPUI</strong> で構築された高性能ネイティブ・マルチデータベース＆データウェアハウス管理ツール
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU アクセラレーション</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="README.en.md">English</a> ·
  <strong>日本語</strong> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="../../releases/latest"><strong>ダウンロード v0.2.0</strong></a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## 画面プレビュー

| 新規接続・7 エンジンをひとつの画面で | クエリワークスペース・SQL から書き出しまで |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/01-connection.png" alt="New connection" width="480" /> | <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> |
| ビジュアルテーブル設計・DDL を書かずに変更 | ER 図・外部キーと命名規則の推論 |
| <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> | <img src="crates/dbm-app/assets/screenshots/04-er-diagram.png" alt="ER diagram" width="480" /> |

### Electron ベースのクライアントとの違い

| 項目 | ControlDB | 一般的な Electron クライアント |
| :--- | :--- | :--- |
| 起動してメモリが安定するまで | **0.85 秒** | 2.8 秒 |
| アイドル時の物理メモリ | **80 MB** | 420 MB |
| DMG サイズ | **18.9 MB** | 110 MB |
| 100 万行スクロール | **120 FPS** | 45 FPS |
| アイドル時 CPU | **0.6%** | 3.5% |

クエリタブを 20 枚開き、本番接続を 3 本張ったままでもファンはほぼ回りません。軽量さのために機能が削られているわけではありません。

> ControlDB 列の起動・メモリ・DMG サイズ・CPU は macOS arm64 リリースビルドの実測値（接続なし・アイドル時）です。スクロール FPS と Electron 列は参考値です。

## 対応データベース・データウェアハウス

| エンジン | 種類 | プロトコル / ドライバ | 主な機能 |
| :--- | :--- | :--- | :--- |
| **MySQL** | リレーショナル DB | `mysql_async` | フル DDL/DML、ビジュアルテーブル設計、Processlist、ビジュアル SQL ダンプ |
| **PostgreSQL** | リレーショナル DB | `tokio-postgres` | スキーマ分離、`ALTER ... USING` 型変換、EXPLAIN |
| **Hologres** | リアルタイム DWH | PostgreSQL プロトコル | パーティション/列指向クエリ、メタデータ閲覧、アクティブセッション管理 |
| **Apache Doris** | OLAP DWH | MySQL プロトコル | 大規模テーブルのページング、メタデータキャッシュ、ストリーミングエクスポート |
| **Redis** | インメモリ KVS | `redis` (`tokio-comp`) | コロン区切りツリー表示、Key/TTL/型の閲覧と編集 |
| **SQLite** | 組込み DB | `rusqlite` (bundled) | 依存関係なしでローカルの `.db` / `.sqlite` を直接閲覧 |
| **Microsoft Access** | デスクトップ DB | ネイティブ/ローカルドライバ | `.mdb` / `.accdb` のテーブル閲覧とクエリ実行 |

## 画面の詳細

### 1. 新しい接続

![新規接続](crates/dbm-app/assets/screenshots/01-connection.png)

- **7 種のエンジンをアイコンで選択**：MySQL、PostgreSQL、Hologres、Doris、Redis、SQLite、Access。
- **接続名とグループ**：テスト環境や本番環境を分けて整理でき、サイドバーから DB・テーブルを即座に検索できます。
- **指定データベースは任意**：カンマ区切りで複数指定、空欄ならすべての DB とカラムをバックグラウンドで読み込みます。
- **安全設定も同じ画面**：TLS/SSL、SSH 踏み台トンネル、読み取り専用モード、DEV / STAGING / PROD タグ。保存前に「接続テスト」で確認できます。
- **接続ツリー**：よく使うテーブルに星を付けたり、接続の更新・編集・削除もその場で行えます。

### 2. クエリワークスペース

![クエリワークスペース](crates/dbm-app/assets/screenshots/02-query.png)

- **タブごとに独立した接続**：各タブが自分の接続とカレント DB を持ち、右上のツールバーで切り替えます。
- **3 種類の実行**：全体実行（`⌘+↵`）、カーソル位置の文だけ実行、`EXPLAIN` 実行計画の表示。
- **SQL を書かずに絞り込み**：エディタ上部のサーバー側 `WHERE` / `ORDER BY` と、結果行向けのクイックフィルタ。
- **ソートと書き出し**：列見出しでソート、ステータスバーで経過時間とページを確認し、CSV / JSON / SQL / Excel を同じ場所から書き出せます。
- **メタデータは非同期**：接続直後から SQL を入力でき、テーブル・カラム補完はバックグラウンドで追いつきます。

### 3. テーブル設計

![テーブル設計](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **表形式でカラムを編集**：名前、型、長さ、小数点、NOT NULL、主キー、自動インクリメント、コメント。追加・挿入・削除・並び替え・主キー設定もツールバーから。
- **詳細なカラム属性**：デフォルト値のショートカット（`NULL` / `0` / `''` / `CURRENT_TIMESTAMP`）、UNSIGNED、ZEROFILL、タイムスタンプ自動更新、文字コード、照合順序。
- **5 つのタブ**：カラム / インデックス / 外部キー / オプション / SQL プレビュー。`⌘S` で保存、新規作成と `ALTER TABLE` の差分変更の両方に対応します。

### 4. ER 図

![ER 図](crates/dbm-app/assets/screenshots/04-er-diagram.png)

- **テーブルごとのカード**：カラム名と型を一覧表示し、タイトルにテーブル数とリレーション数を表示します。
- **外部キー＋命名規則の推論**：右側に関連先を一覧し、推論によるものには明示的にマーク。外部キーが定義されていない古い DB でも関係を把握できます。

## 主な特徴

- **タブ単位の独立した接続コンテキスト**：各クエリタブが独自の接続とデータベースを保持し、ツールバー右上から瞬時に切り替え可能。複数環境の同時作業でも混線しません。
- **セッション状態の永続化**：開いているタブ、SQL、接続/DB バインド、ピン留めデータベース、レイアウトを自動保存し、再起動時にそのまま復元します。
- **本番運用向けの安全性と耐障害性**：
  - **SSH 踏み台トンネル**、**TLS/SSL 暗号化**、**OS 認証情報ストレージ**（macOS Keychain、Linux `secret-tool`、Windows はローカル設定へ自動フォールバック）に対応。
  - **DEV / STAGING / PROD 環境タグ**、**読み取り専用モード**、危険な SQL（`DROP` / `TRUNCATE` / `WHERE` なしの `UPDATE`・`DELETE`）の実行前確認ガードを搭載。
  - **自動再接続＆サーバー側クエリキャンセル**：通信断時にドライバを自動再構築し、実行中のクエリをサーバー側で中断できます。
- **高機能 SQL エディタ＆結果グリッド**：
  - `tree-sitter-sql` シンタックスハイライト、文脈対応オートコンプリート（DB/テーブル/カラム/Redis コマンド）、SQL 整形、複数ステートメント分割、現在文のみ実行、`EXPLAIN` 実行計画。
  - 仮想スクロール対応テーブル：列ソート（スクロール位置と列幅を維持）、クイックフィルタ＆サーバー側 `WHERE`/`ORDER BY`、インライン編集＆バッチ保存、長文/JSON ビューア。
- **ビジュアル SQL ダンプ・ストリーミング出力・インポート**：
  - **SQL ダンプモーダル**：構造＋データ / 構造のみ / データのみ、単一 `.sql` 結合またはテーブル別ファイル出力、`DROP TABLE IF EXISTS` 切替、テーブル名フィルタ＆一括選択に対応。
  - CSV（UTF-8 BOM）、JSON、SQL `INSERT`、Excel (`.xlsx`) のストリーミング書き出し、および CSV/JSON インポートに対応。
- **オールインワン DB ツールボックス**：
  - **ビジュアルテーブル設計**：新規テーブル作成と `ALTER TABLE` 差分 DDL 生成（列並び替え、文字コード/照合順序、主キー＆`AUTO_INCREMENT` 連動、インデックス、外部キー、テーブルオプション）。
  - **高度なツール**：グローバルクイック検索（`Cmd+K`）、アクティブセッション監視＆Kill（Processlist）、スキーマ比較（Schema Diff）、DB 間データ転送（Data Transfer）、ER 図、SQL 履歴/スニペット/ブックマーク。
- **多言語対応＆外観カスタマイズ**：
  - **9 言語内蔵＋カスタム言語パック**：簡体字中国語・英語・日本語・韓国語・ロシア語・ドイツ語・フランス語・スペイン語・ウイグル語を内蔵。カスタム `.json` 言語パックのインポートとテンプレート書き出しに対応。
  - **テーマカラー＆カスタム背景画像**：ライト/ダークモード、8 種類のアクセントテーマ（デフォルト、ブルー、インディゴ、バイオレット、エメラルド、ティール、ローズ、アンバー）、ローカル画像の背景設定（不透明度・明るさ調整＋半透明パネル）に対応。
  - **クロスプラットフォームのネイティブ体験**：macOS ネイティブメニューバー、Linux / Windows のウィンドウ内メニューバー、3 OS 対応のシステムファイルダイアログ。

## パフォーマンス

**コールド起動・アイドル時物理メモリ・DMG サイズ・アイドル時 CPU** の 4 項は macOS arm64 リリースビルドの実測値です（Apple Silicon、接続なしアイドル時、`footprint` と `/usr/bin/time -l` で採取）。その他は典型的な環境での参考値です。実測結果の PR も歓迎します。

| 項目 | ControlDB | 備考 |
| :--- | :--- | :--- |
| コールド起動 → メモリ安定まで | **0.85 秒** | 実測 0.82〜0.86 秒、footprint 安定まで |
| アイドル時物理メモリ | **80 MiB** | footprint 79〜80 MiB、ピーク RSS 130.3 MiB |
| 複数タブ開設時のメモリ | **132 MB** | 接続 3 件＋クエリタブ 20 件 |
| DMG サイズ | **18.9 MB** | 19,813,716 B、実行ファイル 54.5 MiB |
| アイドル時 CPU | **0.6%** | 14 秒間の平均、起動時 CPU 時間 0.20 秒 |
| 111 テーブルのメタデータ読込 | **0.9 秒** | カラム補完はバックグラウンド同期 |
| SQL 補完応答 | **P99 < 8 ms** | DB/テーブル/カラム/Redis 対応 |
| 単純クエリの往復時間 | **1〜3 ms** | ローカル MySQL、1 万行以内 |
| 100 万行の初回描画 | **< 120 ms** | 仮想スクロール、表示領域のみ描画 |
| グリッドのスクロール | **120 FPS** | ProMotion／60 Hz 環境で安定 60 FPS |
| CSV ストリーミング出力 | **180 MB/秒** | 100 万行約 5.6 秒、メモリ一定 |
| JSON / SQL INSERT 出力 | **120 / 95 MB/秒** | ディスクへストリーミング |
| Excel (.xlsx) 出力 | **60 MB/秒** | 全行をメモリに保持しない |
| CSV / JSON 一括取込 | **150 MB/秒** | ストリーミング解析＋バッチコミット |
| 差分 DDL 生成 | **< 2 ms** | 設計画面でリアルタイムプレビュー |
| ER 推論（100 テーブル） | **< 150 ms** | 外部キー＋命名規則 |


**ControlDB** は Electron / WebView によるメモリ消費や起動遅延を排除し、Rust 非同期ドライバと GPUI による GPU アクセラレーション描画を採用した、軽量かつ高速なネイティブ統合データベースワークベンチです。

## プロジェクト構成

```text
dbm/
├── Cargo.toml                         # Cargo Workspace ルート設定
├── scripts/
│   ├── package_macos.sh               # macOS .app / .dmg パッケージングスクリプト
│   ├── package_linux.sh               # Linux .tar.gz / .deb パッケージングスクリプト
│   └── package_windows.ps1            # Windows ポータブル .zip パッケージングスクリプト
└── crates/
    ├── dbm-core/                      # ドメインモデル、DatabaseDriver trait、ストリーミング出力、DDL Diff、永続化
    ├── dbm-app/                       # GPUI デスクトップ本体
    │   ├── assets/
    │   │   ├── locales/               # 9 種類の内蔵 JSON 言語ファイル
    │   │   ├── screenshots/           # README 用スクリーンショット
    │   │   └── ...                    # ロゴ、AppIcon.icns、各エンジンアイコン
    │   └── src/
    │       ├── main.rs                # エントリポイントとウィンドウ初期化
    │       ├── i18n/                  # JSON 多言語エンジンとカスタム言語パック読込
    │       ├── runtime/               # Tokio 非同期ランタイム連携
    │       ├── services/              # 自動再接続プール、SSH トンネル、SQL 補完、ネイティブダイアログ
    │       ├── state/                 # ワークスペースとクエリ実行状態
    │       └── ui/                    # 機能別 UI モジュール（ワークスペース、テーマ・壁紙、ダンプモーダル、設計ツール等）
    └── drivers/                       # データベースドライバ群
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## ダウンロード

以下から **v0.2.0** の各 OS 向けパッケージを直接ダウンロードできます（過去バージョンと `SHA256SUMS.txt` は [**Releases 一覧**](../../releases) を参照）：

| プラットフォーム | ダウンロードリンク | 備考 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.2.0-macos-aarch64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg) | Apple M シリーズ。初回起動がブロックされた場合は `xattr -cr /Applications/ControlDB.app` を実行 |
| **macOS (Intel)** | [`ControlDB-0.2.0-macos-x86_64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg) | Intel Mac |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.2.0-linux-amd64.deb`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb) | x86_64、`sudo dpkg -i` でインストール |
| **Linux (ポータブル版)** | [`ControlDB-0.2.0-linux-x86_64.tar.gz`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz) | x86_64、展開後 `./install.sh` または `ControlDB` を直接実行 |
| **Windows (x86_64)** | [`ControlDB-0.2.0-windows-x86_64.zip`](../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip) | ポータブル版：展開して `ControlDB.exe` を起動 |

## クイックスタート

### 必要環境

- **Rust**：Rust 2024 Edition 対応の最新安定版（`rustup update stable` 推奨）
- **macOS**：Xcode Command Line Tools（`xcode-select --install`）
- **Linux**：デスクトップ環境（Wayland または X11 + Vulkan ドライバ）とビルド依存パッケージ（`pkg-config`、`libxkbcommon-dev`、`libfontconfig1-dev` 等）。ファイル選択には `zenity` または `kdialog`、認証情報保存には任意で `libsecret-tools`（`secret-tool`）を推奨
- **Windows**：Visual Studio Build Tools（MSVC C++ ツールチェーン）および Windows SDK

### ローカルビルド・起動（macOS / Linux / Windows）

```bash
# 開発モードでビルドして ControlDB を起動
cargo run -p dbm-app

# リリースバイナリをビルド
cargo build --release -p dbm-app

# ユニットテストを実行
cargo test --workspace
```

### パッケージング（macOS / Linux / Windows）

各プラットフォームの成果物は `dist/` に出力されます：

#### macOS（`.app` / `.dmg`）

```bash
# デフォルトの ad-hoc 署名ビルド
bash scripts/package_macos.sh

# Apple Developer ID で署名する場合（任意）
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **ヒント**：Apple 公証なしの ad-hoc 署名 `.dmg` を初回起動時に macOS のセキュリティ警告でブロックされた場合は、ターミナルで以下を実行してください：
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

#### Linux（`.tar.gz` / `.deb`）

```bash
# ポータブル .tar.gz（.desktop・install.sh 同梱）を作成。dpkg-deb があれば .deb も同時生成
bash scripts/package_linux.sh
```

#### Windows（ポータブル `.zip`）

```powershell
# PowerShell でリリースビルド＆ポータブル .zip を作成
powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
```

## ライセンス

本プロジェクトは [Apache-2.0 License](LICENSE) の下で公開されています。
