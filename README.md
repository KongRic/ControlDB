<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  基于 <strong>100% Pure Rust + GPUI</strong> 构建的高性能原生跨平台数据库与数仓管理工具
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU 加速渲染</code> · <code>Apache-2.0</code> · <code>macOS</code>
</p>

---

**ControlDB** 摒弃 Electron / WebView 的内存与启动开销，直接采用 Rust 异步驱动与 GPUI GPU 加速渲染，为日常研发与数据工程提供轻量、流畅、原生级的多数据库统一工作台。

## 支持的数据库与数仓

| 引擎 | 类型 | 连接协议 / 驱动 | 特色支持 |
| :--- | :--- | :--- | :--- |
| **MySQL** | 关系型数据库 | `mysql_async` | 完整 DDL/DML、表设计器、Processlist、库/表转储 |
| **PostgreSQL** | 关系型数据库 | `tokio-postgres` | Schema 隔离、类型转换 `ALTER ... USING`、EXPLAIN |
| **Hologres** | 实时数仓 | PostgreSQL 协议 | 分区/列存查询、实时元数据浏览、活跃会话治理 |
| **Apache Doris** | OLAP 数仓 | MySQL 协议 | 大表分页查询、元数据缓存、流式导出 |
| **Redis** | 键值内存库 | `redis` (`tokio-comp`) | 冒号命名空间树形分组、Key/TTL/类型可视化浏览与编辑 |
| **SQLite** | 嵌入式数据库 | `rusqlite` (bundled) | 零依赖本地打开 `.db` / `.sqlite` |
| **Microsoft Access** | 桌面数据库 | 原生/本地驱动 | `.mdb` / `.accdb` 表浏览与查询 |

## 核心特性

- **多标签独立连接上下文**：每个查询标签页独立维护自己的数据库连接与当前库，支持在工具栏右上角快速切换；不同窗口可同时操作不同环境的库互不干扰。
- **会话状态持久化**：自动保存已打开的查询标签页、SQL 内容、绑定的连接/库及面板布局，重启后无感恢复上次工作现场。
- **生产级连接安全与容错**：
  - 支持 **SSH 跳板机隧道**、**TLS/SSL 加密**、**macOS Keychain 凭据存储**。
  - 内置 **DEV / STAGING / PROD 环境标签**、**只读保护模式**与高危 SQL（`DROP` / `TRUNCATE` / 无 `WHERE` 的 `UPDATE`/`DELETE`）二次确认拦截。
  - **断线自动重连**：网络波动或服务端超时断开时自动重建驱动连接，对元数据与幂等读查询自动重试。
- **专业 SQL 编辑器与结果网格**：
  - `tree-sitter-sql` 语法高亮、上下文智能自动补全（库/表/列/Redis 命令）、SQL 格式化、多语句拆分、当前语句执行与 `EXPLAIN` 执行计划。
  - 虚拟滚动数据表，支持列排序（保持滚动位置与列宽）、前端快速过滤与服务端 `WHERE`/`ORDER BY` 过滤、单元格行内编辑/暂存批量提交、大文本/JSON 弹窗查看器。
- **大结果集流式导出与数据导入**：支持 CSV（UTF-8 BOM）、JSON、SQL `INSERT`、Excel (`.xlsx`) 流式写盘导出，以及 CSV/JSON 批量导入。
- **一站式数据库工具箱**：
  - **可视化表设计器**：新建表与 `ALTER TABLE` 增量 DDL 生成（支持列重排、字符集/排序规则、主键与 `AUTO_INCREMENT` 联动、索引、外键及表选项）。
  - **高级工具**：全局快搜（`Cmd+K`）、活跃会话监控与 Kill（Processlist）、表结构对比（Schema Diff）、跨库数据传输（Data Transfer）、ER 关系图、SQL 历史/代码片段/书签。
- **原生体验**：中英文双语切换、浅色/深色主题、macOS 原生菜单栏。

## 项目结构

```text
dbm/
├── Cargo.toml                         # Cargo Workspace 根配置
├── scripts/
│   └── package_macos.sh               # macOS .app / .dmg 一键打包脚本
└── crates/
    ├── dbm-core/                      # 领域模型、DatabaseDriver trait、流式导出、DDL Diff、本地持久化
    ├── dbm-app/                       # GPUI 桌面端主应用
    │   ├── assets/                    # 应用 Logo、AppIcon.icns 及各引擎图标
    │   └── src/
    │       ├── main.rs                # 入口与窗口初始化
    │       ├── i18n/                  # 中英文双语文案
    │       ├── runtime/               # Tokio 异步运行时桥接
    │       ├── services/              # 自动重连驱动池、SSH 隧道、SQL 自动补全
    │       ├── state/                 # 工作区与查询执行状态
    │       └── ui/                    # 按职责拆分的 UI 模块（视图、会话、查询、工具、设计器等）
    └── drivers/                       # 独立数据库驱动 crates
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## 快速开始

### 环境要求

- **Rust**：最新稳定版 Rust（支持 Rust 2024 Edition，建议 `rustup update stable`）
- **macOS**：已安装 Xcode Command Line Tools（`xcode-select --install`）

### 本地开发运行

```bash
# 编译并启动 ControlDB
cargo run -p dbm-app

# 运行单元测试
cargo test --workspace
```

### 打包 macOS `.app` 与 `.dmg`

```bash
# 默认 ad-hoc 签名打包（产物输出至 dist/）
bash scripts/package_macos.sh

# 使用 Apple Developer ID 签名（可选）
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **提示**：若分发未经过 Apple 公证（ad-hoc 签名）的 `.dmg`，首次打开时若遇到 macOS 安全拦截，可在终端执行：
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

## 开源协议

本项目基于 [Apache-2.0 License](LICENSE) 开源。
