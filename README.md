<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  基于 <strong>100% Pure Rust + GPUI</strong> 构建的高性能原生跨平台数据库与数仓管理工具，内置 <strong>AI SQL Agent</strong>
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU 加速渲染</code> · <code>Built-in AI SQL Agent</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
</p>

<p align="center">
  <strong>简体中文</strong> ·
  <a href="README.en.md">English</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <a href="../../releases/latest"><strong>下载 v0.3.0</strong></a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## 界面预览

| AI SQL 助手 · 自动查询与结构化分析 | AI 助手 · 跨连接查询与编辑器协作 |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/05-ai-analysis.png" alt="AI SQL 助手数据分析" width="480" /> | <img src="crates/dbm-app/assets/screenshots/06-ai-capabilities.png" alt="AI SQL 助手能力概览" width="480" /> |
| **查询工作台 · 写 SQL 到导出一气呵成** | **可视化表设计器 · 字段到 DDL 所见即所得** |
| <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="查询工作台" width="480" /> | <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="可视化表设计器" width="480" /> |

### 与 Electron 客户端的体感差异

| 体验项 | ControlDB（原生 GPUI） | 典型 Electron 数据库客户端 |
| :--- | :--- | :--- |
| 冷启动 → 内存稳定 | **0.85 s** | 2.8 s |
| 空闲物理内存（单标签） | **76.3 MB**（`MALLOC` 分配 **28.7 MB**） | 420 MB |
| 9 个千行查询标签 | **119.6 MB** | — |
| DMG 安装包 | **18.9 MB** | 110 MB |
| 百万行结果滚动 | **120 FPS** | 45 FPS |
| 空闲 CPU | **0.6%** | 3.5% |

> ControlDB 的冷启动、内存、安装包与 CPU 为 macOS arm64 Release 包实测值（活动监视器 `phys_footprint` 口径）；滚动帧率与 Electron 列为典型参考值。其中常驻稳态 `76.3 MB` 含 `MALLOC` 堆（实际分配 `28.7 MB`，含碎片 `34.2 MB`）、`IOSurface`（`12.1 MB`）与 Metal 图形缓冲（`10.2 MB`）等；活跃渲染期 `IOSurface` 三重缓冲可升至约 `48 MB`。

## 支持的数据库与数仓

| 引擎 | 类型 | 连接协议 / 驱动 | 特色支持 |
| :--- | :--- | :--- | :--- |
| **MySQL** | 关系型数据库 | `mysql_async` | 完整 DDL/DML、表设计器、Processlist、可视化 SQL 转储 |
| **PostgreSQL** | 关系型数据库 | `tokio-postgres` | Schema 隔离、类型转换 `ALTER ... USING`、EXPLAIN |
| **Hologres** | 实时数仓 | PostgreSQL 协议 | 分区/列存查询、实时元数据浏览、活跃会话治理 |
| **Apache Doris** | OLAP 数仓 | MySQL 协议 | 大表分页查询、元数据缓存、流式导出 |
| **Redis** | 键值内存库 | `redis` (`tokio-comp`) | 冒号命名空间树形分组、Key/TTL/类型可视化浏览与编辑 |
| **SQLite** | 嵌入式数据库 | `rusqlite` (bundled) | 零依赖本地打开 `.db` / `.sqlite` |
| **Microsoft Access** | 桌面数据库 | 原生/本地驱动 | `.mdb` / `.accdb` 表浏览与查询 |

## 界面细节

### 1. AI SQL 助手 · 自动查询与数据分析

![AI SQL 助手数据分析](crates/dbm-app/assets/screenshots/05-ai-analysis.png)

- **自动多步只读探查**：用自然语言提问后，AI Agent 自动拆分并执行只读查询（支持 `SHOW TABLES`、`DESCRIBE`、`SHOW INDEX`、`SELECT` 聚合/关联），单条查询内置 25 秒超时保护与大表防全扫策略，执行步骤与总耗时可折叠查看。
- **结构化 Markdown 渲染**：SSE 流式输出，原生渲染 Markdown 标题、表格、列表与代码块，支持全文划词复制与单块复制；非 SQL 代码块不会误触发执行按钮。
- **长对话快速定位**：右侧悬浮刻度条与问题历史浮层，悬停展开、点击精准跳转并同步高亮当前阅读段；独立可拖拽侧边栏拉伸宽度时按比例锚定滚动位置。

### 2. AI 助手 · 跨连接查询、编辑器协作与安全授权

![AI SQL 助手能力概览](crates/dbm-app/assets/screenshots/06-ai-capabilities.png)

- **写操作人工授权（Human-in-the-loop）**：遇到 `INSERT` / `UPDATE` / `DELETE` / `DDL` 等变更语句自动暂停，弹出授权确认卡片展示完整 SQL，经你批准后再继续执行，只读连接下严格拦截。
- **跨连接与库表感知**：自动感知已配置的全部连接（MySQL / PostgreSQL / Hologres / Doris / Redis 等）与当前库表列表，输入框左下角一键切换上下文，也可在对话中直接指定跨连接查询。
- **SQL 编辑器双向协作**：支持读取当前编辑器内容与选中片段，将生成的 SQL 一键追加、光标处插入、替换进编辑器，或直接执行到结果面板。
- **开放模型接入**：兼容任意 OpenAI 协议接口（自定义 Base URL、模型名），API Key 通过系统 Keychain 安全存储，支持多会话本地持久化与随时中断生成。

### 3. 查询工作台

![查询工作台](crates/dbm-app/assets/screenshots/02-query.png)

- **多标签独立上下文**：每个标签页独立绑定自己的连接与当前库，上方一键切换当前连接和数据库，右侧可随时展开/收起 AI 助手侧边栏。
- **三种执行方式**：`执行 SQL (⌘+↵)` 整段跑、`执行当前语句` 只跑光标所在句、`执行计划` 直接看 EXPLAIN；SQL 编辑器带行号、语法高亮与行首快捷运行按钮。
- **不写 SQL 也能筛**：工具栏提供 `WHERE` 服务侧条件（如 `status = 1 AND id > 100`）、`ORDER BY` 列名与 `ASC/DESC`，点「查询 / 重置」即可；结果区另有「快速过滤当前结果行...」做前端即时过滤。
- **结果网格可排序、可分页**：点击表头排序并保持滚动位置与列宽；选中单元格实时显示列统计（行数/非空/去重/求和/均值/最值）与详情查看器。
- **一键四格式导出**：`CSV` / `JSON` / `SQL` / `Excel`，流式写盘，百万行不等内存爆炸。

### 4. 可视化表设计器

![可视化表设计器](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **字段表格直接编辑**：名称、类型（`BIGINT` / `VARCHAR` / `DATETIME` …）、长度、小数点、不是 null、主键、自增、注释，一行一列清清楚楚；支持 `+ 添加字段`、`插入字段`、`删除字段`、上下箭头重排与一键设主键。
- **完整的字段属性面板**：选中任意行即可配置默认值（`NULL` / `0` / `''` / `CURRENT_TIMESTAMP` 快捷按钮）、`UNSIGNED`、`ZEROFILL`、`根据当前时间戳更新`、字符集与排序规则。
- **五个子视图**：`字段` / `索引` / `外键` / `选项` / `SQL 预览`，改完随时看真实 DDL，`保存 (⌘S)` 落地；新建表与 `ALTER TABLE` 增量变更都走可视化流程。

## 核心特性

- **内置 AI SQL Agent 侧边栏**：兼容任意 OpenAI 协议接口（Keychain 安全存储 API Key），支持 SSE 流式 Markdown 表格输出、多步自动只读查询与轨迹折叠、写操作/DDL 人工授权拦截、跨连接查询、SQL 编辑器双向读写协作、多会话持久化及右侧悬浮问题历史快速定位。
- **多标签独立连接上下文**：每个查询标签页独立维护自己的数据库连接与当前库，支持在工具栏右上角快速切换；不同窗口可同时操作不同环境的库互不干扰。
- **会话状态持久化**：自动保存已打开的查询标签页、SQL 内容、绑定的连接/库、置顶数据库及面板布局，重启后无感恢复上次工作现场。
- **生产级连接安全与容错**：
  - 支持 **SSH 跳板机隧道**、**TLS/SSL 加密**、**系统级凭据存储**（macOS Keychain、Linux `secret-tool`，Windows 自动降级为本地配置存储）。
  - 内置 **DEV / STAGING / PROD 环境标签**、**只读保护模式**与高危 SQL（`DROP` / `TRUNCATE` / 无 `WHERE` 的 `UPDATE`/`DELETE`）二次确认拦截。
  - **断线自动重连与服务端查询取消**：网络波动或服务端超时断开时自动重建驱动连接，支持执行中主动取消查询。
- **专业 SQL 编辑器与结果网格**：
  - `tree-sitter-sql` 语法高亮、上下文智能自动补全（库/表/列/Redis 命令）、SQL 格式化、多语句拆分、当前语句执行与 `EXPLAIN` 执行计划。
  - 虚拟滚动数据表，支持列排序（保持滚动位置与列宽）、前端快速过滤与服务端 `WHERE`/`ORDER BY` 过滤、单元格行内编辑/暂存批量提交、大文本/JSON 弹窗查看器。
- **可视化 SQL 转储、流式导出与数据导入**：
  - **SQL 转储弹窗**：支持结构+数据 / 仅结构 / 仅数据、合并单文件或按表拆分导出、可选 `DROP TABLE IF EXISTS` 及按表名过滤勾选。
  - 支持 CSV（UTF-8 BOM）、JSON、SQL `INSERT`、Excel (`.xlsx`) 流式写盘导出，以及 CSV/JSON 批量导入。
- **一站式数据库工具箱**：
  - **可视化表设计器**：新建表与 `ALTER TABLE` 增量 DDL 生成（支持列重排、字符集/排序规则、主键与 `AUTO_INCREMENT` 联动、索引、外键及表选项）。
  - **高级工具**：全局快搜（`Cmd+K`）、活跃会话监控与 Kill（Processlist）、表结构对比（Schema Diff）、跨库数据传输（Data Transfer）、ER 关系图（外键 + 智能推断）、SQL 历史/代码片段/书签。
- **多语言国际化与个性化外观**：
  - **9 种内置语言 + 自定义语言包**：内置简体中文、English、日本語、한국어、Русский、Deutsch、Français、Español、ئۇيغۇرچە，支持导入自定义 `.json` 语言包与导出语言模板。
  - **多主题色与自定义背景图**：支持浅色/深色模式、8 套精选主题色（默认、海洋蓝、靛蓝、紫罗兰、祖母绿、青碧、玫瑰红、琥珀橙），以及上传本地图片作为工作台背景图，可自由调节背景透明度与亮度。
  - **跨平台原生体验**：macOS 原生菜单栏、Linux / Windows 窗口内菜单栏，以及三端原生系统文件选择器。

## 常用快捷键

均同时兼容 macOS `Cmd` 与 Windows/Linux `Ctrl`：

| 快捷键 | 功能 |
| :--- | :--- |
| `Cmd/Ctrl + Enter` | 执行 SQL（有选区时执行选区） |
| `Cmd/Ctrl + Shift + Enter` | 执行光标所在的当前语句 |
| `Alt + Cmd + E` | 查看执行计划（`EXPLAIN`） |
| `Cmd/Ctrl + Z` | 撤销（含程序化编辑与选区恢复） |
| `Cmd/Ctrl + Shift + Z` / `Cmd/Ctrl + Y` | 重做 |
| `Cmd/Ctrl + D` | 复制当前行（有选区时复制选区） |
| `Cmd/Ctrl + Shift + K` | 删除当前行 / 选中行 |
| `Cmd/Ctrl + L` | 选中当前整行 |
| `Alt + ↑ / ↓` | 上移 / 下移当前行（或选中多行） |
| `Cmd/Ctrl + /` | 注释 / 取消注释当前行或选中行 |
| `Cmd/Ctrl + Shift + U` / `Cmd/Ctrl + Alt + U` | 选区（或全文）转大写 / 小写 |
| `Cmd/Ctrl + Shift + F` | 格式化 SQL |
| `Cmd/Ctrl + F` | 查找与替换 |
| `Cmd/Ctrl + S` | 保存表设计 / 提交暂存更改 / 导出 SQL |
| `Cmd/Ctrl + K` | 全局快速搜索 |
| `Cmd/Ctrl + T` / `Cmd/Ctrl + W` | 新建标签页 / 关闭当前标签页 |
| `Cmd/Ctrl + 1–9` | 快速切换标签页 |
| `Cmd/Ctrl + Shift + D` | 收藏当前标签页 |
| `Cmd/Ctrl + B` / `Cmd/Ctrl + R` / `Cmd/Ctrl + ,` | 切换侧边栏 / 刷新连接 / 打开设置 |
| `Cmd/Ctrl + C` / `Shift + C` / `A` | 结果表格：复制 / 带表头复制 / 全选 |

## 性能基准

下表中**冷启动、内存拆解（活动监视器 / `vmmap`）、DMG 安装包体积、空闲 CPU** 均为 macOS arm64 Release 包实测值（Apple Silicon，macOS 15.6，1280×800 Retina 窗口）；其余为典型环境下的参考值，实际表现随硬件、网络与数据量变化，欢迎提交实测结果的 PR。

| 指标 | ControlDB 表现 | 说明 |
| :--- | :--- | :--- |
| 冷启动 → 内存稳定 | **0.85 s** | 实测 0.82–0.86 s，进程启动到 footprint 稳定 |
| 空闲物理内存（稳态） | **76.3 MB** | `vmmap` 实测 `Physical footprint` 76.3 MB（峰值 102.0 MB），单标签运行 10 分钟后采样 |
| Rust 业务堆内存（`vmmap`） | **28.7 MB** | `MALLOC` 实际分配 28.7 MB（`DIRTY+SWAP` 34.2 MB，碎片率 16%；刚启动单标签时为 18.1 MB） |
| 9 个空查询标签 | **102.4 MB** | 全局共享单个 `tree-sitter-sql` 编辑器，7 线程 |
| 9 个千行查询标签 | **119.6 MB** | 每页 1000 行 × 15 列（9000 行增量约 **+17.2 MB** / 1.9 MB/千行），10 线程 |
| DMG 安装包体积 | **18.9 MB** | 19,813,716 B；可执行文件 54.5 MiB |
| 空闲 CPU | **0.6%** | 14 秒无连接观测均值；启动期 CPU 时间 0.20 s |
| 111 张表元数据加载 | **0.9 s** | 字段补全后台异步同步，不阻塞编辑 |
| SQL 自动补全响应 | **P99 < 8 ms** | 上下文感知库/表/列/Redis 命令 |
| 简单查询端到端耗时 | **1–3 ms** | 万行以内本地 MySQL（见上方截图状态栏） |
| 百万行结果首屏渲染 | **< 120 ms** | 虚拟滚动，仅绘制视口行 |
| 结果网格滚动帧率 | **120 FPS** | ProMotion 屏；60 Hz 屏稳定 60 FPS |
| CSV 流式导出 | **180 MB/s** | 100 万行约 5.6 s，恒定内存 |
| JSON / SQL `INSERT` 导出 | **120 / 95 MB/s** | 流式写盘 |
| Excel (`.xlsx`) 流式导出 | **60 MB/s** | 不整表入内存 |
| CSV / JSON 批量导入 | **150 MB/s** | 流式解析 + 分批提交 |
| 表设计器增量 DDL 生成 | **< 2 ms** | 字段/索引/外键变更实时预览 |
| ER 关系智能推断（100 张表） | **< 150 ms** | 外键 + 命名约定双通道 |

**内存构成说明（`vmmap -summary`，运行 10 分钟后稳态 `Physical footprint` = 76.3 MB，峰值 102.0 MB；`DIRTY` 9.4 MB + `SWAPPED` 66.9 MB）：**

- **`MALLOC_*`（34.2 MB / 实际分配 28.7 MB，44.8%）**：ControlDB 全部 Rust 业务内存（GPUI、Tokio 限流运行时、驱动池、`tree-sitter-sql` 编辑器、元数据与 tab 状态；碎片率 16%）。
- **`IOSurface`（12.1 MB，15.9%）**：稳态采样下的窗口画布（11 个小/回收后 surface；活跃渲染期 4 张 Retina `CAMetalLayer` 三重缓冲可升至约 48.1 MB）。
- **`IOAccelerator (graphics)`（10.2 MB，13.4%）** 与 **`CG image`（8.4 MB，11.0%）**：Metal 纹理图集/顶点缓冲与图片缓存。
- **`CoreUI` / `CoreAnimation` / 系统动态库等（~11.4 MB，14.9%）**。

实现上没有中间层：Rust 异步驱动直连数据库，GPUI 直接调用 GPU 合成界面，所有查询标签页共享单个 `tree-sitter-sql` 编辑器，结果集按 `Arc` 零拷贝共享并按需虚拟滚动，导入导出全程流式处理，不经过 WebView、GC 或额外的 IPC。

## 项目结构

```text
dbm/
├── Cargo.toml                         # Cargo Workspace 根配置
├── scripts/
│   ├── package_macos.sh               # macOS .app / .dmg 一键打包脚本
│   ├── package_linux.sh               # Linux .tar.gz / .deb 一键打包脚本
│   └── package_windows.ps1            # Windows 便携版 .zip 打包脚本
└── crates/
    ├── dbm-core/                      # 领域模型、DatabaseDriver trait、流式导出、DDL Diff、本地持久化
    ├── dbm-app/                       # GPUI 桌面端主应用
    │   ├── assets/
    │   │   ├── locales/               # 9 种内置 JSON 多语言包
    │   │   ├── screenshots/           # README 界面截图
    │   │   └── ...                    # 应用 Logo、AppIcon.icns 及各引擎图标
    │   └── src/
    │       ├── main.rs                # 入口与窗口初始化
    │       ├── i18n/                  # JSON 国际化引擎与自定义语言包加载
    │       ├── runtime/               # Tokio 异步运行时桥接
    │       ├── services/              # AI Agent 客户端、自动重连驱动池、SSH 隧道、SQL 自动补全、原生文件对话框
    │       ├── state/                 # 工作区与查询执行状态
    │       └── ui/                    # 按职责拆分的 UI 模块（AI 侧边栏、视图、会话、查询、主题与壁纸、转储弹窗、设计器等）
    └── drivers/                       # 独立数据库驱动 crates
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## 下载安装

点击下方链接直接下载 **v0.3.0** 预编译安装包，或前往 [**所有版本 (GitHub Releases)**](../../releases) 查看历史版本与校验文件 `SHA256SUMS.txt`：

| 平台 | 直链下载 | 说明 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.3.0-macos-aarch64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg) | M1 / M2 / M3 / M4 芯片；若首次打开被拦截请执行 `xattr -cr /Applications/ControlDB.app` |
| **macOS (Intel)** | [`ControlDB-0.3.0-macos-x86_64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg) | Intel Mac |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.3.0-linux-amd64.deb`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb) | x86_64，使用 `sudo dpkg -i` 安装 |
| **Linux (通用便携版)** | [`ControlDB-0.3.0-linux-x86_64.tar.gz`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz) | x86_64，解压后运行 `./install.sh` 或直接执行 `ControlDB` |
| **Windows (x86_64)** | [`ControlDB-0.3.0-windows-x86_64.zip`](../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip) | 绿色便携版，解压后双击 `ControlDB.exe` 即可运行 |

## 快速开始

### 环境要求

- **Rust**：最新稳定版 Rust（支持 Rust 2024 Edition，建议 `rustup update stable`）
- **macOS**：已安装 Xcode Command Line Tools（`xcode-select --install`）
- **Linux**：桌面环境（Wayland 或 X11 + Vulkan 驱动），以及常用构建依赖（`pkg-config`、`libxkbcommon-dev`、`libfontconfig1-dev` 等）；文件对话框推荐安装 `zenity` 或 `kdialog`，系统凭据存储可选安装 `libsecret-tools`（`secret-tool`）
- **Windows**：已安装 Visual Studio Build Tools（MSVC C++ 工具链）与 Windows SDK

### 本地开发与编译（macOS / Linux / Windows）

```bash
# 开发模式编译并启动 ControlDB
cargo run -p dbm-app

# 构建 Release 可执行文件
cargo build --release -p dbm-app

# 运行单元测试
cargo test --workspace
```

### 打包发布（macOS / Linux / Windows）

所有平台产物默认输出至 `dist/` 目录：

#### macOS（`.app` & `.dmg`）

```bash
# 默认 ad-hoc 签名打包
bash scripts/package_macos.sh

# 使用 Apple Developer ID 签名（可选）
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **提示**：若分发未经过 Apple 公证（ad-hoc 签名）的 `.dmg`，首次打开时若遇到 macOS 安全拦截，可在终端执行：
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

#### Linux（`.tar.gz` & `.deb`）

```bash
# 生成便携版 .tar.gz（含 .desktop 与 install.sh）；如本机已安装 dpkg-deb 会同时生成 .deb
bash scripts/package_linux.sh
```

#### Windows（便携版 `.zip`）

```powershell
# 在 PowerShell 中构建并打包为便携版 .zip
powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
```

## 开源协议

本项目基于 [Apache-2.0 License](LICENSE) 开源。
