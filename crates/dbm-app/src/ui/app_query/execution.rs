use std::collections::HashMap;

use dbm_core::{extract_sql_params, substitute_sql_params};
use gpui_kit::component::input::InputState;

use super::*;
use crate::ui::modals::SqlParamPromptState;

impl DbmApp {
    pub(crate) fn run_editor_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.persist_session(cx);
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (full_sql, sel_range) = {
            let ed = self.sql_editor.read(cx);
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
            let params = extract_sql_params(&sql);
            if !params.is_empty() {
                self.open_sql_param_prompt(tab_id, sql, params, true, window, cx);
                return;
            }
            let stmts = split_sql_statements(&sql);
            if stmts.len() > 1 {
                self.execute_multi_sql(tab_id, stmts, window, cx);
                return;
            }
        }

        let page_size = self.settings.default_page_size;
        self.execute_sql_page(tab_id, sql, None, 1, page_size, window, cx);
    }

    pub(crate) fn open_sql_param_prompt(
        &mut self,
        tab_id: u64,
        sql: String,
        param_names: Vec<String>,
        allow_multi: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fields: Vec<(String, Entity<InputState>)> = param_names
            .into_iter()
            .map(|name| {
                let placeholder = format!(":{name}");
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
                (name, input)
            })
            .collect();
        if let Some((_, first)) = fields.first() {
            first.update(cx, |inp, cx| inp.focus(window, cx));
        }
        self.sql_param_prompt = Some(SqlParamPromptState {
            sql,
            tab_id,
            allow_multi,
            params: fields,
        });
        cx.notify();
    }

    pub(crate) fn submit_sql_param_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.sql_param_prompt.take() else {
            return;
        };
        let mut values = HashMap::with_capacity(prompt.params.len());
        for (name, input) in &prompt.params {
            values.insert(name.clone(), input.read(cx).value().to_string());
        }
        let resolved_sql = substitute_sql_params(&prompt.sql, &values);
        if prompt.allow_multi {
            let stmts = split_sql_statements(&resolved_sql);
            if stmts.len() > 1 {
                self.execute_multi_sql(prompt.tab_id, stmts, window, cx);
                return;
            }
        }
        let page_size = self.settings.default_page_size;
        self.execute_sql_page(prompt.tab_id, resolved_sql, None, 1, page_size, window, cx);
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
            tab.selected_cell_range = None;
            tab.selected_rows.clear();
            tab.selected_cols.clear();
            tab.row_selection_anchor = None;
            tab.col_selection_anchor = None;
            tab.result_selection_mode = ResultSelectionMode::None;
            tab.result_sets.clear();
            tab.active_result_index = 0;
            tab.result_sort = None;
            tab.result_filter.clear();
            tab.pagination = None;
            tab.query_state = QueryExecutionState::Running;
            tab.query_started_at = Some(std::time::Instant::now());
            tab.status_message = Some(locale.status_running_sql().into());
        }
        self.start_query_timer_tick(tab_id, window, cx);
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = active_db.clone();
        let conn_name = config.name.clone();

        let query_id = NEXT_QUERY_ID.fetch_add(1, Ordering::Relaxed);
        let driver_for_cancel = driver.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_in_cancel = cancelled.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let total = statements.len();
                let mut results = Vec::with_capacity(total);
                for (idx, stmt) in statements.into_iter().enumerate() {
                    let res = tokio::select! {
                        _ = async {
                            let _ = (&mut cancel_rx).await;
                            cancelled_in_cancel.store(true, Ordering::Relaxed);
                            let _ = driver_for_cancel.cancel_query(query_id).await;
                        } => {
                            return Err(DbmError::Query("QUERY_CANCELLED".into()));
                        }
                        out = driver.execute_query_with_id(db_for_task.as_deref(), &stmt, query_id) => {
                            if cancelled.load(Ordering::Relaxed) {
                                return Err(DbmError::Query("QUERY_CANCELLED".into()));
                            }
                            out.map_err(|e| DbmError::Query(format!("[#{}/{}] {e}", idx + 1, total)))?
                        }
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
                    tab.query_started_at = None;
                }
                match outcome {
                    Ok(results) => {
                        let total_ms: u128 = results.iter().map(|r| r.elapsed_ms).sum();
                        this.record_history(conn_name, active_db, joined_sql, total_ms, true);
                        let results: Vec<Arc<QueryResult>> =
                            results.into_iter().map(Arc::new).collect();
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
            tab.selected_cell_range = None;
            tab.selected_rows.clear();
            tab.selected_cols.clear();
            tab.row_selection_anchor = None;
            tab.col_selection_anchor = None;
            tab.result_selection_mode = ResultSelectionMode::None;
            tab.result_sets.clear();
            tab.active_result_index = 0;
            tab.result_sort = None;
            tab.result_filter.clear();
            tab.query_state = QueryExecutionState::Running;
            tab.query_started_at = Some(std::time::Instant::now());
            tab.status_message = Some(locale.status_running_sql().into());
        }
        self.start_query_timer_tick(tab_id, window, cx);
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&config);
        let db_for_task = active_db.clone();
        let conn_name = config.name.clone();
        let query_id = NEXT_QUERY_ID.fetch_add(1, Ordering::Relaxed);
        let driver_for_cancel = driver.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_in_cancel = cancelled.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let res = tokio::select! {
                    _ = async {
                        let _ = cancel_rx.await;
                        cancelled_in_cancel.store(true, Ordering::Relaxed);
                        let _ = driver_for_cancel.cancel_query(query_id).await;
                    } => Err(DbmError::Query("QUERY_CANCELLED".into())),
                    res = driver.execute_query_with_id(db_for_task.as_deref(), &sql_to_run, query_id) => res,
                };
                if cancelled.load(Ordering::Relaxed) {
                    Err(DbmError::Query("QUERY_CANCELLED".into()))
                } else {
                    res
                }
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let locale = this.workspace.locale;
                if let Some(tab) = this.tab_by_id_mut(tab_id) {
                    tab.cancel_tx = None;
                    tab.query_started_at = None;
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

                        result.rows.shrink_to_fit();
                        let result = Arc::new(result);
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.result_sets = vec![Arc::clone(&result)];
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

    fn start_query_timer_tick(
        &self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                spawn_tokio(async {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await
                })
                .await;
                let keep_going = this
                    .update_in(cx, |this, _, cx| {
                        let still_running = this.tabs.iter().any(|t| {
                            t.id == tab_id && matches!(t.query_state, QueryExecutionState::Running)
                        });
                        if still_running {
                            cx.notify();
                        }
                        still_running
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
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
            let ed = self.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range().end)
        };
        let Some(stmt) = statement_at_caret(&full_sql, caret) else {
            self.workspace.status_message = Some(self.workspace.locale.status_sql_empty().into());
            cx.notify();
            return;
        };
        self.workspace.completions = None;
        let is_redis = self
            .workspace
            .active_connection()
            .is_some_and(|c| c.kind == DatabaseKind::Redis);
        if !is_redis {
            let params = extract_sql_params(&stmt);
            if !params.is_empty() {
                self.open_sql_param_prompt(tab_id, stmt, params, false, window, cx);
                return;
            }
        }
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
        let (full_sql, sel_range) = {
            let ed = self.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range())
        };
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
        let stmt = selected_fragment
            .or_else(|| statement_at_caret(&full_sql, sel_range.end))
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
        if self.active_tab().is_none() {
            return;
        }
        let ed = self.sql_editor.clone();
        let raw = ed.read(cx).value().to_string();
        let count = raw.matches(&find).count();
        if count == 0 {
            self.workspace.status_message = Some(
                self.workspace.locale.tf("find_no_matches", &[("find", &find)]),
            );
            cx.notify();
            return;
        }
        let updated = raw.replace(&find, &replace);
        ed.update(cx, |s, cx| {
            s.set_value(updated, window, cx);
            s.focus(window, cx);
        });
        let c_s = count.to_string();
        self.workspace.status_message = Some(
            self.workspace.locale.tf("find_replaced_count", &[("count", &c_s)]),
        );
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
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.sql_text = sql.clone();
            tab.sql_cursor = 0;
        }
        self.syncing_sql_editor = true;
        self.sql_editor.update(cx, |s, cx| s.set_value(sql.clone(), window, cx));
        self.syncing_sql_editor = false;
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
}
