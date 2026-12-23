/// Supported UI locales. Defaults to Simplified Chinese (`ZhCn`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    ZhCn,
    EnUs,
}

impl Locale {
    pub fn toggle(self) -> Self {
        match self {
            Locale::ZhCn => Locale::EnUs,
            Locale::EnUs => Locale::ZhCn,
        }
    }

    pub fn switch_button_label(self) -> &'static str {
        match self {
            Locale::ZhCn => "中 / EN",
            Locale::EnUs => "EN / 中",
        }
    }

    // --- Sidebar ---
    pub fn connections_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "连接管理",
            Locale::EnUs => "Connections",
        }
    }

    pub fn new_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "新建",
            Locale::EnUs => "New",
        }
    }

    pub fn edit_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "编辑",
            Locale::EnUs => "Edit",
        }
    }

    pub fn delete_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "删除",
            Locale::EnUs => "Del",
        }
    }

    pub fn refresh_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "刷新",
            Locale::EnUs => "Refresh",
        }
    }

    pub fn search_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "搜索数据库或表名...",
            Locale::EnUs => "Filter databases or tables...",
        }
    }

    pub fn load_all_dbs_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "加载全部数据库",
            Locale::EnUs => "Load all databases",
        }
    }

    pub fn empty_connections_hint(self) -> &'static str {
        match self {
            Locale::ZhCn => "暂无已保存连接，点击右上角「新建」添加数据库连接。",
            Locale::EnUs => "No saved connections yet. Click 'New' to add a database connection.",
        }
    }

    // --- Connection Modal ---
    pub fn new_conn_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "新建数据库连接",
            Locale::EnUs => "New Database Connection",
        }
    }

    pub fn edit_conn_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "编辑数据库连接",
            Locale::EnUs => "Edit Database Connection",
        }
    }

    pub fn field_engine(self) -> &'static str {
        match self {
            Locale::ZhCn => "数据库类型",
            Locale::EnUs => "Engine",
        }
    }

    pub fn field_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "连接名称",
            Locale::EnUs => "Name",
        }
    }

    pub fn field_file_path(self) -> &'static str {
        match self {
            Locale::ZhCn => "本地文件路径",
            Locale::EnUs => "Local File Path",
        }
    }

    pub fn placeholder_file_path(self) -> &'static str {
        match self {
            Locale::ZhCn => "如：~/Desktop/data.db 或 ~/Desktop/sales.accdb",
            Locale::EnUs => "e.g. ~/Desktop/data.db or ~/Desktop/sales.accdb",
        }
    }

    pub fn access_readonly_hint(self) -> &'static str {
        match self {
            Locale::ZhCn => "提示：macOS 下 Access (.mdb/.accdb) 为只读模式，需先安装 mdbtools（brew install mdbtools）。",
            Locale::EnUs => "Note: Access (.mdb/.accdb) is read-only on macOS and requires mdbtools (brew install mdbtools).",
        }
    }

    pub fn field_host(self) -> &'static str {
        match self {
            Locale::ZhCn => "主机地址",
            Locale::EnUs => "Host",
        }
    }

    pub fn field_port(self) -> &'static str {
        match self {
            Locale::ZhCn => "端口",
            Locale::EnUs => "Port",
        }
    }

    pub fn field_username(self) -> &'static str {
        match self {
            Locale::ZhCn => "用户名",
            Locale::EnUs => "Username",
        }
    }

    pub fn field_username_optional(self) -> &'static str {
        match self {
            Locale::ZhCn => "用户名（可选，Redis 6+ ACL 使用）",
            Locale::EnUs => "Username (optional, for Redis 6+ ACL)",
        }
    }

    pub fn field_password(self) -> &'static str {
        match self {
            Locale::ZhCn => "密码",
            Locale::EnUs => "Password",
        }
    }

    pub fn field_database(self) -> &'static str {
        match self {
            Locale::ZhCn => "指定数据库（可选，多个用逗号分隔）",
            Locale::EnUs => "Databases (optional, comma-separated)",
        }
    }

    pub fn field_redis_db(self) -> &'static str {
        match self {
            Locale::ZhCn => "默认 DB 编号（可选，如 0）",
            Locale::EnUs => "Default DB index (optional, e.g. 0)",
        }
    }

    pub fn default_conn_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "本地 MySQL",
            Locale::EnUs => "Local MySQL",
        }
    }

    pub fn err_file_path_empty(self) -> &'static str {
        match self {
            Locale::ZhCn => "本地文件路径不能为空。",
            Locale::EnUs => "File path cannot be empty.",
        }
    }

    pub fn placeholder_password(self) -> &'static str {
        match self {
            Locale::ZhCn => "密码（可选）",
            Locale::EnUs => "Password (optional)",
        }
    }

    pub fn placeholder_database(self) -> &'static str {
        match self {
            Locale::ZhCn => "如：order_db, user_db（留空则加载全部库）",
            Locale::EnUs => "e.g. order_db, user_db (blank loads all)",
        }
    }

    pub fn test_conn_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "测试连接",
            Locale::EnUs => "Test Connection",
        }
    }

    pub fn testing_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "测试中...",
            Locale::EnUs => "Testing...",
        }
    }

    pub fn cancel_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "取消",
            Locale::EnUs => "Cancel",
        }
    }

    pub fn save_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "保存",
            Locale::EnUs => "Save",
        }
    }

    pub fn err_host_empty(self) -> &'static str {
        match self {
            Locale::ZhCn => "主机地址不能为空。",
            Locale::EnUs => "Host cannot be empty.",
        }
    }

    pub fn err_user_empty(self) -> &'static str {
        match self {
            Locale::ZhCn => "用户名不能为空。",
            Locale::EnUs => "Username cannot be empty.",
        }
    }

    pub fn err_invalid_port(self, raw: &str) -> String {
        match self {
            Locale::ZhCn => format!("端口号无效：'{raw}'"),
            Locale::EnUs => format!("Invalid port number: '{raw}'"),
        }
    }

    pub fn test_success(self) -> &'static str {
        match self {
            Locale::ZhCn => "连接成功！",
            Locale::EnUs => "Connection succeeded!",
        }
    }

    // --- SQL Workspace ---
    pub fn run_sql_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "执行 SQL (⌘↵)",
            Locale::EnUs => "Run (⌘↵)",
        }
    }

    pub fn running_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "执行中...",
            Locale::EnUs => "Running...",
        }
    }

    pub fn clear_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "清空",
            Locale::EnUs => "Clear",
        }
    }

    pub fn query_tab_title(self, index: usize) -> String {
        match self {
            Locale::ZhCn => format!("查询 {index}"),
            Locale::EnUs => format!("Query {index}"),
        }
    }

    pub fn export_csv_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "导出 CSV",
            Locale::EnUs => "Export CSV",
        }
    }

    pub fn no_connection_selected(self) -> &'static str {
        match self {
            Locale::ZhCn => "未选择连接",
            Locale::EnUs => "No connection selected",
        }
    }

    pub fn no_database_selected(self) -> &'static str {
        match self {
            Locale::ZhCn => "未选择数据库",
            Locale::EnUs => "(no database)",
        }
    }

    pub fn idle_hint(self) -> &'static str {
        match self {
            Locale::ZhCn => "在上方输入 SQL 后按 ⌘+Enter 或点击「执行 SQL」（无 LIMIT 时默认每页 1000 行），或点击左侧数据表打开新标签页预览。",
            Locale::EnUs => "Write SQL above and press ⌘+Enter or click 'Run' (defaults to 1000 rows/page when LIMIT is omitted), or click a table on the left.",
        }
    }

    pub fn prev_page_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "上一页",
            Locale::EnUs => "Prev",
        }
    }

    pub fn next_page_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "下一页",
            Locale::EnUs => "Next",
        }
    }

    pub fn page_indicator_short(self, page: usize) -> String {
        match self {
            Locale::ZhCn => format!("第 {page} 页"),
            Locale::EnUs => format!("Page {page}"),
        }
    }

    pub fn executing_hint(self) -> &'static str {
        match self {
            Locale::ZhCn => "正在向 MySQL 执行查询...",
            Locale::EnUs => "Executing query against MySQL...",
        }
    }

    pub fn empty_result_hint(self) -> &'static str {
        match self {
            Locale::ZhCn => "查询结果为空。",
            Locale::EnUs => "Result set is empty.",
        }
    }

    pub fn query_ok(self, affected: u64, elapsed_ms: u128) -> String {
        match self {
            Locale::ZhCn => format!("执行成功，影响 {affected} 行（耗时 {elapsed_ms} ms）。"),
            Locale::EnUs => format!("Query OK, {affected} row(s) affected ({elapsed_ms} ms)."),
        }
    }

    // --- Status Bar ---
    pub fn status_ready(self) -> &'static str {
        match self {
            Locale::ZhCn => "就绪。请新建或选择一个 MySQL 连接开始使用。",
            Locale::EnUs => "Ready. Create or select a MySQL connection to begin.",
        }
    }

    pub fn status_ready_short(self) -> &'static str {
        match self {
            Locale::ZhCn => "就绪",
            Locale::EnUs => "Ready",
        }
    }

    pub fn status_saved(self, name: &str) -> String {
        match self {
            Locale::ZhCn => format!("已保存连接「{name}」。"),
            Locale::EnUs => format!("Saved connection '{name}'."),
        }
    }

    pub fn status_deleted(self) -> &'static str {
        match self {
            Locale::ZhCn => "连接已删除。",
            Locale::EnUs => "Connection deleted.",
        }
    }

    pub fn status_save_failed(self, err: &str) -> String {
        match self {
            Locale::ZhCn => format!("保存连接配置失败：{err}"),
            Locale::EnUs => format!("Failed to save connections: {err}"),
        }
    }

    pub fn status_connecting(self, name: &str) -> String {
        match self {
            Locale::ZhCn => format!("正在连接「{name}」..."),
            Locale::EnUs => format!("Connecting to '{name}'..."),
        }
    }

    pub fn status_loaded_dbs(self, count: usize, name: &str) -> String {
        match self {
            Locale::ZhCn => format!("已从「{name}」加载 {count} 个数据库。"),
            Locale::EnUs => format!("Loaded {count} database(s) from '{name}'."),
        }
    }

    pub fn status_using_designated_dbs(self, count: usize, name: &str) -> String {
        match self {
            Locale::ZhCn => format!("「{name}」已按配置直接显示 {count} 个指定数据库（跳过全量拉取）。"),
            Locale::EnUs => format!("Showing {count} designated database(s) for '{name}' (skipped full scan)."),
        }
    }

    pub fn status_conn_error(self, err: &str) -> String {
        match self {
            Locale::ZhCn => format!("连接失败：{err}"),
            Locale::EnUs => format!("Connection error: {err}"),
        }
    }

    pub fn status_loading_tables(self, db: &str) -> String {
        match self {
            Locale::ZhCn => format!("正在加载数据库 `{db}` 的数据表..."),
            Locale::EnUs => format!("Loading tables for `{db}`..."),
        }
    }

    pub fn status_loaded_tables(self, count: usize, db: &str) -> String {
        match self {
            Locale::ZhCn => format!("已加载数据库 `{db}` 中的 {count} 张表（字段补全正在后台同步）。"),
            Locale::EnUs => format!("Loaded {count} table(s) in `{db}` (columns syncing in background)."),
        }
    }

    pub fn status_tables_error(self, err: &str) -> String {
        match self {
            Locale::ZhCn => format!("加载数据表失败：{err}"),
            Locale::EnUs => format!("Failed to list tables: {err}"),
        }
    }

    pub fn status_sql_empty(self) -> &'static str {
        match self {
            Locale::ZhCn => "SQL 编辑器内容为空。",
            Locale::EnUs => "SQL editor is empty.",
        }
    }

    pub fn status_select_conn_first(self) -> &'static str {
        match self {
            Locale::ZhCn => "请先在左侧选择一个 MySQL 连接。",
            Locale::EnUs => "Select a MySQL connection first.",
        }
    }

    pub fn status_running_sql(self) -> &'static str {
        match self {
            Locale::ZhCn => "正在执行 SQL 查询...",
            Locale::EnUs => "Running SQL query...",
        }
    }

    pub fn status_tabular_summary(self, rows: usize, cols: usize, elapsed_ms: u128) -> String {
        match self {
            Locale::ZhCn => format!("共 {rows} 行，{cols} 列 • 耗时 {elapsed_ms} ms"),
            Locale::EnUs => format!("{rows} row(s), {cols} column(s) • {elapsed_ms} ms"),
        }
    }

    pub fn status_paginated_summary(
        self,
        page: usize,
        rows: usize,
        cols: usize,
        elapsed_ms: u128,
        has_next: bool,
    ) -> String {
        match self {
            Locale::ZhCn => {
                let more = if has_next {
                    "（可点击下一页）"
                } else {
                    "（已是最后一页）"
                };
                format!("第 {page} 页 • 本页 {rows} 行，{cols} 列 • 耗时 {elapsed_ms} ms{more}")
            }
            Locale::EnUs => {
                let more = if has_next {
                    " (more available)"
                } else {
                    " (end of results)"
                };
                format!("Page {page} • {rows} row(s), {cols} column(s) • {elapsed_ms} ms{more}")
            }
        }
    }

    pub fn status_query_failed(self) -> &'static str {
        match self {
            Locale::ZhCn => "查询执行失败。",
            Locale::EnUs => "Query failed.",
        }
    }

    pub fn status_locale_switched(self) -> &'static str {
        match self {
            Locale::ZhCn => "已切换为简体中文。",
            Locale::EnUs => "Switched to English.",
        }
    }

    pub fn status_exported_csv(self, file_name: &str) -> String {
        match self {
            Locale::ZhCn => format!("已导出 CSV 到下载目录：{file_name}"),
            Locale::EnUs => format!("Exported CSV to Downloads: {file_name}"),
        }
    }

    pub fn status_export_failed(self, err: &str) -> String {
        match self {
            Locale::ZhCn => format!("导出 CSV 失败：{err}"),
            Locale::EnUs => format!("CSV export failed: {err}"),
        }
    }

    // --- P0 / P1 Extensions ---
    pub fn tls_toggle_label(self) -> &'static str {
        match self {
            Locale::ZhCn => "启用 TLS / SSL 加密",
            Locale::EnUs => "Enable TLS / SSL",
        }
    }

    pub fn ssh_toggle_label(self) -> &'static str {
        match self {
            Locale::ZhCn => "SSH 跳板机隧道",
            Locale::EnUs => "SSH Tunnel",
        }
    }

    pub fn field_ssh_host(self) -> &'static str {
        match self {
            Locale::ZhCn => "SSH 主机",
            Locale::EnUs => "SSH Host",
        }
    }

    pub fn field_ssh_port(self) -> &'static str {
        match self {
            Locale::ZhCn => "SSH 端口",
            Locale::EnUs => "SSH Port",
        }
    }

    pub fn field_ssh_user(self) -> &'static str {
        match self {
            Locale::ZhCn => "SSH 用户名",
            Locale::EnUs => "SSH User",
        }
    }

    pub fn field_ssh_key(self) -> &'static str {
        match self {
            Locale::ZhCn => "私钥路径（可选，留空走 ssh-agent）",
            Locale::EnUs => "Private Key Path (optional)",
        }
    }

    pub fn format_sql_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "格式化",
            Locale::EnUs => "Format",
        }
    }

    pub fn history_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "历史",
            Locale::EnUs => "History",
        }
    }

    pub fn structure_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "结构",
            Locale::EnUs => "DDL",
        }
    }

    pub fn insert_row_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "+ 新增行",
            Locale::EnUs => "+ Insert Row",
        }
    }

    pub fn copy_cell_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制值",
            Locale::EnUs => "Copy Cell",
        }
    }

    pub fn copy_row_json_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制行 JSON",
            Locale::EnUs => "Copy Row JSON",
        }
    }

    pub fn copy_row_insert_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制 INSERT",
            Locale::EnUs => "Copy INSERT",
        }
    }

    pub fn preview_update_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "预览 UPDATE",
            Locale::EnUs => "Preview UPDATE",
        }
    }

    pub fn apply_update_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "保存修改",
            Locale::EnUs => "Apply Update",
        }
    }

    pub fn history_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "SQL 执行历史（最近 200 条）",
            Locale::EnUs => "Query History (Last 200)",
        }
    }

    pub fn history_empty(self) -> &'static str {
        match self {
            Locale::ZhCn => "暂无执行历史。运行任意 SQL 或命令后将自动记录在此。",
            Locale::EnUs => "No query history yet. Executed queries will appear here.",
        }
    }

    pub fn clear_history_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "清空历史",
            Locale::EnUs => "Clear History",
        }
    }

    pub fn close_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "关闭",
            Locale::EnUs => "Close",
        }
    }

    pub fn status_copied(self) -> &'static str {
        match self {
            Locale::ZhCn => "已复制到剪贴板。",
            Locale::EnUs => "Copied to clipboard.",
        }
    }

    pub fn status_formatted(self) -> &'static str {
        match self {
            Locale::ZhCn => "SQL 已格式化。",
            Locale::EnUs => "SQL formatted.",
        }
    }

    pub fn cell_inspector_title(self, row_one_based: usize, col_name: &str) -> String {
        match self {
            Locale::ZhCn => format!("第 {row_one_based} 行 · {col_name}"),
            Locale::EnUs => format!("Row {row_one_based} · {col_name}"),
        }
    }

    pub fn cell_edit_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "输入新值（输入 NULL 设为 NULL）...",
            Locale::EnUs => "Enter new value (type NULL for SQL NULL)...",
        }
    }

    pub fn menu_open_table(self) -> &'static str {
        match self {
            Locale::ZhCn => "打开表",
            Locale::EnUs => "Open Table",
        }
    }

    pub fn menu_show_structure(self) -> &'static str {
        match self {
            Locale::ZhCn => "展示表结构 (DDL)",
            Locale::EnUs => "Show Structure (DDL)",
        }
    }

    pub fn menu_copy_table_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制表名",
            Locale::EnUs => "Copy Table Name",
        }
    }

    // --- P2 Extensions ---
    pub fn stop_sql_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "停止",
            Locale::EnUs => "Stop",
        }
    }

    pub fn snippets_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "片段",
            Locale::EnUs => "Snippets",
        }
    }

    pub fn snippets_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "常用 SQL 片段库",
            Locale::EnUs => "SQL Snippets",
        }
    }

    pub fn snippet_title_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "输入片段标题，将当前编辑器 SQL 保存为片段...",
            Locale::EnUs => "Snippet title to save current editor SQL...",
        }
    }

    pub fn save_snippet_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "保存当前 SQL",
            Locale::EnUs => "Save Current SQL",
        }
    }

    pub fn result_filter_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "快速过滤当前结果行...",
            Locale::EnUs => "Filter result rows...",
        }
    }

    pub fn result_tab_label(self, idx_one_based: usize) -> String {
        match self {
            Locale::ZhCn => format!("结果 {idx_one_based}"),
            Locale::EnUs => format!("Result {idx_one_based}"),
        }
    }

    pub fn delete_row_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "删除行",
            Locale::EnUs => "Delete Row",
        }
    }

    pub fn preview_delete_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "预览 DELETE",
            Locale::EnUs => "Preview DELETE",
        }
    }

    pub fn status_cancelled(self) -> &'static str {
        match self {
            Locale::ZhCn => "已取消当前查询。",
            Locale::EnUs => "Query cancelled.",
        }
    }

    pub fn status_snippet_saved(self, title: &str) -> String {
        match self {
            Locale::ZhCn => format!("已保存 SQL 片段「{title}」。"),
            Locale::EnUs => format!("Saved SQL snippet '{title}'."),
        }
    }

    pub fn menu_new_query(self) -> &'static str {
        match self {
            Locale::ZhCn => "新建查询",
            Locale::EnUs => "New Query",
        }
    }

    pub fn menu_refresh(self) -> &'static str {
        match self {
            Locale::ZhCn => "刷新",
            Locale::EnUs => "Refresh",
        }
    }

    pub fn menu_edit_conn(self) -> &'static str {
        match self {
            Locale::ZhCn => "编辑连接",
            Locale::EnUs => "Edit Connection",
        }
    }

    pub fn menu_duplicate_conn(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制连接",
            Locale::EnUs => "Duplicate Connection",
        }
    }

    pub fn menu_delete_conn(self) -> &'static str {
        match self {
            Locale::ZhCn => "删除连接",
            Locale::EnUs => "Delete Connection",
        }
    }

    pub fn menu_pin_db(self, pinned: bool) -> &'static str {
        match (self, pinned) {
            (Locale::ZhCn, true) => "取消置顶",
            (Locale::ZhCn, false) => "置顶数据库",
            (Locale::EnUs, true) => "Unpin Database",
            (Locale::EnUs, false) => "Pin Database",
        }
    }

    pub fn menu_copy_db_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制库名",
            Locale::EnUs => "Copy Database Name",
        }
    }

    // --- Top Menu Bar, Bookmarks & Settings ---
    pub fn top_menu_file(self) -> &'static str {
        match self {
            Locale::ZhCn => "文件",
            Locale::EnUs => "File",
        }
    }

    pub fn top_menu_edit(self) -> &'static str {
        match self {
            Locale::ZhCn => "编辑",
            Locale::EnUs => "Edit",
        }
    }

    pub fn top_menu_view(self) -> &'static str {
        match self {
            Locale::ZhCn => "显示",
            Locale::EnUs => "View",
        }
    }

    pub fn top_menu_query(self) -> &'static str {
        match self {
            Locale::ZhCn => "查询",
            Locale::EnUs => "Query",
        }
    }

    pub fn top_menu_bookmarks(self) -> &'static str {
        match self {
            Locale::ZhCn => "书签",
            Locale::EnUs => "Bookmarks",
        }
    }

    pub fn top_menu_settings(self) -> &'static str {
        match self {
            Locale::ZhCn => "设置",
            Locale::EnUs => "Settings",
        }
    }

    pub fn menu_new_connection(self) -> &'static str {
        match self {
            Locale::ZhCn => "新建数据库连接",
            Locale::EnUs => "New Connection",
        }
    }

    pub fn menu_import_sql(self) -> &'static str {
        match self {
            Locale::ZhCn => "导入 .sql 文件...",
            Locale::EnUs => "Import .sql File...",
        }
    }

    pub fn menu_export_sql(self) -> &'static str {
        match self {
            Locale::ZhCn => "导出当前 SQL (.sql)",
            Locale::EnUs => "Export SQL (.sql)",
        }
    }

    pub fn menu_close_tab(self) -> &'static str {
        match self {
            Locale::ZhCn => "关闭当前标签页",
            Locale::EnUs => "Close Current Tab",
        }
    }

    pub fn menu_toggle_comment(self) -> &'static str {
        match self {
            Locale::ZhCn => "切换行注释 (--)",
            Locale::EnUs => "Toggle Line Comment",
        }
    }

    pub fn menu_uppercase_sql(self) -> &'static str {
        match self {
            Locale::ZhCn => "转为大写 SQL",
            Locale::EnUs => "Uppercase SQL",
        }
    }

    pub fn menu_copy_sql(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制当前 SQL",
            Locale::EnUs => "Copy Current SQL",
        }
    }

    pub fn menu_clear_editor(self) -> &'static str {
        match self {
            Locale::ZhCn => "清空编辑器",
            Locale::EnUs => "Clear Editor",
        }
    }

    pub fn menu_toggle_sidebar(self, visible: bool) -> &'static str {
        match (self, visible) {
            (Locale::ZhCn, true) => "隐藏左侧边栏",
            (Locale::ZhCn, false) => "显示左侧边栏",
            (Locale::EnUs, true) => "Hide Sidebar",
            (Locale::EnUs, false) => "Show Sidebar",
        }
    }

    pub fn menu_toggle_result_panel(self, visible: bool) -> &'static str {
        match (self, visible) {
            (Locale::ZhCn, true) => "隐藏结果面板",
            (Locale::ZhCn, false) => "显示结果面板",
            (Locale::EnUs, true) => "Hide Result Panel",
            (Locale::EnUs, false) => "Show Result Panel",
        }
    }

    pub fn menu_toggle_theme(self, dark: bool) -> &'static str {
        match (self, dark) {
            (Locale::ZhCn, true) => "切换为浅色主题",
            (Locale::ZhCn, false) => "切换为深色主题",
            (Locale::EnUs, true) => "Switch to Light Theme",
            (Locale::EnUs, false) => "Switch to Dark Theme",
        }
    }

    pub fn menu_refresh_active_conn(self) -> &'static str {
        match self {
            Locale::ZhCn => "刷新当前连接",
            Locale::EnUs => "Refresh Active Connection",
        }
    }

    pub fn menu_bookmark_current(self) -> &'static str {
        match self {
            Locale::ZhCn => "收藏当前标签页",
            Locale::EnUs => "Bookmark Current Tab",
        }
    }

    pub fn menu_manage_bookmarks(self) -> &'static str {
        match self {
            Locale::ZhCn => "管理书签...",
            Locale::EnUs => "Manage Bookmarks...",
        }
    }

    pub fn bookmarks_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "书签管理",
            Locale::EnUs => "Bookmarks",
        }
    }

    pub fn bookmarks_empty(self) -> &'static str {
        match self {
            Locale::ZhCn => "暂无书签。按 ⌘D 或点击「书签 → 收藏当前标签页」即可保存常用表或查询。",
            Locale::EnUs => "No bookmarks yet. Press ⌘D or choose 'Bookmarks → Bookmark Current Tab'.",
        }
    }

    pub fn bookmark_kind_table(self) -> &'static str {
        match self {
            Locale::ZhCn => "数据表",
            Locale::EnUs => "Table",
        }
    }

    pub fn bookmark_kind_query(self) -> &'static str {
        match self {
            Locale::ZhCn => "查询",
            Locale::EnUs => "Query",
        }
    }

    pub fn menu_preferences(self) -> &'static str {
        match self {
            Locale::ZhCn => "偏好设置...",
            Locale::EnUs => "Preferences...",
        }
    }

    pub fn settings_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "偏好设置",
            Locale::EnUs => "Preferences",
        }
    }

    pub fn setting_language(self) -> &'static str {
        match self {
            Locale::ZhCn => "界面语言",
            Locale::EnUs => "Language",
        }
    }

    pub fn setting_theme(self) -> &'static str {
        match self {
            Locale::ZhCn => "外观主题",
            Locale::EnUs => "Appearance",
        }
    }

    pub fn setting_theme_light(self) -> &'static str {
        match self {
            Locale::ZhCn => "浅色",
            Locale::EnUs => "Light",
        }
    }

    pub fn setting_theme_dark(self) -> &'static str {
        match self {
            Locale::ZhCn => "深色",
            Locale::EnUs => "Dark",
        }
    }

    pub fn setting_page_size(self) -> &'static str {
        match self {
            Locale::ZhCn => "默认每页行数",
            Locale::EnUs => "Default Page Size",
        }
    }

    pub fn setting_autocomplete(self) -> &'static str {
        match self {
            Locale::ZhCn => "SQL 智能补全",
            Locale::EnUs => "SQL Autocomplete",
        }
    }

    pub fn setting_line_numbers(self) -> &'static str {
        match self {
            Locale::ZhCn => "编辑器显示行号（新标签生效）",
            Locale::EnUs => "Editor Line Numbers (new tabs)",
        }
    }

    pub fn setting_on(self) -> &'static str {
        match self {
            Locale::ZhCn => "开启",
            Locale::EnUs => "On",
        }
    }

    pub fn setting_off(self) -> &'static str {
        match self {
            Locale::ZhCn => "关闭",
            Locale::EnUs => "Off",
        }
    }

    pub fn status_bookmarked(self, title: &str) -> String {
        match self {
            Locale::ZhCn => format!("已收藏到书签：「{title}」。"),
            Locale::EnUs => format!("Bookmarked '{title}'."),
        }
    }

    pub fn status_exported_sql(self, file_name: &str) -> String {
        match self {
            Locale::ZhCn => format!("已导出 SQL 到下载目录：{file_name}"),
            Locale::EnUs => format!("Exported SQL to Downloads: {file_name}"),
        }
    }

    pub fn status_imported_sql(self, file_name: &str) -> String {
        match self {
            Locale::ZhCn => format!("已导入 SQL 文件：{file_name}"),
            Locale::EnUs => format!("Imported SQL file: {file_name}"),
        }
    }

    pub fn menu_quit(self) -> &'static str {
        match self {
            Locale::ZhCn => "退出 ControlDB",
            Locale::EnUs => "Quit ControlDB",
        }
    }

    pub fn menu_services(self) -> &'static str {
        match self {
            Locale::ZhCn => "服务",
            Locale::EnUs => "Services",
        }
    }

    pub fn menu_bookmarks_empty_item(self) -> &'static str {
        match self {
            Locale::ZhCn => "（暂无书签）",
            Locale::EnUs => "(No Bookmarks)",
        }
    }

    // --- Tier 1 & Tier 2 Extensions ---
    pub fn readonly_toggle_label(self) -> &'static str {
        match self {
            Locale::ZhCn => "只读保护（拦截写操作与 DDL）",
            Locale::EnUs => "Read-Only Safe Mode (block writes/DDL)",
        }
    }

    pub fn field_env_tag(self) -> &'static str {
        match self {
            Locale::ZhCn => "环境标签（视觉防误操作）",
            Locale::EnUs => "Environment Tag",
        }
    }

    pub fn env_none(self) -> &'static str {
        match self {
            Locale::ZhCn => "无",
            Locale::EnUs => "None",
        }
    }

    pub fn danger_modal_title(self) -> &'static str {
        match self {
            Locale::ZhCn => "高危 SQL 执行确认",
            Locale::EnUs => "Dangerous SQL Confirmation",
        }
    }

    pub fn danger_confirm_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "确认继续执行",
            Locale::EnUs => "Execute Anyway",
        }
    }

    pub fn readonly_blocked_msg(self, verb: &str) -> String {
        match self {
            Locale::ZhCn => format!("当前连接已开启「只读保护」，已拦截写操作：{verb}。"),
            Locale::EnUs => format!("Connection is in Read-Only mode; blocked write statement: {verb}."),
        }
    }

    pub fn explain_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "执行计划",
            Locale::EnUs => "EXPLAIN",
        }
    }

    pub fn explain_analyze_menu(self) -> &'static str {
        match self {
            Locale::ZhCn => "EXPLAIN ANALYZE 分析",
            Locale::EnUs => "EXPLAIN ANALYZE",
        }
    }

    pub fn run_current_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "执行当前语句",
            Locale::EnUs => "Run Current",
        }
    }

    pub fn find_replace_menu(self) -> &'static str {
        match self {
            Locale::ZhCn => "查找与替换",
            Locale::EnUs => "Find & Replace",
        }
    }

    pub fn find_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "查找内容...",
            Locale::EnUs => "Find...",
        }
    }

    pub fn replace_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "替换为...",
            Locale::EnUs => "Replace with...",
        }
    }

    pub fn replace_all_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "全部替换",
            Locale::EnUs => "Replace All",
        }
    }

    pub fn where_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "服务端 WHERE 条件（如 status = 1 AND id > 100）",
            Locale::EnUs => "Server WHERE filter (e.g. status = 1 AND id > 100)",
        }
    }

    pub fn order_by_placeholder(self) -> &'static str {
        match self {
            Locale::ZhCn => "ORDER BY 列名",
            Locale::EnUs => "ORDER BY column",
        }
    }

    pub fn apply_filter_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "查询",
            Locale::EnUs => "Apply",
        }
    }

    pub fn reset_filter_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "重置",
            Locale::EnUs => "Reset",
        }
    }

    pub fn stage_edit_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "加入暂存",
            Locale::EnUs => "Stage Edit",
        }
    }

    pub fn stage_delete_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "暂存删除行",
            Locale::EnUs => "Stage Delete",
        }
    }

    pub fn apply_staged_btn(self, count: usize) -> String {
        match self {
            Locale::ZhCn => format!("提交暂存 ({count}) ✓"),
            Locale::EnUs => format!("Apply Staged ({count}) ✓"),
        }
    }

    pub fn discard_staged_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "放弃暂存 ✗",
            Locale::EnUs => "Discard ✗",
        }
    }

    pub fn expand_viewer_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "大窗查看 / JSON",
            Locale::EnUs => "Expand / JSON",
        }
    }

    pub fn menu_run_sql_file(self) -> &'static str {
        match self {
            Locale::ZhCn => "直接运行 .sql 脚本文件...",
            Locale::EnUs => "Run .sql Script File...",
        }
    }

    pub fn menu_import_data(self) -> &'static str {
        match self {
            Locale::ZhCn => "导入 CSV / JSON 到表...",
            Locale::EnUs => "Import CSV / JSON into Table...",
        }
    }

    pub fn export_json_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "JSON",
            Locale::EnUs => "JSON",
        }
    }

    pub fn export_sql_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "SQL",
            Locale::EnUs => "SQL",
        }
    }

    pub fn export_xlsx_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "Excel",
            Locale::EnUs => "Excel",
        }
    }

    pub fn menu_create_db(self) -> &'static str {
        match self {
            Locale::ZhCn => "新建数据库...",
            Locale::EnUs => "Create Database...",
        }
    }

    pub fn menu_new_table(self) -> &'static str {
        match self {
            Locale::ZhCn => "新建表（可视化设计器）...",
            Locale::EnUs => "New Table (Designer)...",
        }
    }

    pub fn menu_add_column(self) -> &'static str {
        match self {
            Locale::ZhCn => "新增字段（ALTER TABLE）...",
            Locale::EnUs => "Add Column (ALTER TABLE)...",
        }
    }

    pub fn menu_rename_table(self) -> &'static str {
        match self {
            Locale::ZhCn => "重命名表...",
            Locale::EnUs => "Rename Table...",
        }
    }

    pub fn menu_duplicate_structure(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制表（仅结构）...",
            Locale::EnUs => "Duplicate Table (Structure)...",
        }
    }

    pub fn menu_duplicate_with_data(self) -> &'static str {
        match self {
            Locale::ZhCn => "复制表（结构 + 数据）...",
            Locale::EnUs => "Duplicate Table (Structure + Data)...",
        }
    }

    pub fn menu_truncate_table(self) -> &'static str {
        match self {
            Locale::ZhCn => "清空表 (TRUNCATE)",
            Locale::EnUs => "Truncate Table",
        }
    }

    pub fn menu_drop_table(self) -> &'static str {
        match self {
            Locale::ZhCn => "删除表 (DROP TABLE)",
            Locale::EnUs => "Drop Table",
        }
    }

    pub fn menu_gen_select(self) -> &'static str {
        match self {
            Locale::ZhCn => "生成 SELECT 语句",
            Locale::EnUs => "Generate SELECT SQL",
        }
    }

    pub fn menu_gen_insert(self) -> &'static str {
        match self {
            Locale::ZhCn => "生成 INSERT 语句",
            Locale::EnUs => "Generate INSERT SQL",
        }
    }

    pub fn menu_gen_update(self) -> &'static str {
        match self {
            Locale::ZhCn => "生成 UPDATE 语句",
            Locale::EnUs => "Generate UPDATE SQL",
        }
    }

    pub fn menu_gen_delete(self) -> &'static str {
        match self {
            Locale::ZhCn => "生成 DELETE 语句",
            Locale::EnUs => "Generate DELETE SQL",
        }
    }

    pub fn designer_create_title(self, db: &str) -> String {
        match self {
            Locale::ZhCn => format!("可视化建表 · `{db}`"),
            Locale::EnUs => format!("Table Designer · `{db}`"),
        }
    }

    pub fn designer_add_col_title(self, table: &str) -> String {
        match self {
            Locale::ZhCn => format!("新增字段 · `{table}`"),
            Locale::EnUs => format!("Add Column · `{table}`"),
        }
    }

    pub fn designer_add_row_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "+ 添加字段",
            Locale::EnUs => "+ Add Column",
        }
    }

    pub fn designer_execute_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "执行 DDL",
            Locale::EnUs => "Execute DDL",
        }
    }

    pub fn cell_viewer_title(self, col: &str) -> String {
        match self {
            Locale::ZhCn => format!("大窗字段查看与编辑 · {col}"),
            Locale::EnUs => format!("Cell Viewer & Editor · {col}"),
        }
    }

    pub fn format_json_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "格式化 JSON",
            Locale::EnUs => "Pretty JSON",
        }
    }

    pub fn minify_json_btn(self) -> &'static str {
        match self {
            Locale::ZhCn => "压缩 JSON",
            Locale::EnUs => "Minify JSON",
        }
    }
}
