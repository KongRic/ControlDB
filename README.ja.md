<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  <strong>100% Pure Rust + GPUI</strong> で構築された高性能ネイティブ・マルチデータベース＆データウェアハウス管理ツール（<strong>AI SQL Agent</strong> 内蔵）
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU アクセラレーション</code> · <code>AI SQL Agent 内蔵</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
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
  <a href="../../releases/latest"><strong>ダウンロード v0.3.0</strong></a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## 画面プレビュー

| AI SQL Agent・自動クエリ実行＆構造化データ分析 | AI アシスタント・クロス接続＆エディタ双方向連携 |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/05-ai-analysis.png" alt="AI SQL Agent data analysis" width="480" /> | <img src="crates/dbm-app/assets/screenshots/06-ai-capabilities.png" alt="AI assistant capabilities" width="480" /> |
| クエリワークスペース・SQL から書き出しまで | ビジュアルテーブル設計・DDL を書かずに変更 |
| <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> | <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> |

### Electron ベースのクライアントとの違い

| 項目 | ControlDB（ネイティブ GPUI） | 一般的な Electron クライアント |
| :--- | :--- | :--- |
| 起動してメモリが安定するまで | **0.85 秒** | 2.8 秒 |
| アイドル時の物理メモリ（単一タブ） | **76.3 MB**（`MALLOC` 割当 **28.7 MB**） | 420 MB |
| 1,000 行クエリタブ × 9 | **119.6 MB** | — |
| DMG サイズ | **18.9 MB** | 110 MB |
| 100 万行スクロール | **120 FPS** | 45 FPS |
| アイドル時 CPU | **0.6%** | 3.5% |

> ControlDB 列の起動・メモリ・DMG サイズ・CPU は macOS arm64 リリースビルドの実測値（アクティビティモニタ `phys_footprint` 基準）です。スクロール FPS と Electron 列は参考値です。定常状態の `76.3 MB` には `MALLOC` ヒープ（実割当 `28.7 MB`、断片化含む `34.2 MB`）、`IOSurface`（`12.1 MB`）、Metal グラフィックスバッファ（`10.2 MB`）等が含まれます。アクティブ描画時は `IOSurface` トリプルバッファにより約 `48 MB` まで上がることがあります。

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

### 1. AI SQL Agent — 自動クエリ実行＆データ分析

![AI SQL Agent データ分析](crates/dbm-app/assets/screenshots/05-ai-analysis.png)

- **複数ステップの読み取り専用 SQL 自動実行**：自然言語の質問から `SHOW TABLES` / `DESCRIBE` / `SHOW INDEX` / `SELECT` 結合・集計を自動計画して実行し、実行トレースと合計経過時間を折りたたみ表示します。
- **ネイティブ Markdown レンダリング**：SSE ストリーミングでテーブル・リスト・見出し・インラインコード・コードブロックを直接描画し、ドラッグ選択・コピーや SQL ブロックへのワンクリック操作に対応します。
- **大規模テーブル保護とタイムアウト制御**：大テーブルではインデックスと行数を事前確認してサンプリング/軽量クエリを優先し、1 クエリあたり 25 秒のタイムアウトと停止ボタンを備えます。
- **右端クイックジャンプ＆質問履歴**：会話サイドバー右端のタイムライン目盛りにホバーすると質問履歴ポップアップが開き、任意のターンへ即座にジャンプできます。

### 2. AI アシスタント — クロス接続・エディタ連携・書き込み承認

![AI アシスタント機能一覧](crates/dbm-app/assets/screenshots/06-ai-capabilities.png)

- **クロス接続・現行スキーマ認識**：利用可能なすべての接続とアクティブ DB のテーブル構造を自動認識し、入力欄のピルから接続/DB を切り替えたり、別接続に対するクエリを直接指示できます。
- **SQL エディタ双方向連携**：現在の SQL エディタ全文や選択範囲を読み取ってエラー診断・最適化を行い、生成した SQL をエディタへ追加・カーソル位置へ挿入・置換、または直接実行できます。
- **書き込み/DDL のヒューマン承認**：`INSERT` / `UPDATE` / `DELETE` / `DDL` は自動実行せず確認カードで一時停止し、ユーザー承認後に実行します（読み取り専用接続では厳格にブロック）。
- **OpenAI 互換プロトコル＆安全な鍵管理**：任意の OpenAI 互換 API（カスタム Base URL・モデル名）に対応し、API Key は OS Keychain に安全に保存されます。

### 3. クエリワークスペース

![クエリワークスペース](crates/dbm-app/assets/screenshots/02-query.png)

- **タブごとに独立した接続＆AI サイドバー**：各タブが自分の接続とカレント DB を保持し、上部ツールバーから接続切替と右側 AI サイドバーの表示/リサイズを即座に行えます。
- **3 種類の実行＆行ガター実行**：全体実行（`⌘+↵`）、カーソル位置の文だけ実行（行ガターの再生ボタン対応）、`EXPLAIN` 実行計画の表示。
- **SQL を書かずに絞り込み**：エディタ上部のサーバー側 `WHERE` / `ORDER BY` と、結果行向けのクイックフィルタ。
- **ソート・列統計・書き出し**：列見出しでソート、選択列のリアルタイム統計（件数・NULL・合計・平均など）を確認し、CSV / JSON / SQL / Excel を同じ場所から書き出せます。
- **メタデータは非同期**：接続直後から SQL を入力でき、テーブル・カラム補完はバックグラウンドで追いつきます。

### 4. テーブル設計

![テーブル設計](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **表形式でカラムを編集**：名前、型、長さ、小数点、NOT NULL、主キー、自動インクリメント、コメント。追加・挿入・削除・並び替え・主キー設定もツールバーから。
- **詳細なカラム属性**：デフォルト値のショートカット（`NULL` / `0` / `''` / `CURRENT_TIMESTAMP`）、UNSIGNED、ZEROFILL、タイムスタンプ自動更新、文字コード、照合順序。
- **5 つのタブ**：カラム / インデックス / 外部キー / オプション / SQL プレビュー。`⌘S` で保存、新規作成と `ALTER TABLE` の差分変更の両方に対応します。

## 主な特徴

- **内蔵 AI SQL Agent サイドバー**：
  - **自動調査＆構造化分析**：自然言語から複数ステップの読み取り専用クエリを自動実行し、実行トレースとネイティブ Markdown テーブル・結論をストリーミング表示。大テーブル保護と 25 秒クエリタイムアウトを搭載。
  - **安全な書き込み承認＆クロス接続**：`INSERT` / `UPDATE` / `DELETE` / `DDL` は承認カードで一時停止（読み取り専用接続では禁止）。クロス接続クエリやアクティブ DB のスキーマ自動認識に対応。
  - **SQL エディタ双方向連携＆会話管理**：エディタ全文/選択範囲の読み取り、追加・挿入・置換・実行、複数セッション永続化、停止ボタン、右端クイックジャンプ目盛り、任意の OpenAI 互換 API（API Key は OS Keychain 保存）に対応。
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

## キーボードショートカット

macOS の `Cmd` と Windows/Linux の `Ctrl` の両方に対応しています：

| ショートカット | 機能 |
| :--- | :--- |
| `Cmd/Ctrl + Enter` | SQL を実行（選択範囲がある場合は選択部分） |
| `Cmd/Ctrl + Shift + Enter` | カーソル位置のステートメントを実行 |
| `Alt + Cmd + E` | 実行計画（`EXPLAIN`）を表示 |
| `Cmd/Ctrl + Z` | 元に戻す（プログラム編集と選択範囲を含む） |
| `Cmd/Ctrl + Shift + Z` / `Cmd/Ctrl + Y` | やり直す |
| `Cmd/Ctrl + D` | 現在行または選択範囲を複製 |
| `Cmd/Ctrl + Shift + K` | 現在行 / 選択行を削除 |
| `Cmd/Ctrl + L` | 現在行を選択 |
| `Alt + ↑ / ↓` | 現在行（または選択行）を上下に移動 |
| `Cmd/Ctrl + /` | 現在行 / 選択行の `-- ` コメントを切替 |
| `Cmd/Ctrl + Shift + U` / `Cmd/Ctrl + Alt + U` | 選択範囲（または全体）を大文字 / 小文字に変換 |
| `Cmd/Ctrl + Shift + F` | SQL を整形 |
| `Cmd/Ctrl + F` | 検索・置換 |
| `Cmd/Ctrl + S` | テーブル設計を保存 / ステージ変更を適用 / SQL 出力 |
| `Cmd/Ctrl + K` | グローバルクイック検索 |
| `Cmd/Ctrl + T` / `Cmd/Ctrl + W` | 新しいタブ / 現在のタブを閉じる |
| `Cmd/Ctrl + 1–9` | タブを素早く切替 |
| `Cmd/Ctrl + Shift + D` | 現在のタブをブックマーク |
| `Cmd/Ctrl + B` / `Cmd/Ctrl + R` / `Cmd/Ctrl + ,` | サイドバー切替 / 接続更新 / 設定 |
| `Cmd/Ctrl + C` / `Shift + C` / `A` | 結果グリッド：コピー / ヘッダー付きコピー / 全選択 |

## パフォーマンス

**コールド起動・メモリ内訳（アクティビティモニタ / `vmmap`）・DMG サイズ・アイドル時 CPU** は macOS arm64 リリースビルドの実測値です（Apple Silicon、macOS 15.6、1280×800 Retina ウィンドウ）。その他は典型的な環境での参考値で、ハードウェア・ネットワーク・データ量により変わります。実測結果の PR も歓迎します。

| 項目 | ControlDB | 備考 |
| :--- | :--- | :--- |
| コールド起動 → メモリ安定まで | **0.85 秒** | 実測 0.82〜0.86 秒、footprint 安定まで |
| アイドル時物理メモリ（定常） | **76.3 MB** | `vmmap` `Physical footprint` 76.3 MB（ピーク 102.0 MB）、単一タブ 10 分稼働後 |
| Rust ヒープメモリ（`vmmap`） | **28.7 MB** | `MALLOC` 実割当 28.7 MB（`DIRTY+SWAP` 34.2 MB、断片化率 16%；起動直後は 18.1 MB） |
| 空のクエリタブ × 9 | **102.4 MB** | 単一の `tree-sitter-sql` エディタを共有、7 スレッド |
| 1,000 行クエリタブ × 9 | **119.6 MB** | 各タブ 1,000 行 × 15 列（9,000 行の増分約 **+17.2 MB** / 1.9 MB/千行）、10 スレッド |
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

**メモリ構成の内訳（`vmmap -summary`、10 分稼働後の定常 `Physical footprint` = 76.3 MB、ピーク 102.0 MB；`DIRTY` 9.4 MB + `SWAPPED` 66.9 MB）：**

- **`MALLOC_*`（34.2 MB / 実割当 28.7 MB、44.8%）**：ControlDB の全 Rust メモリ（GPUI、制限付き Tokio ランタイム、ドライバプール、`tree-sitter-sql` エディタ、メタデータ、タブ状態；断片化率 16%）。
- **`IOSurface`（12.1 MB、15.9%）**：定常時のウィンドウキャンバス（11 個の小型/回収済みサーフェス。アクティブ描画時は 4 枚の Retina `CAMetalLayer` トリプルバッファで約 48.1 MB）。
- **`IOAccelerator (graphics)`（10.2 MB、13.4%）** と **`CG image`（8.4 MB、11.0%）**：Metal テクスチャアトラス／頂点バッファおよび画像キャッシュ。
- **`CoreUI` / `CoreAnimation` / システム dylib 等（~11.4 MB、14.9%）**。

中間に余分な層はありません。Rust 非同期ドライバがデータベースへ直接接続し、GPUI が GPU 上で UI を合成します。すべてのクエリタブが単一の `tree-sitter-sql` エディタを共有し、結果セットは `Arc` によるゼロコピー共有と仮想スクロールで描画され、インポート／エクスポートも WebView・GC・追加 IPC なしでストリーミング処理されます。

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
    │       ├── services/              # AI Agent クライアント、自動再接続プール、SSH トンネル、SQL 補完、ネイティブダイアログ
    │       ├── state/                 # ワークスペースとクエリ実行状態
    │       └── ui/                    # 機能別 UI モジュール（ワークスペース、AI サイドバー、テーマ・壁紙、ダンプモーダル、設計ツール等）
    └── drivers/                       # データベースドライバ群
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## ダウンロード

以下から **v0.3.0** の各 OS 向けパッケージを直接ダウンロードできます（過去バージョンと `SHA256SUMS.txt` は [**Releases 一覧**](../../releases) を参照）：

| プラットフォーム | ダウンロードリンク | 備考 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.3.0-macos-aarch64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg) | Apple M シリーズ。初回起動がブロックされた場合は `xattr -cr /Applications/ControlDB.app` を実行 |
| **macOS (Intel)** | [`ControlDB-0.3.0-macos-x86_64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg) | Intel Mac |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.3.0-linux-amd64.deb`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb) | x86_64、`sudo dpkg -i` でインストール |
| **Linux (ポータブル版)** | [`ControlDB-0.3.0-linux-x86_64.tar.gz`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz) | x86_64、展開後 `./install.sh` または `ControlDB` を直接実行 |
| **Windows (x86_64)** | [`ControlDB-0.3.0-windows-x86_64.zip`](../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip) | ポータブル版：展開して `ControlDB.exe` を起動 |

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
