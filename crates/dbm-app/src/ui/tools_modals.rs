use dbm_core::{
    ColumnInfo, DatabaseKind, ErRelation, QueryResult, group_redis_keys,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::ui::app_view::DbmApp;

// =============================================================================
// Feature 5: Global Quick Search (⌘K)
// =============================================================================

#[derive(Debug, Clone)]
pub enum QuickSearchTarget {
    Table {
        conn_id: String,
        database: String,
        table: String,
    },
    Database {
        conn_id: String,
        database: String,
    },
    Connection {
        conn_id: String,
    },
    Bookmark(usize),
    Snippet(String),
    HistorySql(String),
    Action(&'static str),
}

#[derive(Debug, Clone)]
pub struct QuickSearchHit {
    pub badge: String,
    pub title: String,
    pub subtitle: String,
    pub target: QuickSearchTarget,
}

// =============================================================================
// Feature 6: Session Monitor / Processlist
// =============================================================================

#[derive(Debug, Clone, Default)]
pub struct ProcesslistState {
    pub visible: bool,
    pub loading: bool,
    pub conn_id: Option<String>,
    pub conn_name: String,
    pub kind: Option<DatabaseKind>,
    pub read_only: bool,
    pub result: Option<QueryResult>,
    pub error: Option<String>,
}

// =============================================================================
// Feature 7: Schema Diff & Data Transfer
// =============================================================================

pub struct SchemaDiffState {
    pub visible: bool,
    pub loading: bool,
    pub src_conn_idx: usize,
    pub dst_conn_idx: usize,
    pub src_db_input: Entity<InputState>,
    pub src_table_input: Entity<InputState>,
    pub dst_db_input: Entity<InputState>,
    pub dst_table_input: Entity<InputState>,
    pub diff_sql: String,
    pub summary: String,
    pub error: Option<String>,
}

impl SchemaDiffState {
    pub fn new(window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        Self {
            visible: false,
            loading: false,
            src_conn_idx: 0,
            dst_conn_idx: 0,
            src_db_input: cx.new(|cx| InputState::new(window, cx).placeholder("源数据库")),
            src_table_input: cx.new(|cx| InputState::new(window, cx).placeholder("源表名")),
            dst_db_input: cx.new(|cx| InputState::new(window, cx).placeholder("目标数据库")),
            dst_table_input: cx.new(|cx| InputState::new(window, cx).placeholder("目标表名")),
            diff_sql: String::new(),
            summary: String::new(),
            error: None,
        }
    }
}

pub struct DataTransferState {
    pub visible: bool,
    pub running: bool,
    pub src_conn_idx: usize,
    pub dst_conn_idx: usize,
    pub src_db_input: Entity<InputState>,
    pub src_table_input: Entity<InputState>,
    pub dst_db_input: Entity<InputState>,
    pub dst_table_input: Entity<InputState>,
    pub limit_input: Entity<InputState>,
    pub status: String,
    pub error: Option<String>,
}

impl DataTransferState {
    pub fn new(window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        Self {
            visible: false,
            running: false,
            src_conn_idx: 0,
            dst_conn_idx: 0,
            src_db_input: cx.new(|cx| InputState::new(window, cx).placeholder("源数据库")),
            src_table_input: cx.new(|cx| InputState::new(window, cx).placeholder("源表名")),
            dst_db_input: cx.new(|cx| InputState::new(window, cx).placeholder("目标数据库")),
            dst_table_input: cx.new(|cx| InputState::new(window, cx).placeholder("目标表名")),
            limit_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("1000")
                    .default_value("1000".to_string())
            }),
            status: String::new(),
            error: None,
        }
    }
}

// =============================================================================
// Feature 8: Redis Dedicated Key Explorer & Editor
// =============================================================================

pub struct RedisExplorerState {
    pub visible: bool,
    pub loading: bool,
    pub conn_id: Option<String>,
    pub conn_name: String,
    pub database: String,
    pub keys: Vec<String>,
    pub selected_key: Option<String>,
    pub selected_type: String,
    pub selected_ttl: String,
    pub filter_input: Entity<InputState>,
    pub ttl_input: Entity<InputState>,
    pub value_input: Entity<InputState>,
    pub new_key_input: Entity<InputState>,
    pub raw_preview: String,
    pub error: Option<String>,
}

impl RedisExplorerState {
    pub fn new(window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        Self {
            visible: false,
            loading: false,
            conn_id: None,
            conn_name: String::new(),
            database: "db0".to_string(),
            keys: Vec::new(),
            selected_key: None,
            selected_type: String::new(),
            selected_ttl: String::new(),
            filter_input: cx.new(|cx| InputState::new(window, cx).placeholder("过滤 Key 前缀或关键词...")),
            ttl_input: cx.new(|cx| InputState::new(window, cx).placeholder("TTL 秒 (-1 永不过期)")),
            value_input: cx.new(|cx| InputState::new(window, cx).placeholder("输入新值 (SET)...")),
            new_key_input: cx.new(|cx| InputState::new(window, cx).placeholder("新 Key 名...")),
            raw_preview: String::new(),
            error: None,
        }
    }
}

// =============================================================================
// Feature 9: ER Relationship Diagram
// =============================================================================

#[derive(Debug, Clone, Default)]
pub struct ErDiagramState {
    pub visible: bool,
    pub loading: bool,
    pub conn_id: Option<String>,
    pub database: String,
    pub tables: Vec<(String, Vec<ColumnInfo>)>,
    pub relations: Vec<ErRelation>,
    pub selected_table: Option<String>,
    pub error: Option<String>,
}

impl DbmApp {
    // -------------------------------------------------------------------------
    // Feature 5: Render Global Quick Search (⌘K)
    // -------------------------------------------------------------------------
    pub(crate) fn render_quick_search_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let query = self
            .quick_search_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let hits = self.collect_quick_search_hits(&query);

        div()
            .id("quick-search-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(72.))
            .bg(hsla(0., 0., 0., 0.42))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.quick_search_visible = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("quick-search-card")
                    .w(px(620.))
                    .max_h(px(500.))
                    .p_3()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.quick_search_input).small()))
                            .child(
                                Button::new("qs-close-btn")
                                    .xsmall()
                                    .ghost()
                                    .label("Esc")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.quick_search_visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("qs-hits-scroll")
                            .flex_1()
                            .min_h(px(120.))
                            .max_h(px(390.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .when(hits.is_empty(), |el| {
                                el.child(
                                    div()
                                        .p_5()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh {
                                            "未找到匹配的连接、库、表、书签、代码片段或工具命令。"
                                        } else {
                                            "No matching connections, databases, tables, bookmarks, or commands."
                                        }),
                                )
                            })
                            .children(hits.into_iter().enumerate().map(|(i, hit)| {
                                let target = hit.target;
                                div()
                                    .id(SharedString::from(format!("qs-hit-{i}")))
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(px(6.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.quick_search_visible = false;
                                        this.execute_quick_search_target(target.clone(), window, cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded(px(4.))
                                                    .bg(cx.theme().blue.opacity(0.14))
                                                    .text_xs()
                                                    .text_color(cx.theme().blue)
                                                    .child(hit.badge),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().foreground)
                                                    .whitespace_nowrap()
                                                    .child(hit.title),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .whitespace_nowrap()
                                            .child(hit.subtitle),
                                    )
                            })),
                    ),
            )
    }

    fn collect_quick_search_hits(&self, query: &str) -> Vec<QuickSearchHit> {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let mut hits = Vec::new();
        let matches = |s: &str| query.is_empty() || s.to_ascii_lowercase().contains(query);

        // Quick tool commands
        let cmds: [(&'static str, &'static str, &'static str); 6] = [
            ("processlist", if is_zh { "会话监控 / Processlist" } else { "Session Monitor" }, "Tools"),
            ("schema_diff", if is_zh { "结构对比 (Schema Diff)" } else { "Schema Diff" }, "Tools"),
            ("data_transfer", if is_zh { "数据传输 (Data Transfer)" } else { "Data Transfer" }, "Tools"),
            ("er_diagram", if is_zh { "ER 关系图" } else { "ER Diagram" }, "Tools"),
            ("redis_explorer", if is_zh { "Redis 键值浏览器" } else { "Redis Key Explorer" }, "Tools"),
            ("new_query", if is_zh { "新建 SQL 查询标签" } else { "New SQL Query Tab" }, "⌘T"),
        ];
        for (act, title, sub) in cmds {
            if matches(title) || matches(act) {
                hits.push(QuickSearchHit {
                    badge: if is_zh { "命令" } else { "CMD" }.to_string(),
                    title: title.to_string(),
                    subtitle: sub.to_string(),
                    target: QuickSearchTarget::Action(act),
                });
            }
        }

        // Tables
        for ((conn_id, db), tables) in &self.workspace.tables_by_db {
            let conn_name = self
                .workspace
                .connection_by_id(conn_id)
                .map(|c| c.name.as_str())
                .unwrap_or("");
            for tbl in tables {
                if matches(tbl) || matches(db) {
                    hits.push(QuickSearchHit {
                        badge: if is_zh { "表" } else { "TBL" }.to_string(),
                        title: tbl.clone(),
                        subtitle: format!("{conn_name} · {db}"),
                        target: QuickSearchTarget::Table {
                            conn_id: conn_id.clone(),
                            database: db.clone(),
                            table: tbl.clone(),
                        },
                    });
                    if hits.len() >= 40 {
                        return hits;
                    }
                }
            }
        }

        // Databases
        for (conn_id, dbs) in &self.workspace.databases_by_conn {
            let conn_name = self
                .workspace
                .connection_by_id(conn_id)
                .map(|c| c.name.as_str())
                .unwrap_or("");
            for db in dbs {
                if matches(db) {
                    hits.push(QuickSearchHit {
                        badge: if is_zh { "库" } else { "DB" }.to_string(),
                        title: db.clone(),
                        subtitle: conn_name.to_string(),
                        target: QuickSearchTarget::Database {
                            conn_id: conn_id.clone(),
                            database: db.clone(),
                        },
                    });
                }
            }
        }

        // Connections
        for conn in &self.workspace.connections {
            if matches(&conn.name) || matches(&conn.host) {
                hits.push(QuickSearchHit {
                    badge: conn.kind.short_badge().to_string(),
                    title: conn.name.clone(),
                    subtitle: conn.endpoint_label(),
                    target: QuickSearchTarget::Connection {
                        conn_id: conn.id.clone(),
                    },
                });
            }
        }

        // Bookmarks
        for (idx, bm) in self.bookmarks.iter().enumerate() {
            if matches(&bm.title) {
                hits.push(QuickSearchHit {
                    badge: if is_zh { "书签" } else { "BM" }.to_string(),
                    title: bm.title.clone(),
                    subtitle: String::new(),
                    target: QuickSearchTarget::Bookmark(idx),
                });
            }
        }

        // Snippets
        for sn in &self.snippets {
            if matches(&sn.title) || matches(&sn.sql) {
                hits.push(QuickSearchHit {
                    badge: if is_zh { "片段" } else { "SNP" }.to_string(),
                    title: sn.title.clone(),
                    subtitle: sn.sql.chars().take(40).collect(),
                    target: QuickSearchTarget::Snippet(sn.sql.clone()),
                });
            }
        }

        // Query History (latest 15)
        for h in self.history_entries.iter().take(15) {
            if matches(&h.sql) {
                let compact: String = h.sql.split_whitespace().collect::<Vec<_>>().join(" ");
                hits.push(QuickSearchHit {
                    badge: if is_zh { "历史" } else { "HIS" }.to_string(),
                    title: compact.chars().take(52).collect(),
                    subtitle: h.database.clone().unwrap_or_default(),
                    target: QuickSearchTarget::HistorySql(h.sql.clone()),
                });
            }
        }

        hits.truncate(45);
        hits
    }

    // -------------------------------------------------------------------------
    // Feature 6: Render Processlist / Session Monitor Modal
    // -------------------------------------------------------------------------
    pub(crate) fn render_processlist_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let state = self.processlist.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(900.))
                    .max_h(px(620.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(if is_zh {
                                                format!("会话监控 (Processlist) — {}", state.conn_name)
                                            } else {
                                                format!("Session Monitor — {}", state.conn_name)
                                            }),
                                    )
                                    .when(state.read_only, |el| {
                                        el.child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded(px(4.))
                                                .bg(cx.theme().red.opacity(0.15))
                                                .text_xs()
                                                .text_color(cx.theme().red)
                                                .child(if is_zh { "只读连接（禁止 KILL）" } else { "Read-Only" }),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("pl-refresh-btn")
                                            .xsmall()
                                            .primary()
                                            .label(if is_zh { "刷新" } else { "Refresh" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.refresh_processlist(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("pl-close-btn")
                                            .xsmall()
                                            .outline()
                                            .label(if is_zh { "关闭" } else { "Close" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.processlist.visible = false;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .when_some(state.error.clone(), |el, err| {
                        el.child(
                            div()
                                .p_2p5()
                                .rounded(px(6.))
                                .bg(cx.theme().red.opacity(0.12))
                                .text_xs()
                                .text_color(cx.theme().red)
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .id("pl-table-scroll")
                            .flex_1()
                            .min_h(px(240.))
                            .max_h(px(470.))
                            .overflow_y_scroll()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_col()
                            .when(state.loading, |el| {
                                el.child(
                                    div()
                                        .p_5()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh { "正在加载活跃会话..." } else { "Loading sessions..." }),
                                )
                            })
                            .when_some(state.result, |el, res| {
                                let read_only = state.read_only;
                                let headers: Vec<String> = res.columns.iter().take(7).map(|c| c.name.clone()).collect();
                                el.child(
                                    div()
                                        .px_2p5()
                                        .py_1p5()
                                        .bg(cx.theme().sidebar)
                                        .border_b_1()
                                        .border_color(cx.theme().border)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .children(headers.into_iter().enumerate().map(|(ci, h)| {
                                            let w = if ci == 0 {
                                                px(70.)
                                            } else if ci == 6 {
                                                px(260.)
                                            } else {
                                                px(92.)
                                            };
                                            div().w(w).overflow_hidden().whitespace_nowrap().child(h)
                                        }))
                                        .child(div().w(px(64.)).text_right().child("Action")),
                                )
                                .children(res.rows.into_iter().enumerate().map(|(ri, row)| {
                                    let sid = row.first().map(|c| c.display_text()).unwrap_or_default();
                                    let sid_kill = sid.clone();
                                    div()
                                        .px_2p5()
                                        .py_1()
                                        .border_b_1()
                                        .border_color(cx.theme().border.opacity(0.45))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .children(row.into_iter().take(7).enumerate().map(|(ci, cell)| {
                                            let w = if ci == 0 {
                                                px(70.)
                                            } else if ci == 6 {
                                                px(260.)
                                            } else {
                                                px(92.)
                                            };
                                            div()
                                                .w(w)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_color(cx.theme().foreground)
                                                .child(cell.display_text())
                                        }))
                                        .child(
                                            div().w(px(64.)).flex().justify_end().child(
                                                Button::new(SharedString::from(format!("pl-kill-{ri}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .disabled(read_only)
                                                    .label("KILL")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.kill_processlist_session(sid_kill.clone(), cx);
                                                    })),
                                            ),
                                        )
                                }))
                            }),
                    ),
            )
    }

    // -------------------------------------------------------------------------
    // Feature 7A: Render Schema Diff Modal
    // -------------------------------------------------------------------------
    pub(crate) fn render_schema_diff_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let conns = self.workspace.connections.clone();
        let src_name = conns
            .get(self.schema_diff.src_conn_idx)
            .map(|c| format!("{} ({})", c.name, c.kind.short_badge()))
            .unwrap_or_else(|| "-".into());
        let dst_name = conns
            .get(self.schema_diff.dst_conn_idx)
            .map(|c| format!("{} ({})", c.name, c.kind.short_badge()))
            .unwrap_or_else(|| "-".into());
        let diff_sql = self.schema_diff.diff_sql.clone();
        let diff_sql_copy = diff_sql.clone();
        let diff_sql_open = diff_sql.clone();
        let summary = self.schema_diff.summary.clone();
        let error = self.schema_diff.error.clone();
        let loading = self.schema_diff.loading;

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(760.))
                    .max_h(px(620.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(if is_zh {
                                        "表结构对比与迁移 SQL 生成 (Schema Diff)"
                                    } else {
                                        "Schema Diff & Migration SQL"
                                    }),
                            )
                            .child(
                                Button::new("sdiff-close-btn")
                                    .xsmall()
                                    .outline()
                                    .label(if is_zh { "关闭" } else { "Close" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.schema_diff.visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Source & Target selectors
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .p_2p5()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(cx.theme().blue)
                                                    .child(if is_zh { "源表（期望结构）" } else { "Source (Desired)" }),
                                            )
                                            .child(
                                                Button::new("sdiff-src-conn-btn")
                                                    .xsmall()
                                                    .outline()
                                                    .label(src_name)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if !this.workspace.connections.is_empty() {
                                                            this.schema_diff.src_conn_idx = (this.schema_diff.src_conn_idx + 1)
                                                                % this.workspace.connections.len();
                                                            cx.notify();
                                                        }
                                                    })),
                                            ),
                                    )
                                    .child(Input::new(&self.schema_diff.src_db_input).small())
                                    .child(Input::new(&self.schema_diff.src_table_input).small()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .p_2p5()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(cx.theme().green)
                                                    .child(if is_zh { "目标表（待升级）" } else { "Target (To Alter)" }),
                                            )
                                            .child(
                                                Button::new("sdiff-dst-conn-btn")
                                                    .xsmall()
                                                    .outline()
                                                    .label(dst_name)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if !this.workspace.connections.is_empty() {
                                                            this.schema_diff.dst_conn_idx = (this.schema_diff.dst_conn_idx + 1)
                                                                % this.workspace.connections.len();
                                                            cx.notify();
                                                        }
                                                    })),
                                            ),
                                    )
                                    .child(Input::new(&self.schema_diff.dst_db_input).small())
                                    .child(Input::new(&self.schema_diff.dst_table_input).small()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(summary),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("sdiff-run-btn")
                                            .small()
                                            .primary()
                                            .disabled(loading)
                                            .label(if loading {
                                                if is_zh { "对比中..." } else { "Comparing..." }
                                            } else if is_zh {
                                                "开始对比"
                                            } else {
                                                "Compare"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_schema_diff(cx);
                                            })),
                                    )
                                    .when(!diff_sql.is_empty(), |el| {
                                        el.child(
                                            Button::new("sdiff-copy-btn")
                                                .small()
                                                .outline()
                                                .label(if is_zh { "复制 SQL" } else { "Copy SQL" })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                                        diff_sql_copy.clone(),
                                                    ));
                                                    this.workspace.status_message =
                                                        Some(this.workspace.locale.status_copied().into());
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("sdiff-open-btn")
                                                .small()
                                                .outline()
                                                .label(if is_zh { "在查询中打开" } else { "Open in Query" })
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.schema_diff.visible = false;
                                                    this.load_sql_into_new_query_tab(
                                                        diff_sql_open.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .when_some(error, |el, err| {
                        el.child(
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .bg(cx.theme().red.opacity(0.12))
                                .text_xs()
                                .text_color(cx.theme().red)
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .id("sdiff-sql-scroll")
                            .h(px(230.))
                            .overflow_y_scroll()
                            .p_3()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().sidebar)
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(if diff_sql.is_empty() {
                                if is_zh {
                                    "-- 点击「开始对比」生成增量 ALTER TABLE 迁移脚本"
                                } else {
                                    "-- Click Compare to generate incremental ALTER TABLE statements"
                                }
                                .to_string()
                            } else {
                                diff_sql
                            }),
                    ),
            )
    }

    // -------------------------------------------------------------------------
    // Feature 7B: Render Data Transfer Modal
    // -------------------------------------------------------------------------
    pub(crate) fn render_data_transfer_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let conns = self.workspace.connections.clone();
        let src_name = conns
            .get(self.data_transfer.src_conn_idx)
            .map(|c| format!("{} ({})", c.name, c.kind.short_badge()))
            .unwrap_or_else(|| "-".into());
        let dst_name = conns
            .get(self.data_transfer.dst_conn_idx)
            .map(|c| format!("{} ({})", c.name, c.kind.short_badge()))
            .unwrap_or_else(|| "-".into());
        let running = self.data_transfer.running;
        let status = self.data_transfer.status.clone();
        let error = self.data_transfer.error.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(700.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(if is_zh {
                                        "跨库数据传输 (Data Transfer)"
                                    } else {
                                        "Cross-Connection Data Transfer"
                                    }),
                            )
                            .child(
                                Button::new("dt-close-btn")
                                    .xsmall()
                                    .outline()
                                    .label(if is_zh { "关闭" } else { "Close" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.data_transfer.visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .p_2p5()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(cx.theme().blue)
                                                    .child(if is_zh { "数据源" } else { "Source" }),
                                            )
                                            .child(
                                                Button::new("dt-src-conn-btn")
                                                    .xsmall()
                                                    .outline()
                                                    .label(src_name)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if !this.workspace.connections.is_empty() {
                                                            this.data_transfer.src_conn_idx = (this.data_transfer.src_conn_idx + 1)
                                                                % this.workspace.connections.len();
                                                            cx.notify();
                                                        }
                                                    })),
                                            ),
                                    )
                                    .child(Input::new(&self.data_transfer.src_db_input).small())
                                    .child(Input::new(&self.data_transfer.src_table_input).small()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .p_2p5()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(cx.theme().green)
                                                    .child(if is_zh { "目标库" } else { "Target" }),
                                            )
                                            .child(
                                                Button::new("dt-dst-conn-btn")
                                                    .xsmall()
                                                    .outline()
                                                    .label(dst_name)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if !this.workspace.connections.is_empty() {
                                                            this.data_transfer.dst_conn_idx = (this.data_transfer.dst_conn_idx + 1)
                                                                % this.workspace.connections.len();
                                                            cx.notify();
                                                        }
                                                    })),
                                            ),
                                    )
                                    .child(Input::new(&self.data_transfer.dst_db_input).small())
                                    .child(Input::new(&self.data_transfer.dst_table_input).small()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(if is_zh { "最大迁移行数:" } else { "Row Limit:" }),
                                    )
                                    .child(div().w(px(110.)).child(Input::new(&self.data_transfer.limit_input).small())),
                            )
                            .child(
                                Button::new("dt-run-btn")
                                    .small()
                                    .primary()
                                    .disabled(running)
                                    .label(if running {
                                        if is_zh { "传输中..." } else { "Transferring..." }
                                    } else if is_zh {
                                        "开始批量传输"
                                    } else {
                                        "Start Transfer"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_data_transfer(cx);
                                    })),
                            ),
                    )
                    .when(!status.is_empty(), |el| {
                        el.child(
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .bg(cx.theme().green.opacity(0.12))
                                .text_xs()
                                .text_color(cx.theme().green)
                                .child(status),
                        )
                    })
                    .when_some(error, |el, err| {
                        el.child(
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .bg(cx.theme().red.opacity(0.12))
                                .text_xs()
                                .text_color(cx.theme().red)
                                .child(err),
                        )
                    }),
            )
    }

    // -------------------------------------------------------------------------
    // Feature 8: Render Redis Dedicated Key Explorer Modal
    // -------------------------------------------------------------------------
    pub(crate) fn render_redis_explorer_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let filter = self
            .redis_explorer
            .filter_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let filtered_keys: Vec<String> = self
            .redis_explorer
            .keys
            .iter()
            .filter(|k| filter.is_empty() || k.to_ascii_lowercase().contains(&filter))
            .cloned()
            .collect();
        let groups = group_redis_keys(&filtered_keys, ':');
        let selected_key = self.redis_explorer.selected_key.clone();
        let selected_type = self.redis_explorer.selected_type.clone();
        let selected_ttl = self.redis_explorer.selected_ttl.clone();
        let raw_preview = self.redis_explorer.raw_preview.clone();
        let conn_name = self.redis_explorer.conn_name.clone();
        let error = self.redis_explorer.error.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(880.))
                    .h(px(600.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(if is_zh {
                                        format!("Redis 键值浏览器 — {conn_name} ({} keys)", filtered_keys.len())
                                    } else {
                                        format!("Redis Key Explorer — {conn_name} ({} keys)", filtered_keys.len())
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("redis-refresh-btn")
                                            .xsmall()
                                            .primary()
                                            .label(if is_zh { "刷新 Keys" } else { "Refresh" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.refresh_redis_explorer_keys(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("redis-close-btn")
                                            .xsmall()
                                            .outline()
                                            .label(if is_zh { "关闭" } else { "Close" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.redis_explorer.visible = false;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .when_some(error, |el, err| {
                        el.child(
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .bg(cx.theme().red.opacity(0.12))
                                .text_xs()
                                .text_color(cx.theme().red)
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_row()
                            .gap_3()
                            // Left: Grouped Key Tree
                            .child(
                                div()
                                    .w(px(300.))
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(Input::new(&self.redis_explorer.filter_input).small())
                                    .child(
                                        div()
                                            .id("redis-keys-tree-scroll")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .rounded(px(6.))
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .bg(cx.theme().sidebar)
                                            .p_2()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .children(groups.into_iter().enumerate().map(|(gi, grp)| {
                                                let sel_k = selected_key.clone();
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(cx.theme().blue)
                                                            .child(format!("▸ {} ({})", grp.prefix, grp.keys.len())),
                                                    )
                                                    .children(grp.keys.into_iter().enumerate().map(|(ki, k)| {
                                                        let is_sel = sel_k.as_deref() == Some(k.as_str());
                                                        let k_click = k.clone();
                                                        div()
                                                            .id(SharedString::from(format!("rkey-{gi}-{ki}")))
                                                            .pl_3()
                                                            .pr_2()
                                                            .py_0p5()
                                                            .rounded(px(4.))
                                                            .cursor_pointer()
                                                            .bg(if is_sel {
                                                                cx.theme().accent
                                                            } else {
                                                                gpui_kit::transparent_black()
                                                            })
                                                            .hover(|s| s.bg(cx.theme().accent))
                                                            .text_xs()
                                                            .text_color(cx.theme().foreground)
                                                            .whitespace_nowrap()
                                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                                this.inspect_redis_key(k_click.clone(), window, cx);
                                                            }))
                                                            .child(k)
                                                    }))
                                            })),
                                    ),
                            )
                            // Right: Inspector + Value/TTL Editor
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .gap_2p5()
                                    // Add new string key bar
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(div().w(px(180.)).child(Input::new(&self.redis_explorer.new_key_input).small()))
                                            .child(div().flex_1().child(Input::new(&self.redis_explorer.value_input).small()))
                                            .child(
                                                Button::new("redis-set-btn")
                                                    .small()
                                                    .primary()
                                                    .label("SET")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.redis_explorer_set_key(window, cx);
                                                    })),
                                            ),
                                    )
                                    // Selected key metadata & TTL controls
                                    .when_some(selected_key.clone(), |el, skey| {
                                        let skey_del = skey.clone();
                                        el.child(
                                            div()
                                                .p_2p5()
                                                .rounded(px(6.))
                                                .border_1()
                                                .border_color(cx.theme().border)
                                                .bg(cx.theme().sidebar)
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .px_1p5()
                                                                .py_0p5()
                                                                .rounded(px(4.))
                                                                .bg(cx.theme().green.opacity(0.15))
                                                                .text_xs()
                                                                .text_color(cx.theme().green)
                                                                .child(if selected_type.is_empty() {
                                                                    "KEY".to_string()
                                                                } else {
                                                                    selected_type
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(cx.theme().foreground)
                                                                .child(skey),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(format!("TTL: {selected_ttl}")),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .child(div().w(px(90.)).child(Input::new(&self.redis_explorer.ttl_input).small()))
                                                        .child(
                                                            Button::new("redis-ttl-btn")
                                                                .xsmall()
                                                                .outline()
                                                                .label("EXPIRE")
                                                                .on_click(cx.listener(|this, _, window, cx| {
                                                                    this.redis_explorer_update_ttl(window, cx);
                                                                })),
                                                        )
                                                        .child(
                                                            Button::new("redis-del-btn")
                                                                .xsmall()
                                                                .ghost()
                                                                .label("DEL")
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.redis_explorer_delete_key(skey_del.clone(), cx);
                                                                })),
                                                        ),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("redis-value-preview-scroll")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .p_3()
                                            .rounded(px(6.))
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .bg(cx.theme().sidebar)
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(if raw_preview.is_empty() {
                                                if is_zh {
                                                    "点击左侧 Key 查看键值内容、类型与 TTL。"
                                                } else {
                                                    "Select a key on the left to inspect its value, type, and TTL."
                                                }
                                                .to_string()
                                            } else {
                                                raw_preview
                                            }),
                                    ),
                            ),
                    ),
            )
    }

    // -------------------------------------------------------------------------
    // Feature 9: Render ER Relationship Diagram Modal
    // -------------------------------------------------------------------------
    pub(crate) fn render_er_diagram_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let state = self.er_diagram.clone();
        let conn_id_opt = state.conn_id.clone();
        let db_name = state.database.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(940.))
                    .h(px(640.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(if is_zh {
                                        format!(
                                            "ER 关系图 — {} ({} 张表, {} 条关联)",
                                            state.database,
                                            state.tables.len(),
                                            state.relations.len()
                                        )
                                    } else {
                                        format!(
                                            "ER Diagram — {} ({} tables, {} relations)",
                                            state.database,
                                            state.tables.len(),
                                            state.relations.len()
                                        )
                                    }),
                            )
                            .child(
                                Button::new("er-close-btn")
                                    .xsmall()
                                    .outline()
                                    .label(if is_zh { "关闭" } else { "Close" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.er_diagram.visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when_some(state.error, |el, err| {
                        el.child(
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .bg(cx.theme().red.opacity(0.12))
                                .text_xs()
                                .text_color(cx.theme().red)
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_row()
                            .gap_3()
                            // Left: Entity Cards Grid
                            .child(
                                div()
                                    .id("er-entities-scroll")
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_y_scroll()
                                    .p_2()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .gap_3()
                                            .children(state.tables.into_iter().take(48).enumerate().map(
                                                |(ti, (tbl_name, cols))| {
                                                    let is_sel = state.selected_table.as_deref() == Some(tbl_name.as_str());
                                                    let t_sel = tbl_name.clone();
                                                    let t_open = tbl_name.clone();
                                                    let cid_open = conn_id_opt.clone();
                                                    let db_open = db_name.clone();
                                                    div()
                                                        .id(SharedString::from(format!("er-tbl-{ti}")))
                                                        .w(px(195.))
                                                        .rounded(px(6.))
                                                        .border_1()
                                                        .border_color(if is_sel {
                                                            cx.theme().blue
                                                        } else {
                                                            cx.theme().border
                                                        })
                                                        .bg(cx.theme().background)
                                                        .flex()
                                                        .flex_col()
                                                        .overflow_hidden()
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                                            if event.click_count() >= 2
                                                                && let Some(cid) = cid_open.clone()
                                                            {
                                                                this.er_diagram.visible = false;
                                                                this.preview_table(cid, db_open.clone(), t_open.clone(), window, cx);
                                                            } else {
                                                                this.er_diagram.selected_table = Some(t_sel.clone());
                                                                cx.notify();
                                                            }
                                                        }))
                                                        .child(
                                                            div()
                                                                .px_2()
                                                                .py_1()
                                                                .bg(cx.theme().blue.opacity(0.12))
                                                                .border_b_1()
                                                                .border_color(cx.theme().border)
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(cx.theme().blue)
                                                                .whitespace_nowrap()
                                                                .child(tbl_name),
                                                        )
                                                        .child(
                                                            div()
                                                                .p_1p5()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_0p5()
                                                                .children(cols.into_iter().take(10).map(|c| {
                                                                    let is_fk_like = c.name.ends_with("_id");
                                                                    let is_id = c.name.eq_ignore_ascii_case("id");
                                                                    div()
                                                                        .flex()
                                                                        .flex_row()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .gap_1()
                                                                        .text_xs()
                                                                        .child(
                                                                            div()
                                                                                .overflow_hidden()
                                                                                .whitespace_nowrap()
                                                                                .text_color(if is_id {
                                                                                    cx.theme().yellow
                                                                                } else if is_fk_like {
                                                                                    cx.theme().blue
                                                                                } else {
                                                                                    cx.theme().foreground
                                                                                })
                                                                                .child(c.name),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .text_color(cx.theme().muted_foreground)
                                                                                .whitespace_nowrap()
                                                                                .child(c.data_type),
                                                                        )
                                                                })),
                                                        )
                                                },
                                            )),
                                    ),
                            )
                            // Right: Relationship Edges Panel
                            .child(
                                div()
                                    .w(px(270.))
                                    .h_full()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .p_2p5()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(if is_zh {
                                                "表关联关系（外键 + 智能推断）"
                                            } else {
                                                "Relationships (FK + Inferred)"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("er-rels-scroll")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .when(state.relations.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(if is_zh {
                                                            "未检测到外键或 *_id 命名关联。"
                                                        } else {
                                                            "No foreign keys or *_id relations detected."
                                                        }),
                                                )
                                            })
                                            .children(state.relations.into_iter().map(|rel| {
                                                let badge_lbl = if rel.inferred {
                                                    if is_zh { "推断" } else { "INF" }
                                                } else {
                                                    "FK"
                                                };
                                                let badge_col = if rel.inferred {
                                                    cx.theme().muted_foreground
                                                } else {
                                                    cx.theme().green
                                                };
                                                div()
                                                    .p_2()
                                                    .rounded(px(5.))
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .bg(cx.theme().background)
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_between()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(cx.theme().foreground)
                                                                    .child(format!("{}.{}", rel.from_table, rel.from_col)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px_1()
                                                                    .rounded(px(3.))
                                                                    .bg(badge_col.opacity(0.14))
                                                                    .text_xs()
                                                                    .text_color(badge_col)
                                                                    .child(badge_lbl),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().blue)
                                                            .child(format!("→ {}.{}", rel.to_table, rel.to_col)),
                                                    )
                                            })),
                                    ),
                            ),
                    ),
            )
    }
}
