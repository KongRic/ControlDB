use std::collections::HashSet;
use std::sync::Arc;

use dbm_core::{
    AppSettings, Bookmark, BookmarkStore, ConnectionConfig, ConnectionStore, DEFAULT_PAGE_SIZE,
    DatabaseKind, MetadataCacheStore, QueryHistoryEntry, QueryHistoryStore, QueryResult,
    SessionStore, SettingsStore, SnippetStore, SqlSnippet, delete_keychain_password,
};
use gpui_kit::component::input::{EditorState, InputEvent, InputState, TabSize};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::table::TableState;
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::runtime::spawn_tokio;
use crate::services::{
    COMPLETION_VISIBLE_ROWS, DriverPool, compute_completions, detect_qualifier_database,
};
use crate::state::{PaginationState, QueryExecutionState, WorkspaceState};
use crate::ui::connection_form::ConnectionFormState;
use crate::ui::menu_bar::{
    BookmarkCurrentTab, ClearEditor, CloseTab, CopySql, DumpDatabaseSql, ExplainAnalyzeSql,
    ExplainSql, ExportCsv, ExportJson, ExportSql, ExportSqlInserts, ExportXlsx, FormatSql,
    ImportSql, ImportTableData, ManageBookmarks, NewConnection, NewQueryTab, OpenBookmark0,
    OpenBookmark1, OpenBookmark2, OpenBookmark3, OpenBookmark4, OpenBookmark5, OpenBookmark6,
    OpenBookmark7, OpenBookmark8, OpenBookmark9, OpenDataTransfer, OpenErDiagram, OpenHistory,
    OpenProcesslist, OpenQuickSearch, OpenRedisExplorer, OpenSchemaDiff, OpenSettings,
    OpenSnippets, RefreshConnection, RunCurrentSql, RunSql, RunSqlFile, StopQuery, ToggleComment,
    ToggleFindReplace, ToggleLocale, ToggleResultPanel, ToggleSidebar, ToggleTheme, TopMenu,
    UppercaseSql,
};
use crate::ui::modals::{
    CellViewerModalState, DangerousSqlPrompt, SimplePromptKind, SimplePromptState,
};
use crate::ui::result_table::QueryResultDelegate;
use crate::ui::table_designer::{DesignerDropdownState, TableDesignerMode, TableDesignerState};
use crate::ui::tools_modals::{
    DataTransferState, ErDiagramState, ProcesslistState, RedisExplorerState, SchemaDiffState,
};

/// Pre-decoded per-engine PNG logos embedded directly in the binary.
#[derive(Clone)]
pub(crate) struct EngineIcons {
    mysql: Arc<Image>,
    postgresql: Arc<Image>,
    hologres: Arc<Image>,
    doris: Arc<Image>,
    redis: Arc<Image>,
    sqlite: Arc<Image>,
    access: Arc<Image>,
}

impl EngineIcons {
    pub(crate) fn load() -> Self {
        let decode = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()));
        Self {
            mysql: decode(include_bytes!("../../assets/icons/mysql.png")),
            postgresql: decode(include_bytes!("../../assets/icons/postgresql.png")),
            hologres: decode(include_bytes!("../../assets/icons/hologres.png")),
            doris: decode(include_bytes!("../../assets/icons/doris.png")),
            redis: decode(include_bytes!("../../assets/icons/redis.png")),
            sqlite: decode(include_bytes!("../../assets/icons/sqlite.png")),
            access: decode(include_bytes!("../../assets/icons/access.png")),
        }
    }

    pub(crate) fn for_kind(&self, kind: DatabaseKind) -> Arc<Image> {
        match kind {
            DatabaseKind::MySql => self.mysql.clone(),
            DatabaseKind::PostgreSql => self.postgresql.clone(),
            DatabaseKind::Hologres => self.hologres.clone(),
            DatabaseKind::Doris => self.doris.clone(),
            DatabaseKind::Redis => self.redis.clone(),
            DatabaseKind::Sqlite => self.sqlite.clone(),
            DatabaseKind::Access => self.access.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabKind {
    Query,
    Table {
        conn_id: String,
        database: String,
        table: String,
    },
    Designer {
        conn_id: String,
        database: String,
        mode: TableDesignerMode,
    },
}

/// Independent workspace tab holding its own SQL editor, result grid(s), PKs, filter/sort, designer, and status.
pub struct QueryTab {
    pub id: u64,
    pub title: String,
    pub kind: TabKind,
    pub connection_id: Option<String>,
    pub database: Option<String>,
    pub sql_editor: Entity<EditorState>,
    pub result_table: Option<Entity<TableState<QueryResultDelegate>>>,
    pub primary_keys: Vec<String>,
    pub result_sets: Vec<QueryResult>,
    pub active_result_index: usize,
    pub result_filter: String,
    pub result_sort: Option<(usize, bool)>,
    pub selected_cell: Option<(usize, usize)>,
    pub query_state: QueryExecutionState,
    pub pagination: Option<PaginationState>,
    pub staged_sql: Vec<String>,
    pub designer: Option<TableDesignerState>,
    pub status_message: Option<String>,
    pub cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
    _editor_subscription: Subscription,
}

#[derive(Debug, Clone)]
pub(crate) enum SidebarContextMenu {
    Connection {
        conn_id: String,
        position: Point<Pixels>,
    },
    Database {
        conn_id: String,
        database: String,
        is_pinned: bool,
        position: Point<Pixels>,
    },
    Table {
        conn_id: String,
        database: String,
        table: String,
        supports_structure: bool,
        position: Point<Pixels>,
    },
}

pub(crate) struct InlineAddRowState {
    pub fields: Vec<(String, Entity<InputState>)>,
}

#[derive(Debug, Clone)]
pub(crate) enum ToolbarDropdown {
    Connection { position: Point<Pixels> },
    Database { position: Point<Pixels> },
}

/// Root GPUI view coordinating the sidebar, multi-tab SQL workspace, virtualized result grid, and modals.
pub struct DbmApp {
    pub(crate) app_logo: Arc<Image>,
    pub(crate) engine_icons: EngineIcons,
    pub(crate) store: Option<ConnectionStore>,
    pub(crate) cache_store: Option<MetadataCacheStore>,
    pub(crate) history_store: Option<QueryHistoryStore>,
    pub(crate) history_entries: Vec<QueryHistoryEntry>,
    pub(crate) history_visible: bool,
    pub(crate) snippet_store: Option<SnippetStore>,
    pub(crate) snippets: Vec<SqlSnippet>,
    pub(crate) snippets_visible: bool,
    pub(crate) snippet_title_input: Entity<InputState>,
    pub(crate) bookmark_store: Option<BookmarkStore>,
    pub(crate) bookmarks: Vec<Bookmark>,
    pub(crate) bookmarks_visible: bool,
    pub(crate) settings_store: Option<SettingsStore>,
    pub(crate) session_store: Option<SessionStore>,
    pub(crate) last_session_save_secs: u64,
    pub(crate) settings: AppSettings,
    pub(crate) settings_visible: bool,
    pub(crate) open_top_menu: Option<TopMenu>,
    pub(crate) sidebar_visible: bool,
    pub(crate) result_panel_visible: bool,
    pub(crate) selected_sidebar_table: Option<(String, String, String)>,
    pub(crate) sidebar_context_menu: Option<SidebarContextMenu>,
    pub(crate) designer_dropdown: Option<DesignerDropdownState>,
    pub(crate) toolbar_dropdown: Option<ToolbarDropdown>,
    pub(crate) collapsed_schemas: HashSet<(String, String, String)>,
    pub(crate) find_replace_visible: bool,
    pub(crate) find_input: Entity<InputState>,
    pub(crate) replace_input: Entity<InputState>,
    pub(crate) table_where_input: Entity<InputState>,
    pub(crate) table_order_input: Entity<InputState>,
    pub(crate) table_order_desc: bool,
    pub(crate) inline_add_row: Option<InlineAddRowState>,
    pub(crate) quick_search_visible: bool,
    pub(crate) quick_search_input: Entity<InputState>,
    pub(crate) processlist: ProcesslistState,
    pub(crate) schema_diff: SchemaDiffState,
    pub(crate) data_transfer: DataTransferState,
    pub(crate) redis_explorer: RedisExplorerState,
    pub(crate) er_diagram: ErDiagramState,
    pub(crate) dangerous_sql_prompt: Option<DangerousSqlPrompt>,
    pub(crate) simple_prompt: Option<SimplePromptState>,
    pub(crate) cell_viewer_modal: Option<CellViewerModalState>,
    pub(crate) driver_pool: DriverPool,
    pub(crate) workspace: WorkspaceState,
    pub(crate) sidebar_search: Entity<InputState>,
    pub(crate) result_filter_input: Entity<InputState>,
    pub(crate) cell_edit_input: Entity<InputState>,
    pub(crate) tabs: Vec<QueryTab>,
    pub(crate) active_tab_id: u64,
    pub(crate) next_tab_id: u64,
    pub(crate) query_tab_counter: usize,
    pub(crate) connection_form: ConnectionFormState,
    root_focus: FocusHandle,
    _search_subscription: Subscription,
    _result_filter_subscription: Subscription,
    _keystroke_subscription: Subscription,
}

impl DbmApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings_store = SettingsStore::default_store().ok();
        let session_store = SessionStore::default_store().ok();
        let settings = settings_store
            .as_ref()
            .map(|s| s.load())
            .unwrap_or_default();
        if settings.dark_mode {
            Theme::change(ThemeMode::Dark, None, cx);
        }

        let bookmark_store = BookmarkStore::default_store().ok();
        let bookmarks = bookmark_store
            .as_ref()
            .and_then(|s| s.load().ok())
            .unwrap_or_default();

        let store = ConnectionStore::default_store().ok();
        let saved_connections = store
            .as_ref()
            .and_then(|s| s.load_all().ok())
            .unwrap_or_default();

        let cache_store = MetadataCacheStore::default_store().ok();
        let cached_metadata = cache_store
            .as_ref()
            .and_then(|s| s.load().ok())
            .unwrap_or_default();

        let history_store = QueryHistoryStore::default_store().ok();
        let history_entries = history_store
            .as_ref()
            .and_then(|s| s.load().ok())
            .unwrap_or_default();

        let snippet_store = SnippetStore::default_store().ok();
        let snippets = snippet_store
            .as_ref()
            .map(|s| s.load_or_default())
            .unwrap_or_else(SnippetStore::starter_snippets);

        let mut workspace = WorkspaceState::new(saved_connections);
        workspace.locale = if settings.locale_en {
            Locale::EnUs
        } else {
            Locale::ZhCn
        };
        workspace.apply_metadata_cache(cached_metadata);
        let locale = workspace.locale;

        let sidebar_search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.search_placeholder())
                .clean_on_escape()
        });

        let result_filter_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.result_filter_placeholder())
                .clean_on_escape()
        });

        let snippet_title_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(locale.snippet_title_placeholder())
        });

        let cell_edit_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(locale.cell_edit_placeholder())
        });

        let find_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.find_placeholder())
                .clean_on_escape()
        });
        let replace_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.replace_placeholder())
                .clean_on_escape()
        });
        let table_where_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.where_placeholder())
                .clean_on_escape()
        });
        let table_order_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.order_by_placeholder())
                .clean_on_escape()
        });
        let quick_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(if locale == Locale::ZhCn {
                    "搜索表、库、连接、书签、代码片段或工具命令... (⌘K)"
                } else {
                    "Search tables, databases, connections, bookmarks, or commands... (⌘K)"
                })
                .clean_on_escape()
        });
        let schema_diff = SchemaDiffState::new(window, cx);
        let data_transfer = DataTransferState::new(window, cx);
        let redis_explorer = RedisExplorerState::new(window, cx);

        let _search_subscription =
            cx.subscribe(&sidebar_search, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.workspace.sidebar_filter = input.read(cx).value().trim().to_string();
                    cx.notify();
                }
            });

        let _result_filter_subscription = cx.subscribe_in(
            &result_filter_input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let filter_val = input.read(cx).value().to_string();
                    let tab_id = this.active_tab_id;
                    if let Some(tab) = this.tab_by_id_mut(tab_id) {
                        if tab.result_filter == filter_val {
                            return;
                        }
                        tab.result_filter = filter_val;
                    }
                    this.rebuild_tab_result_table(tab_id, window, cx);
                }
            },
        );

        let weak_self = cx.entity().downgrade();
        let _keystroke_subscription = cx.intercept_keystrokes(move |event, window, cx| {
            let mods = &event.keystroke.modifiers;
            let key = event.keystroke.key.as_str();

            // Shift+Cmd+F: Format SQL
            if mods.platform && mods.shift && !mods.control && !mods.alt && key == "f" {
                if let Some(app) = weak_self.upgrade() {
                    app.update(cx, |this, cx| {
                        this.format_active_sql(window, cx);
                    });
                    cx.stop_propagation();
                    window.prevent_default();
                }
                return;
            }

            // Global shortcuts: Cmd+Enter (Run), Cmd+S (Save Designer / Commit Staged), Cmd+K (Quick Search), Cmd+T (New Tab), Cmd+W (Close), Cmd+B (Sidebar), Cmd+D (Bookmark), Cmd+F (Find), Cmd+, (Settings), Cmd+/ (Comment)
            if mods.platform && !mods.control && !mods.alt && !mods.shift {
                if matches!(key, "enter" | "s" | "k" | "t" | "w" | "b" | "d" | "f" | "," | "/") {
                    let Some(app) = weak_self.upgrade() else {
                        return;
                    };
                    let handled = app.update(cx, |this, cx| match key {
                        "enter" => {
                            this.run_editor_sql(window, cx);
                            true
                        }
                        "s" => {
                            if this.active_tab().is_some_and(|t| t.designer.is_some()) {
                                this.execute_active_designer_ddl(window, cx);
                                true
                            } else if this.active_tab().is_some_and(|t| !t.staged_sql.is_empty()) {
                                this.apply_staged_changes(window, cx);
                                true
                            } else {
                                false
                            }
                        }
                        "k" => {
                            this.open_quick_search(window, cx);
                            true
                        }
                        "t" => {
                            this.new_query_tab(window, cx);
                            true
                        }
                        "w" => {
                            if this.tabs.len() > 1 {
                                let id = this.active_tab_id;
                                this.close_tab(id, window, cx);
                                true
                            } else {
                                false
                            }
                        }
                        "b" => {
                            this.toggle_sidebar(cx);
                            true
                        }
                        "d" => {
                            this.bookmark_current_tab(cx);
                            true
                        }
                        "f" => {
                            this.find_replace_visible = !this.find_replace_visible;
                            if this.find_replace_visible {
                                this.find_input.update(cx, |inp, cx| inp.focus(window, cx));
                            }
                            cx.notify();
                            true
                        }
                        "," => {
                            this.settings_visible = !this.settings_visible;
                            this.open_top_menu = None;
                            cx.notify();
                            true
                        }
                        "/" => {
                            this.toggle_line_comment(window, cx);
                            true
                        }
                        _ => false,
                    });
                    if handled {
                        cx.stop_propagation();
                        window.prevent_default();
                    }
                }
                return;
            }

            if mods.platform || mods.control || mods.alt || mods.shift {
                return;
            }
            if !matches!(key, "up" | "down" | "enter" | "tab" | "escape") {
                return;
            }
            let Some(app) = weak_self.upgrade() else {
                return;
            };
            let handled = app.update(cx, |this, cx| {
                if key == "escape" {
                    if this.open_top_menu.take().is_some()
                        || this.sidebar_context_menu.take().is_some()
                        || this.designer_dropdown.take().is_some()
                        || this.toolbar_dropdown.take().is_some()
                        || this.dangerous_sql_prompt.take().is_some()
                        || this.simple_prompt.take().is_some()
                        || this.cell_viewer_modal.take().is_some()
                        || this.inline_add_row.take().is_some()
                    {
                        cx.notify();
                        return true;
                    }
                    if this.quick_search_visible
                        || this.processlist.visible
                        || this.schema_diff.visible
                        || this.data_transfer.visible
                        || this.redis_explorer.visible
                        || this.er_diagram.visible
                        || this.bookmarks_visible
                        || this.settings_visible
                        || this.find_replace_visible
                    {
                        this.quick_search_visible = false;
                        this.processlist.visible = false;
                        this.schema_diff.visible = false;
                        this.data_transfer.visible = false;
                        this.redis_explorer.visible = false;
                        this.er_diagram.visible = false;
                        this.bookmarks_visible = false;
                        this.settings_visible = false;
                        this.find_replace_visible = false;
                        cx.notify();
                        return true;
                    }
                }
                let Some(matched) = this.workspace.completions.as_ref() else {
                    return false;
                };
                if matched.items.is_empty() {
                    return false;
                }
                match key {
                    "down" => {
                        this.move_completion_selection(1, cx);
                        true
                    }
                    "up" => {
                        this.move_completion_selection(-1, cx);
                        true
                    }
                    "enter" | "tab" => {
                        let idx = matched.selected_index;
                        this.apply_completion(idx, window, cx);
                        true
                    }
                    "escape" => {
                        this.dismiss_completions(cx);
                        true
                    }
                    _ => false,
                }
            });
            if handled {
                cx.stop_propagation();
                window.prevent_default();
            }
        });

        let connection_form = ConnectionFormState::new(locale, window, cx);

        let app_logo = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../assets/logo.png").to_vec(),
        ));
        let engine_icons = EngineIcons::load();

        let mut app = Self {
            app_logo,
            engine_icons,
            store,
            cache_store,
            history_store,
            history_entries,
            history_visible: false,
            snippet_store,
            snippets,
            snippets_visible: false,
            snippet_title_input,
            bookmark_store,
            bookmarks,
            bookmarks_visible: false,
            settings_store,
            session_store,
            last_session_save_secs: 0,
            settings,
            settings_visible: false,
            open_top_menu: None,
            sidebar_visible: true,
            result_panel_visible: true,
            selected_sidebar_table: None,
            sidebar_context_menu: None,
            designer_dropdown: None,
            toolbar_dropdown: None,
            collapsed_schemas: HashSet::new(),
            find_replace_visible: false,
            find_input,
            replace_input,
            table_where_input,
            table_order_input,
            table_order_desc: false,
            inline_add_row: None,
            quick_search_visible: false,
            quick_search_input,
            processlist: ProcesslistState::default(),
            schema_diff,
            data_transfer,
            redis_explorer,
            er_diagram: ErDiagramState::default(),
            dangerous_sql_prompt: None,
            simple_prompt: None,
            cell_viewer_modal: None,
            driver_pool: DriverPool::new(),
            workspace,
            sidebar_search,
            result_filter_input,
            cell_edit_input,
            tabs: Vec::new(),
            active_tab_id: 0,
            next_tab_id: 1,
            query_tab_counter: 0,
            connection_form,
            root_focus: cx.focus_handle(),
            _search_subscription,
            _result_filter_subscription,
            _keystroke_subscription,
        };

        app.restore_session(window, cx);
        app.sync_native_menus(cx);
        app
    }

    pub(crate) fn active_tab(&self) -> Option<&QueryTab> {
        self.tabs.iter().find(|t| t.id == self.active_tab_id)
    }

    pub(crate) fn tab_by_id_mut(&mut self, tab_id: u64) -> Option<&mut QueryTab> {
        self.tabs.iter_mut().find(|t| t.id == tab_id)
    }

    pub(crate) fn active_tab_connection_id(&self) -> Option<String> {
        if let Some(tab) = self.active_tab() {
            tab.connection_id.clone()
        } else {
            self.workspace.active_connection_id.clone()
        }
    }

    pub(crate) fn active_tab_database(&self) -> Option<String> {
        if let Some(tab) = self.active_tab() {
            tab.database.clone()
        } else {
            self.workspace.active_database.clone()
        }
    }

    pub(crate) fn default_db_for_connection(&self, conn_id: &str) -> Option<String> {
        let config = self.workspace.connection_by_id(conn_id);
        if let Some(dbs) = self.workspace.databases_by_conn.get(conn_id) {
            return config
                .and_then(|c| c.default_database())
                .filter(|d| dbs.contains(d))
                .or_else(|| dbs.first().cloned());
        }
        config
            .and_then(|c| c.designated_databases().into_iter().next())
            .or_else(|| config.and_then(|c| c.default_database()))
    }

    pub(crate) fn sync_workspace_context_from_active_tab(&mut self) {
        if let Some((conn_id, database)) = self
            .active_tab()
            .map(|t| (t.connection_id.clone(), t.database.clone()))
        {
            self.workspace.active_connection_id = conn_id;
            self.workspace.active_database = database;
        }
    }

    pub(crate) fn set_active_tab_context(&mut self, conn_id: Option<String>, database: Option<String>) {
        let tab_id = self.active_tab_id;
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.connection_id = conn_id.clone();
            tab.database = database.clone();
        }
        self.workspace.active_connection_id = conn_id;
        self.workspace.active_database = database;
    }

    pub(crate) fn bind_if_unbound_query_tab(&mut self, conn_id: String, database: Option<String>) {
        let should_bind = self
            .active_tab()
            .is_some_and(|t| matches!(t.kind, TabKind::Query) && t.connection_id.is_none());
        if should_bind {
            let resolved_db = database.or_else(|| self.default_db_for_connection(&conn_id));
            self.set_active_tab_context(Some(conn_id), resolved_db);
        } else if self.active_tab().is_none() {
            self.workspace.active_connection_id = Some(conn_id);
            if let Some(db) = database {
                self.workspace.active_database = Some(db);
            }
        }
    }

    pub(crate) fn create_tab(
        &mut self,
        title: String,
        kind: TabKind,
        initial_sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> u64 {
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let show_line_numbers = self.settings.show_line_numbers;
        let sql_editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("sql")
                .line_number(show_line_numbers)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .default_value(initial_sql)
        });

        let _editor_subscription =
            cx.subscribe(&sql_editor, move |this, editor, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Blur) {
                    this.persist_session(cx);
                    return;
                }
                if matches!(event, InputEvent::Change) && this.active_tab_id == tab_id {
                    this.persist_session_throttled(cx);
                    if !this.settings.autocomplete_enabled {
                        this.workspace.completions = None;
                        return;
                    }
                    let state = editor.read(cx);
                    let sql = state.value();
                    let caret = state.selected_range().end;
                    this.workspace.completions = compute_completions(&sql, caret, &this.workspace);

                    if let Some(target_db) =
                        detect_qualifier_database(&sql, caret, &this.workspace)
                        && let Some(conn_id) = this.workspace.active_connection_id.clone()
                    {
                        let key = (conn_id.clone(), target_db.clone());
                        if !this.workspace.tables_by_db.contains_key(&key)
                            && !this.workspace.loading_databases.contains(&key)
                        {
                            this.prefetch_database_tables_for_completion(conn_id, target_db, cx);
                        }
                    }

                    cx.notify();
                }
            });

        let (connection_id, database) = match &kind {
            TabKind::Table {
                conn_id, database, ..
            }
            | TabKind::Designer {
                conn_id, database, ..
            } => (Some(conn_id.clone()), Some(database.clone())),
            TabKind::Query => (
                self.workspace.active_connection_id.clone(),
                self.workspace.active_database.clone(),
            ),
        };

        self.tabs.push(QueryTab {
            id: tab_id,
            title,
            kind,
            connection_id,
            database,
            sql_editor,
            result_table: None,
            primary_keys: Vec::new(),
            result_sets: Vec::new(),
            active_result_index: 0,
            result_filter: String::new(),
            result_sort: None,
            selected_cell: None,
            query_state: QueryExecutionState::Idle,
            pagination: None,
            staged_sql: Vec::new(),
            designer: None,
            status_message: None,
            cancel_tx: None,
            _editor_subscription,
        });

        tab_id
    }

    pub(crate) fn new_query_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let conn_id = self.active_tab_connection_id();
        let database = self.active_tab_database();
        self.new_query_tab_for(conn_id, database, window, cx);
    }

    pub(crate) fn new_query_tab_for(
        &mut self,
        conn_id: Option<String>,
        database: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.query_tab_counter += 1;
        let title = self.workspace.locale.query_tab_title(self.query_tab_counter);
        let tab_id = self.create_tab(title, TabKind::Query, String::new(), window, cx);
        self.active_tab_id = tab_id;
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        self.set_active_tab_context(conn_id, database);
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        if let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) {
            tab.sql_editor.update(cx, |ed, cx| ed.focus(window, cx));
        }
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn select_tab(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tab_id != tab_id && self.tabs.iter().any(|t| t.id == tab_id) {
            self.active_tab_id = tab_id;
            self.toolbar_dropdown = None;
            self.workspace.completions = None;
            let filter_to_sync = self
                .active_tab()
                .map(|t| t.result_filter.clone())
                .unwrap_or_default();
            self.result_filter_input
                .update(cx, |inp, cx| inp.set_value(filter_to_sync, window, cx));
            self.sync_workspace_context_from_active_tab();
            self.persist_session(cx);
            cx.notify();
        }
    }

    pub(crate) fn close_tab(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let mut removed = self.tabs.remove(pos);
        if let Some(tx) = removed.cancel_tx.take() {
            let _ = tx.send(());
        }
        self.toolbar_dropdown = None;
        self.workspace.completions = None;

        if self.tabs.is_empty() {
            self.query_tab_counter += 1;
            let title = self.workspace.locale.query_tab_title(self.query_tab_counter);
            let new_id = self.create_tab(title, TabKind::Query, String::new(), window, cx);
            self.active_tab_id = new_id;
        } else if self.active_tab_id == tab_id {
            let next_idx = pos.min(self.tabs.len() - 1);
            self.active_tab_id = self.tabs[next_idx].id;
        }
        self.sync_workspace_context_from_active_tab();
        let filter_to_sync = self
            .active_tab()
            .map(|t| t.result_filter.clone())
            .unwrap_or_default();
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value(filter_to_sync, window, cx));
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn cancel_active_query(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let tab_id = self.active_tab_id;
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            if let Some(tx) = tab.cancel_tx.take() {
                let _ = tx.send(());
            }
            tab.query_state = QueryExecutionState::Idle;
            let msg = locale.status_cancelled().to_string();
            tab.status_message = Some(msg.clone());
            self.workspace.status_message = Some(msg);
        }
        cx.notify();
    }

    pub(crate) fn select_result_set(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab_id = self.active_tab_id;
        let Some(res) = self
            .active_tab()
            .and_then(|t| t.result_sets.get(index).cloned())
        else {
            return;
        };
        let locale = self.workspace.locale;
        let summary = if res.is_tabular() {
            locale.status_tabular_summary(res.rows.len(), res.columns.len(), res.elapsed_ms)
        } else {
            locale.query_ok(res.affected_rows, res.elapsed_ms)
        };
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.active_result_index = index;
            tab.selected_cell = None;
            tab.result_sort = None;
            tab.status_message = Some(summary);
            tab.query_state = QueryExecutionState::Success(res);
        }
        self.rebuild_tab_result_table(tab_id, window, cx);
    }

    pub(crate) fn toggle_result_sort(
        &mut self,
        tab_id: u64,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.result_sort = match tab.result_sort {
                Some((c, true)) if c == col_ix => Some((col_ix, false)),
                Some((c, false)) if c == col_ix => None,
                _ => Some((col_ix, true)),
            };
        }
        self.rebuild_tab_result_table(tab_id, window, cx);
    }

    pub(crate) fn rebuild_tab_result_table(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let maybe_data = self.tabs.iter().find(|t| t.id == tab_id).and_then(|t| {
            if let QueryExecutionState::Success(res) = &t.query_state
                && res.is_tabular()
            {
                Some((
                    res.clone(),
                    t.result_filter.clone(),
                    t.result_sort,
                    t.result_table.clone(),
                ))
            } else {
                None
            }
        });

        if let Some((res, filter, sort, Some(existing_table))) = &maybe_data {
            let updated_in_place = existing_table.update(cx, |table, cx| {
                if table.delegate_mut().update_rows_in_place(res, filter, *sort) {
                    cx.notify();
                    true
                } else {
                    false
                }
            });
            if updated_in_place {
                cx.notify();
                return;
            }
        }

        let table_state = maybe_data.map(|(res, filter, sort, _)| {
            let delegate = QueryResultDelegate::from_result(
                &res,
                &filter,
                sort,
                cx.entity().downgrade(),
                tab_id,
            );
            cx.new(|cx| {
                TableState::new(delegate, window, cx)
                    .col_resizable(true)
                    .row_selectable(true)
            })
        });

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.result_table = table_state;
        }
        cx.notify();
    }

    pub(crate) fn move_completion_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(matched) = self.workspace.completions.as_mut() else {
            return;
        };
        let len = matched.items.len();
        if len == 0 {
            return;
        }
        let next = (matched.selected_index as isize + delta).rem_euclid(len as isize) as usize;
        matched.selected_index = next;
        if next < matched.scroll_offset {
            matched.scroll_offset = next;
        } else if next >= matched.scroll_offset + COMPLETION_VISIBLE_ROWS {
            matched.scroll_offset = next + 1 - COMPLETION_VISIBLE_ROWS;
        }
        cx.notify();
    }

    pub(crate) fn dismiss_completions(&mut self, cx: &mut Context<Self>) {
        if self.workspace.completions.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn apply_completion(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(matched) = self.workspace.completions.clone() else {
            return;
        };
        let Some(item) = matched.items.get(index) else {
            return;
        };
        let Some(editor) = self.active_tab().map(|t| t.sql_editor.clone()) else {
            return;
        };

        let current_sql = editor.read(cx).value().to_string();
        if matched.replace_start > current_sql.len()
            || matched.replace_end > current_sql.len()
            || matched.replace_start > matched.replace_end
        {
            self.workspace.completions = None;
            cx.notify();
            return;
        }

        let mut next_sql = String::with_capacity(current_sql.len() + item.insert_text.len());
        next_sql.push_str(&current_sql[..matched.replace_start]);
        next_sql.push_str(&item.insert_text);
        let new_caret = next_sql.len();
        next_sql.push_str(&current_sql[matched.replace_end..]);

        editor.update(cx, |ed, cx| {
            ed.set_value(next_sql, window, cx);
            ed.set_selected_range_with_direction(new_caret..new_caret, false, cx);
            ed.focus(window, cx);
        });
        self.workspace.completions = None;
        cx.notify();
    }

    pub(crate) fn prefetch_database_tables_for_completion(
        &mut self,
        conn_id: String,
        database: String,
        cx: &mut Context<Self>,
    ) {
        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let key = (conn_id.clone(), database.clone());
        self.workspace.loading_databases.insert(key.clone());

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_tables = database.clone();
        cx.spawn(async move |this, cx| {
            let outcome =
                spawn_tokio(async move { driver.list_tables(&db_for_tables).await }).await;

            let _ = this.update(cx, |this, cx| {
                this.workspace.loading_databases.remove(&key);
                if let Ok(tables) = outcome {
                    this.workspace.tables_by_db.insert(key.clone(), tables);
                    this.persist_metadata_cache();

                    if let Some(editor) = this.active_tab().map(|t| t.sql_editor.clone()) {
                        let state = editor.read(cx);
                        let sql = state.value();
                        let caret = state.selected_range().end;
                        this.workspace.completions =
                            compute_completions(&sql, caret, &this.workspace);
                    }
                    cx.notify();
                }
            });
        })
        .detach();

        if !self
            .workspace
            .columns_by_db
            .contains_key(&(conn_id.clone(), database.clone()))
            && !self
                .workspace
                .loading_columns
                .contains(&(conn_id.clone(), database.clone()))
        {
            let col_key = (conn_id, database.clone());
            self.workspace.loading_columns.insert(col_key.clone());
            let driver_cols = self.driver_pool.get_or_connect(&config);
            cx.spawn(async move |this, cx| {
                let outcome =
                    spawn_tokio(async move { driver_cols.list_database_columns(&database).await })
                        .await;
                let _ = this.update(cx, |this, cx| {
                    this.workspace.loading_columns.remove(&col_key);
                    if let Ok(columns) = outcome {
                        this.workspace.columns_by_db.insert(col_key, columns);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub(crate) fn persist_connections(&mut self) {
        let locale = self.workspace.locale;
        if let Some(store) = &self.store
            && let Err(err) = store.save_all(&self.workspace.connections)
        {
            self.workspace.status_message = Some(locale.status_save_failed(&err.to_string()));
        }
    }

    pub(crate) fn open_edit_connection(
        &mut self,
        conn_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.workspace.locale;
        if let Some(cfg) = self.workspace.connection_by_id(conn_id).cloned() {
            self.connection_form
                .open_for(locale, Some(&cfg), window, cx);
            cx.notify();
        }
    }

    pub(crate) fn duplicate_connection(&mut self, conn_id: &str, cx: &mut Context<Self>) {
        let Some(orig) = self.workspace.connection_by_id(conn_id).cloned() else {
            return;
        };
        let copy_name = format!("{} (Copy)", orig.name);
        let mut cloned = if orig.kind.is_file_based() {
            ConnectionConfig::new_file(
                orig.kind,
                copy_name,
                orig.file_path.clone().unwrap_or_default(),
            )
        } else {
            let mut c = ConnectionConfig::new_server(
                orig.kind,
                copy_name,
                orig.host,
                orig.port,
                orig.username,
                orig.password,
                orig.database,
            );
            c.use_tls = orig.use_tls;
            c.ssh_enabled = orig.ssh_enabled;
            c.ssh_host = orig.ssh_host;
            c.ssh_port = orig.ssh_port;
            c.ssh_user = orig.ssh_user;
            c.ssh_key_path = orig.ssh_key_path;
            c
        };
        cloned.pinned_databases = orig.pinned_databases;
        cloned.read_only = orig.read_only;
        cloned.env_tag = orig.env_tag;
        let saved_name = cloned.name.clone();
        self.workspace.upsert_connection(cloned);
        self.persist_connections();
        let locale = self.workspace.locale;
        self.workspace.status_message = Some(locale.status_saved(&saved_name));
        cx.notify();
    }

    pub(crate) fn save_form_connection(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        match self.connection_form.build_config(locale, cx) {
            Ok(config) => {
                let conn_id = config.id.clone();
                if let Some(old_driver) = self.driver_pool.invalidate(&conn_id) {
                    cx.background_executor()
                        .spawn(async move {
                            let _ = spawn_tokio(async move { old_driver.close().await }).await;
                        })
                        .detach();
                }
                self.workspace.upsert_connection(config.clone());
                self.persist_connections();
                self.persist_metadata_cache();
                self.connection_form.visible = false;
                self.workspace.status_message = Some(locale.status_saved(&config.name));
                cx.notify();
            }
            Err(err) => {
                self.connection_form.feedback = Some(Err(err));
                cx.notify();
            }
        }
    }

    pub(crate) fn delete_connection(&mut self, conn_id: &str, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        if let Some(old_driver) = self.driver_pool.invalidate(conn_id) {
            cx.background_executor()
                .spawn(async move {
                    let _ = spawn_tokio(async move { old_driver.close().await }).await;
                })
                .detach();
        }
        delete_keychain_password(conn_id);
        self.workspace.remove_connection(conn_id);
        for tab in &mut self.tabs {
            if tab.connection_id.as_deref() == Some(conn_id) {
                tab.connection_id = None;
                tab.database = None;
            }
        }
        self.sync_workspace_context_from_active_tab();
        self.persist_connections();
        self.persist_metadata_cache();
        self.persist_session(cx);
        self.workspace.status_message = Some(locale.status_deleted().into());
        cx.notify();
    }

    pub(crate) fn test_form_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let config = match self.connection_form.build_config(locale, cx) {
            Ok(cfg) => cfg,
            Err(err) => {
                self.connection_form.feedback = Some(Err(err));
                cx.notify();
                return;
            }
        };

        self.connection_form.testing = true;
        self.connection_form.feedback = None;
        cx.notify();

        let driver = DriverPool::build_driver(&config);
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let ping_res = driver.ping().await;
                let _ = driver.close().await;
                ping_res
            })
            .await;

            let _ = this.update_in(cx, |this, _, cx| {
                let locale = this.workspace.locale;
                this.connection_form.testing = false;
                this.connection_form.feedback = Some(match outcome {
                    Ok(()) => Ok(locale.test_success().into()),
                    Err(err) => Err(err.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_pin_database(
        &mut self,
        conn_id: &str,
        database: &str,
        cx: &mut Context<Self>,
    ) {
        self.workspace.toggle_pin_database(conn_id, database);
        self.persist_connections();
        cx.notify();
    }

    pub(crate) fn refresh_connection(
        &mut self,
        conn_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace.databases_by_conn.remove(&conn_id);
        self.workspace.tables_by_db.retain(|(cid, _), _| cid != &conn_id);
        self.workspace.columns_by_db.retain(|(cid, _), _| cid != &conn_id);
        self.workspace.expanded_connections.insert(conn_id.clone());

        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let designated = config.designated_databases();
        if !designated.is_empty() && !self.workspace.loaded_all_dbs_conns.contains(&conn_id) {
            let locale = self.workspace.locale;
            self.workspace.status_message =
                Some(locale.status_using_designated_dbs(designated.len(), &config.name));
            self.workspace.databases_by_conn.insert(conn_id, designated);
            cx.notify();
        } else {
            self.load_all_databases(conn_id, false, window, cx);
        }
    }

    pub(crate) fn refresh_database(
        &mut self,
        conn_id: String,
        database: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = (conn_id.clone(), database.clone());
        self.workspace.tables_by_db.remove(&key);
        self.workspace.columns_by_db.remove(&key);
        self.workspace.expanded_databases.remove(&key);
        self.toggle_database(conn_id, database, window, cx);
    }

    pub(crate) fn load_all_databases(
        &mut self,
        conn_id: String,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };

        let locale = self.workspace.locale;
        self.workspace.expanded_connections.insert(conn_id.clone());
        if !silent {
            self.workspace.loading_connections.insert(conn_id.clone());
            self.workspace.status_message = Some(locale.status_connecting(&config.name));
            cx.notify();
        }

        let driver = self.driver_pool.get_or_connect(&config);
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move { driver.list_databases().await }).await;

            let _ = this.update_in(cx, |this, _, cx| {
                let locale = this.workspace.locale;
                this.workspace.loading_connections.remove(&conn_id);
                match outcome {
                    Ok(dbs) => {
                        this.workspace.loaded_all_dbs_conns.insert(conn_id.clone());
                        this.workspace.status_message =
                            Some(locale.status_loaded_dbs(dbs.len(), &config.name));
                        let default_db = this
                            .workspace
                            .connection_by_id(&conn_id)
                            .and_then(|c| c.default_database())
                            .filter(|d| dbs.contains(d))
                            .or_else(|| dbs.first().cloned());
                        for tab in &mut this.tabs {
                            if tab.connection_id.as_deref() == Some(conn_id.as_str())
                                && tab.database.is_none()
                            {
                                tab.database = default_db.clone();
                            }
                        }
                        this.sync_workspace_context_from_active_tab();
                        this.workspace.databases_by_conn.insert(conn_id.clone(), dbs);
                        this.persist_metadata_cache();
                    }
                    Err(err) => {
                        if !this.workspace.databases_by_conn.contains_key(&conn_id) {
                            this.workspace.expanded_connections.remove(&conn_id);
                        }
                        if !silent {
                            this.workspace.status_message =
                                Some(locale.status_conn_error(&err.to_string()));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn select_connection(&mut self, conn_id: String, cx: &mut Context<Self>) {
        self.bind_if_unbound_query_tab(conn_id, None);
        self.selected_sidebar_table = None;
        self.sidebar_context_menu = None;
        cx.notify();
    }

    pub(crate) fn toggle_connection(
        &mut self,
        conn_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bind_if_unbound_query_tab(conn_id.clone(), None);

        if self.workspace.expanded_connections.contains(&conn_id) {
            self.workspace.expanded_connections.remove(&conn_id);
            cx.notify();
            return;
        }

        self.workspace.expanded_connections.insert(conn_id.clone());

        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };

        if self.workspace.databases_by_conn.contains_key(&conn_id) {
            cx.notify();
            if !self.workspace.loaded_all_dbs_conns.contains(&conn_id)
                && config.designated_databases().is_empty()
            {
                self.load_all_databases(conn_id, true, window, cx);
            }
            return;
        }

        let designated = config.designated_databases();
        if !designated.is_empty() {
            let locale = self.workspace.locale;
            self.workspace.status_message =
                Some(locale.status_using_designated_dbs(designated.len(), &config.name));
            self.workspace.databases_by_conn.insert(conn_id, designated);
            cx.notify();
            return;
        }

        self.load_all_databases(conn_id, false, window, cx);
    }

    pub(crate) fn select_database(
        &mut self,
        conn_id: String,
        database: String,
        cx: &mut Context<Self>,
    ) {
        self.bind_if_unbound_query_tab(conn_id, Some(database));
        self.selected_sidebar_table = None;
        self.sidebar_context_menu = None;
        cx.notify();
    }

    pub(crate) fn select_sidebar_table(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        cx: &mut Context<Self>,
    ) {
        self.bind_if_unbound_query_tab(conn_id.clone(), Some(database.clone()));
        self.selected_sidebar_table = Some((conn_id, database, table));
        self.sidebar_context_menu = None;
        cx.notify();
    }

    pub(crate) fn open_connection_context_menu(
        &mut self,
        conn_id: String,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.selected_sidebar_table = None;
        self.sidebar_context_menu = Some(SidebarContextMenu::Connection { conn_id, position });
        cx.notify();
    }

    pub(crate) fn open_database_context_menu(
        &mut self,
        conn_id: String,
        database: String,
        is_pinned: bool,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.selected_sidebar_table = None;
        self.sidebar_context_menu = Some(SidebarContextMenu::Database {
            conn_id,
            database,
            is_pinned,
            position,
        });
        cx.notify();
    }

    pub(crate) fn open_table_context_menu(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        supports_structure: bool,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.selected_sidebar_table = Some((conn_id.clone(), database.clone(), table.clone()));
        self.sidebar_context_menu = Some(SidebarContextMenu::Table {
            conn_id,
            database,
            table,
            supports_structure,
            position,
        });
        cx.notify();
    }

    pub(crate) fn close_sidebar_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.sidebar_context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn copy_text_to_clipboard(&mut self, text: String, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.workspace.status_message = Some(locale.status_copied().to_string());
        self.sidebar_context_menu = None;
        cx.notify();
    }

    fn render_sidebar_context_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.sidebar_context_menu.clone()?;
        let locale = self.workspace.locale;

        let position = match &menu {
            SidebarContextMenu::Connection { position, .. }
            | SidebarContextMenu::Database { position, .. }
            | SidebarContextMenu::Table { position, .. } => *position,
        };

        let mut card = div()
            .id("sidebar-context-menu-card")
            .absolute()
            .left(position.x)
            .top(position.y)
            .w(px(216.))
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            });

        match menu {
            SidebarContextMenu::Connection { conn_id, .. } => {
                let conn_kind = self.workspace.connection_by_id(&conn_id).map(|c| c.kind);
                let supports_ddl = conn_kind
                    .map(|k| k.supports_ddl() && !k.is_file_based())
                    .unwrap_or(false);
                let is_redis = conn_kind == Some(DatabaseKind::Redis);
                let cid_q = conn_id.clone();
                let cid_db = conn_id.clone();
                let cid_pl = conn_id.clone();
                let cid_rd = conn_id.clone();
                let cid_ref = conn_id.clone();
                let cid_edit = conn_id.clone();
                let cid_dup = conn_id.clone();
                let cid_del = conn_id;
                card = card
                    .child(ctx_menu_item(
                        "ctx-conn-new-query",
                        locale.menu_new_query(),
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.sidebar_context_menu = None;
                            let db = this.default_db_for_connection(&cid_q);
                            this.new_query_tab_for(Some(cid_q.clone()), db, window, cx);
                        }),
                    ))
                    .when(supports_ddl, |el| {
                        el.child(ctx_menu_item(
                            "ctx-conn-create-db",
                            locale.menu_create_db(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_simple_prompt(
                                    SimplePromptKind::CreateDatabase {
                                        conn_id: cid_db.clone(),
                                    },
                                    locale.menu_create_db().to_string(),
                                    if locale == Locale::ZhCn {
                                        "新数据库名称".into()
                                    } else {
                                        "New database name".into()
                                    },
                                    String::new(),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-conn-processlist",
                            if locale == Locale::ZhCn {
                                "会话监控 (Processlist)"
                            } else {
                                "Session Monitor"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.open_processlist(Some(cid_pl.clone()), cx);
                            }),
                        ))
                    })
                    .when(is_redis, |el| {
                        el.child(ctx_menu_item(
                            "ctx-conn-redis-explorer",
                            if locale == Locale::ZhCn {
                                "Redis 键值浏览器"
                            } else {
                                "Redis Key Explorer"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.open_redis_explorer(Some(cid_rd.clone()), cx);
                            }),
                        ))
                    })
                    .child(ctx_menu_item(
                        "ctx-conn-refresh",
                        locale.menu_refresh(),
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.sidebar_context_menu = None;
                            this.refresh_connection(cid_ref.clone(), window, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-conn-edit",
                        locale.menu_edit_conn(),
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.sidebar_context_menu = None;
                            this.open_edit_connection(&cid_edit, window, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-conn-dup",
                        locale.menu_duplicate_conn(),
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.sidebar_context_menu = None;
                            this.duplicate_connection(&cid_dup, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-conn-del",
                        locale.menu_delete_conn(),
                        true,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.sidebar_context_menu = None;
                            this.delete_connection(&cid_del, cx);
                        }),
                    ));
            }
            SidebarContextMenu::Database {
                conn_id,
                database,
                is_pinned,
                ..
            } => {
                let supports_ddl = self
                    .workspace
                    .connection_by_id(&conn_id)
                    .map(|c| c.kind.supports_ddl())
                    .unwrap_or(false);
                let cid_q = conn_id.clone();
                let db_q = database.clone();
                let cid_new_tbl = conn_id.clone();
                let db_new_tbl = database.clone();
                let cid_er = conn_id.clone();
                let db_er = database.clone();
                let cid_d1 = conn_id.clone();
                let db_d1 = database.clone();
                let cid_d2 = conn_id.clone();
                let db_d2 = database.clone();
                let cid_ref = conn_id.clone();
                let db_ref = database.clone();
                let cid_pin = conn_id;
                let db_pin = database.clone();
                let db_copy = database;
                card = card
                    .child(ctx_menu_item(
                        "ctx-db-new-query",
                        locale.menu_new_query(),
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.sidebar_context_menu = None;
                            this.new_query_tab_for(
                                Some(cid_q.clone()),
                                Some(db_q.clone()),
                                window,
                                cx,
                            );
                        }),
                    ))
                    .when(supports_ddl, |el| {
                        el.child(ctx_menu_item(
                            "ctx-db-new-table",
                            locale.menu_new_table(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_table_designer(
                                    cid_new_tbl.clone(),
                                    db_new_tbl.clone(),
                                    None,
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-db-er-diagram",
                            if locale == Locale::ZhCn {
                                "查看 ER 关系图"
                            } else {
                                "View ER Diagram"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.open_er_diagram(
                                    Some((cid_er.clone(), db_er.clone())),
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-db-dump-struct",
                            if locale == Locale::ZhCn {
                                "转储 SQL（仅结构）"
                            } else {
                                "Dump SQL (Structure Only)"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.dump_database_sql(cid_d1.clone(), db_d1.clone(), false, cx);
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-db-dump-all",
                            if locale == Locale::ZhCn {
                                "转储 SQL（结构和数据）"
                            } else {
                                "Dump SQL (Structure + Data)"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.dump_database_sql(cid_d2.clone(), db_d2.clone(), true, cx);
                            }),
                        ))
                    })
                    .child(ctx_menu_item(
                        "ctx-db-refresh",
                        locale.menu_refresh(),
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.sidebar_context_menu = None;
                            this.refresh_database(cid_ref.clone(), db_ref.clone(), window, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-db-pin",
                        locale.menu_pin_db(is_pinned),
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.sidebar_context_menu = None;
                            this.toggle_pin_database(&cid_pin, &db_pin, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-db-copy",
                        locale.menu_copy_db_name(),
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.copy_text_to_clipboard(db_copy.clone(), cx);
                        }),
                    ));
            }
            SidebarContextMenu::Table {
                conn_id,
                database,
                table,
                supports_structure,
                ..
            } => {
                let supports_ddl = self
                    .workspace
                    .connection_by_id(&conn_id)
                    .map(|c| c.kind.supports_ddl())
                    .unwrap_or(false);
                let cid_open = conn_id.clone();
                let db_open = database.clone();
                let tbl_open = table.clone();
                let cid_ddl = conn_id.clone();
                let db_ddl = database.clone();
                let tbl_ddl = table.clone();
                let cid_alt = conn_id.clone();
                let db_alt = database.clone();
                let tbl_alt = table.clone();
                let cid_td1 = conn_id.clone();
                let db_td1 = database.clone();
                let tbl_td1 = table.clone();
                let cid_td2 = conn_id.clone();
                let db_td2 = database.clone();
                let tbl_td2 = table.clone();
                let cid_addcol = conn_id.clone();
                let db_addcol = database.clone();
                let tbl_addcol = table.clone();
                let cid_imp = conn_id.clone();
                let db_imp = database.clone();
                let tbl_imp = table.clone();
                let cid_ren = conn_id.clone();
                let db_ren = database.clone();
                let tbl_ren = table.clone();
                let cid_dup1 = conn_id.clone();
                let db_dup1 = database.clone();
                let tbl_dup1 = table.clone();
                let cid_dup2 = conn_id.clone();
                let db_dup2 = database.clone();
                let tbl_dup2 = table.clone();
                let cid_g1 = conn_id.clone();
                let db_g1 = database.clone();
                let tbl_g1 = table.clone();
                let cid_g2 = conn_id.clone();
                let db_g2 = database.clone();
                let tbl_g2 = table.clone();
                let cid_g3 = conn_id.clone();
                let db_g3 = database.clone();
                let tbl_g3 = table.clone();
                let cid_g4 = conn_id.clone();
                let db_g4 = database.clone();
                let tbl_g4 = table.clone();
                let cid_tr = conn_id.clone();
                let db_tr = database.clone();
                let tbl_tr = table.clone();
                let cid_dr = conn_id;
                let db_dr = database;
                let tbl_dr = table.clone();
                let tbl_copy = table;
                card = card
                    .child(ctx_menu_item(
                        "ctx-menu-open-table",
                        locale.menu_open_table(),
                        false,
                        cx,
                        cx.listener(move |this, _, window, cx| {
                            this.sidebar_context_menu = None;
                            this.preview_table(
                                cid_open.clone(),
                                db_open.clone(),
                                tbl_open.clone(),
                                window,
                                cx,
                            );
                        }),
                    ))
                    .when(supports_structure, |el| {
                        el.child(ctx_menu_item(
                            "ctx-menu-show-ddl",
                            locale.menu_show_structure(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.inspect_table_structure(
                                    cid_ddl.clone(),
                                    db_ddl.clone(),
                                    tbl_ddl.clone(),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                    })
                    .when(supports_ddl, |el| {
                        el.child(ctx_menu_item(
                            "ctx-menu-design-table",
                            if locale == Locale::ZhCn {
                                "设计表 (ALTER)"
                            } else {
                                "Design Table (ALTER)"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_alter_table_designer(
                                    cid_alt.clone(),
                                    db_alt.clone(),
                                    tbl_alt.clone(),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-dump-tbl-struct",
                            if locale == Locale::ZhCn {
                                "转储 SQL（仅结构）"
                            } else {
                                "Dump SQL (Structure Only)"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.dump_table_sql(
                                    cid_td1.clone(),
                                    db_td1.clone(),
                                    tbl_td1.clone(),
                                    false,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-dump-tbl-all",
                            if locale == Locale::ZhCn {
                                "转储 SQL（结构和数据）"
                            } else {
                                "Dump SQL (Structure + Data)"
                            },
                            false,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                this.dump_table_sql(
                                    cid_td2.clone(),
                                    db_td2.clone(),
                                    tbl_td2.clone(),
                                    true,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-add-col",
                            locale.menu_add_column(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_table_designer(
                                    cid_addcol.clone(),
                                    db_addcol.clone(),
                                    Some(tbl_addcol.clone()),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-import-data",
                            locale.menu_import_data(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.import_table_data_file(
                                    Some((cid_imp.clone(), db_imp.clone(), tbl_imp.clone())),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-rename-table",
                            locale.menu_rename_table(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_simple_prompt(
                                    SimplePromptKind::RenameTable {
                                        conn_id: cid_ren.clone(),
                                        database: db_ren.clone(),
                                        old_table: tbl_ren.clone(),
                                    },
                                    locale.menu_rename_table().to_string(),
                                    if locale == Locale::ZhCn {
                                        "新表名".into()
                                    } else {
                                        "New table name".into()
                                    },
                                    tbl_ren.clone(),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-dup-struct",
                            locale.menu_duplicate_structure(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_simple_prompt(
                                    SimplePromptKind::DuplicateTable {
                                        conn_id: cid_dup1.clone(),
                                        database: db_dup1.clone(),
                                        source_table: tbl_dup1.clone(),
                                        with_data: false,
                                    },
                                    locale.menu_duplicate_structure().to_string(),
                                    if locale == Locale::ZhCn {
                                        "目标表名".into()
                                    } else {
                                        "Target table name".into()
                                    },
                                    format!("{}_copy", tbl_dup1),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-dup-data",
                            locale.menu_duplicate_with_data(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.open_simple_prompt(
                                    SimplePromptKind::DuplicateTable {
                                        conn_id: cid_dup2.clone(),
                                        database: db_dup2.clone(),
                                        source_table: tbl_dup2.clone(),
                                        with_data: true,
                                    },
                                    locale.menu_duplicate_with_data().to_string(),
                                    if locale == Locale::ZhCn {
                                        "目标表名".into()
                                    } else {
                                        "Target table name".into()
                                    },
                                    format!("{}_copy", tbl_dup2),
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-gen-select",
                            locale.menu_gen_select(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.generate_table_sql_template(
                                    cid_g1.clone(),
                                    db_g1.clone(),
                                    tbl_g1.clone(),
                                    "SELECT",
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-gen-insert",
                            locale.menu_gen_insert(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.generate_table_sql_template(
                                    cid_g2.clone(),
                                    db_g2.clone(),
                                    tbl_g2.clone(),
                                    "INSERT",
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-gen-update",
                            locale.menu_gen_update(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.generate_table_sql_template(
                                    cid_g3.clone(),
                                    db_g3.clone(),
                                    tbl_g3.clone(),
                                    "UPDATE",
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-gen-delete",
                            locale.menu_gen_delete(),
                            false,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.generate_table_sql_template(
                                    cid_g4.clone(),
                                    db_g4.clone(),
                                    tbl_g4.clone(),
                                    "DELETE",
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-truncate-table",
                            locale.menu_truncate_table(),
                            true,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.run_table_destructive_ddl(
                                    cid_tr.clone(),
                                    db_tr.clone(),
                                    tbl_tr.clone(),
                                    true,
                                    window,
                                    cx,
                                );
                            }),
                        ))
                        .child(ctx_menu_item(
                            "ctx-menu-drop-table",
                            locale.menu_drop_table(),
                            true,
                            cx,
                            cx.listener(move |this, _, window, cx| {
                                this.sidebar_context_menu = None;
                                this.run_table_destructive_ddl(
                                    cid_dr.clone(),
                                    db_dr.clone(),
                                    tbl_dr.clone(),
                                    false,
                                    window,
                                    cx,
                                );
                            }),
                        ))
                    })
                    .child(ctx_menu_item(
                        "ctx-menu-copy-table",
                        locale.menu_copy_table_name(),
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.copy_text_to_clipboard(tbl_copy.clone(), cx);
                        }),
                    ));
            }
        }

        Some(
            div()
                .id("sidebar-context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.close_sidebar_context_menu(cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.close_sidebar_context_menu(cx);
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    pub(crate) fn open_toolbar_connection_dropdown(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.toolbar_dropdown, Some(ToolbarDropdown::Connection { .. })) {
            self.toolbar_dropdown = None;
            cx.notify();
            return;
        }
        self.sidebar_context_menu = None;
        self.open_top_menu = None;
        self.designer_dropdown = None;
        self.toolbar_dropdown = Some(ToolbarDropdown::Connection { position });
        cx.notify();
    }

    pub(crate) fn open_toolbar_database_dropdown(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.toolbar_dropdown, Some(ToolbarDropdown::Database { .. })) {
            self.toolbar_dropdown = None;
            cx.notify();
            return;
        }
        self.sidebar_context_menu = None;
        self.open_top_menu = None;
        self.designer_dropdown = None;
        self.toolbar_dropdown = Some(ToolbarDropdown::Database { position });
        if let Some(conn_id) = self.active_tab_connection_id() {
            if !self.workspace.databases_by_conn.contains_key(&conn_id)
                && !self.workspace.loading_connections.contains(&conn_id)
            {
                if let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() {
                    let designated = config.designated_databases();
                    if !designated.is_empty() {
                        self.workspace.databases_by_conn.insert(conn_id, designated);
                    } else {
                        self.load_all_databases(conn_id, false, window, cx);
                    }
                }
            }
        }
        cx.notify();
    }

    fn switch_active_connection_from_toolbar(
        &mut self,
        conn_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        self.selected_sidebar_table = None;

        let current_db = self.active_tab_database();
        let config = self.workspace.connection_by_id(&conn_id).cloned();
        if let Some(dbs) = self.workspace.databases_by_conn.get(&conn_id).cloned() {
            let keep_current = current_db.filter(|d| dbs.contains(d));
            let next_db = keep_current
                .or_else(|| {
                    config
                        .as_ref()
                        .and_then(|c| c.default_database())
                        .filter(|d| dbs.contains(d))
                })
                .or_else(|| dbs.first().cloned());
            self.set_active_tab_context(Some(conn_id.clone()), next_db.clone());
            if let Some(db) = next_db {
                let key = (conn_id.clone(), db.clone());
                if !self.workspace.tables_by_db.contains_key(&key)
                    && !self.workspace.loading_databases.contains(&key)
                {
                    self.prefetch_database_tables_for_completion(conn_id, db, cx);
                }
            }
        } else if let Some(cfg) = config {
            let designated = cfg.designated_databases();
            if !designated.is_empty() {
                let first_db = designated.first().cloned();
                self.workspace
                    .databases_by_conn
                    .insert(conn_id.clone(), designated);
                self.set_active_tab_context(Some(conn_id.clone()), first_db.clone());
                if let Some(db) = first_db {
                    self.prefetch_database_tables_for_completion(conn_id, db, cx);
                }
            } else {
                let default_db = cfg.default_database();
                self.set_active_tab_context(Some(conn_id.clone()), default_db);
                if !self.workspace.loading_connections.contains(&conn_id) {
                    self.load_all_databases(conn_id, true, window, cx);
                }
            }
        } else {
            self.set_active_tab_context(Some(conn_id), None);
        }
        self.persist_session(cx);
        cx.notify();
    }

    fn switch_active_database_from_toolbar(
        &mut self,
        conn_id: String,
        database: String,
        cx: &mut Context<Self>,
    ) {
        self.toolbar_dropdown = None;
        self.set_active_tab_context(Some(conn_id.clone()), Some(database.clone()));
        self.workspace.completions = None;
        self.selected_sidebar_table = None;
        let key = (conn_id.clone(), database.clone());
        if !self.workspace.tables_by_db.contains_key(&key)
            && !self.workspace.loading_databases.contains(&key)
        {
            self.prefetch_database_tables_for_completion(conn_id, database, cx);
        }
        self.persist_session(cx);
        cx.notify();
    }

    fn render_toolbar_dropdown(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dropdown = self.toolbar_dropdown.clone()?;
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let (position, card_width) = match &dropdown {
            ToolbarDropdown::Connection { position } => (*position, px(320.)),
            ToolbarDropdown::Database { position } => (*position, px(240.)),
        };

        let mut card = div()
            .id("toolbar-dropdown-card")
            .absolute()
            .right(px(12.))
            .top(position.y + px(14.))
            .w(card_width)
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_lg()
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            });

        match dropdown {
            ToolbarDropdown::Connection { .. } => {
                let active_id = self.active_tab_connection_id();
                let conns = self.workspace.connections.clone();
                card = card
                    .child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().sidebar)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(if is_zh { "切换连接" } else { "Switch Connection" }),
                    )
                    .child(
                        div()
                            .id("toolbar-conn-dropdown-list")
                            .max_h(px(320.))
                            .overflow_y_scroll()
                            .py_1()
                            .flex()
                            .flex_col()
                            .when(conns.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px_3()
                                        .py_2()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh {
                                            "暂无可用连接"
                                        } else {
                                            "No connections available"
                                        }),
                                )
                            })
                            .children(conns.into_iter().enumerate().map(|(idx, cfg)| {
                                let is_active = active_id.as_deref() == Some(cfg.id.as_str());
                                let icon = self.engine_icons.for_kind(cfg.kind);
                                let cid = cfg.id.clone();
                                let name = cfg.name.clone();
                                let endpoint = cfg.endpoint_label();
                                let ro = cfg.read_only;
                                div()
                                    .id(SharedString::from(format!("tb-dd-conn-{idx}")))
                                    .mx_1()
                                    .px_2()
                                    .py_1p5()
                                    .rounded(px(4.))
                                    .cursor_pointer()
                                    .bg(if is_active {
                                        cx.theme().accent
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.switch_active_connection_from_toolbar(
                                            cid.clone(),
                                            window,
                                            cx,
                                        );
                                    }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                img(icon)
                                                    .w(px(14.))
                                                    .h(px(14.))
                                                    .rounded(px(2.)),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(if is_active {
                                                                FontWeight::SEMIBOLD
                                                            } else {
                                                                FontWeight::MEDIUM
                                                            })
                                                            .text_color(cx.theme().foreground)
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(
                                                                cx.theme().muted_foreground,
                                                            )
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(endpoint),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1()
                                            .when(ro, |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().red)
                                                        .child("RO"),
                                                )
                                            })
                                            .when(is_active, |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().blue)
                                                        .child("✓"),
                                                )
                                            }),
                                    )
                            })),
                    );
            }
            ToolbarDropdown::Database { .. } => {
                let active_conn_id = self.active_tab_connection_id();
                let active_db = self.active_tab_database();
                let is_loading = active_conn_id
                    .as_ref()
                    .is_some_and(|id| self.workspace.loading_connections.contains(id));
                let pinned: Vec<String> = active_conn_id
                    .as_ref()
                    .and_then(|id| self.workspace.connection_by_id(id))
                    .map(|c| c.pinned_databases.clone())
                    .unwrap_or_default();
                let mut dbs: Vec<String> = active_conn_id
                    .as_ref()
                    .and_then(|id| self.workspace.databases_by_conn.get(id))
                    .cloned()
                    .unwrap_or_default();
                dbs.sort_by(|a, b| {
                    let ap = pinned.iter().any(|p| p == a);
                    let bp = pinned.iter().any(|p| p == b);
                    bp.cmp(&ap).then_with(|| a.cmp(b))
                });

                let refresh_cid = active_conn_id.clone();
                card = card
                    .child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().sidebar)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if is_zh { "切换数据库" } else { "Switch Database" }),
                            )
                            .when_some(refresh_cid, |el, cid| {
                                el.child(
                                    div()
                                        .id("tb-dd-db-refresh")
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(3.))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(cx.theme().blue)
                                        .hover(|s| s.bg(cx.theme().accent))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.load_all_databases(cid.clone(), false, window, cx);
                                        }))
                                        .child(if is_zh { "刷新" } else { "Refresh" }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("toolbar-db-dropdown-list")
                            .max_h(px(320.))
                            .overflow_y_scroll()
                            .py_1()
                            .flex()
                            .flex_col()
                            .when(active_conn_id.is_none(), |el| {
                                el.child(
                                    div()
                                        .px_3()
                                        .py_2()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh {
                                            "请先选择连接"
                                        } else {
                                            "Select a connection first"
                                        }),
                                )
                            })
                            .when(active_conn_id.is_some() && is_loading, |el| {
                                el.child(
                                    div()
                                        .px_3()
                                        .py_2()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh {
                                            "正在加载数据库..."
                                        } else {
                                            "Loading databases..."
                                        }),
                                )
                            })
                            .when(
                                active_conn_id.is_some() && !is_loading && dbs.is_empty(),
                                |el| {
                                    el.child(
                                        div()
                                            .px_3()
                                            .py_2()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if is_zh {
                                                "暂无数据库，请点击刷新"
                                            } else {
                                                "No databases found. Click Refresh."
                                            }),
                                    )
                                },
                            )
                            .when_some(active_conn_id, |el, cid| {
                                el.children(dbs.into_iter().enumerate().map(|(idx, db)| {
                                    let is_active = active_db.as_deref() == Some(db.as_str());
                                    let is_pinned = pinned.iter().any(|p| p == &db);
                                    let cid_click = cid.clone();
                                    let db_click = db.clone();
                                    div()
                                        .id(SharedString::from(format!("tb-dd-db-{idx}")))
                                        .mx_1()
                                        .px_2()
                                        .py_1p5()
                                        .rounded(px(4.))
                                        .cursor_pointer()
                                        .bg(if is_active {
                                            cx.theme().accent
                                        } else {
                                            gpui_kit::transparent_black()
                                        })
                                        .hover(|s| s.bg(cx.theme().accent))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.switch_active_database_from_toolbar(
                                                cid_click.clone(),
                                                db_click.clone(),
                                                cx,
                                            );
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .when(is_pinned, |el| {
                                                    el.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().yellow)
                                                            .child("★"),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(if is_active {
                                                            FontWeight::SEMIBOLD
                                                        } else {
                                                            FontWeight::NORMAL
                                                        })
                                                        .text_color(cx.theme().foreground)
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .child(db),
                                                ),
                                        )
                                        .when(is_active, |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(cx.theme().blue)
                                                    .child("✓"),
                                            )
                                        })
                                }))
                            }),
                    );
            }
        }

        Some(
            div()
                .id("toolbar-dropdown-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.toolbar_dropdown = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.toolbar_dropdown = None;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    pub(crate) fn toggle_database(
        &mut self,
        conn_id: String,
        database: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bind_if_unbound_query_tab(conn_id.clone(), Some(database.clone()));
        let key = (conn_id.clone(), database.clone());

        if self.workspace.expanded_databases.contains(&key) {
            self.workspace.expanded_databases.remove(&key);
            cx.notify();
            return;
        }

        self.workspace.expanded_databases.insert(key.clone());

        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };

        if !self.workspace.columns_by_db.contains_key(&key)
            && !self.workspace.loading_columns.contains(&key)
        {
            self.workspace.loading_columns.insert(key.clone());
            let driver_cols = self.driver_pool.get_or_connect(&config);
            let db_cols = database.clone();
            let key_cols = key.clone();
            cx.spawn_in(window, async move |this, cx| {
                let outcome =
                    spawn_tokio(async move { driver_cols.list_database_columns(&db_cols).await })
                        .await;
                let _ = this.update_in(cx, |this, _, cx| {
                    this.workspace.loading_columns.remove(&key_cols);
                    if let Ok(columns) = outcome {
                        this.workspace.columns_by_db.insert(key_cols, columns);
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        if self.workspace.tables_by_db.contains_key(&key) {
            cx.notify();
            return;
        }

        let locale = self.workspace.locale;
        self.workspace.loading_databases.insert(key.clone());
        self.workspace.status_message = Some(locale.status_loading_tables(&database));
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = database.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move { driver.list_tables(&db_for_task).await }).await;

            let _ = this.update_in(cx, |this, _, cx| {
                let locale = this.workspace.locale;
                this.workspace.loading_databases.remove(&key);
                match outcome {
                    Ok(tables) => {
                        this.workspace.status_message =
                            Some(locale.status_loaded_tables(tables.len(), &database));
                        this.workspace.tables_by_db.insert(key, tables);
                        this.persist_metadata_cache();
                    }
                    Err(err) => {
                        this.workspace.expanded_databases.remove(&key);
                        this.workspace.status_message =
                            Some(locale.status_tables_error(&err.to_string()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn preview_table(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace.active_connection_id = Some(conn_id.clone());
        self.workspace.active_database = Some(database.clone());
        self.workspace.completions = None;

        let target_kind = TabKind::Table {
            conn_id: conn_id.clone(),
            database: database.clone(),
            table: table.clone(),
        };

        // Reuse existing table tab if already open (Navicat-style).
        if let Some(existing_id) = self
            .tabs
            .iter()
            .find(|t| t.kind == target_kind)
            .map(|t| t.id)
        {
            self.select_tab(existing_id, window, cx);
            return;
        }

        let config_opt = self.workspace.connection_by_id(&conn_id).cloned();
        let sql = config_opt
            .as_ref()
            .map(|cfg| cfg.kind.preview_query(&database, &table))
            .unwrap_or_else(|| {
                let escaped_db = database.replace('`', "``");
                let escaped_tbl = table.replace('`', "``");
                format!("SELECT * FROM `{escaped_db}`.`{escaped_tbl}`;")
            });

        let tab_id = self.create_tab(table.clone(), target_kind, sql.clone(), window, cx);
        self.active_tab_id = tab_id;
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));

        // Fetch real primary key columns in background for safe UPDATE / DELETE.
        if let Some(cfg) = config_opt {
            let driver_pk = self.driver_pool.get_or_connect(&cfg);
            let db_pk = database.clone();
            let tbl_pk = table;
            cx.spawn_in(window, async move |this, cx| {
                let pks = spawn_tokio(async move {
                    driver_pk.primary_key_columns(&db_pk, &tbl_pk).await
                })
                .await;
                if let Ok(cols) = pks {
                    let _ = this.update_in(cx, |this, _, cx| {
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.primary_keys = cols;
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
        }

        let page_size = self.settings.default_page_size;
        self.execute_sql_page(tab_id, sql, Some(database), 1, page_size, window, cx);
    }
}

impl Render for DbmApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main_body: AnyElement = if self.sidebar_visible {
            h_resizable("dbm-main-split")
                .child(
                    resizable_panel()
                        .size(px(280.))
                        .size_range(px(160.)..px(720.))
                        .child(self.render_sidebar(cx)),
                )
                .child(
                    resizable_panel()
                        .size_range(px(320.)..Pixels::MAX)
                        .child(self.render_sql_workspace(cx)),
                )
                .into_any_element()
        } else {
            self.render_sql_workspace(cx).into_any_element()
        };

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .track_focus(&self.root_focus)
            .on_action(cx.listener(|this, _: &NewConnection, window, cx| {
                let locale = this.workspace.locale;
                this.connection_form.open_for(locale, None, window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NewQueryTab, window, cx| {
                this.new_query_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ImportSql, window, cx| {
                this.import_sql_file(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RunSqlFile, window, cx| {
                this.run_sql_script_file(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ImportTableData, window, cx| {
                this.import_table_data_file(None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ExportSql, _, cx| {
                this.export_active_sql(cx);
            }))
            .on_action(cx.listener(|this, _: &ExportCsv, _, cx| {
                this.export_active_csv(cx);
            }))
            .on_action(cx.listener(|this, _: &ExportJson, _, cx| {
                this.export_active_json(cx);
            }))
            .on_action(cx.listener(|this, _: &ExportSqlInserts, _, cx| {
                this.export_active_sql_inserts(cx);
            }))
            .on_action(cx.listener(|this, _: &ExportXlsx, _, cx| {
                this.export_active_xlsx(cx);
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                let tid = this.active_tab_id;
                this.close_tab(tid, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleFindReplace, window, cx| {
                this.find_replace_visible = !this.find_replace_visible;
                if this.find_replace_visible {
                    this.find_input.update(cx, |inp, cx| inp.focus(window, cx));
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &FormatSql, window, cx| {
                this.format_active_sql(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleComment, window, cx| {
                this.toggle_line_comment(window, cx);
            }))
            .on_action(cx.listener(|this, _: &UppercaseSql, window, cx| {
                this.uppercase_active_sql(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopySql, _, cx| {
                this.copy_active_sql(cx);
            }))
            .on_action(cx.listener(|this, _: &ClearEditor, window, cx| {
                if let Some(ed) = this.active_tab().map(|t| t.sql_editor.clone()) {
                    ed.update(cx, |s, cx| s.set_value("", window, cx));
                }
                this.workspace.completions = None;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleResultPanel, _, cx| {
                this.toggle_result_panel(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, _, cx| {
                this.toggle_theme_mode(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleLocale, _, cx| {
                this.toggle_locale(cx);
            }))
            .on_action(cx.listener(|this, _: &RunSql, window, cx| {
                this.run_editor_sql(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RunCurrentSql, window, cx| {
                this.run_current_statement(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ExplainSql, window, cx| {
                this.run_explain_sql(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ExplainAnalyzeSql, window, cx| {
                this.run_explain_sql(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &StopQuery, _, cx| {
                this.cancel_active_query(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSnippets, _, cx| {
                this.snippets_visible = true;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenHistory, _, cx| {
                this.history_visible = true;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &RefreshConnection, window, cx| {
                if let Some(cid) = this.workspace.active_connection_id.clone() {
                    this.refresh_connection(cid, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &BookmarkCurrentTab, _, cx| {
                this.bookmark_current_tab(cx);
            }))
            .on_action(cx.listener(|this, _: &ManageBookmarks, _, cx| {
                this.bookmarks_visible = true;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.settings_visible = true;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark0, window, cx| {
                this.open_bookmark(0, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark1, window, cx| {
                this.open_bookmark(1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark2, window, cx| {
                this.open_bookmark(2, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark3, window, cx| {
                this.open_bookmark(3, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark4, window, cx| {
                this.open_bookmark(4, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark5, window, cx| {
                this.open_bookmark(5, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark6, window, cx| {
                this.open_bookmark(6, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark7, window, cx| {
                this.open_bookmark(7, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark8, window, cx| {
                this.open_bookmark(8, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenBookmark9, window, cx| {
                this.open_bookmark(9, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenQuickSearch, window, cx| {
                this.open_quick_search(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenProcesslist, _, cx| {
                this.open_processlist(None, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSchemaDiff, window, cx| {
                this.open_schema_diff(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenDataTransfer, window, cx| {
                this.open_data_transfer(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenErDiagram, _, cx| {
                this.open_er_diagram(None, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenRedisExplorer, _, cx| {
                this.open_redis_explorer(None, cx);
            }))
            .on_action(cx.listener(|this, _: &DumpDatabaseSql, _, cx| {
                if let (Some(cid), Some(db)) = (
                    this.workspace.active_connection_id.clone(),
                    this.workspace.active_database.clone(),
                ) {
                    this.dump_database_sql(cid, db, true, cx);
                } else {
                    this.workspace.status_message = Some(if this.workspace.locale == Locale::ZhCn {
                        "请先选择一个数据库再执行转储 SQL。".into()
                    } else {
                        "Select a database first to dump SQL.".into()
                    });
                    cx.notify();
                }
            }));

        #[cfg(not(target_os = "macos"))]
        {
            root = root.child(self.render_top_menu_bar(cx));
        }

        root = root
            .child(div().flex_1().min_h_0().overflow_hidden().child(main_body))
            .when(self.connection_form.visible, |root| {
                root.child(self.render_connection_modal(cx))
            })
            .when(self.history_visible, |root| {
                root.child(self.render_history_modal(cx))
            })
            .when(self.snippets_visible, |root| {
                root.child(self.render_snippets_modal(cx))
            })
            .when(self.bookmarks_visible, |root| {
                root.child(self.render_bookmarks_modal(cx))
            })
            .when(self.settings_visible, |root| {
                root.child(self.render_settings_modal(cx))
            })
            .when(self.quick_search_visible, |root| {
                root.child(self.render_quick_search_modal(cx))
            })
            .when(self.processlist.visible, |root| {
                root.child(self.render_processlist_modal(cx))
            })
            .when(self.schema_diff.visible, |root| {
                root.child(self.render_schema_diff_modal(cx))
            })
            .when(self.data_transfer.visible, |root| {
                root.child(self.render_data_transfer_modal(cx))
            })
            .when(self.redis_explorer.visible, |root| {
                root.child(self.render_redis_explorer_modal(cx))
            })
            .when(self.er_diagram.visible, |root| {
                root.child(self.render_er_diagram_modal(cx))
            })
            .children(self.render_cell_viewer_modal(cx))
            .children(self.render_simple_prompt_modal(cx))
            .children(self.render_dangerous_sql_modal(cx));

        #[cfg(not(target_os = "macos"))]
        {
            root = root.children(self.render_top_menu_dropdown(cx));
        }

        root.children(self.render_sidebar_context_menu(cx))
            .children(self.render_designer_dropdown_overlay(cx))
            .children(self.render_toolbar_dropdown(cx))
    }
}

fn ctx_menu_item(
    id: &'static str,
    label: &'static str,
    danger: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .mx_1()
        .px_2p5()
        .py_1p5()
        .rounded(px(4.))
        .cursor_pointer()
        .text_xs()
        .text_color(if danger {
            cx.theme().red
        } else {
            cx.theme().foreground
        })
        .hover(|s| s.bg(cx.theme().accent))
        .on_click(on_click)
        .child(label)
}
