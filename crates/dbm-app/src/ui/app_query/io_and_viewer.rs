use super::*;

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
                locale.tf("status_exported_json", &[("name", name)])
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
                locale.tf("status_exported_xlsx", &[("name", name)])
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
                let path = crate::services::file_dialog::pick_file(
                    "Run SQL script file",
                    &["sql", "txt"],
                )
                .await?;
                let content = std::fs::read_to_string(&path).ok()?;
                let name = path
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
                    this.activate_tab(tab_id, false, window, cx);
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
            self.workspace.status_message =
                Some(self.workspace.locale.t("status_open_table_to_import"));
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
                let path = crate::services::file_dialog::pick_file(
                    "Import CSV or JSON into table",
                    &["csv", "json", "txt"],
                )
                .await?;
                let content = std::fs::read_to_string(&path).ok()?;
                let is_json = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"));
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
                                this.workspace.status_message =
                                    Some(this.workspace.locale.t("status_import_empty"));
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
                modal.validation_msg = Some(Ok(self.workspace.locale.t("status_valid_json")));
            }
            Err(err) => {
                let err_s = err.to_string();
                modal.validation_msg = Some(Err(
                    self.workspace.locale.tf("err_json_syntax", &[("err", &err_s)]),
                ));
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
