use std::collections::BTreeMap;

use dbm_core::DatabaseKind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ui::app_view::{DbmApp, TabKind};

impl DbmApp {
    pub(crate) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let connections = self.workspace.connections.clone();
        let filter_lower = self.workspace.sidebar_filter.to_ascii_lowercase();
        let active_table_target = self.selected_sidebar_table.clone().or_else(|| {
            self.active_tab().and_then(|t| match &t.kind {
                TabKind::Table {
                    conn_id,
                    database,
                    table,
                } => Some((conn_id.clone(), database.clone(), table.clone())),
                TabKind::Query | TabKind::Designer { .. } => None,
            })
        });

        div()
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            // Header
            .child(
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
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
                                img(self.app_logo.clone())
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(5.)),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child("ControlDB"),
                            ),
                    )
                    .child(
                        Button::new("new-connection-btn")
                            .xsmall()
                            .primary()
                            .icon(IconName::Plus)
                            .label(locale.new_btn())
                            .on_click(cx.listener(|this, _, window, cx| {
                                let locale = this.workspace.locale;
                                this.connection_form.open_for(locale, None, window, cx);
                                cx.notify();
                            })),
                    ),
            )
            // Real-time search box for databases and tables
            .child(
                div()
                    .px_2()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Input::new(&self.sidebar_search)
                            .small()
                            .cleanable(true)
                            .prefix(Icon::new(IconName::Search).xsmall()),
                    ),
            )
            // Tree list
            .child(
                div()
                    .id("sidebar-tree-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(connections.is_empty(), |el| {
                        el.child(
                            div()
                                .p_4()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(locale.empty_connections_hint()),
                        )
                    })
                    .children(connections.into_iter().map(|conn| {
                        let conn_id = conn.id.clone();
                        let is_active =
                            self.workspace.active_connection_id.as_deref() == Some(&conn_id);
                        let is_expanded = self.workspace.expanded_connections.contains(&conn_id);
                        let is_loading = self.workspace.loading_connections.contains(&conn_id);
                        let has_designated = !conn.designated_databases().is_empty();
                        let loaded_all = self.workspace.loaded_all_dbs_conns.contains(&conn_id);
                        let show_load_all_btn = has_designated && !loaded_all && !is_loading;

                        let mut databases = self
                            .workspace
                            .databases_by_conn
                            .get(&conn_id)
                            .cloned()
                            .unwrap_or_default();

                        // Sort pinned databases to the top.
                        databases.sort_by(|a, b| {
                            let a_pin = conn.pinned_databases.iter().any(|p| p == a);
                            let b_pin = conn.pinned_databases.iter().any(|p| p == b);
                            b_pin.cmp(&a_pin).then_with(|| a.cmp(b))
                        });

                        // Filter databases (match db name or any cached table inside it).
                        if !filter_lower.is_empty() {
                            databases.retain(|db| {
                                if db.to_ascii_lowercase().contains(&filter_lower) {
                                    return true;
                                }
                                self.workspace
                                    .tables_by_db
                                    .get(&(conn_id.clone(), db.clone()))
                                    .is_some_and(|tbls| {
                                        tbls.iter()
                                            .any(|t| t.to_ascii_lowercase().contains(&filter_lower))
                                    })
                            });
                        }

                        let expand_prefix = if is_loading {
                            "…"
                        } else if is_expanded {
                            "▾"
                        } else {
                            "▸"
                        };

                        let conn_id_arrow = conn_id.clone();
                        let conn_id_toggle = conn_id.clone();
                        let conn_id_ctx = conn_id.clone();
                        let conn_id_refresh = conn_id.clone();
                        let conn_id_edit = conn_id.clone();
                        let conn_id_delete = conn_id.clone();
                        let conn_id_load_all = conn_id.clone();
                        let active_tbl_for_conn = active_table_target.clone();

                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .px_1p5()
                                    .py_1()
                                    .rounded(px(6.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_0p5()
                                    .bg(if is_active {
                                        cx.theme().accent
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(
                                            move |this, event: &MouseDownEvent, _, cx| {
                                                this.open_connection_context_menu(
                                                    conn_id_ctx.clone(),
                                                    event.position,
                                                    cx,
                                                );
                                            },
                                        ),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("conn-arrow-{conn_id}")))
                                            .w(px(18.))
                                            .h(px(18.))
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .hover(|s| {
                                                s.bg(cx.theme().secondary)
                                                    .text_color(cx.theme().foreground)
                                            })
                                            .on_click(cx.listener(
                                                move |this, _, window, cx| {
                                                    this.toggle_connection(
                                                        conn_id_arrow.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .child(expand_prefix),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("conn-toggle-{conn_id}")))
                                            .flex_1()
                                            .min_w_0()
                                            .cursor_pointer()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .on_click(cx.listener(
                                                move |this, event: &ClickEvent, window, cx| {
                                                    if event.click_count() >= 2 {
                                                        this.toggle_connection(
                                                            conn_id_toggle.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    } else {
                                                        this.select_connection(
                                                            conn_id_toggle.clone(),
                                                            cx,
                                                        );
                                                    }
                                                },
                                            ))
                                            // Connection status indicator dot (green when open)
                                            .child(
                                                div()
                                                    .w(px(7.))
                                                    .h(px(7.))
                                                    .rounded_full()
                                                    .bg(if is_expanded {
                                                        cx.theme().green
                                                    } else {
                                                        cx.theme().muted_foreground.opacity(0.45)
                                                    }),
                                            )
                                            // Engine graphic logo
                                            .child(
                                                img(self.engine_icons.for_kind(conn.kind))
                                                    .w(px(16.))
                                                    .h(px(16.))
                                                    .rounded(px(3.)),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().foreground)
                                                    .whitespace_nowrap()
                                                    .child(conn.name.clone()),
                                            )
                                            .when(conn.read_only, |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().red)
                                                        .child("🔒"),
                                                )
                                            })
                                            .when_some(conn.env_tag.as_deref(), |el, tag| {
                                                let (label, color) = match tag {
                                                    "prod" => ("PROD", cx.theme().red),
                                                    "staging" => ("STG", cx.theme().yellow),
                                                    _ => ("DEV", cx.theme().green),
                                                };
                                                el.child(
                                                    div()
                                                        .px_1()
                                                        .rounded(px(3.))
                                                        .bg(color.opacity(0.16))
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(color)
                                                        .child(label),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap_0p5()
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "refresh-{conn_id}"
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .label(locale.refresh_btn())
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.refresh_connection(
                                                            conn_id_refresh.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "edit-{conn_id}"
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .label(locale.edit_btn())
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.open_edit_connection(
                                                            &conn_id_edit,
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "del-{conn_id}"
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .label(locale.delete_btn())
                                                .on_click(cx.listener(
                                                    move |this, _, _, cx| {
                                                        this.delete_connection(&conn_id_delete, cx);
                                                    },
                                                )),
                                            ),
                                    ),
                            )
                            .when(is_expanded, |container| {
                                container
                                    .children(databases.into_iter().map(|db_name| {
                                        let db_key = (conn_id.clone(), db_name.clone());
                                        let db_expanded =
                                            self.workspace.expanded_databases.contains(&db_key);
                                        let db_loading =
                                            self.workspace.loading_databases.contains(&db_key);
                                        let db_active = is_active
                                            && self.workspace.active_database.as_deref()
                                                == Some(db_name.as_str());
                                        let is_pinned =
                                            conn.pinned_databases.iter().any(|p| p == &db_name);

                                        let mut tables = self
                                            .workspace
                                            .tables_by_db
                                            .get(&db_key)
                                            .cloned()
                                            .unwrap_or_default();

                                        if !filter_lower.is_empty()
                                            && !db_name.to_ascii_lowercase().contains(&filter_lower)
                                        {
                                            tables.retain(|t| {
                                                t.to_ascii_lowercase().contains(&filter_lower)
                                            });
                                        }

                                        let db_prefix = if db_loading {
                                            "…"
                                        } else if db_expanded {
                                            "▾"
                                        } else {
                                            "▸"
                                        };

                                        let cid_db_arrow = conn_id.clone();
                                        let dbname_arrow = db_name.clone();
                                        let cid_db = conn_id.clone();
                                        let dbname_click = db_name.clone();
                                        let cid_db_ctx = conn_id.clone();
                                        let dbname_ctx = db_name.clone();
                                        let cid_pin = conn_id.clone();
                                        let dbname_pin = db_name.clone();
                                        let active_tbl_for_db = active_tbl_for_conn.clone();

                                        div()
                                            .pl_3()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .px_1p5()
                                                    .py_1()
                                                    .rounded(px(6.))
                                                    .bg(if db_active {
                                                        cx.theme().accent
                                                    } else {
                                                        gpui_kit::transparent_black()
                                                    })
                                                    .hover(|s| s.bg(cx.theme().accent))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_0p5()
                                                    .on_mouse_down(
                                                        MouseButton::Right,
                                                        cx.listener(
                                                            move |this, event: &MouseDownEvent, _, cx| {
                                                                this.open_database_context_menu(
                                                                    cid_db_ctx.clone(),
                                                                    dbname_ctx.clone(),
                                                                    is_pinned,
                                                                    event.position,
                                                                    cx,
                                                                );
                                                            },
                                                        ),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "db-arrow-{conn_id}-{db_name}"
                                                            )))
                                                            .w(px(16.))
                                                            .h(px(16.))
                                                            .rounded(px(4.))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .hover(|s| {
                                                                s.bg(cx.theme().secondary)
                                                                    .text_color(
                                                                        cx.theme().foreground,
                                                                    )
                                                            })
                                                            .on_click(cx.listener(
                                                                move |this, _, window, cx| {
                                                                    this.toggle_database(
                                                                        cid_db_arrow.clone(),
                                                                        dbname_arrow.clone(),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(db_prefix),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "db-{conn_id}-{db_name}"
                                                            )))
                                                            .flex_1()
                                                            .min_w_0()
                                                            .cursor_pointer()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .on_click(cx.listener(
                                                                move |this, event: &ClickEvent, window, cx| {
                                                                    if event.click_count() >= 2 {
                                                                        this.toggle_database(
                                                                            cid_db.clone(),
                                                                            dbname_click.clone(),
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    } else {
                                                                        this.select_database(
                                                                            cid_db.clone(),
                                                                            dbname_click.clone(),
                                                                            cx,
                                                                        );
                                                                    }
                                                                },
                                                            ))
                                                            // Database mini color badge
                                                            .child(
                                                                div()
                                                                    .w(px(7.))
                                                                    .h(px(7.))
                                                                    .rounded(px(2.))
                                                                    .bg(cx
                                                                        .theme()
                                                                        .blue
                                                                        .opacity(0.75)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .overflow_hidden()
                                                                    .text_xs()
                                                                    .font_weight(if db_active {
                                                                        FontWeight::SEMIBOLD
                                                                    } else {
                                                                        FontWeight::NORMAL
                                                                    })
                                                                    .text_color(
                                                                        cx.theme().foreground,
                                                                    )
                                                                    .whitespace_nowrap()
                                                                    .child(
                                                                        if conn.kind == DatabaseKind::Redis
                                                                            && !tables.is_empty()
                                                                        {
                                                                            format!("{db_name} ({})", tables.len())
                                                                        } else {
                                                                            db_name.clone()
                                                                        },
                                                                    ),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "pin-{conn_id}-{db_name}"
                                                            )))
                                                            .px_1()
                                                            .cursor_pointer()
                                                            .text_xs()
                                                            .text_color(if is_pinned {
                                                                cx.theme().yellow
                                                            } else {
                                                                cx.theme().muted_foreground
                                                            })
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.toggle_pin_database(
                                                                        &cid_pin,
                                                                        &dbname_pin,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(if is_pinned { "★" } else { "☆" }),
                                                    ),
                                            )
                                            .when(db_expanded, |db_el| {
                                                let supports_structure =
                                                    conn.kind.structure_query("", "").is_some();
                                                let group_by_schema = matches!(
                                                    conn.kind,
                                                    DatabaseKind::PostgreSql | DatabaseKind::Hologres
                                                ) && tables.iter().any(|t| t.contains('.'));

                                                if conn.kind == DatabaseKind::Redis {
                                                    if tables.is_empty() {
                                                        let is_zh = self.workspace.locale
                                                            == crate::i18n::Locale::ZhCn;
                                                        db_el.child(
                                                            div()
                                                                .pl_6()
                                                                .py_0p5()
                                                                .text_xs()
                                                                .italic()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(if db_loading {
                                                                    "…"
                                                                } else if is_zh {
                                                                    "(无键)"
                                                                } else {
                                                                    "(no keys)"
                                                                }),
                                                        )
                                                    } else {
                                                        let tree = RedisKeyTree::from_keys(&tables);
                                                        let nodes = self.render_redis_tree_nodes(
                                                            &conn_id,
                                                            &db_name,
                                                            "",
                                                            &tree,
                                                            0,
                                                            !filter_lower.is_empty(),
                                                            &active_tbl_for_db,
                                                            cx,
                                                        );
                                                        db_el.children(nodes)
                                                    }
                                                } else if group_by_schema {
                                                    let mut by_schema: BTreeMap<String, Vec<(String, String)>> =
                                                        BTreeMap::new();
                                                    for full_name in tables {
                                                        let (schema, short) = full_name
                                                            .split_once('.')
                                                            .map(|(s, t)| (s.to_string(), t.to_string()))
                                                            .unwrap_or_else(|| {
                                                                ("public".to_string(), full_name.clone())
                                                            });
                                                        by_schema
                                                            .entry(schema)
                                                            .or_default()
                                                            .push((full_name, short));
                                                    }
                                                    db_el.children(by_schema.into_iter().map(
                                                        |(schema_name, schema_tables)| {
                                                            let skey = (
                                                                conn_id.clone(),
                                                                db_name.clone(),
                                                                schema_name.clone(),
                                                            );
                                                            let schema_collapsed = self
                                                                .collapsed_schemas
                                                                .contains(&skey)
                                                                && filter_lower.is_empty();
                                                            let count = schema_tables.len();
                                                            let skey_click = skey.clone();
                                                            let cid_s = conn_id.clone();
                                                            let db_s = db_name.clone();
                                                            let active_for_s = active_tbl_for_db.clone();

                                                            div()
                                                                .pl_4()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_0p5()
                                                                .child(
                                                                    div()
                                                                        .id(SharedString::from(format!(
                                                                            "schema-{conn_id}-{db_name}-{schema_name}"
                                                                        )))
                                                                        .px_1p5()
                                                                        .py_0p5()
                                                                        .rounded(px(4.))
                                                                        .cursor_pointer()
                                                                        .hover(|s| s.bg(cx.theme().accent))
                                                                        .flex()
                                                                        .flex_row()
                                                                        .items_center()
                                                                        .gap_1()
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                if !this
                                                                                    .collapsed_schemas
                                                                                    .remove(&skey_click)
                                                                                {
                                                                                    this.collapsed_schemas
                                                                                        .insert(skey_click.clone());
                                                                                }
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .text_color(cx.theme().muted_foreground)
                                                                                .child(if schema_collapsed {
                                                                                    "▸"
                                                                                } else {
                                                                                    "▾"
                                                                                }),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .font_weight(FontWeight::MEDIUM)
                                                                                .text_color(cx.theme().blue)
                                                                                .child(format!("{schema_name} ({count})")),
                                                                        ),
                                                                )
                                                                .when(!schema_collapsed, |sel| {
                                                                    sel.children(schema_tables.into_iter().map(
                                                                        |(full_name, short_name)| {
                                                                            let is_tbl_active = active_for_s
                                                                                .as_ref()
                                                                                .is_some_and(|(c, d, t)| {
                                                                                    c == &cid_s
                                                                                        && d == &db_s
                                                                                        && t == &full_name
                                                                                });
                                                                            let cid_tbl = cid_s.clone();
                                                                            let db_tbl = db_s.clone();
                                                                            let tbl_click = full_name.clone();
                                                                            let cid_ctx = cid_s.clone();
                                                                            let db_ctx = db_s.clone();
                                                                            let tbl_ctx = full_name.clone();

                                                                            div()
                                                                                .id(SharedString::from(format!(
                                                                                    "tbl-{cid_s}-{db_s}-{full_name}"
                                                                                )))
                                                                                .pl_4()
                                                                                .pr_2()
                                                                                .py_0p5()
                                                                                .rounded(px(4.))
                                                                                .cursor_pointer()
                                                                                .bg(if is_tbl_active {
                                                                                    cx.theme().accent
                                                                                } else {
                                                                                    gpui_kit::transparent_black()
                                                                                })
                                                                                .hover(|s| {
                                                                                    s.bg(cx.theme().accent).text_color(
                                                                                        cx.theme().foreground,
                                                                                    )
                                                                                })
                                                                                .flex()
                                                                                .flex_row()
                                                                                .items_center()
                                                                                .gap_1p5()
                                                                                .on_click(cx.listener(
                                                                                    move |this, event: &ClickEvent, window, cx| {
                                                                                        if event.click_count() >= 2 {
                                                                                            this.preview_table(
                                                                                                cid_tbl.clone(),
                                                                                                db_tbl.clone(),
                                                                                                tbl_click.clone(),
                                                                                                window,
                                                                                                cx,
                                                                                            );
                                                                                        } else {
                                                                                            this.select_sidebar_table(
                                                                                                cid_tbl.clone(),
                                                                                                db_tbl.clone(),
                                                                                                tbl_click.clone(),
                                                                                                cx,
                                                                                            );
                                                                                        }
                                                                                    },
                                                                                ))
                                                                                .on_mouse_down(
                                                                                    MouseButton::Right,
                                                                                    cx.listener(
                                                                                        move |this, event: &MouseDownEvent, _, cx| {
                                                                                            this.open_table_context_menu(
                                                                                                cid_ctx.clone(),
                                                                                                db_ctx.clone(),
                                                                                                tbl_ctx.clone(),
                                                                                                supports_structure,
                                                                                                event.position,
                                                                                                cx,
                                                                                            );
                                                                                        },
                                                                                    ),
                                                                                )
                                                                                .child(
                                                                                    div()
                                                                                        .w(px(6.))
                                                                                        .h(px(6.))
                                                                                        .rounded(px(1.5))
                                                                                        .bg(if is_tbl_active {
                                                                                            cx.theme().green
                                                                                        } else {
                                                                                            cx.theme()
                                                                                                .green
                                                                                                .opacity(0.55)
                                                                                        }),
                                                                                )
                                                                                .child(
                                                                                    div()
                                                                                        .text_xs()
                                                                                        .font_weight(if is_tbl_active {
                                                                                            FontWeight::MEDIUM
                                                                                        } else {
                                                                                            FontWeight::NORMAL
                                                                                        })
                                                                                        .text_color(if is_tbl_active {
                                                                                            cx.theme().foreground
                                                                                        } else {
                                                                                            cx.theme().muted_foreground
                                                                                        })
                                                                                        .whitespace_nowrap()
                                                                                        .child(short_name),
                                                                                )
                                                                        },
                                                                    ))
                                                                })
                                                        },
                                                    ))
                                                } else {
                                                    db_el
                                                        .children(tables.into_iter().map(
                                                            |table_name| {
                                                                let is_tbl_active = active_tbl_for_db
                                                                    .as_ref()
                                                                    .is_some_and(|(c, d, t)| {
                                                                        c == &conn_id
                                                                            && d == &db_name
                                                                            && t == &table_name
                                                                    });
                                                                let tbl_key = (
                                                                    conn_id.clone(),
                                                                    db_name.clone(),
                                                                    table_name.clone(),
                                                                );
                                                                let tbl_expanded = self
                                                                    .workspace
                                                                    .expanded_tables
                                                                    .contains(&tbl_key);
                                                                let cols_for_tbl = self
                                                                    .workspace
                                                                    .columns_by_db
                                                                    .get(&(conn_id.clone(), db_name.clone()))
                                                                    .and_then(|m| m.get(&table_name))
                                                                    .cloned()
                                                                    .unwrap_or_default();

                                                                let cid_arrow = conn_id.clone();
                                                                let db_arrow = db_name.clone();
                                                                let tbl_arrow = table_name.clone();
                                                                let cid_tbl = conn_id.clone();
                                                                let db_tbl = db_name.clone();
                                                                let tbl_click = table_name.clone();
                                                                let cid_ctx = conn_id.clone();
                                                                let db_ctx = db_name.clone();
                                                                let tbl_ctx = table_name.clone();

                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .child(
                                                                        div()
                                                                            .pl_4()
                                                                            .pr_2()
                                                                            .py_0p5()
                                                                            .rounded(px(4.))
                                                                            .bg(if is_tbl_active {
                                                                                cx.theme().accent
                                                                            } else {
                                                                                gpui_kit::transparent_black()
                                                                            })
                                                                            .hover(|s| {
                                                                                s.bg(cx.theme().accent)
                                                                            })
                                                                            .flex()
                                                                            .flex_row()
                                                                            .items_center()
                                                                            .gap_1()
                                                                            .on_mouse_down(
                                                                                MouseButton::Right,
                                                                                cx.listener(
                                                                                    move |this, event: &MouseDownEvent, _, cx| {
                                                                                        this.open_table_context_menu(
                                                                                            cid_ctx.clone(),
                                                                                            db_ctx.clone(),
                                                                                            tbl_ctx.clone(),
                                                                                            supports_structure,
                                                                                            event.position,
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                ),
                                                                            )
                                                                            .when(conn.kind != DatabaseKind::Redis, |el| {
                                                                                el.child(
                                                                                    div()
                                                                                        .id(SharedString::from(format!(
                                                                                            "tbl-arrow-{conn_id}-{db_name}-{table_name}"
                                                                                        )))
                                                                                        .w(px(14.))
                                                                                        .h(px(14.))
                                                                                        .cursor_pointer()
                                                                                        .flex()
                                                                                        .items_center()
                                                                                        .justify_center()
                                                                                        .text_xs()
                                                                                        .text_color(cx.theme().muted_foreground)
                                                                                        .on_click(cx.listener(
                                                                                            move |this, _, window, cx| {
                                                                                                this.toggle_table_columns(
                                                                                                    cid_arrow.clone(),
                                                                                                    db_arrow.clone(),
                                                                                                    tbl_arrow.clone(),
                                                                                                    window,
                                                                                                    cx,
                                                                                                );
                                                                                            },
                                                                                        ))
                                                                                        .child(if tbl_expanded { "▾" } else { "▸" }),
                                                                                )
                                                                            })
                                                                            .child(
                                                                                div()
                                                                                    .id(SharedString::from(format!(
                                                                                        "tbl-{conn_id}-{db_name}-{table_name}"
                                                                                    )))
                                                                                    .flex_1()
                                                                                    .min_w_0()
                                                                                    .cursor_pointer()
                                                                                    .flex()
                                                                                    .flex_row()
                                                                                    .items_center()
                                                                                    .gap_1p5()
                                                                                    .on_click(cx.listener(
                                                                                        move |this, event: &ClickEvent, window, cx| {
                                                                                            if event.click_count() >= 2 {
                                                                                                this.preview_table(
                                                                                                    cid_tbl.clone(),
                                                                                                    db_tbl.clone(),
                                                                                                    tbl_click.clone(),
                                                                                                    window,
                                                                                                    cx,
                                                                                                );
                                                                                            } else {
                                                                                                this.select_sidebar_table(
                                                                                                    cid_tbl.clone(),
                                                                                                    db_tbl.clone(),
                                                                                                    tbl_click.clone(),
                                                                                                    cx,
                                                                                                );
                                                                                            }
                                                                                        },
                                                                                    ))
                                                                                    .child(
                                                                                        div()
                                                                                            .w(px(6.))
                                                                                            .min_w(px(6.))
                                                                                            .h(px(6.))
                                                                                            .rounded(px(1.5))
                                                                                            .bg(if is_tbl_active {
                                                                                                cx.theme().green
                                                                                            } else {
                                                                                                cx.theme()
                                                                                                    .green
                                                                                                    .opacity(0.55)
                                                                                            }),
                                                                                    )
                                                                                    .child(
                                                                                        div()
                                                                                            .flex_1()
                                                                                            .min_w_0()
                                                                                            .overflow_hidden()
                                                                                            .text_xs()
                                                                                            .font_weight(if is_tbl_active {
                                                                                                FontWeight::MEDIUM
                                                                                            } else {
                                                                                                FontWeight::NORMAL
                                                                                            })
                                                                                            .text_color(if is_tbl_active {
                                                                                                cx.theme().foreground
                                                                                            } else {
                                                                                                cx.theme().muted_foreground
                                                                                            })
                                                                                            .whitespace_nowrap()
                                                                                            .child(table_name.clone()),
                                                                                    ),
                                                                            ),
                                                                    )
                                                                    .when(tbl_expanded, |col_container| {
                                                                        col_container.child(
                                                                            div()
                                                                                .pl_9()
                                                                                .flex()
                                                                                .flex_col()
                                                                                .gap_0p5()
                                                                                .when(cols_for_tbl.is_empty(), |el| {
                                                                                    el.child(
                                                                                        div()
                                                                                            .text_xs()
                                                                                            .italic()
                                                                                            .text_color(cx.theme().muted_foreground)
                                                                                            .child("…"),
                                                                                    )
                                                                                })
                                                                                .children(cols_for_tbl.into_iter().map(|col| {
                                                                                    div()
                                                                                        .flex()
                                                                                        .flex_row()
                                                                                        .items_center()
                                                                                        .justify_between()
                                                                                        .pr_2()
                                                                                        .py_0p5()
                                                                                        .text_xs()
                                                                                        .child(
                                                                                            div()
                                                                                                .text_color(cx.theme().foreground.opacity(0.85))
                                                                                                .whitespace_nowrap()
                                                                                                .child(col.name),
                                                                                        )
                                                                                        .child(
                                                                                            div()
                                                                                                .text_color(cx.theme().muted_foreground)
                                                                                                .whitespace_nowrap()
                                                                                                .child(col.data_type),
                                                                                        )
                                                                                })),
                                                                        )
                                                                    })
                                                            },
                                                        ))
                                                        .when(conn.kind != DatabaseKind::Redis && conn.kind != DatabaseKind::Access, |el| {
                                                            let is_zh = self.workspace.locale == crate::i18n::Locale::ZhCn;
                                                            let folder_specs: [(&'static str, &'static str, Vec<String>); 3] = [
                                                                (
                                                                    "views",
                                                                    if is_zh { "视图" } else { "Views" },
                                                                    self.workspace.views_by_db.get(&(conn_id.clone(), db_name.clone())).cloned().unwrap_or_default(),
                                                                ),
                                                                (
                                                                    "routines",
                                                                    if is_zh { "函数/过程" } else { "Functions" },
                                                                    self.workspace.routines_by_db.get(&(conn_id.clone(), db_name.clone())).cloned().unwrap_or_default(),
                                                                ),
                                                                (
                                                                    "triggers",
                                                                    if is_zh { "触发器" } else { "Triggers" },
                                                                    self.workspace.triggers_by_db.get(&(conn_id.clone(), db_name.clone())).cloned().unwrap_or_default(),
                                                                ),
                                                            ];
                                                            el.children(folder_specs.into_iter().map(|(fkey, flabel, items)| {
                                                                let ftuple = (conn_id.clone(), db_name.clone(), fkey.to_string());
                                                                let fexp = self.workspace.expanded_db_folders.contains(&ftuple);
                                                                let cid_f = conn_id.clone();
                                                                let db_f = db_name.clone();
                                                                let fkey_str = fkey.to_string();
                                                                let count_lbl = if items.is_empty() {
                                                                    flabel.to_string()
                                                                } else {
                                                                    format!("{flabel} ({})", items.len())
                                                                };
                                                                div()
                                                                    .pl_4()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_0p5()
                                                                    .child(
                                                                        div()
                                                                            .id(SharedString::from(format!("dbfolder-{conn_id}-{db_name}-{fkey}")))
                                                                            .px_1p5()
                                                                            .py_0p5()
                                                                            .rounded(px(4.))
                                                                            .cursor_pointer()
                                                                            .hover(|s| s.bg(cx.theme().accent))
                                                                            .flex()
                                                                            .flex_row()
                                                                            .items_center()
                                                                            .gap_1()
                                                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                                                this.toggle_db_object_folder(
                                                                                    cid_f.clone(),
                                                                                    db_f.clone(),
                                                                                    fkey_str.clone(),
                                                                                    window,
                                                                                    cx,
                                                                                );
                                                                            }))
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .text_color(cx.theme().muted_foreground)
                                                                                    .child(if fexp { "▾" } else { "▸" }),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .font_weight(FontWeight::MEDIUM)
                                                                                    .text_color(cx.theme().blue.opacity(0.85))
                                                                                    .child(count_lbl),
                                                                            ),
                                                                    )
                                                                    .when(fexp, |fel| {
                                                                        let cid_item = conn_id.clone();
                                                                        let db_item = db_name.clone();
                                                                        let is_view = fkey == "views";
                                                                        fel.child(
                                                                            div()
                                                                                .pl_5()
                                                                                .flex()
                                                                                .flex_col()
                                                                                .gap_0p5()
                                                                                .when(items.is_empty(), |e| {
                                                                                    e.child(
                                                                                        div()
                                                                                            .text_xs()
                                                                                            .italic()
                                                                                            .text_color(cx.theme().muted_foreground)
                                                                                            .child(if is_zh { "(空)" } else { "(empty)" }),
                                                                                    )
                                                                                })
                                                                                .children(items.into_iter().enumerate().map(|(ii, item_name)| {
                                                                                    let c_i = cid_item.clone();
                                                                                    let d_i = db_item.clone();
                                                                                    let n_i = item_name.clone();
                                                                                    div()
                                                                                        .id(SharedString::from(format!("dbobj-{conn_id}-{db_name}-{fkey}-{ii}")))
                                                                                        .px_1p5()
                                                                                        .py_0p5()
                                                                                        .rounded(px(4.))
                                                                                        .cursor_pointer()
                                                                                        .hover(|s| s.bg(cx.theme().accent))
                                                                                        .text_xs()
                                                                                        .text_color(cx.theme().muted_foreground)
                                                                                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                                                                            if is_view && event.click_count() >= 2 {
                                                                                                this.preview_table(c_i.clone(), d_i.clone(), n_i.clone(), window, cx);
                                                                                            }
                                                                                        }))
                                                                                        .child(item_name)
                                                                                })),
                                                                        )
                                                                    })
                                                            }))
                                                        })
                                                }
                                            })
                                    }))
                                    .when(show_load_all_btn, |el| {
                                        el.child(
                                            div().pl_4().pt_1().child(
                                                Button::new(SharedString::from(format!(
                                                    "load-all-dbs-{conn_id}"
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .label(locale.load_all_dbs_btn())
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.load_all_databases(
                                                            conn_id_load_all.clone(),
                                                            false,
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            ),
                                        )
                                    })
                            })
                    })),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_redis_tree_nodes(
        &self,
        conn_id: &str,
        db_name: &str,
        prefix_path: &str,
        node: &RedisKeyTree,
        depth: usize,
        force_expand: bool,
        active_target: &Option<(String, String, String)>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements: Vec<AnyElement> = Vec::new();
        let indent = px(12.0 + (depth as f32) * 12.0);

        for (seg, child) in &node.folders {
            let full_prefix = if prefix_path.is_empty() {
                seg.clone()
            } else {
                format!("{prefix_path}:{seg}")
            };
            let folder_key = (
                conn_id.to_string(),
                db_name.to_string(),
                full_prefix.clone(),
            );
            let is_expanded =
                force_expand || self.workspace.expanded_redis_folders.contains(&folder_key);
            let count = child.total_keys;
            let fkey_click = folder_key.clone();

            let mut folder_col = div().flex().flex_col().gap_0p5().child(
                div()
                    .id(SharedString::from(format!(
                        "redis-dir-{conn_id}-{db_name}-{full_prefix}"
                    )))
                    .pl(indent)
                    .pr_2()
                    .py_0p5()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(cx.theme().accent))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .overflow_hidden()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.workspace.expanded_redis_folders.remove(&fkey_click) {
                            this.workspace
                                .expanded_redis_folders
                                .insert(fkey_click.clone());
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(12.))
                            .min_w(px(12.))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if is_expanded { "▾" } else { "▸" }),
                    )
                    .child(
                        div()
                            .w(px(8.))
                            .min_w(px(8.))
                            .h(px(7.))
                            .rounded(px(1.5))
                            .bg(cx.theme().yellow.opacity(0.85)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground)
                            .whitespace_nowrap()
                            .child(seg.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .whitespace_nowrap()
                            .child(format!("({count})")),
                    ),
            );

            if is_expanded {
                let sub = self.render_redis_tree_nodes(
                    conn_id,
                    db_name,
                    &full_prefix,
                    child,
                    depth + 1,
                    force_expand,
                    active_target,
                    cx,
                );
                folder_col = folder_col.children(sub);
            }

            elements.push(folder_col.into_any_element());
        }

        for (full_key, display_name) in &node.keys {
            let is_active = active_target
                .as_ref()
                .is_some_and(|(c, d, k)| c == conn_id && d == db_name && k == full_key);
            let cid_k = conn_id.to_string();
            let db_k = db_name.to_string();
            let full_click = full_key.clone();
            let cid_ctx = conn_id.to_string();
            let db_ctx = db_name.to_string();
            let full_ctx = full_key.clone();

            let leaf_row = div()
                .id(SharedString::from(format!(
                    "redis-key-{conn_id}-{db_name}-{full_key}"
                )))
                .pl(indent + px(12.0))
                .pr_2()
                .py_0p5()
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
                .gap_1p5()
                .min_w_0()
                .overflow_hidden()
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() >= 2 {
                        this.preview_table(
                            cid_k.clone(),
                            db_k.clone(),
                            full_click.clone(),
                            window,
                            cx,
                        );
                    } else {
                        this.select_sidebar_table(
                            cid_k.clone(),
                            db_k.clone(),
                            full_click.clone(),
                            cx,
                        );
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_table_context_menu(
                            cid_ctx.clone(),
                            db_ctx.clone(),
                            full_ctx.clone(),
                            false,
                            event.position,
                            cx,
                        );
                    }),
                )
                .child(
                    div()
                        .w(px(6.))
                        .min_w(px(6.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(if is_active {
                            cx.theme().green
                        } else {
                            cx.theme().green.opacity(0.55)
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_xs()
                        .font_weight(if is_active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_active {
                            cx.theme().foreground
                        } else {
                            cx.theme().muted_foreground
                        })
                        .whitespace_nowrap()
                        .child(display_name.clone()),
                );

            elements.push(leaf_row.into_any_element());
        }

        elements
    }
}

#[derive(Default)]
struct RedisKeyTree {
    folders: BTreeMap<String, RedisKeyTree>,
    keys: Vec<(String, String)>,
    total_keys: usize,
}

impl RedisKeyTree {
    fn from_keys(keys: &[String]) -> Self {
        let mut root = Self::default();
        for key in keys {
            root.insert(key);
        }
        root.sort_leaves();
        root
    }

    fn insert(&mut self, full_key: &str) {
        self.total_keys += 1;
        let parts: Vec<&str> = full_key.split(':').collect();
        if parts.len() <= 1 {
            self.keys.push((full_key.to_string(), full_key.to_string()));
            return;
        }
        let mut cur = self;
        for seg in &parts[..parts.len() - 1] {
            let folder_name = if seg.is_empty() {
                "(empty)".to_string()
            } else {
                (*seg).to_string()
            };
            cur = cur.folders.entry(folder_name).or_default();
            cur.total_keys += 1;
        }
        let leaf_display = parts.last().copied().unwrap_or(full_key);
        let display = if leaf_display.is_empty() {
            full_key.to_string()
        } else {
            leaf_display.to_string()
        };
        cur.keys.push((full_key.to_string(), display));
    }

    fn sort_leaves(&mut self) {
        self.keys
            .sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        for child in self.folders.values_mut() {
            child.sort_leaves();
        }
    }
}
