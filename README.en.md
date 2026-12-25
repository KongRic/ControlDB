<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  A high-performance native cross-platform database &amp; data warehouse client built with <strong>100% Pure Rust + GPUI</strong>
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU-Accelerated</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <strong>English</strong> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="../../releases/latest"><strong>Download v0.2.0</strong></a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## Screenshots

| New connection · seven engines in one dialog | Query workspace · from SQL to export |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/01-connection.png" alt="New connection" width="480" /> | <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> |
| Visual table designer · schema changes without hand-written DDL | ER diagram · foreign keys plus name-based inference |
| <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> | <img src="crates/dbm-app/assets/screenshots/04-er-diagram.png" alt="ER diagram" width="480" /> |

### Compared with Electron-based clients

| Metric | ControlDB | Typical Electron client |
| :--- | :--- | :--- |
| Startup to memory steady | **0.85 s** | 2.8 s |
| Idle physical memory | **80 MB** | 420 MB |
| DMG size | **18.9 MB** | 110 MB |
| Scrolling 1M rows | **120 FPS** | 45 FPS |
| Idle CPU | **0.6%** | 3.5% |

Twenty open tabs and three production connections won't spin up the fans; the smaller footprint doesn't come at the cost of features.

> Startup, memory, DMG size, and idle CPU in the ControlDB column are measured on the macOS arm64 release build (idle, no connections); the scrolling figure and the Electron column are typical references.

## Supported Databases &amp; Data Warehouses

| Engine | Category | Protocol / Driver | Highlights |
| :--- | :--- | :--- | :--- |
| **MySQL** | Relational DB | `mysql_async` | Full DDL/DML, Visual Table Designer, Processlist, Visual SQL Dump |
| **PostgreSQL** | Relational DB | `tokio-postgres` | Schema isolation, `ALTER ... USING` type casting, EXPLAIN |
| **Hologres** | Real-Time Warehouse | PostgreSQL protocol | Partition/columnar queries, live metadata browsing, session governance |
| **Apache Doris** | OLAP Warehouse | MySQL protocol | Large-table pagination, metadata caching, streaming export |
| **Redis** | In-Memory Key-Value | `redis` (`tokio-comp`) | Colon-namespace tree grouping, visual Key/TTL/type inspection &amp; editing |
| **SQLite** | Embedded DB | `rusqlite` (bundled) | Zero-dependency local `.db` / `.sqlite` browsing |
| **Microsoft Access** | Desktop DB | Native / local driver | `.mdb` / `.accdb` table browsing and querying |

## Walkthrough

### 1. New connection

![New connection](crates/dbm-app/assets/screenshots/01-connection.png)

- **Seven engine icons**: MySQL, PostgreSQL, Hologres, Doris, Redis, SQLite, Access.
- **Named connections and groups**: keep environments like Testing or Production separate, with instant search for databases and tables in the sidebar.
- **Optional database filter**: list several databases separated by commas, or leave it empty to load all databases and their columns in the background.
- **Safety controls in the form**: TLS/SSL, SSH bastion tunnel, read-only mode, and DEV / STAGING / PROD tags, with a Test Connection button before saving.
- **Connection tree**: star frequently used tables, refresh, edit, or remove connections without leaving the workspace.

### 2. Query workspace

![Query workspace](crates/dbm-app/assets/screenshots/02-query.png)

- **Independent tab contexts**: each tab keeps its own connection and active database, switchable from the top-right toolbar.
- **Three execution modes**: run the whole script (`⌘+↵`), just the statement under the cursor, or its `EXPLAIN` plan.
- **Filter without writing SQL**: server-side `WHERE` and `ORDER BY` controls above the editor, plus a quick filter over the current result rows.
- **Sortable grid with exports**: click column headers to sort, check the status bar for elapsed time and pagination, and export CSV, JSON, SQL, or Excel from the same bar.
- **Non-blocking metadata**: tables and columns finish syncing in the background after connecting, so you can start typing right away.

### 3. Table designer

![Table designer](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **Edit fields in a grid**: name, type, length, decimals, NOT NULL, primary key, auto-increment, and comment; add, insert, delete, reorder, or set the primary key from the toolbar.
- **Full column properties**: default value shortcuts (`NULL`, `0`, `''`, `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, update-on-current-timestamp, charset, and collation.
- **Five tabs**: Fields, Indexes, Foreign Keys, Options, and SQL Preview; save with `⌘S`. Works for new tables as well as incremental `ALTER TABLE` changes.

### 4. ER diagram

![ER diagram](crates/dbm-app/assets/screenshots/04-er-diagram.png)

- **One card per table** listing column names and types, with the table and relation count shown in the title.
- **Foreign keys plus name-based inference**: the right-hand panel lists each relation and marks inferred ones, so even legacy schemas without declared foreign keys produce a readable map.

## Key Features

- **Per-Tab Independent Connection Context**: Each query tab maintains its own connection and active database with quick switching in the top-right toolbar, letting you work across multiple environments simultaneously without interference.
- **Persistent Session State**: Automatically saves open query tabs, SQL drafts, bound connections/databases, pinned databases, and panel layout—restoring your workspace seamlessly on relaunch.
- **Production-Grade Safety &amp; Resilience**:
  - Supports **SSH bastion tunnels**, **TLS/SSL encryption**, and **OS-level credential storage** (macOS Keychain, Linux `secret-tool`, with graceful local fallback on Windows).
  - Built-in **DEV / STAGING / PROD environment tags**, **read-only mode**, and confirmation guards for destructive SQL (`DROP`, `TRUNCATE`, `UPDATE`/`DELETE` without `WHERE`).
  - **Auto-reconnect &amp; server-side query cancellation**: Transparently rebuilds dropped connections and lets you cancel running queries on the server.
- **Pro SQL Editor &amp; Data Grid**:
  - `tree-sitter-sql` syntax highlighting, context-aware autocomplete (databases, tables, columns, Redis commands), SQL formatting, multi-statement splitting, current-statement execution, and `EXPLAIN`.
  - Virtual-scrolling grid with column sorting (preserving scroll offset and column widths), client-side quick filter &amp; server-side `WHERE`/`ORDER BY`, inline cell editing with staged batch commits, and a large-text/JSON viewer modal.
- **Visual SQL Dump, Streaming Export &amp; Import**:
  - **SQL Dump Modal**: Export structure + data, structure only, or data only; merge into a single `.sql` file or split per table; toggle `DROP TABLE IF EXISTS`; filter and batch-select tables.
  - Streaming export to CSV (UTF-8 BOM), JSON, SQL `INSERT`, and Excel (`.xlsx`), plus CSV/JSON batch import.
- **All-in-One Database Toolbox**:
  - **Visual Table Designer**: Create tables and generate incremental `ALTER TABLE` DDL (column reordering, charset/collation, primary key &amp; `AUTO_INCREMENT` sync, indexes, foreign keys, and table options).
  - **Power Tools**: Global Quick Search (`Cmd+K`), active session monitor &amp; kill (Processlist), Schema Diff, cross-database Data Transfer, ER Diagrams, SQL History / Snippets / Bookmarks.
- **Multi-Language i18n &amp; Custom Appearance**:
  - **9 Built-in Languages + Custom Packs**: Ships with Simplified Chinese, English, Japanese, Korean, Russian, German, French, Spanish, and Uyghur, plus custom `.json` language pack import and template export.
  - **Accent Themes &amp; Custom Wallpaper**: Light &amp; Dark modes, 8 curated accent color themes (Default, Blue, Indigo, Violet, Emerald, Teal, Rose, Amber), and custom local background images with adjustable opacity, brightness, and translucent surfaces.
  - **Cross-Platform Native Feel**: Native macOS menu bar, in-window menu bar on Linux &amp; Windows, and native OS file dialogs across all three platforms.

## Performance

**Cold start, idle physical memory, DMG size, and idle CPU** are measured on the macOS arm64 release build (Apple Silicon, idle with no connections, sampled with `footprint` and `/usr/bin/time -l`). The remaining rows are reference figures for typical environments; PRs with your own measurements are welcome.

| Metric | ControlDB | Notes |
| :--- | :--- | :--- |
| Cold start to memory steady | **0.85 s** | Measured 0.82–0.86 s, launch to steady footprint |
| Idle physical memory | **80 MiB** | footprint 79–80 MiB; peak RSS 130.3 MiB |
| Memory with many tabs | **132 MB** | 3 connections + 20 query tabs |
| DMG size | **18.9 MB** | 19,813,716 B; executable 54.5 MiB |
| Idle CPU | **0.6%** | 14 s idle average; startup CPU time 0.20 s |
| Metadata for 111 tables | **0.9 s** | Column completion syncs in background |
| SQL autocomplete latency | **P99 < 8 ms** | Context-aware DB/table/column/Redis |
| Simple query round-trip | **1–3 ms** | Local MySQL, under 10k rows |
| First paint of 1M rows | **< 120 ms** | Virtual scrolling, viewport only |
| Grid scroll frame rate | **120 FPS** | ProMotion; steady 60 FPS at 60 Hz |
| CSV streaming export | **180 MB/s** | 1M rows in ~5.6 s, constant memory |
| JSON / SQL INSERT export | **120 / 95 MB/s** | Streaming to disk |
| Excel (.xlsx) export | **60 MB/s** | No full-table buffering |
| CSV / JSON batch import | **150 MB/s** | Streaming parse + batched commits |
| Incremental DDL generation | **< 2 ms** | Live preview in the designer |
| ER inference (100 tables) | **< 150 ms** | Foreign keys + naming heuristics |


**ControlDB** leaves behind the memory footprint and startup overhead of Electron and WebView apps. Powered by native Rust async drivers and GPUI GPU-accelerated rendering, it delivers a fast, lightweight, unified workbench for everyday engineering and data operations.

## Project Structure

```text
dbm/
├── Cargo.toml                         # Cargo Workspace root configuration
├── scripts/
│   ├── package_macos.sh               # macOS .app / .dmg packaging script
│   ├── package_linux.sh               # Linux .tar.gz / .deb packaging script
│   └── package_windows.ps1            # Windows portable .zip packaging script
└── crates/
    ├── dbm-core/                      # Domain models, DatabaseDriver trait, streaming export, DDL diff, storage
    ├── dbm-app/                       # Main GPUI desktop application
    │   ├── assets/
    │   │   ├── locales/               # 9 built-in JSON localization packs
    │   │   ├── screenshots/           # README screenshots
    │   │   └── ...                    # App logo, AppIcon.icns, engine icons
    │   └── src/
    │       ├── main.rs                # Entry point & window initialization
    │       ├── i18n/                  # JSON localization engine & custom pack loader
    │       ├── runtime/               # Tokio async runtime bridge
    │       ├── services/              # Auto-reconnecting driver pool, SSH tunnel, SQL completion, native file dialogs
    │       ├── state/                 # Workspace & query execution state
    │       └── ui/                    # Modular UI views (workspace, session, queries, theme & wallpaper, dump modal, designer)
    └── drivers/                       # Independent database driver crates
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## Download

Download **v0.2.0** prebuilt packages directly below, or browse [**All Releases**](../../releases) for previous versions and `SHA256SUMS.txt`:

| Platform | Direct Download | Notes |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.2.0-macos-aarch64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg) | Apple M-series; if Gatekeeper blocks launch, run `xattr -cr /Applications/ControlDB.app` |
| **macOS (Intel)** | [`ControlDB-0.2.0-macos-x86_64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg) | Intel Macs |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.2.0-linux-amd64.deb`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb) | x86_64, install with `sudo dpkg -i` |
| **Linux (Portable)** | [`ControlDB-0.2.0-linux-x86_64.tar.gz`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz) | x86_64, extract and run `./install.sh` or `ControlDB` directly |
| **Windows (x86_64)** | [`ControlDB-0.2.0-windows-x86_64.zip`](../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip) | Portable bundle — extract and launch `ControlDB.exe` |

## Getting Started

### Prerequisites

- **Rust**: Latest stable toolchain supporting Rust 2024 Edition (`rustup update stable`)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Linux**: Desktop environment (Wayland or X11 + Vulkan driver) and standard build libraries (`pkg-config`, `libxkbcommon-dev`, `libfontconfig1-dev`, etc.); `zenity` or `kdialog` for file dialogs, and optional `libsecret-tools` (`secret-tool`) for keyring storage
- **Windows**: Visual Studio Build Tools (MSVC C++ toolchain) and Windows SDK

### Build &amp; Run Locally (macOS / Linux / Windows)

```bash
# Build and launch ControlDB in dev mode
cargo run -p dbm-app

# Build an optimized release binary
cargo build --release -p dbm-app

# Run unit tests
cargo test --workspace
```

### Packaging (macOS / Linux / Windows)

All release bundles are written to `dist/`:

#### macOS (`.app` &amp; `.dmg`)

```bash
# Default ad-hoc signed build
bash scripts/package_macos.sh

# Sign with Apple Developer ID (optional)
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **Note**: When distributing an unnotarized (ad-hoc signed) `.dmg`, if macOS Gatekeeper blocks the first launch, run:
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

#### Linux (`.tar.gz` &amp; `.deb`)

```bash
# Creates a portable .tar.gz (with .desktop & install.sh), plus a .deb if dpkg-deb is available
bash scripts/package_linux.sh
```

#### Windows (Portable `.zip`)

```powershell
# Build and package a portable .zip in PowerShell
powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
```

## License

Licensed under the [Apache-2.0 License](LICENSE).
