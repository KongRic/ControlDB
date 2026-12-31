use super::*;

impl DbmApp {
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
        self.workspace.views_by_db.retain(|(cid, _), _| cid != &conn_id);
        self.workspace.routines_by_db.retain(|(cid, _), _| cid != &conn_id);
        self.workspace.triggers_by_db.retain(|(cid, _), _| cid != &conn_id);
        self.workspace.expanded_db_folders.retain(|(cid, _, _)| cid != &conn_id);
        self.workspace.expanded_connections.insert(conn_id.clone());

        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let designated = config.designated_databases();
        if !designated.is_empty() && !self.workspace.loaded_all_dbs_conns.contains(&conn_id) {
            let locale = self.workspace.locale;
            self.workspace.status_message =
                Some(locale.status_using_designated_dbs(designated.len(), &config.name));
            let expanded_dbs: Vec<String> = self
                .workspace
                .expanded_databases
                .iter()
                .filter(|(cid, db)| cid == &conn_id && designated.contains(db))
                .map(|(_, db)| db.clone())
                .collect();
            self.workspace
                .expanded_databases
                .retain(|(cid, db)| cid != &conn_id || designated.contains(db));
            self.workspace.databases_by_conn.insert(conn_id.clone(), designated);
            if expanded_dbs.is_empty() {
                cx.notify();
            } else {
                for db in expanded_dbs {
                    self.load_database_tables_and_columns(conn_id.clone(), db, window, cx);
                }
            }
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
        self.workspace.views_by_db.remove(&key);
        self.workspace.routines_by_db.remove(&key);
        self.workspace.triggers_by_db.remove(&key);
        self.workspace
            .expanded_db_folders
            .retain(|(cid, db, _)| !(cid == &conn_id && db == &database));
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

            let _ = this.update_in(cx, |this, window, cx| {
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
                        this.workspace
                            .expanded_databases
                            .retain(|(cid, db)| cid != &conn_id || dbs.contains(db));
                        let dbs_to_reload: Vec<String> = this
                            .workspace
                            .expanded_databases
                            .iter()
                            .filter(|(cid, db)| {
                                cid == &conn_id
                                    && !this
                                        .workspace
                                        .tables_by_db
                                        .contains_key(&(cid.clone(), db.clone()))
                                    && !this
                                        .workspace
                                        .loading_databases
                                        .contains(&(cid.clone(), db.clone()))
                            })
                            .map(|(_, db)| db.clone())
                            .collect();
                        this.workspace.databases_by_conn.insert(conn_id.clone(), dbs);
                        this.persist_metadata_cache();
                        for db in dbs_to_reload {
                            this.load_database_tables_and_columns(
                                conn_id.clone(),
                                db,
                                window,
                                cx,
                            );
                        }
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

        self.workspace.expanded_databases.insert(key);
        self.load_database_tables_and_columns(conn_id, database, window, cx);
    }

    pub(crate) fn load_database_tables_and_columns(
        &mut self,
        conn_id: String,
        database: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = (conn_id.clone(), database.clone());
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

        if self.workspace.tables_by_db.contains_key(&key)
            || self.workspace.loading_databases.contains(&key)
        {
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
        self.activate_tab(tab_id, false, window, cx);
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
