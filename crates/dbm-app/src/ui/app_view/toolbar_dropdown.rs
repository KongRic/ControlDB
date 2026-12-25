use super::*;

impl DbmApp {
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

    pub(super) fn switch_active_connection_from_toolbar(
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

    pub(super) fn switch_active_database_from_toolbar(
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

    pub(super) fn render_toolbar_dropdown(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
}
