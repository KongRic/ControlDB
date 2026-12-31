use super::*;

impl DbmApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_sidebar_database_node(
        &self,
        conn: &ConnectionConfig,
        db_name: String,
        is_active: bool,
        filter_lower: &str,
        active_tbl_for_conn: &Option<(String, String, String)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let conn_id = conn.id.clone();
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
            && !db_name.to_ascii_lowercase().contains(filter_lower)
        {
            tables.retain(|t| {
                t.to_ascii_lowercase().contains(filter_lower)
            });
        }

        let db_indicator: AnyElement = if db_loading {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("…")
                .into_any_element()
        } else {
            Icon::new(if db_expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .into_any_element()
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
                            .child(db_indicator),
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
                        let locale = self.workspace.locale;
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
                                    "…".to_string()
                                } else {
                                    locale.t("sidebar_no_keys")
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
                                            Icon::new(if schema_collapsed {
                                                IconName::ChevronRight
                                            } else {
                                                IconName::ChevronDown
                                            })
                                            .size(px(12.))
                                            .flex_shrink_0()
                                            .text_color(cx.theme().muted_foreground),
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
                                                        .child(
                                                            Icon::new(if tbl_expanded {
                                                                IconName::ChevronDown
                                                            } else {
                                                                IconName::ChevronRight
                                                            })
                                                            .size(px(11.))
                                                            .text_color(cx.theme().muted_foreground),
                                                        ),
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
                                                .children(cols_for_tbl.into_iter().enumerate().map(|(col_idx, col)| {
                                                    let comment = col.comment;
                                                    let has_comment = !comment.is_empty();
                                                    let tooltip_text = if has_comment {
                                                        Some(SharedString::from(format!("{} ({})", comment, col.data_type)))
                                                    } else {
                                                        None
                                                    };
                                                    let sidebar_bg = cx.theme().sidebar;
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "col-{conn_id}-{db_name}-{table_name}-{col_idx}"
                                                        )))
                                                        .relative()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .pr_2()
                                                        .py_0p5()
                                                        .text_xs()
                                                        .when_some(tooltip_text, |el, tip| {
                                                            el.tooltip(move |_, cx| {
                                                                let text = tip.clone();
                                                                cx.new(|_| TextTooltip::new(text)).into()
                                                            })
                                                        })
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
                                                        .when(has_comment, |el| {
                                                            el.child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .overflow_hidden()
                                                                    .text_color(cx.theme().muted_foreground.opacity(0.68))
                                                                    .whitespace_nowrap()
                                                                    .child(comment),
                                                            )
                                                            .child(
                                                                div()
                                                                    .absolute()
                                                                    .top_0()
                                                                    .right_0()
                                                                    .bottom_0()
                                                                    .w(px(28.))
                                                                    .bg(linear_gradient(
                                                                        90.,
                                                                        linear_color_stop(sidebar_bg.opacity(0.0), 0.),
                                                                        linear_color_stop(sidebar_bg, 1.),
                                                                    )),
                                                            )
                                                        })
                                                })),
                                        )
                                    })
                            },
                        ))
                        .when(conn.kind != DatabaseKind::Redis && conn.kind != DatabaseKind::Access, |el| {
                            let locale = self.workspace.locale;
                            let folder_specs: [(&'static str, String, Vec<String>); 3] = [
                                (
                                    "views",
                                    locale.t("sidebar_views"),
                                    self.workspace.views_by_db.get(&(conn_id.clone(), db_name.clone())).cloned().unwrap_or_default(),
                                ),
                                (
                                    "routines",
                                    locale.t("sidebar_functions"),
                                    self.workspace.routines_by_db.get(&(conn_id.clone(), db_name.clone())).cloned().unwrap_or_default(),
                                ),
                                (
                                    "triggers",
                                    locale.t("sidebar_triggers"),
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
                                                Icon::new(if fexp {
                                                    IconName::ChevronDown
                                                } else {
                                                    IconName::ChevronRight
                                                })
                                                .size(px(11.))
                                                .flex_shrink_0()
                                                .text_color(cx.theme().muted_foreground),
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
                                                            .child(locale.t("sidebar_empty")),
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
            .into_any_element()
    }
}
