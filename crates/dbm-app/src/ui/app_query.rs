use dbm_core::{
    CellValue, DEFAULT_PAGE_SIZE, DatabaseKind, DbmError, QueryResult, SqlRisk, analyze_sql_risk,
    build_batch_insert_statements, export_query_result_csv, export_query_result_json,
    export_query_result_sql_inserts, export_query_result_xlsx, format_sql, parse_csv_for_import,
    parse_json_for_import, prepare_paginated_sql, split_sql_statements, statement_at_caret,
};
use gpui_kit::component::input::EditorState;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::runtime::spawn_tokio;
use crate::state::{PaginationState, QueryExecutionState};
use crate::ui::app_view::{DbmApp, QueryTab, TabKind};
use crate::ui::modals::{CellViewerModalState, DangerousSqlPrompt};

impl DbmApp {
    pub(crate) fn export_active_csv(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let prefix = tab.title.clone();
        let tab_id = tab.id;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        if !result.is_tabular() {
            return;
        }

        let msg = match export_query_result_csv(&prefix, result) {
            Ok(path) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("export.csv");
                locale.status_exported_csv(name)
            }
            Err(err) => locale.status_export_failed(&err.to_string()),
        };

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn format_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let editor = tab.sql_editor.clone();
        let raw = editor.read(cx).value().to_string();
        if raw.trim().is_empty() {
            return;
        }
        let formatted = format_sql(&raw);
        editor.update(cx, |ed, cx| {
            ed.set_value(formatted, window, cx);
            ed.focus(window, cx);
        });
        self.workspace.completions = None;
        let msg = locale.status_formatted().to_string();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn inspect_table_structure(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let Some(sql) = cfg.kind.structure_query(&database, &table) else {
            return;
        };

        self.workspace.active_connection_id = Some(conn_id);
        self.workspace.active_database = Some(database.clone());
        self.workspace.completions = None;

        let title = format!("{table} · DDL");
        let tab_id = self.create_tab(title, TabKind::Query, sql.clone(), window, cx);
        self.active_tab_id = tab_id;
        self.execute_sql_page(tab_id, sql, Some(database), 1, DEFAULT_PAGE_SIZE, window, cx);
    }

    pub(crate) fn insert_row_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let TabKind::Table {
            conn_id,
            database,
            table,
        } = tab.kind.clone()
        else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };

        let mut col_names: Vec<String> = match &tab.query_state {
            QueryExecutionState::Success(res) if !res.columns.is_empty() => {
                res.columns.iter().map(|c| c.name.clone()).collect()
            }
            _ => Vec::new(),
        };
        if col_names.is_empty()
            && let Some(cols_map) = self
                .workspace
                .columns_by_db
                .get(&(conn_id.clone(), database.clone()))
            && let Some(cols) = cols_map.get(&table)
        {
            col_names = cols.iter().map(|c| c.name.clone()).collect();
        }

        let target_tbl = cfg.kind.qualified_table(&database, &table);
        let sql = if col_names.is_empty() {
            format!("INSERT INTO {target_tbl} (col1, col2)\nVALUES ('val1', 'val2');")
        } else {
            let quoted_cols: Vec<String> = col_names
                .iter()
                .map(|c| cfg.kind.quote_ident(c))
                .collect();
            let placeholders: Vec<String> = col_names
                .iter()
                .map(|c| format!("'<{c}>'"))
                .collect();
            format!(
                "INSERT INTO {target_tbl} ({})\nVALUES ({});",
                quoted_cols.join(", "),
                placeholders.join(", ")
            )
        };

        let title = format!("INSERT · {table}");
        let tab_id = self.create_tab(title, TabKind::Query, sql, window, cx);
        self.active_tab_id = tab_id;
        if let Some(new_tab) = self.tabs.iter().find(|t| t.id == tab_id) {
            new_tab.sql_editor.update(cx, |ed, cx| ed.focus(window, cx));
        }
        cx.notify();
    }

    pub(crate) fn select_result_cell(
        &mut self,
        tab_id: u64,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cell_text = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| match &t.query_state {
                QueryExecutionState::Success(res) => res
                    .rows
                    .get(row_ix)
                    .and_then(|r| r.get(col_ix))
                    .map(|c| c.display_text()),
                _ => None,
            });

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cell = Some((row_ix, col_ix));
        }
        if let Some(text) = cell_text {
            self.cell_edit_input
                .update(cx, |inp, cx| inp.set_value(text, window, cx));
        }
        cx.notify();
    }

    pub(crate) fn clear_selected_cell(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cell = None;
        }
        cx.notify();
    }

    pub(crate) fn copy_selected_cell(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let Some((row_ix, col_ix)) = tab.selected_cell else {
            return;
        };
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(cell) = result.rows.get(row_ix).and_then(|r| r.get(col_ix)) else {
            return;
        };

        cx.write_to_clipboard(ClipboardItem::new_string(cell.display_text()));
        let msg = locale.status_copied().to_string();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn copy_selected_row_json(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let Some((row_ix, _)) = tab.selected_cell else {
            return;
        };
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(row) = result.rows.get(row_ix) else {
            return;
        };

        let mut map = serde_json::Map::new();
        for (idx, col) in result.columns.iter().enumerate() {
            let val = row
                .get(idx)
                .map(json_value_from_cell)
                .unwrap_or(serde_json::Value::Null);
            map.insert(col.name.clone(), val);
        }
        if let Ok(pretty) = serde_json::to_string_pretty(&serde_json::Value::Object(map)) {
            cx.write_to_clipboard(ClipboardItem::new_string(pretty));
            let msg = locale.status_copied().to_string();
            if let Some(tab) = self.tab_by_id_mut(tab_id) {
                tab.status_message = Some(msg.clone());
            }
            self.workspace.status_message = Some(msg);
            cx.notify();
        }
    }

    pub(crate) fn copy_selected_row_insert(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let Some((row_ix, _)) = tab.selected_cell else {
            return;
        };
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(row) = result.rows.get(row_ix) else {
            return;
        };

        let kind = self
            .workspace
            .active_connection()
            .map(|c| c.kind)
            .unwrap_or(DatabaseKind::MySql);
        let table_ref = match &tab.kind {
            TabKind::Table {
                database, table, ..
            } => kind.qualified_table(database, table),
            TabKind::Query | TabKind::Designer { .. } => kind.quote_ident("table_name"),
        };

        let cols: Vec<String> = result
            .columns
            .iter()
            .map(|c| kind.quote_ident(&c.name))
            .collect();
        let vals: Vec<String> = result
            .columns
            .iter()
            .enumerate()
            .map(|(i, _)| {
                row.get(i)
                    .map(sql_literal_from_cell)
                    .unwrap_or_else(|| "NULL".to_string())
            })
            .collect();

        let insert_sql = format!(
            "INSERT INTO {table_ref} ({}) VALUES ({});",
            cols.join(", "),
            vals.join(", ")
        );
        cx.write_to_clipboard(ClipboardItem::new_string(insert_sql));
        let msg = locale.status_copied().to_string();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    /// Build a `WHERE` clause using the table's real primary key columns (including composite PKs),
    /// falling back to column 0 only if the table has no declared primary key.
    fn build_where_clause_for_row(
        tab: &QueryTab,
        result: &QueryResult,
        row_ix: usize,
        kind: DatabaseKind,
    ) -> Result<String, String> {
        let row = result.rows.get(row_ix).ok_or("选中的行已失效。")?;

        let mut key_indices: Vec<usize> = Vec::new();
        for pk in &tab.primary_keys {
            if let Some(idx) = result
                .columns
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(pk))
            {
                key_indices.push(idx);
            }
        }
        if key_indices.is_empty() {
            if result.columns.is_empty() {
                return Err("无法确定定位列。".into());
            }
            key_indices.push(0);
        }

        let mut parts = Vec::with_capacity(key_indices.len());
        for idx in key_indices {
            let col = result.columns.get(idx).ok_or("主键列索引越界。")?;
            let val = row.get(idx).ok_or("无法读取主键列的值。")?;
            let quoted = kind.quote_ident(&col.name);
            if val.is_null() {
                parts.push(format!("{quoted} IS NULL"));
            } else {
                parts.push(format!("{quoted} = {}", sql_literal_from_cell(val)));
            }
        }
        Ok(parts.join(" AND "))
    }

    pub(crate) fn build_update_sql_for_selected_cell(&self, cx: &App) -> Result<String, String> {
        let tab = self.active_tab().ok_or("No active tab")?;
        let TabKind::Table {
            conn_id,
            database,
            table,
        } = &tab.kind
        else {
            return Err("仅支持在数据表标签页内直接编辑单元格。".into());
        };
        let (row_ix, col_ix) = tab.selected_cell.ok_or("请先选中一个单元格。")?;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return Err("当前没有可编辑的查询结果。".into());
        };
        let row = result.rows.get(row_ix).ok_or("选中的行已失效。")?;
        let target_col = result.columns.get(col_ix).ok_or("选中的列已失效。")?;

        let kind = self
            .workspace
            .connection_by_id(conn_id)
            .map(|c| c.kind)
            .unwrap_or(DatabaseKind::MySql);
        let new_raw = self.cell_edit_input.read(cx).value().to_string();
        let new_lit = sql_literal_from_input(&new_raw, row.get(col_ix));

        let table_ref = kind.qualified_table(database, table);
        let set_col = kind.quote_ident(&target_col.name);
        let where_clause = Self::build_where_clause_for_row(tab, result, row_ix, kind)?;

        Ok(format!(
            "UPDATE {table_ref}\nSET {set_col} = {new_lit}\nWHERE {where_clause};"
        ))
    }

    pub(crate) fn build_delete_sql_for_selected_row(&self) -> Result<String, String> {
        let tab = self.active_tab().ok_or("No active tab")?;
        let TabKind::Table {
            conn_id,
            database,
            table,
        } = &tab.kind
        else {
            return Err("仅支持在数据表标签页内删除行。".into());
        };
        let (row_ix, _) = tab.selected_cell.ok_or("请先选中要删除的行。")?;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return Err("当前没有可删除的查询结果。".into());
        };

        let kind = self
            .workspace
            .connection_by_id(conn_id)
            .map(|c| c.kind)
            .unwrap_or(DatabaseKind::MySql);
        let table_ref = kind.qualified_table(database, table);
        let where_clause = Self::build_where_clause_for_row(tab, result, row_ix, kind)?;

        Ok(format!("DELETE FROM {table_ref}\nWHERE {where_clause};"))
    }

    pub(crate) fn preview_update_selected_cell(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.build_update_sql_for_selected_cell(cx) {
            Ok(sql) => {
                let table_name = match self.active_tab().map(|t| &t.kind) {
                    Some(TabKind::Table { table, .. }) => table.clone(),
                    _ => "table".to_string(),
                };
                let title = format!("UPDATE · {table_name}");
                let tab_id = self.create_tab(title, TabKind::Query, sql, window, cx);
                self.active_tab_id = tab_id;
                if let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) {
                    tab.sql_editor.update(cx, |ed, cx| ed.focus(window, cx));
                }
                cx.notify();
            }
            Err(err) => {
                self.workspace.status_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn preview_delete_selected_row(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.build_delete_sql_for_selected_row() {
            Ok(sql) => {
                let table_name = match self.active_tab().map(|t| &t.kind) {
                    Some(TabKind::Table { table, .. }) => table.clone(),
                    _ => "table".to_string(),
                };
                let title = format!("DELETE · {table_name}");
                let tab_id = self.create_tab(title, TabKind::Query, sql, window, cx);
                self.active_tab_id = tab_id;
                if let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) {
                    tab.sql_editor.update(cx, |ed, cx| ed.focus(window, cx));
                }
                cx.notify();
            }
            Err(err) => {
                self.workspace.status_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn apply_update_selected_cell(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.build_update_sql_for_selected_cell(cx) {
            Ok(sql) => self.execute_table_mutation_and_refresh(sql, "更新失败", window, cx),
            Err(err) => {
                self.workspace.status_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn delete_selected_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.build_delete_sql_for_selected_row() {
            Ok(sql) => self.execute_table_mutation_and_refresh(sql, "删除失败", window, cx),
            Err(err) => {
                self.workspace.status_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn execute_table_mutation_and_refresh(
        &mut self,
        dml_sql: String,
        err_prefix: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let TabKind::Table {
            conn_id, database, ..
        } = tab.kind.clone()
        else {
            return;
        };
        let Some(config) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        if config.read_only {
            let msg = self.workspace.locale.readonly_blocked_msg("DML");
            if let Some(tab) = self.tab_by_id_mut(tab_id) {
                tab.status_message = Some(msg.clone());
            }
            self.workspace.status_message = Some(msg);
            cx.notify();
            return;
        }

        let refresh_sql = tab.sql_editor.read(cx).value().trim().to_string();
        let refresh_page = tab.pagination.as_ref().map(|p| p.page).unwrap_or(1);
        let refresh_page_size = tab
            .pagination
            .as_ref()
            .map(|p| p.page_size)
            .unwrap_or(DEFAULT_PAGE_SIZE);

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = database.clone();
        let sql_for_task = dml_sql.clone();
        let conn_name = config.name.clone();

        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                driver
                    .execute_query(Some(db_for_task.as_str()), &sql_for_task)
                    .await
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let locale = this.workspace.locale;
                match outcome {
                    Ok(res) => {
                        this.record_history(
                            conn_name,
                            Some(database.clone()),
                            dml_sql,
                            res.elapsed_ms,
                            true,
                        );
                        let msg = locale.query_ok(res.affected_rows, res.elapsed_ms);
                        this.workspace.status_message = Some(msg);
                        if !refresh_sql.is_empty() {
                            this.execute_sql_page(
                                tab_id,
                                refresh_sql,
                                Some(database),
                                refresh_page,
                                refresh_page_size,
                                window,
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        this.record_history(conn_name, Some(database), dml_sql, 0, false);
                        let msg = format!("{err_prefix}：{err}");
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.status_message = Some(msg.clone());
                        }
                        this.workspace.status_message = Some(msg);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn run_editor_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.persist_session(cx);
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (full_sql, sel_range) = {
            let ed = tab.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range())
        };

        // Execute only the highlighted fragment when the user selects a non-empty SQL slice.
        let selected_fragment = if sel_range.start != sel_range.end {
            let (lo, hi) = if sel_range.start <= sel_range.end {
                (sel_range.start, sel_range.end)
            } else {
                (sel_range.end, sel_range.start)
            };
            full_sql
                .get(lo..hi)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        };

        let sql = selected_fragment.unwrap_or_else(|| full_sql.trim().to_string());
        if sql.is_empty() {
            let locale = self.workspace.locale;
            self.workspace.status_message = Some(locale.status_sql_empty().into());
            cx.notify();
            return;
        }
        self.workspace.completions = None;

        let is_redis = self
            .workspace
            .active_connection()
            .is_some_and(|c| c.kind == DatabaseKind::Redis);
        if !is_redis {
            let stmts = split_sql_statements(&sql);
            if stmts.len() > 1 {
                self.execute_multi_sql(tab_id, stmts, window, cx);
                return;
            }
        }

        let page_size = self.settings.default_page_size;
        self.execute_sql_page(tab_id, sql, None, 1, page_size, window, cx);
    }

    pub(crate) fn go_prev_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let Some(p) = tab.pagination.clone() else {
            return;
        };
        if !p.enabled || p.page <= 1 {
            return;
        }
        self.execute_sql_page(
            tab_id,
            p.base_sql,
            p.database,
            p.page - 1,
            p.page_size,
            window,
            cx,
        );
    }

    pub(crate) fn go_next_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let Some(p) = tab.pagination.clone() else {
            return;
        };
        if !p.enabled || !p.has_next_page {
            return;
        }
        self.execute_sql_page(
            tab_id,
            p.base_sql,
            p.database,
            p.page + 1,
            p.page_size,
            window,
            cx,
        );
    }

    pub(crate) fn execute_multi_sql(
        &mut self,
        tab_id: u64,
        statements: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.execute_multi_sql_inner(tab_id, statements, None, false, None, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn execute_multi_sql_inner(
        &mut self,
        tab_id: u64,
        statements: Vec<String>,
        override_db: Option<String>,
        bypass_safety: bool,
        refresh_sidebar_after: Option<(String, Option<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.workspace.locale;
        let Some(config) = self.workspace.active_connection().cloned() else {
            self.workspace.status_message = Some(locale.status_select_conn_first().into());
            cx.notify();
            return;
        };
        let joined_sql = statements.join(";\n");
        if !bypass_safety {
            for stmt in &statements {
                match analyze_sql_risk(stmt, config.read_only) {
                    SqlRisk::Safe => {}
                    SqlRisk::WriteOnReadOnly { verb } => {
                        let msg = locale.readonly_blocked_msg(&verb);
                        if let Some(tab) = self.tab_by_id_mut(tab_id) {
                            tab.status_message = Some(msg.clone());
                        }
                        self.workspace.status_message = Some(msg);
                        cx.notify();
                        return;
                    }
                    risk => {
                        self.dangerous_sql_prompt = Some(DangerousSqlPrompt {
                            sql: joined_sql,
                            risk,
                            page: 1,
                            page_size: self.settings.default_page_size,
                            tab_id,
                            override_db,
                            multi_statements: Some(statements),
                            refresh_sidebar_after,
                        });
                        cx.notify();
                        return;
                    }
                }
            }
        }

        let active_db = override_db
            .or_else(|| self.workspace.active_database.clone())
            .or_else(|| config.default_database());

        let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel::<()>();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            if let Some(old_tx) = tab.cancel_tx.take() {
                let _ = old_tx.send(());
            }
            tab.cancel_tx = Some(cancel_tx);
            tab.selected_cell = None;
            tab.result_sets.clear();
            tab.active_result_index = 0;
            tab.result_sort = None;
            tab.result_filter.clear();
            tab.pagination = None;
            tab.query_state = QueryExecutionState::Running;
            tab.status_message = Some(locale.status_running_sql().into());
        }
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = active_db.clone();
        let conn_name = config.name.clone();

        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let mut results = Vec::with_capacity(statements.len());
                for stmt in statements {
                    let res = tokio::select! {
                        _ = &mut cancel_rx => {
                            return Err(DbmError::Query("QUERY_CANCELLED".into()));
                        }
                        out = driver.execute_query(db_for_task.as_deref(), &stmt) => out?,
                    };
                    results.push(res);
                }
                Ok::<Vec<QueryResult>, DbmError>(results)
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let locale = this.workspace.locale;
                if let Some(tab) = this.tab_by_id_mut(tab_id) {
                    tab.cancel_tx = None;
                }
                match outcome {
                    Ok(results) => {
                        let total_ms: u128 = results.iter().map(|r| r.elapsed_ms).sum();
                        this.record_history(conn_name, active_db, joined_sql, total_ms, true);
                        if let Some(first) = results.first().cloned() {
                            let summary = if first.is_tabular() {
                                locale.status_tabular_summary(
                                    first.rows.len(),
                                    first.columns.len(),
                                    total_ms,
                                )
                            } else {
                                locale.query_ok(first.affected_rows, total_ms)
                            };
                            if let Some(tab) = this.tab_by_id_mut(tab_id) {
                                tab.result_sets = results;
                                tab.active_result_index = 0;
                                tab.status_message = Some(summary);
                                tab.query_state = QueryExecutionState::Success(first);
                            }
                            this.rebuild_tab_result_table(tab_id, window, cx);
                        }
                        if let Some((cid, maybe_db)) = refresh_sidebar_after {
                            if let Some(db) = maybe_db {
                                this.refresh_database(cid, db, window, cx);
                            } else {
                                this.refresh_connection(cid, window, cx);
                            }
                        }
                    }
                    Err(err) => {
                        let err_str = err.to_string();
                        if err_str.contains("QUERY_CANCELLED") {
                            return;
                        }
                        this.record_history(conn_name, active_db, joined_sql, 0, false);
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.result_table = None;
                            tab.result_sets.clear();
                            tab.pagination = None;
                            tab.status_message = Some(locale.status_query_failed().into());
                            tab.query_state = QueryExecutionState::Error(err_str);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn execute_sql_page(
        &mut self,
        tab_id: u64,
        base_sql: String,
        override_db: Option<String>,
        page: usize,
        page_size: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.execute_sql_page_inner(
            tab_id,
            base_sql,
            override_db,
            page,
            page_size,
            false,
            None,
            window,
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn execute_sql_page_inner(
        &mut self,
        tab_id: u64,
        base_sql: String,
        override_db: Option<String>,
        page: usize,
        page_size: usize,
        bypass_safety: bool,
        refresh_sidebar_after: Option<(String, Option<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.workspace.locale;
        let Some(config) = self.workspace.active_connection().cloned() else {
            self.workspace.status_message = Some(locale.status_select_conn_first().into());
            cx.notify();
            return;
        };

        if !bypass_safety {
            match analyze_sql_risk(&base_sql, config.read_only) {
                SqlRisk::Safe => {}
                SqlRisk::WriteOnReadOnly { verb } => {
                    let msg = locale.readonly_blocked_msg(&verb);
                    if let Some(tab) = self.tab_by_id_mut(tab_id) {
                        tab.status_message = Some(msg.clone());
                    }
                    self.workspace.status_message = Some(msg);
                    cx.notify();
                    return;
                }
                risk => {
                    self.dangerous_sql_prompt = Some(DangerousSqlPrompt {
                        sql: base_sql,
                        risk,
                        page,
                        page_size,
                        tab_id,
                        override_db,
                        multi_statements: None,
                        refresh_sidebar_after,
                    });
                    cx.notify();
                    return;
                }
            }
        }

        let active_db = override_db
            .or_else(|| self.workspace.active_database.clone())
            .or_else(|| config.default_database());

        let (sql_to_run, auto_paginated) = if config.kind.supports_sql_pagination() {
            let prepared = prepare_paginated_sql(&base_sql, page, page_size);
            (prepared.sql, prepared.auto_paginated)
        } else {
            (base_sql.clone(), false)
        };

        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            if let Some(old_tx) = tab.cancel_tx.take() {
                let _ = old_tx.send(());
            }
            tab.cancel_tx = Some(cancel_tx);
            tab.selected_cell = None;
            tab.result_sets.clear();
            tab.active_result_index = 0;
            tab.result_sort = None;
            tab.result_filter.clear();
            tab.query_state = QueryExecutionState::Running;
            tab.status_message = Some(locale.status_running_sql().into());
        }
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = active_db.clone();
        let conn_name = config.name.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                tokio::select! {
                    _ = cancel_rx => Err(DbmError::Query("QUERY_CANCELLED".into())),
                    res = driver.execute_query(db_for_task.as_deref(), &sql_to_run) => res,
                }
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let locale = this.workspace.locale;
                if let Some(tab) = this.tab_by_id_mut(tab_id) {
                    tab.cancel_tx = None;
                }
                match outcome {
                    Ok(mut result) => {
                        this.record_history(
                            conn_name,
                            active_db.clone(),
                            base_sql.clone(),
                            result.elapsed_ms,
                            true,
                        );

                        let (summary, next_pagination) = if result.is_tabular() {
                            if auto_paginated {
                                let has_next_page = result.rows.len() > page_size;
                                if has_next_page {
                                    result.rows.truncate(page_size);
                                }
                                result.affected_rows = result.rows.len() as u64;
                                let summary = locale.status_paginated_summary(
                                    page,
                                    result.rows.len(),
                                    result.columns.len(),
                                    result.elapsed_ms,
                                    has_next_page,
                                );
                                let pag = Some(PaginationState {
                                    base_sql: base_sql.clone(),
                                    database: active_db.clone(),
                                    page,
                                    page_size,
                                    enabled: true,
                                    has_next_page,
                                });
                                (summary, pag)
                            } else {
                                let summary = locale.status_tabular_summary(
                                    result.rows.len(),
                                    result.columns.len(),
                                    result.elapsed_ms,
                                );
                                (summary, None)
                            }
                        } else {
                            (
                                locale.query_ok(result.affected_rows, result.elapsed_ms),
                                None,
                            )
                        };

                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.result_sets = vec![result.clone()];
                            tab.active_result_index = 0;
                            tab.pagination = next_pagination;
                            tab.status_message = Some(summary);
                            tab.query_state = QueryExecutionState::Success(result);
                        }
                        this.rebuild_tab_result_table(tab_id, window, cx);
                        if let Some((cid, maybe_db)) = refresh_sidebar_after {
                            if let Some(db) = maybe_db {
                                this.refresh_database(cid, db, window, cx);
                            } else {
                                this.refresh_connection(cid, window, cx);
                            }
                        }
                    }
                    Err(err) => {
                        let err_str = err.to_string();
                        if err_str.contains("QUERY_CANCELLED") {
                            return;
                        }
                        this.record_history(conn_name, active_db, base_sql, 0, false);
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.result_table = None;
                            tab.result_sets.clear();
                            tab.pagination = None;
                            tab.status_message = Some(locale.status_query_failed().into());
                            tab.query_state = QueryExecutionState::Error(err_str);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // --- Tier 1 & Tier 2 Productivity Methods ---

    pub(crate) fn confirm_dangerous_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.dangerous_sql_prompt.take() else {
            return;
        };
        if let Some(stmts) = prompt.multi_statements {
            self.execute_multi_sql_inner(
                prompt.tab_id,
                stmts,
                prompt.override_db,
                true,
                prompt.refresh_sidebar_after,
                window,
                cx,
            );
        } else {
            self.execute_sql_page_inner(
                prompt.tab_id,
                prompt.sql,
                prompt.override_db,
                prompt.page,
                prompt.page_size,
                true,
                prompt.refresh_sidebar_after,
                window,
                cx,
            );
        }
    }

    pub(crate) fn run_current_statement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.persist_session(cx);
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (full_sql, caret) = {
            let ed = tab.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range().end)
        };
        let Some(stmt) = statement_at_caret(&full_sql, caret) else {
            self.workspace.status_message = Some(self.workspace.locale.status_sql_empty().into());
            cx.notify();
            return;
        };
        self.workspace.completions = None;
        let page_size = self.settings.default_page_size;
        self.execute_sql_page(tab_id, stmt, None, 1, page_size, window, cx);
    }

    pub(crate) fn run_explain_sql(
        &mut self,
        analyze: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let Some(cfg) = self.workspace.active_connection().cloned() else {
            self.workspace.status_message =
                Some(self.workspace.locale.status_select_conn_first().into());
            cx.notify();
            return;
        };
        let (full_sql, caret) = {
            let ed = tab.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range().end)
        };
        let stmt = statement_at_caret(&full_sql, caret)
            .unwrap_or_else(|| full_sql.trim().to_string());
        if stmt.is_empty() {
            self.workspace.status_message = Some(self.workspace.locale.status_sql_empty().into());
            cx.notify();
            return;
        }
        let Some(explain_sql) = cfg.kind.explain_query(&stmt, analyze) else {
            return;
        };
        let page_size = self.settings.default_page_size;
        self.execute_sql_page(tab_id, explain_sql, None, 1, page_size, window, cx);
    }

    pub(crate) fn replace_all_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let find = self.find_input.read(cx).value().to_string();
        if find.is_empty() {
            return;
        }
        let replace = self.replace_input.read(cx).value().to_string();
        let Some(ed) = self.active_tab().map(|t| t.sql_editor.clone()) else {
            return;
        };
        let raw = ed.read(cx).value().to_string();
        let count = raw.matches(&find).count();
        if count == 0 {
            self.workspace.status_message = Some(if self.workspace.locale == Locale::ZhCn {
                format!("未找到匹配项：「{find}」。")
            } else {
                format!("No matches found for '{find}'.")
            });
            cx.notify();
            return;
        }
        let updated = raw.replace(&find, &replace);
        ed.update(cx, |s, cx| {
            s.set_value(updated, window, cx);
            s.focus(window, cx);
        });
        self.workspace.status_message = Some(if self.workspace.locale == Locale::ZhCn {
            format!("已替换 {count} 处匹配项。")
        } else {
            format!("Replaced {count} occurrence(s).")
        });
        cx.notify();
    }

    pub(crate) fn apply_table_server_filter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let TabKind::Table {
            conn_id,
            database,
            table,
        } = tab.kind.clone()
        else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let where_raw = self.table_where_input.read(cx).value().trim().to_string();
        let order_raw = self.table_order_input.read(cx).value().trim().to_string();
        let where_opt = (!where_raw.is_empty()).then_some(where_raw.as_str());
        let order_opt =
            (!order_raw.is_empty()).then_some((order_raw.as_str(), self.table_order_desc));
        let sql = cfg
            .kind
            .preview_query_filtered(&database, &table, where_opt, order_opt);
        if let Some(ed) = self.active_tab().map(|t| t.sql_editor.clone()) {
            ed.update(cx, |s, cx| s.set_value(sql.clone(), window, cx));
        }
        let page_size = self.settings.default_page_size;
        self.execute_sql_page(tab_id, sql, Some(database), 1, page_size, window, cx);
    }

    pub(crate) fn reset_table_server_filter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.table_where_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.table_order_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.table_order_desc = false;
        self.apply_table_server_filter(window, cx);
    }

    pub(crate) fn stage_update_selected_cell(&mut self, cx: &mut Context<Self>) {
        match self.build_update_sql_for_selected_cell(cx) {
            Ok(sql) => {
                let tab_id = self.active_tab_id;
                let count = if let Some(tab) = self.tab_by_id_mut(tab_id) {
                    tab.staged_sql.push(sql);
                    tab.staged_sql.len()
                } else {
                    0
                };
                self.workspace.status_message = Some(if self.workspace.locale == Locale::ZhCn {
                    format!("已加入暂存队列（当前共 {count} 条待提交修改）。")
                } else {
                    format!("Staged edit ({count} pending change(s)).")
                });
                cx.notify();
            }
            Err(err) => {
                self.workspace.status_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn stage_delete_selected_row(&mut self, cx: &mut Context<Self>) {
        match self.build_delete_sql_for_selected_row() {
            Ok(sql) => {
                let tab_id = self.active_tab_id;
                let count = if let Some(tab) = self.tab_by_id_mut(tab_id) {
                    tab.staged_sql.push(sql);
                    tab.staged_sql.len()
                } else {
                    0
                };
                self.workspace.status_message = Some(if self.workspace.locale == Locale::ZhCn {
                    format!("已加入暂存删除队列（当前共 {count} 条待提交修改）。")
                } else {
                    format!("Staged row delete ({count} pending change(s)).")
                });
                cx.notify();
            }
            Err(err) => {
                self.workspace.status_message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn discard_staged_changes(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.staged_sql.clear();
        }
        self.workspace.status_message = Some(if self.workspace.locale == Locale::ZhCn {
            "已清空暂存的批量修改。".into()
        } else {
            "Discarded staged changes.".into()
        });
        cx.notify();
    }

    pub(crate) fn apply_staged_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        let (stmts, db_opt) = match self.tab_by_id_mut(tab_id) {
            Some(tab) if !tab.staged_sql.is_empty() => {
                let stmts = std::mem::take(&mut tab.staged_sql);
                let db = match &tab.kind {
                    TabKind::Table { database, .. } | TabKind::Designer { database, .. } => {
                        Some(database.clone())
                    }
                    TabKind::Query => None,
                };
                (stmts, db)
            }
            _ => return,
        };
        self.execute_multi_sql_inner(tab_id, stmts, db_opt, false, None, window, cx);
    }

    pub(crate) fn export_active_json(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let prefix = tab.title.clone();
        let tab_id = tab.id;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        if !result.is_tabular() {
            return;
        }
        let msg = match export_query_result_json(&prefix, result) {
            Ok(path) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("export.json");
                if locale == Locale::ZhCn {
                    format!("已导出 JSON 到下载目录：{name}")
                } else {
                    format!("Exported JSON to Downloads: {name}")
                }
            }
            Err(err) => locale.status_export_failed(&err.to_string()),
        };
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn export_active_sql_inserts(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let prefix = tab.title.clone();
        let tab_id = tab.id;
        let kind = self
            .workspace
            .active_connection()
            .map(|c| c.kind)
            .unwrap_or(DatabaseKind::MySql);
        let table_ref = match &tab.kind {
            TabKind::Table { database, table, .. } => kind.qualified_table(database, table),
            TabKind::Query | TabKind::Designer { .. } => kind.quote_ident(&prefix),
        };
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        if !result.is_tabular() {
            return;
        }
        let msg = match export_query_result_sql_inserts(&prefix, kind, &table_ref, result) {
            Ok(path) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("export.sql");
                locale.status_exported_sql(name)
            }
            Err(err) => locale.status_export_failed(&err.to_string()),
        };
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn export_active_xlsx(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let prefix = tab.title.clone();
        let tab_id = tab.id;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        if !result.is_tabular() {
            return;
        }
        let msg = match export_query_result_xlsx(&prefix, result) {
            Ok(path) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("export.xlsx");
                if locale == Locale::ZhCn {
                    format!("已导出 Excel (.xlsx) 到下载目录：{name}")
                } else {
                    format!("Exported Excel (.xlsx) to Downloads: {name}")
                }
            }
            Err(err) => locale.status_export_failed(&err.to_string()),
        };
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn run_sql_script_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = spawn_tokio(async move {
                let output = tokio::process::Command::new("osascript")
                    .args([
                        "-e",
                        r#"POSIX path of (choose file of type {"sql", "txt"} with prompt "Run SQL script file")"#,
                    ])
                    .output()
                    .await
                    .ok()?;
                if !output.status.success() {
                    return None;
                }
                let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if path_str.is_empty() {
                    return None;
                }
                let content = std::fs::read_to_string(&path_str).ok()?;
                let name = std::path::Path::new(&path_str)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("script.sql")
                    .to_string();
                Some((name, content))
            })
            .await;

            if let Some((file_name, content)) = picked {
                let _ = this.update_in(cx, |this, window, cx| {
                    let stmts = split_sql_statements(&content);
                    if stmts.is_empty() {
                        return;
                    }
                    let tab_id = this.create_tab(
                        format!("▶ {file_name}"),
                        TabKind::Query,
                        content,
                        window,
                        cx,
                    );
                    this.active_tab_id = tab_id;
                    this.execute_multi_sql_inner(tab_id, stmts, None, false, None, window, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn import_table_data_file(
        &mut self,
        target: Option<(String, String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let resolved = target.or_else(|| {
            self.active_tab().and_then(|t| match &t.kind {
                TabKind::Table {
                    conn_id,
                    database,
                    table,
                } => Some((conn_id.clone(), database.clone(), table.clone())),
                TabKind::Query | TabKind::Designer { .. } => None,
            })
        });
        let Some((conn_id, database, table)) = resolved else {
            self.workspace.status_message = Some(if self.workspace.locale == Locale::ZhCn {
                "请先打开一张数据表，或在左侧右键点击目标表选择导入。".into()
            } else {
                "Open a table tab or right-click a table in the sidebar to import data.".into()
            });
            cx.notify();
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        self.workspace.active_connection_id = Some(conn_id);
        self.workspace.active_database = Some(database.clone());

        cx.spawn_in(window, async move |this, cx| {
            let picked = spawn_tokio(async move {
                let output = tokio::process::Command::new("osascript")
                    .args([
                        "-e",
                        r#"POSIX path of (choose file of type {"csv", "json", "txt"} with prompt "Import CSV or JSON into table")"#,
                    ])
                    .output()
                    .await
                    .ok()?;
                if !output.status.success() {
                    return None;
                }
                let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if path_str.is_empty() {
                    return None;
                }
                let content = std::fs::read_to_string(&path_str).ok()?;
                let is_json = path_str.to_ascii_lowercase().ends_with(".json");
                Some((is_json, content))
            })
            .await;

            if let Some((is_json, content)) = picked {
                let _ = this.update_in(cx, |this, window, cx| {
                    let parsed = if is_json {
                        parse_json_for_import(&content)
                    } else {
                        parse_csv_for_import(&content)
                    };
                    match parsed {
                        Ok((cols, rows)) => {
                            let qualified = cfg.kind.qualified_table(&database, &table);
                            let stmts = build_batch_insert_statements(
                                cfg.kind,
                                &qualified,
                                &cols,
                                &rows,
                                100,
                            );
                            if stmts.is_empty() {
                                this.workspace.status_message = Some("导入文件为空。".into());
                                cx.notify();
                                return;
                            }
                            let tab_id = this.active_tab_id;
                            this.execute_multi_sql_inner(
                                tab_id,
                                stmts,
                                Some(database),
                                false,
                                None,
                                window,
                                cx,
                            );
                        }
                        Err(err) => {
                            this.workspace.status_message = Some(err.to_string());
                            cx.notify();
                        }
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn open_cell_viewer_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some((row_ix, col_ix)) = tab.selected_cell else {
            return;
        };
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(col) = result.columns.get(col_ix) else {
            return;
        };
        let raw = result
            .rows
            .get(row_ix)
            .and_then(|r| r.get(col_ix))
            .map(|c| c.display_text())
            .unwrap_or_default();
        let trimmed = raw.trim();
        let initial = if (trimmed.starts_with('{') && trimmed.ends_with('}'))
            || (trimmed.starts_with('[') && trimmed.ends_with(']'))
        {
            serde_json::from_str::<serde_json::Value>(trimmed)
                .ok()
                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                .unwrap_or(raw)
        } else {
            raw
        };
        let col_name = col.name.clone();
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .default_value(initial)
        });
        self.cell_viewer_modal = Some(CellViewerModalState {
            column_name: col_name,
            row_idx: row_ix,
            col_idx: col_ix,
            editor,
            validation_msg: None,
        });
        cx.notify();
    }

    pub(crate) fn format_cell_viewer_json(
        &mut self,
        pretty: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(modal) = self.cell_viewer_modal.as_mut() else {
            return;
        };
        let raw = modal.editor.read(cx).value().to_string();
        match serde_json::from_str::<serde_json::Value>(raw.trim()) {
            Ok(val) => {
                let formatted = if pretty {
                    serde_json::to_string_pretty(&val).unwrap_or(raw)
                } else {
                    serde_json::to_string(&val).unwrap_or(raw)
                };
                modal
                    .editor
                    .update(cx, |ed, cx| ed.set_value(formatted, window, cx));
                modal.validation_msg = Some(Ok(if self.workspace.locale == Locale::ZhCn {
                    "JSON 校验通过。".into()
                } else {
                    "Valid JSON.".into()
                }));
            }
            Err(err) => {
                modal.validation_msg = Some(Err(format!("JSON 语法错误：{err}")));
            }
        }
        cx.notify();
    }

    pub(crate) fn save_cell_viewer_modal(
        &mut self,
        apply_now: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(modal) = self.cell_viewer_modal.take() else {
            return;
        };
        let new_val = modal.editor.read(cx).value().to_string();
        self.cell_edit_input
            .update(cx, |inp, cx| inp.set_value(new_val, window, cx));
        if apply_now {
            self.apply_update_selected_cell(window, cx);
        } else {
            self.stage_update_selected_cell(cx);
        }
    }
}

fn json_value_from_cell(cell: &CellValue) -> serde_json::Value {
    match cell {
        CellValue::Null => serde_json::Value::Null,
        CellValue::Bool(b) => serde_json::Value::Bool(*b),
        CellValue::Int(v) => serde_json::Value::Number((*v).into()),
        CellValue::UInt(v) => serde_json::Value::Number((*v).into()),
        CellValue::Float(v) => serde_json::Number::from_f64(*v)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        CellValue::Text(s) | CellValue::DateTime(s) => serde_json::Value::String(s.clone()),
        CellValue::Bytes(_) => serde_json::Value::String(cell.display_text()),
    }
}

fn sql_literal_from_cell(cell: &CellValue) -> String {
    match cell {
        CellValue::Null => "NULL".to_string(),
        CellValue::Bool(b) => {
            if *b {
                "TRUE".to_string()
            } else {
                "FALSE".to_string()
            }
        }
        CellValue::Int(v) => v.to_string(),
        CellValue::UInt(v) => v.to_string(),
        CellValue::Float(v) => v.to_string(),
        CellValue::Text(s) | CellValue::DateTime(s) => format!("'{}'", s.replace('\'', "''")),
        CellValue::Bytes(_) => format!("'{}'", cell.display_text().replace('\'', "''")),
    }
}

pub(crate) fn sql_literal_from_input(raw: &str, original: Option<&CellValue>) -> String {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("NULL") {
        return "NULL".to_string();
    }
    if matches!(
        original,
        Some(CellValue::Int(_) | CellValue::UInt(_) | CellValue::Float(_))
    ) && trimmed.parse::<f64>().is_ok()
    {
        return trimmed.to_string();
    }
    if matches!(original, Some(CellValue::Bool(_)))
        && (trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("false"))
    {
        return trimmed.to_ascii_uppercase();
    }
    format!("'{}'", raw.replace('\'', "''"))
}
