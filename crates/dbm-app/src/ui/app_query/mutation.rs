use super::*;

impl DbmApp {
    /// Build a `WHERE` clause using the table's real primary key columns (including composite PKs),
    /// falling back to column 0 only if the table has no declared primary key.
    pub(super) fn build_where_clause_for_row(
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
}
