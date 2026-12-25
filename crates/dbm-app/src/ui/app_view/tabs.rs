use super::*;

impl DbmApp {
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

        let _editor_observer = cx.observe(&sql_editor, move |this, _, cx| {
            if this.active_tab_id == tab_id {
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
            selected_cell_range: None,
            result_selection_mode: ResultSelectionMode::None,
            selected_rows: HashSet::new(),
            selected_cols: HashSet::new(),
            row_selection_anchor: None,
            col_selection_anchor: None,
            query_state: QueryExecutionState::Idle,
            pagination: None,
            staged_sql: Vec::new(),
            designer: None,
            status_message: None,
            cancel_tx: None,
            _editor_subscription,
            _editor_observer,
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
            tab.selected_cell_range = None;
            tab.selected_rows.clear();
            tab.selected_cols.clear();
            tab.row_selection_anchor = None;
            tab.col_selection_anchor = None;
            tab.result_selection_mode = ResultSelectionMode::None;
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
            tab.selected_cell_range = None;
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
                    t.selected_cell,
                    t.selected_cell_range,
                    t.selected_rows.clone(),
                    t.selected_cols.clone(),
                    t.connection_id
                        .clone()
                        .or_else(|| self.workspace.active_connection_id.clone()),
                    t.database
                        .clone()
                        .or_else(|| self.workspace.active_database.clone()),
                ))
            } else {
                None
            }
        });

        let Some((
            res,
            filter,
            sort,
            existing_table,
            selected_cell,
            selected_cell_range,
            selected_rows,
            selected_cols,
            conn_id_opt,
            db_opt,
        )) = maybe_data
        else {
            if let Some(tab) = self.tab_by_id_mut(tab_id) {
                tab.result_table = None;
            }
            cx.notify();
            return;
        };

        let col_tooltips = self.resolve_result_column_tooltips(tab_id, &res);

        if let (Some(conn_id), Some(db)) = (conn_id_opt, db_opt) {
            self.ensure_columns_loaded_for_tab(tab_id, conn_id, db, window, cx);
        }

        if let Some(existing_table) = existing_table {
            let updated_in_place = existing_table.update(cx, |table, cx| {
                if table
                    .delegate_mut()
                    .update_rows_in_place(&res, &filter, sort, col_tooltips.clone())
                {
                    table.delegate_mut().sync_selection(
                        selected_cell,
                        selected_cell_range,
                        selected_rows.clone(),
                        selected_cols.clone(),
                    );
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

        let mut delegate = QueryResultDelegate::from_result(
            &res,
            &filter,
            sort,
            col_tooltips,
            cx.entity().downgrade(),
            tab_id,
        );
        delegate.sync_selection(
            selected_cell,
            selected_cell_range,
            selected_rows,
            selected_cols,
        );
        let table_state = cx.new(|cx| {
            TableState::new(delegate, window, cx)
                .col_resizable(true)
                .col_movable(true)
                .row_selectable(false)
        });

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.result_table = Some(table_state);
        }
        cx.notify();
    }

    pub(super) fn ensure_columns_loaded_for_tab(
        &mut self,
        tab_id: u64,
        conn_id: String,
        database: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = (conn_id.clone(), database.clone());
        if self.workspace.columns_by_db.contains_key(&key)
            || self.workspace.loading_columns.contains(&key)
        {
            return;
        }
        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        if matches!(config.kind, DatabaseKind::Redis | DatabaseKind::Access) {
            return;
        }

        self.workspace.loading_columns.insert(key.clone());
        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = database;
        cx.spawn_in(window, async move |this, cx| {
            let outcome =
                spawn_tokio(async move { driver.list_database_columns(&db_for_task).await }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.workspace.loading_columns.remove(&key);
                if let Ok(columns) = outcome {
                    this.workspace.columns_by_db.insert(key, columns);
                    this.rebuild_tab_result_table(tab_id, window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn resolve_result_column_tooltips(
        &self,
        tab_id: u64,
        res: &QueryResult,
    ) -> Vec<Option<String>> {
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else {
            return vec![None; res.columns.len()];
        };
        let conn_id = tab
            .connection_id
            .as_deref()
            .or(self.workspace.active_connection_id.as_deref());
        let active_db = tab
            .database
            .as_deref()
            .or(self.workspace.active_database.as_deref());
        let Some(conn_id) = conn_id else {
            return vec![None; res.columns.len()];
        };

        let mut table_refs: Vec<(Option<String>, String)> = Vec::new();
        if let TabKind::Table {
            database, table, ..
        } = &tab.kind
        {
            table_refs.push((Some(database.clone()), table.clone()));
        }
        if let Some(base_sql) = tab.pagination.as_ref().map(|p| p.base_sql.as_str()) {
            table_refs.extend(extract_sql_table_refs(base_sql));
        }
        table_refs.extend(extract_sql_table_refs(&res.executed_sql));

        let mut candidate_cols: Vec<&dbm_core::ColumnInfo> = Vec::new();
        for (opt_prefix, tbl) in &table_refs {
            if let Some(prefix) = opt_prefix {
                if let Some(db_map) = self
                    .workspace
                    .columns_by_db
                    .get(&(conn_id.to_string(), prefix.clone()))
                {
                    if let Some(cols) = find_table_columns_ci(db_map, tbl) {
                        candidate_cols.extend(cols.iter());
                        continue;
                    }
                }
                if let Some(db) = active_db
                    && let Some(db_map) = self
                        .workspace
                        .columns_by_db
                        .get(&(conn_id.to_string(), db.to_string()))
                {
                    let qualified = format!("{prefix}.{tbl}");
                    if let Some(cols) = find_table_columns_ci(db_map, &qualified) {
                        candidate_cols.extend(cols.iter());
                        continue;
                    }
                }
            } else if let Some(db) = active_db
                && let Some(db_map) = self
                    .workspace
                    .columns_by_db
                    .get(&(conn_id.to_string(), db.to_string()))
            {
                if let Some(cols) = find_table_columns_ci(db_map, tbl) {
                    candidate_cols.extend(cols.iter());
                } else {
                    let public_name = format!("public.{tbl}");
                    if let Some(cols) = find_table_columns_ci(db_map, &public_name) {
                        candidate_cols.extend(cols.iter());
                    }
                }
            }
        }

        res.columns
            .iter()
            .map(|col| {
                candidate_cols
                    .iter()
                    .find(|info| {
                        info.name.eq_ignore_ascii_case(&col.name) && !info.comment.trim().is_empty()
                    })
                    .map(|info| {
                        let comment = info.comment.trim();
                        if info.data_type.trim().is_empty() {
                            comment.to_string()
                        } else {
                            format!("{comment} ({})", info.data_type.trim())
                        }
                    })
            })
            .collect()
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
}

fn find_table_columns_ci<'a>(
    db_map: &'a std::collections::HashMap<String, Vec<dbm_core::ColumnInfo>>,
    table_name: &str,
) -> Option<&'a Vec<dbm_core::ColumnInfo>> {
    db_map.get(table_name).or_else(|| {
        db_map
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(table_name))
            .map(|(_, v)| v)
    })
}

/// Extract `(Option<db_or_schema>, table_name)` references following `FROM` / `JOIN` keywords.
fn extract_sql_table_refs(sql: &str) -> Vec<(Option<String>, String)> {
    let mut tokens: Vec<&str> = Vec::new();
    let bytes = sql.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' || b == b';' || b == b'(' || b == b')' {
            if b == b'(' {
                tokens.push("(");
            }
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_whitespace() || c == b',' || c == b';' || c == b'(' || c == b')' {
                break;
            }
            i += 1;
        }
        tokens.push(&sql[start..i]);
    }

    let mut out = Vec::new();
    for idx in 0..tokens.len() {
        let kw = tokens[idx];
        if kw.eq_ignore_ascii_case("FROM") || kw.eq_ignore_ascii_case("JOIN") {
            if let Some(&next) = tokens.get(idx + 1) {
                if next == "(" {
                    continue;
                }
                let clean = |s: &str| {
                    s.trim()
                        .trim_matches(|c| c == '`' || c == '"' || c == '[' || c == ']')
                        .to_string()
                };
                if let Some((left, right)) = next.split_once('.') {
                    let l = clean(left);
                    let r = clean(right);
                    if !r.is_empty() {
                        out.push(((!l.is_empty()).then_some(l), r));
                    }
                } else {
                    let t = clean(next);
                    if !t.is_empty() {
                        out.push((None, t));
                    }
                }
            }
        }
    }
    out
}
