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

    pub(crate) fn save_active_sql_editor_to_tab(&mut self, cx: &App) {
        let active_id = self.active_tab_id;
        let (text, cursor) = {
            let ed = self.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range().end)
        };
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == active_id) {
            tab.sql_text = text;
            tab.sql_cursor = cursor;
        }
    }

    pub(crate) fn load_sql_editor_from_tab(
        &mut self,
        tab_id: u64,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((sql_text, sql_cursor)) = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| (t.sql_text.clone(), t.sql_cursor))
        else {
            return;
        };
        let clamped = sql_cursor.min(sql_text.len());
        let cursor = if sql_text.is_char_boundary(clamped) {
            clamped
        } else {
            sql_text.len()
        };
        self.syncing_sql_editor = true;
        self.sql_editor.update(cx, |ed, cx| {
            ed.set_value(sql_text, window, cx);
            ed.set_selected_range_with_direction(cursor..cursor, false, cx);
            if focus {
                ed.focus(window, cx);
            }
        });
        self.syncing_sql_editor = false;
        self.workspace.completions = None;
    }

    pub(crate) fn activate_tab(
        &mut self,
        tab_id: u64,
        focus_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab_id != tab_id && self.active_tab_id != 0 {
            self.save_active_sql_editor_to_tab(cx);
        }
        self.active_tab_id = tab_id;
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        self.load_sql_editor_from_tab(tab_id, focus_editor, window, cx);
        self.sync_workspace_context_from_active_tab();
    }

    pub(crate) fn create_tab(
        &mut self,
        title: String,
        kind: TabKind,
        initial_sql: String,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> u64 {
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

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
            sql_text: initial_sql,
            sql_cursor: 0,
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
            query_started_at: None,
            sql_undo_stack: Vec::new(),
            sql_redo_stack: Vec::new(),
            pagination: None,
            staged_sql: Vec::new(),
            designer: None,
            status_message: None,
            cancel_tx: None,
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
        self.activate_tab(tab_id, true, window, cx);
        self.set_active_tab_context(conn_id, database);
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn select_tab(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tab_id != tab_id && self.tabs.iter().any(|t| t.id == tab_id) {
            self.activate_tab(tab_id, false, window, cx);
            let filter_to_sync = self
                .active_tab()
                .map(|t| t.result_filter.clone())
                .unwrap_or_default();
            self.result_filter_input
                .update(cx, |inp, cx| inp.set_value(filter_to_sync, window, cx));
            self.persist_session(cx);
            cx.notify();
        }
    }

    pub(crate) fn close_tab(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let was_active = self.active_tab_id == tab_id;
        let mut removed = self.tabs.remove(pos);
        if let Some(tx) = removed.cancel_tx.take() {
            let _ = tx.send(());
        }
        self.toolbar_dropdown = None;
        self.workspace.completions = None;

        if self.tabs.is_empty() {
            self.query_tab_counter = 1;
            let title = self.workspace.locale.query_tab_title(self.query_tab_counter);
            let new_id = self.create_tab(title, TabKind::Query, String::new(), window, cx);
            self.active_tab_id = new_id;
            self.load_sql_editor_from_tab(new_id, true, window, cx);
        } else if was_active {
            let next_idx = pos.min(self.tabs.len() - 1);
            let next_id = self.tabs[next_idx].id;
            self.active_tab_id = next_id;
            self.load_sql_editor_from_tab(next_id, false, window, cx);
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

    pub(crate) fn close_other_tabs(
        &mut self,
        keep_tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tabs.iter().any(|t| t.id == keep_tab_id) {
            return;
        }
        self.save_active_sql_editor_to_tab(cx);
        let mut kept = Vec::new();
        for mut tab in self.tabs.drain(..) {
            if tab.id == keep_tab_id {
                kept.push(tab);
            } else if let Some(tx) = tab.cancel_tx.take() {
                let _ = tx.send(());
            }
        }
        self.tabs = kept;
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        self.active_tab_id = keep_tab_id;
        self.load_sql_editor_from_tab(keep_tab_id, false, window, cx);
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

    pub(crate) fn close_tabs_to_left(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        if pos == 0 {
            return;
        }
        let active_was_removed = self.tabs[..pos].iter().any(|t| t.id == self.active_tab_id);
        if !active_was_removed {
            self.save_active_sql_editor_to_tab(cx);
        }
        for mut removed in self.tabs.drain(..pos) {
            if let Some(tx) = removed.cancel_tx.take() {
                let _ = tx.send(());
            }
        }
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        if active_was_removed {
            self.active_tab_id = tab_id;
            self.load_sql_editor_from_tab(tab_id, false, window, cx);
            self.sync_workspace_context_from_active_tab();
            let filter_to_sync = self
                .active_tab()
                .map(|t| t.result_filter.clone())
                .unwrap_or_default();
            self.result_filter_input
                .update(cx, |inp, cx| inp.set_value(filter_to_sync, window, cx));
        }
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn close_tabs_to_right(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        if pos + 1 >= self.tabs.len() {
            return;
        }
        let active_was_removed = self.tabs[pos + 1..]
            .iter()
            .any(|t| t.id == self.active_tab_id);
        if !active_was_removed {
            self.save_active_sql_editor_to_tab(cx);
        }
        for mut removed in self.tabs.drain(pos + 1..) {
            if let Some(tx) = removed.cancel_tx.take() {
                let _ = tx.send(());
            }
        }
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        if active_was_removed {
            self.active_tab_id = tab_id;
            self.load_sql_editor_from_tab(tab_id, false, window, cx);
            self.sync_workspace_context_from_active_tab();
            let filter_to_sync = self
                .active_tab()
                .map(|t| t.result_filter.clone())
                .unwrap_or_default();
            self.result_filter_input
                .update(cx, |inp, cx| inp.set_value(filter_to_sync, window, cx));
        }
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn close_all_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for mut removed in self.tabs.drain(..) {
            if let Some(tx) = removed.cancel_tx.take() {
                let _ = tx.send(());
            }
        }
        self.toolbar_dropdown = None;
        self.workspace.completions = None;
        self.query_tab_counter = 1;
        let title = self.workspace.locale.query_tab_title(self.query_tab_counter);
        let new_id = self.create_tab(title, TabKind::Query, String::new(), window, cx);
        self.active_tab_id = new_id;
        self.load_sql_editor_from_tab(new_id, true, window, cx);
        self.sync_workspace_context_from_active_tab();
        self.result_filter_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn open_tab_context_menu(
        &mut self,
        tab_id: u64,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_context_menu = None;
        self.result_context_menu = None;
        self.toolbar_dropdown = None;
        self.open_top_menu = None;
        self.tab_context_menu = Some(TabContextMenu { tab_id, position });
        cx.notify();
    }

    pub(crate) fn close_tab_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.tab_context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn render_tab_context_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.tab_context_menu.clone()?;
        let pos = self.tabs.iter().position(|t| t.id == menu.tab_id)?;
        let tab = &self.tabs[pos];
        let tab_id = tab.id;
        let tab_title = tab.title.clone();
        let is_query_tab = matches!(tab.kind, TabKind::Query);
        let can_bookmark = !matches!(tab.kind, TabKind::Designer { .. });
        let has_others = self.tabs.len() > 1;
        let has_left = pos > 0;
        let has_right = pos + 1 < self.tabs.len();
        let locale = self.workspace.locale;

        let card = div()
            .id("tab-context-menu-card")
            .absolute()
            .left(menu.position.x)
            .top(menu.position.y)
            .w(px(200.))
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
            })
            .child(ctx_menu_item(
                "tab-ctx-rename",
                locale.t("tab_ctx_rename"),
                false,
                cx,
                cx.listener(move |this, _, window, cx| {
                    this.tab_context_menu = None;
                    let locale = this.workspace.locale;
                    this.open_simple_prompt(
                        SimplePromptKind::RenameTab { tab_id },
                        locale.t("tab_ctx_rename"),
                        locale.t("prompt_rename_tab"),
                        tab_title.clone(),
                        window,
                        cx,
                    );
                }),
            ))
            .when(is_query_tab, |el| {
                el.child(ctx_menu_item(
                    "tab-ctx-save-sql",
                    locale.t("tab_ctx_save_sql"),
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.tab_context_menu = None;
                        if this.active_tab_id != tab_id {
                            this.select_tab(tab_id, window, cx);
                        }
                        this.export_active_sql(cx);
                    }),
                ))
            })
            .when(can_bookmark, |el| {
                el.child(ctx_menu_item(
                    "tab-ctx-bookmark",
                    locale.t("tab_ctx_bookmark"),
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.tab_context_menu = None;
                        if this.active_tab_id != tab_id {
                            this.select_tab(tab_id, window, cx);
                        }
                        this.bookmark_current_tab(cx);
                    }),
                ))
            })
            .child(div().my_1().h(px(1.)).bg(cx.theme().border))
            .child(ctx_menu_item(
                "tab-ctx-close",
                locale.t("tab_ctx_close"),
                false,
                cx,
                cx.listener(move |this, _, window, cx| {
                    this.tab_context_menu = None;
                    this.close_tab(tab_id, window, cx);
                }),
            ))
            .when(has_others, |el| {
                el.child(ctx_menu_item(
                    "tab-ctx-close-others",
                    locale.t("tab_ctx_close_others"),
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.tab_context_menu = None;
                        this.close_other_tabs(tab_id, window, cx);
                    }),
                ))
            })
            .when(has_left, |el| {
                el.child(ctx_menu_item(
                    "tab-ctx-close-left",
                    locale.t("tab_ctx_close_left"),
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.tab_context_menu = None;
                        this.close_tabs_to_left(tab_id, window, cx);
                    }),
                ))
            })
            .when(has_right, |el| {
                el.child(ctx_menu_item(
                    "tab-ctx-close-right",
                    locale.t("tab_ctx_close_right"),
                    false,
                    cx,
                    cx.listener(move |this, _, window, cx| {
                        this.tab_context_menu = None;
                        this.close_tabs_to_right(tab_id, window, cx);
                    }),
                ))
            })
            .child(ctx_menu_item(
                "tab-ctx-close-all",
                locale.t("tab_ctx_close_all"),
                true,
                cx,
                cx.listener(|this, _, window, cx| {
                    this.tab_context_menu = None;
                    this.close_all_tabs(window, cx);
                }),
            ));

        Some(
            div()
                .id("tab-context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.close_tab_context_menu(cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.close_tab_context_menu(cx);
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    pub(crate) fn cancel_active_query(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let tab_id = self.active_tab_id;
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            if let Some(tx) = tab.cancel_tx.take() {
                let _ = tx.send(());
            }
            tab.query_state = QueryExecutionState::Idle;
            tab.query_started_at = None;
            let msg = locale.status_cancelled().to_string();
            tab.status_message = Some(msg.clone());
            self.workspace.status_message = Some(msg);
        }
        cx.notify();
    }

    pub(crate) fn jump_to_editor_line(
        &mut self,
        line_one_based: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target_line = line_one_based.saturating_sub(1);
        self.sql_editor.update(cx, |ed, cx| {
            let text = ed.value().to_string();
            let mut byte_offset = 0usize;
            for (idx, line) in text.split('\n').enumerate() {
                if idx == target_line {
                    break;
                }
                byte_offset = (byte_offset + line.len() + 1).min(text.len());
            }
            let line_end = text[byte_offset..]
                .find('\n')
                .map(|i| byte_offset + i)
                .unwrap_or(text.len());
            let range = if byte_offset <= line_end
                && text.is_char_boundary(byte_offset)
                && text.is_char_boundary(line_end)
            {
                byte_offset..line_end
            } else {
                let clamped = byte_offset.min(text.len());
                clamped..clamped
            };
            ed.set_selected_range_with_direction(range, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn select_explain_table_row(
        &mut self,
        row_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab_id = self.active_tab_id;
        let visual_row = self
            .active_tab()
            .and_then(|t| {
                let (visual_rows, _) = self.tab_visual_order(t, cx);
                visual_rows.iter().position(|&r| r == row_index)
            });
        if let Some(vr) = visual_row {
            self.select_result_row_with_modifiers(tab_id, vr, row_index, false, false, window, cx);
        }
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
                    .update_rows_in_place(Arc::clone(&res), &filter, sort, col_tooltips.clone())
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
            res,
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
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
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

                    if this.active_tab().is_some() {
                        let state = this.sql_editor.read(cx);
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
