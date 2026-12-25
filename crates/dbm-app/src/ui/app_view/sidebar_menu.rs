use super::*;

impl DbmApp {
    pub(super) fn render_sidebar_context_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
}
