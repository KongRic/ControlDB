use super::*;

impl DbmApp {
    pub(super) fn render_sidebar_connection_node(
        &self,
        conn: ConnectionConfig,
        filter_lower: &str,
        active_table_target: &Option<(String, String, String)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locale = self.workspace.locale;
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
                if db.to_ascii_lowercase().contains(filter_lower) {
                    return true;
                }
                self.workspace
                    .tables_by_db
                    .get(&(conn_id.clone(), db.clone()))
                    .is_some_and(|tbls| {
                        tbls.iter()
                            .any(|t| t.to_ascii_lowercase().contains(filter_lower))
                    })
            });
        }

        let expand_indicator: AnyElement = if is_loading {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("…")
                .into_any_element()
        } else {
            Icon::new(if is_expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .size(px(13.))
            .text_color(cx.theme().muted_foreground)
            .into_any_element()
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
                    .group(SharedString::from(format!("conn-row-{conn_id}")))
                    .relative()
                    .px_1p5()
                    .py_1()
                    .rounded(px(6.))
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .items_center()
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
                            .flex_shrink_0()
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
                            .child(expand_indicator),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("conn-toggle-{conn_id}")))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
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
                                    .flex_shrink_0()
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
                                    .flex_shrink_0()
                                    .rounded(px(3.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground)
                                    .whitespace_nowrap()
                                    .child(conn.name.clone()),
                            )
                            .when(conn.read_only, |el| {
                                el.child(
                                    div()
                                        .flex_shrink_0()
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
                                        .flex_shrink_0()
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
                            .absolute()
                            .right_1()
                            .top_0p5()
                            .bottom_0p5()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_0p5()
                            .px_1()
                            .rounded(px(4.))
                            .bg(if is_active {
                                cx.theme().accent
                            } else {
                                cx.theme().sidebar
                            })
                            .opacity(0.)
                            .group_hover(
                                SharedString::from(format!("conn-row-{conn_id}")),
                                |s| s.opacity(1.),
                            )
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
                        self.render_sidebar_database_node(
                            &conn,
                            db_name,
                            is_active,
                            filter_lower,
                            &active_tbl_for_conn,
                            cx,
                        )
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
            .into_any_element()
    }
}
