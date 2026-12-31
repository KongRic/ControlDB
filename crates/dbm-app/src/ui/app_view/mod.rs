use std::collections::HashSet;
use std::sync::Arc;

use dbm_core::{
    AppSettings, Bookmark, BookmarkStore, ConnectionConfig, ConnectionStore,
    DatabaseKind, MetadataCacheStore, QueryHistoryEntry, QueryHistoryStore, QueryResult,
    SessionStore, SettingsStore, SnippetStore, SqlSnippet, delete_keychain_password,
};
use gpui_kit::component::input::{EditorState, InputEvent, InputState, TabSize};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::table::TableState;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::runtime::spawn_tokio;
use crate::services::{
    COMPLETION_VISIBLE_ROWS, DriverPool, compute_completions, detect_qualifier_database,
};
use crate::state::{PaginationState, QueryExecutionState, WorkspaceState};
use crate::ui::ai_modal::AiAssistantState;
use crate::ui::connection_form::ConnectionFormState;
use crate::ui::menu_bar::{
    BookmarkCurrentTab, ClearEditor, CloseTab, CopySql, DeleteLine, DumpDatabaseSql,
    DuplicateLine, ExplainAnalyzeSql, ExplainSql, ExportCsv, ExportJson, ExportLanguageTemplate,
    ExportSql, ExportSqlInserts, ExportXlsx, FormatSql, ImportLanguagePack, ImportSql,
    ImportTableData, LowercaseSql, ManageBookmarks, MoveLineDown, MoveLineUp, NewConnection,
    NewQueryTab, OpenBookmark0, OpenBookmark1, OpenBookmark2, OpenBookmark3, OpenBookmark4,
    OpenBookmark5, OpenBookmark6, OpenBookmark7, OpenBookmark8, OpenBookmark9, OpenDataTransfer,
    OpenErDiagram, OpenAiAssistant, OpenHistory, OpenProcesslist, OpenQuickSearch, OpenRedisExplorer,
    OpenSchemaDiff, OpenSettings, OpenSnippets, RefreshConnection, RunCurrentSql, RunSql,
    RunSqlFile, SelectLine, SelectLocale0, SelectLocale1, SelectLocale10, SelectLocale11,
    SelectLocale12, SelectLocale13, SelectLocale14, SelectLocale15, SelectLocale2, SelectLocale3,
    SelectLocale4, SelectLocale5, SelectLocale6, SelectLocale7, SelectLocale8, SelectLocale9,
    StopQuery, ToggleComment, ToggleFindReplace, ToggleLocale, ToggleResultPanel, ToggleSidebar,
    ToggleTheme, TopMenu, UppercaseSql,
};
use crate::ui::dump_modal::{DumpContentMode, DumpSqlModalState};
use crate::ui::modals::{
    CellViewerModalState, DangerousSqlPrompt, SimplePromptKind, SimplePromptState,
    SqlParamPromptState,
};
use crate::ui::result_table::QueryResultDelegate;
use crate::ui::table_designer::{DesignerDropdownState, TableDesignerMode, TableDesignerState};
use crate::ui::theme_presets::{apply_app_theme, load_background_image, solid_background};
use crate::ui::tools_modals::{
    DataTransferState, ErDiagramState, ProcesslistState, RedisExplorerState, SchemaDiffState,
};

mod connections;
mod sidebar_menu;
mod tabs;
mod toolbar_dropdown;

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
            mysql: decode(include_bytes!("../../../assets/icons/mysql.png")),
            postgresql: decode(include_bytes!("../../../assets/icons/postgresql.png")),
            hologres: decode(include_bytes!("../../../assets/icons/hologres.png")),
            doris: decode(include_bytes!("../../../assets/icons/doris.png")),
            redis: decode(include_bytes!("../../../assets/icons/redis.png")),
            sqlite: decode(include_bytes!("../../../assets/icons/sqlite.png")),
            access: decode(include_bytes!("../../../assets/icons/access.png")),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResultSelectionMode {
    #[default]
    None,
    Cell,
    Rows,
    Columns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ResultDragMode {
    #[default]
    None,
    Cells { tab_id: u64 },
    Rows { tab_id: u64 },
}

/// Independent workspace tab holding its SQL text/cursor, result grid(s), PKs, filter/sort, designer, and status.
/// All tabs share a single `DbmApp::sql_editor` (`tree-sitter-sql`) to avoid per-tab editor memory overhead.
pub struct QueryTab {
    pub id: u64,
    pub title: String,
    pub kind: TabKind,
    pub connection_id: Option<String>,
    pub database: Option<String>,
    pub sql_text: String,
    pub sql_cursor: usize,
    pub result_table: Option<Entity<TableState<QueryResultDelegate>>>,
    pub primary_keys: Vec<String>,
    pub result_sets: Vec<Arc<QueryResult>>,
    pub active_result_index: usize,
    pub result_filter: String,
    pub result_sort: Option<(usize, bool)>,
    pub selected_cell: Option<(usize, usize)>,
    pub selected_cell_range: Option<((usize, usize), (usize, usize))>,
    pub result_selection_mode: ResultSelectionMode,
    pub selected_rows: HashSet<usize>,
    pub selected_cols: HashSet<usize>,
    pub row_selection_anchor: Option<usize>,
    pub col_selection_anchor: Option<usize>,
    pub query_state: QueryExecutionState,
    pub pagination: Option<PaginationState>,
    pub staged_sql: Vec<String>,
    pub designer: Option<TableDesignerState>,
    pub status_message: Option<String>,
    pub cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
    pub query_started_at: Option<std::time::Instant>,
    pub sql_undo_stack: Vec<(String, std::ops::Range<usize>)>,
    pub sql_redo_stack: Vec<(String, std::ops::Range<usize>)>,
}

#[derive(Debug, Clone)]
pub(crate) enum ResultContextMenu {
    Header {
        tab_id: u64,
        orig_col: usize,
        position: Point<Pixels>,
    },
    Cell {
        tab_id: u64,
        row_ix: usize,
        col_ix: usize,
        position: Point<Pixels>,
    },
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

#[derive(Debug, Clone)]
pub(crate) struct TabContextMenu {
    pub tab_id: u64,
    pub position: Point<Pixels>,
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
    pub(crate) play_icon: Arc<Image>,
    pub(crate) engine_icons: EngineIcons,
    pub(crate) bg_image: Option<Arc<Image>>,
    pub(crate) picking_bg_image: bool,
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
    pub(crate) ai: AiAssistantState,
    pub(crate) open_top_menu: Option<TopMenu>,
    pub(crate) sidebar_visible: bool,
    pub(crate) result_panel_visible: bool,
    pub(crate) selected_sidebar_table: Option<(String, String, String)>,
    pub(crate) sidebar_context_menu: Option<SidebarContextMenu>,
    pub(crate) result_context_menu: Option<ResultContextMenu>,
    pub(crate) tab_context_menu: Option<TabContextMenu>,
    pub(crate) result_drag_mode: ResultDragMode,
    pub(crate) designer_dropdown: Option<DesignerDropdownState>,
    pub(crate) toolbar_dropdown: Option<ToolbarDropdown>,
    pub(crate) collapsed_schemas: HashSet<(String, String, String)>,
    pub(crate) collapsed_conn_groups: HashSet<String>,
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
    pub(crate) sql_param_prompt: Option<SqlParamPromptState>,
    pub(crate) simple_prompt: Option<SimplePromptState>,
    pub(crate) cell_viewer_modal: Option<CellViewerModalState>,
    pub(crate) dump_sql_modal: Option<DumpSqlModalState>,
    pub(crate) driver_pool: DriverPool,
    pub(crate) workspace: WorkspaceState,
    pub(crate) sidebar_search: Entity<InputState>,
    pub(crate) result_filter_input: Entity<InputState>,
    pub(crate) cell_edit_input: Entity<InputState>,
    pub(crate) sql_editor: Entity<EditorState>,
    pub(crate) syncing_sql_editor: bool,
    pub(crate) tabs: Vec<QueryTab>,
    pub(crate) active_tab_id: u64,
    pub(crate) next_tab_id: u64,
    pub(crate) query_tab_counter: usize,
    pub(crate) connection_form: ConnectionFormState,
    pub(crate) root_focus: FocusHandle,
    pub(crate) result_table_focus: FocusHandle,
    _search_subscription: Subscription,
    _result_filter_subscription: Subscription,
    _keystroke_subscription: Subscription,
    _sql_editor_subscription: Subscription,
    _sql_editor_observer: Subscription,
}

impl DbmApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings_store = SettingsStore::default_store().ok();
        let session_store = SessionStore::default_store().ok();
        let settings = settings_store
            .as_ref()
            .map(|s| s.load())
            .unwrap_or_default();
        apply_app_theme(&settings, cx);
        let bg_image = settings
            .background_image
            .as_deref()
            .and_then(|p| load_background_image(p).ok());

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
        workspace.locale = Locale::from_code(settings.resolved_locale_code());
        workspace.apply_metadata_cache(cached_metadata);
        let locale = workspace.locale;

        let show_line_numbers = settings.show_line_numbers;
        let sql_editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("sql")
                .line_number(show_line_numbers)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
        });

        let _sql_editor_subscription =
            cx.subscribe(&sql_editor, |this, editor, event: &InputEvent, cx| {
                if this.syncing_sql_editor {
                    return;
                }
                if matches!(event, InputEvent::Blur) {
                    this.save_active_sql_editor_to_tab(cx);
                    this.persist_session(cx);
                    return;
                }
                if matches!(event, InputEvent::Change) {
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

        let _sql_editor_observer = cx.observe(&sql_editor, |this, _, cx| {
            if !this.syncing_sql_editor {
                cx.notify();
            }
        });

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
                .placeholder(locale.t("quick_search_placeholder"))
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

            // Result-table copy / select-all shortcuts (support both Cmd and Ctrl on macOS/Windows/Linux)
            if (mods.platform || mods.control) && !mods.alt {
                if mods.shift && key.eq_ignore_ascii_case("c") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.result_table_focus.contains_focused(window, cx)
                                && this.has_active_result_selection()
                            {
                                this.copy_active_result_selection(true, cx)
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                } else if !mods.shift && key.eq_ignore_ascii_case("c") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.result_table_focus.contains_focused(window, cx)
                                && this.has_active_result_selection()
                            {
                                this.copy_active_result_selection(false, cx)
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                } else if !mods.shift && key.eq_ignore_ascii_case("a") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.result_table_focus.contains_focused(window, cx) {
                                this.select_all_result_rows(cx)
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                }
            }

            // Alt+Up / Alt+Down: Move current line / selected lines up or down
            if mods.alt && !mods.platform && !mods.control && !mods.shift {
                if matches!(key, "up" | "down") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.workspace.completions.is_some()
                                || this.active_tab().is_some_and(|t| t.designer.is_some())
                            {
                                return false;
                            }
                            this.move_selected_lines(key == "up", window, cx);
                            true
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                }
            }

            // Alt+Cmd/Ctrl+U: Lowercase selected SQL (or whole editor)
            if (mods.platform || mods.control) && mods.alt && !mods.shift {
                if key.eq_ignore_ascii_case("u") {
                    if let Some(app) = weak_self.upgrade() {
                        app.update(cx, |this, cx| {
                            this.lowercase_active_sql(window, cx);
                        });
                        cx.stop_propagation();
                        window.prevent_default();
                    }
                    return;
                }
            }

            // Shift+Cmd/Ctrl shortcuts: F (Format SQL), Enter (Run Current), K (Delete Line), D (Bookmark), U (Uppercase), Z (Redo)
            if (mods.platform || mods.control) && mods.shift && !mods.alt {
                if key.eq_ignore_ascii_case("z") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.active_tab().is_some_and(|t| t.designer.is_none()) {
                                this.redo_sql_editor(window, cx)
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                } else if key.eq_ignore_ascii_case("f")
                    || key == "enter"
                    || key.eq_ignore_ascii_case("k")
                    || key.eq_ignore_ascii_case("d")
                    || key.eq_ignore_ascii_case("u")
                    || key.eq_ignore_ascii_case("l")
                {
                    if let Some(app) = weak_self.upgrade() {
                        app.update(cx, |this, cx| {
                            if key.eq_ignore_ascii_case("f") {
                                this.format_active_sql(window, cx);
                            } else if key == "enter" {
                                this.run_current_statement(window, cx);
                            } else if key.eq_ignore_ascii_case("k") {
                                this.delete_selected_lines(window, cx);
                            } else if key.eq_ignore_ascii_case("d") {
                                this.bookmark_current_tab(cx);
                            } else if key.eq_ignore_ascii_case("u") {
                                this.uppercase_active_sql(window, cx);
                            } else if key.eq_ignore_ascii_case("l") && this.settings.ai.enabled {
                                this.attach_editor_selection_to_ai(window, cx);
                            }
                        });
                        cx.stop_propagation();
                        window.prevent_default();
                    }
                    return;
                }
            }

            // Global shortcuts (support both Cmd on macOS and Ctrl on Win/Linux):
            // Enter (Run), S (Save Designer / Commit Staged), K (Quick Search), T (New Tab),
            // W (Close), B (Sidebar), D (Duplicate Line/Selection), L (Select Line),
            // F (Find), , (Settings), / (Comment), Z (Undo), Y (Redo), 1..9 (Switch Tab)
            if (mods.platform || mods.control) && !mods.alt && !mods.shift {
                if key.eq_ignore_ascii_case("z") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.active_tab().is_some_and(|t| t.designer.is_none()) {
                                this.undo_sql_editor(window, cx)
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                } else if key.eq_ignore_ascii_case("y") {
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if this.active_tab().is_some_and(|t| t.designer.is_none()) {
                                this.redo_sql_editor(window, cx)
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                }

                if let Some(digit) = key.chars().next().filter(|c| key.len() == 1 && ('1'..='9').contains(c)) {
                    let idx = (digit as u8 - b'1') as usize;
                    if let Some(app) = weak_self.upgrade() {
                        let handled = app.update(cx, |this, cx| {
                            if let Some(tab) = this.tabs.get(idx) {
                                let tid = tab.id;
                                this.select_tab(tid, window, cx);
                                true
                            } else {
                                false
                            }
                        });
                        if handled {
                            cx.stop_propagation();
                            window.prevent_default();
                            return;
                        }
                    }
                }

                if matches!(
                    key,
                    "enter" | "s" | "k" | "t" | "w" | "b" | "d" | "l" | "f" | "," | "/"
                ) {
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
                            if this.active_tab().is_some_and(|t| t.designer.is_none()) {
                                this.duplicate_line_or_selection(window, cx);
                                true
                            } else {
                                false
                            }
                        }
                        "l" => {
                            if this.active_tab().is_some_and(|t| t.designer.is_none()) {
                                this.select_current_line(window, cx);
                                true
                            } else {
                                false
                            }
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
                        || this.result_context_menu.take().is_some()
                        || this.tab_context_menu.take().is_some()
                        || this.designer_dropdown.take().is_some()
                        || this.toolbar_dropdown.take().is_some()
                        || this.dangerous_sql_prompt.take().is_some()
                        || this.sql_param_prompt.take().is_some()
                        || this.simple_prompt.take().is_some()
                        || this.cell_viewer_modal.take().is_some()
                        || (this.dump_sql_modal.as_ref().is_some_and(|m| !m.running)
                            && this.dump_sql_modal.take().is_some())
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
                        || this.ai.visible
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
                        this.ai.visible = false;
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

        let ai = AiAssistantState::new(&settings, locale, window, cx);
        let connection_form = ConnectionFormState::new(locale, window, cx);

        let app_logo = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../../assets/logo.png").to_vec(),
        ));
        let play_icon = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../../assets/icons/play.png").to_vec(),
        ));
        let engine_icons = EngineIcons::load();

        let mut app = Self {
            app_logo,
            play_icon,
            engine_icons,
            bg_image,
            picking_bg_image: false,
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
            ai,
            open_top_menu: None,
            sidebar_visible: true,
            result_panel_visible: true,
            selected_sidebar_table: None,
            sidebar_context_menu: None,
            result_context_menu: None,
            tab_context_menu: None,
            result_drag_mode: ResultDragMode::None,
            designer_dropdown: None,
            toolbar_dropdown: None,
            collapsed_schemas: HashSet::new(),
            collapsed_conn_groups: HashSet::new(),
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
            sql_param_prompt: None,
            simple_prompt: None,
            cell_viewer_modal: None,
            dump_sql_modal: None,
            driver_pool: DriverPool::new(),
            workspace,
            sidebar_search,
            result_filter_input,
            cell_edit_input,
            sql_editor,
            syncing_sql_editor: false,
            tabs: Vec::new(),
            active_tab_id: 0,
            next_tab_id: 1,
            query_tab_counter: 0,
            connection_form,
            root_focus: cx.focus_handle(),
            result_table_focus: cx.focus_handle(),
            _search_subscription,
            _result_filter_subscription,
            _keystroke_subscription,
            _sql_editor_subscription,
            _sql_editor_observer,
        };

        app.restore_session(window, cx);
        app.sync_native_menus(cx);
        app
    }
}

impl Render for DbmApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main_content: AnyElement = if self.sidebar_visible {
            h_resizable("dbm-main-split")
                .child(
                    resizable_panel()
                        .size(px(280.))
                        .size_range(px(200.)..px(720.))
                        .child(self.render_sidebar(cx)),
                )
                .child(
                    resizable_panel()
                        .size_range(px(320.)..Pixels::MAX)
                        .child(self.render_sql_workspace(window, cx)),
                )
                .into_any_element()
        } else {
            self.render_sql_workspace(window, cx).into_any_element()
        };

        // Keep the AI sidebar in its own outer resizable split so folding/unfolding
        // the left database sidebar never resets the AI panel width (and vice versa).
        let main_body: AnyElement = if self.ai.visible {
            h_resizable("dbm-ai-outer-split")
                .child(
                    resizable_panel()
                        .size_range(px(320.)..Pixels::MAX)
                        .child(main_content),
                )
                .child(
                    resizable_panel()
                        .size(px(460.))
                        .size_range(px(300.)..px(900.))
                        .child(self.render_ai_sidebar(window, cx)),
                )
                .into_any_element()
        } else {
            main_content
        };

        let bg_image_layer = self.bg_image.clone().map(|bg| {
            let opacity = (self.settings.background_opacity.min(100) as f32) / 100.0;
            let brightness = self.settings.background_brightness.clamp(20, 180);
            let brightness_overlay: Option<Hsla> = if brightness < 100 {
                Some(hsla(0., 0., 0., ((100 - brightness) as f32 / 100.0) * 0.85))
            } else if brightness > 100 {
                Some(hsla(0., 0., 1., ((brightness - 100) as f32 / 100.0) * 0.65))
            } else {
                None
            };
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .child(
                    div()
                        .size_full()
                        .opacity(opacity)
                        .child(img(bg).size_full().object_fit(ObjectFit::Cover)),
                )
                .when_some(brightness_overlay, |el, scrim| {
                    el.child(div().absolute().inset_0().bg(scrim))
                })
        });

        let mut root = div()
            .relative()
            .size_full()
            .bg(solid_background(cx))
            .flex()
            .flex_col()
            .overflow_hidden()
            .track_focus(&self.root_focus)
            .child(gpui_kit::base::TextSelectionLayer)
            .children(bg_image_layer)
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| {
                this.result_drag_mode = ResultDragMode::None;
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| {
                this.result_drag_mode = ResultDragMode::None;
            }))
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
            .on_action(cx.listener(|this, _: &DuplicateLine, window, cx| {
                this.duplicate_line_or_selection(window, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteLine, window, cx| {
                this.delete_selected_lines(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLine, window, cx| {
                this.select_current_line(window, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveLineUp, window, cx| {
                this.move_selected_lines(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveLineDown, window, cx| {
                this.move_selected_lines(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &UppercaseSql, window, cx| {
                this.uppercase_active_sql(window, cx);
            }))
            .on_action(cx.listener(|this, _: &LowercaseSql, window, cx| {
                this.lowercase_active_sql(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopySql, _, cx| {
                this.copy_active_sql(cx);
            }))
            .on_action(cx.listener(|this, _: &ClearEditor, window, cx| {
                let active_id = this.active_tab_id;
                if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == active_id) {
                    tab.sql_text.clear();
                    tab.sql_cursor = 0;
                }
                this.sql_editor.update(cx, |s, cx| s.set_value("", window, cx));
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
            .on_action(cx.listener(|this, _: &ImportLanguagePack, window, cx| {
                this.import_language_pack_file(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ExportLanguageTemplate, _, cx| {
                this.export_language_template(cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale0, _, cx| {
                this.select_locale_by_index(0, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale1, _, cx| {
                this.select_locale_by_index(1, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale2, _, cx| {
                this.select_locale_by_index(2, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale3, _, cx| {
                this.select_locale_by_index(3, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale4, _, cx| {
                this.select_locale_by_index(4, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale5, _, cx| {
                this.select_locale_by_index(5, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale6, _, cx| {
                this.select_locale_by_index(6, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale7, _, cx| {
                this.select_locale_by_index(7, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale8, _, cx| {
                this.select_locale_by_index(8, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale9, _, cx| {
                this.select_locale_by_index(9, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale10, _, cx| {
                this.select_locale_by_index(10, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale11, _, cx| {
                this.select_locale_by_index(11, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale12, _, cx| {
                this.select_locale_by_index(12, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale13, _, cx| {
                this.select_locale_by_index(13, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale14, _, cx| {
                this.select_locale_by_index(14, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLocale15, _, cx| {
                this.select_locale_by_index(15, cx);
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
            .on_action(cx.listener(|this, _: &OpenAiAssistant, window, cx| {
                this.open_ai_assistant(window, cx);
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
            .on_action(cx.listener(|this, _: &DumpDatabaseSql, window, cx| {
                if let (Some(cid), Some(db)) = (
                    this.workspace.active_connection_id.clone(),
                    this.workspace.active_database.clone(),
                ) {
                    this.open_dump_sql_modal(
                        cid,
                        db,
                        None,
                        DumpContentMode::StructureAndData,
                        window,
                        cx,
                    );
                } else {
                    this.workspace.status_message =
                        Some(this.workspace.locale.t("status_select_db_for_dump"));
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
            .when(self.ai.config_visible, |root| {
                root.child(self.render_ai_settings_modal(cx))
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
            .children(self.render_dump_sql_modal(cx))
            .children(self.render_cell_viewer_modal(cx))
            .children(self.render_simple_prompt_modal(cx))
            .children(self.render_sql_param_modal(cx))
            .children(self.render_dangerous_sql_modal(cx));

        #[cfg(not(target_os = "macos"))]
        {
            root = root.children(self.render_top_menu_dropdown(cx));
        }

        root.children(self.render_sidebar_context_menu(cx))
            .children(self.render_result_context_menu(cx))
            .children(self.render_tab_context_menu(cx))
            .children(self.render_designer_dropdown_overlay(cx))
            .children(self.render_toolbar_dropdown(window, cx))
    }
}

pub(crate) fn ctx_menu_item(
    id: &'static str,
    label: impl Into<SharedString>,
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
        .child(label.into())
}
