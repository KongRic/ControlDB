use super::*;

impl DbmApp {
    pub(crate) fn copy_active_result_selection(
        &mut self,
        with_headers: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let mode = tab.result_selection_mode;
        let has_cols = !tab.selected_cols.is_empty();
        let has_rows = !tab.selected_rows.is_empty();
        let has_cell = tab.selected_cell.is_some();
        let has_multi_cell_range = tab
            .selected_cell_range
            .is_some_and(|((r1, c1), (r2, c2))| r1 != r2 || c1 != c2);

        match mode {
            ResultSelectionMode::Columns if has_cols => {
                self.copy_selected_columns_data(with_headers, cx)
            }
            ResultSelectionMode::Cell if has_multi_cell_range => {
                self.copy_selected_cell_range_tsv(with_headers, cx)
            }
            ResultSelectionMode::Cell if has_cell => {
                self.copy_selected_cell_with_header(with_headers, cx)
            }
            ResultSelectionMode::Rows if has_rows => {
                self.copy_selected_rows_tsv(with_headers, cx)
            }
            _ => {
                if has_cols {
                    self.copy_selected_columns_data(with_headers, cx)
                } else if has_rows {
                    self.copy_selected_rows_tsv(with_headers, cx)
                } else if has_multi_cell_range {
                    self.copy_selected_cell_range_tsv(with_headers, cx)
                } else if has_cell {
                    self.copy_selected_cell_with_header(with_headers, cx)
                } else {
                    false
                }
            }
        }
    }

    pub(crate) fn copy_selected_cell_range_tsv(
        &mut self,
        with_headers: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let tab_id = tab.id;
        let Some(((r1, c1), (r2, c2))) = tab.selected_cell_range else {
            return false;
        };
        let (r_min, r_max) = (r1.min(r2), r1.max(r2));
        let (c_min, c_max) = (c1.min(c2), c1.max(c2));
        if r_min == r_max && c_min == c_max {
            return false;
        }

        let (visual_rows, visual_cols) = self.tab_visual_order(tab, cx);
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return false;
        };

        let target_cols: Vec<usize> = (c_min..=c_max)
            .filter_map(|vc| visual_cols.get(vc).copied())
            .collect();
        let target_rows: Vec<usize> = (r_min..=r_max)
            .filter_map(|vr| visual_rows.get(vr).copied())
            .collect();
        if target_cols.is_empty() || target_rows.is_empty() {
            return false;
        }

        let mut lines = Vec::with_capacity(target_rows.len() + usize::from(with_headers));
        if with_headers {
            let hdr: Vec<&str> = target_cols
                .iter()
                .filter_map(|&c| result.columns.get(c).map(|col| col.name.as_str()))
                .collect();
            lines.push(hdr.join("\t"));
        }
        for &r_ix in &target_rows {
            if let Some(row) = result.rows.get(r_ix) {
                let cells: Vec<String> = target_cols
                    .iter()
                    .map(|&c| {
                        row.get(c)
                            .map(|cell| cell.display_text())
                            .unwrap_or_default()
                    })
                    .collect();
                lines.push(cells.join("\t"));
            }
        }

        let r_cnt = target_rows.len();
        let c_cnt = target_cols.len();
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
        let r_s = r_cnt.to_string();
        let c_s = c_cnt.to_string();
        let key = if with_headers { "copy_cells_with_headers" } else { "copy_cells_plain" };
        let msg = self.workspace.locale.tf(key, &[("rows", &r_s), ("cols", &c_s)]);
        self.set_copy_status(tab_id, msg, cx);
        true
    }

    pub(crate) fn copy_single_column_name(&mut self, orig_col: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(col) = result.columns.get(orig_col) else {
            return;
        };
        let name = col.name.clone();
        cx.write_to_clipboard(ClipboardItem::new_string(name.clone()));
        let msg = self.workspace.locale.tf("copy_col_name_one", &[("name", &name)]);
        self.set_copy_status(tab_id, msg, cx);
    }

    pub(crate) fn copy_selected_column_names(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (_, visual_cols) = self.tab_visual_order(tab, cx);
        let selected_cols = tab.selected_cols.clone();
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let names: Vec<&str> = visual_cols
            .iter()
            .filter(|c| selected_cols.contains(c))
            .filter_map(|&c| result.columns.get(c).map(|col| col.name.as_str()))
            .collect();
        if names.is_empty() {
            return;
        }
        let text = names.join("\t");
        let count = names.len();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let c_s = count.to_string();
        let msg = self.workspace.locale.tf("copy_col_names_many", &[("count", &c_s)]);
        self.set_copy_status(tab_id, msg, cx);
    }

    pub(crate) fn copy_single_column_data(
        &mut self,
        orig_col: usize,
        with_headers: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (visual_rows, _) = self.tab_visual_order(tab, cx);
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(col) = result.columns.get(orig_col) else {
            return;
        };
        let col_name = col.name.clone();
        let mut lines = Vec::with_capacity(visual_rows.len() + usize::from(with_headers));
        if with_headers {
            lines.push(col_name.clone());
        }
        for r_ix in &visual_rows {
            let val = result
                .rows
                .get(*r_ix)
                .and_then(|r| r.get(orig_col))
                .map(|c| c.display_text())
                .unwrap_or_default();
            lines.push(val);
        }
        let row_count = visual_rows.len();
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
        let r_s = row_count.to_string();
        let msg = self.workspace.locale.tf("copy_col_rows", &[("col", &col_name), ("rows", &r_s)]);
        self.set_copy_status(tab_id, msg, cx);
    }

    pub(crate) fn copy_selected_columns_data(
        &mut self,
        with_headers: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let tab_id = tab.id;
        let (visual_rows, visual_cols) = self.tab_visual_order(tab, cx);
        let selected_cols = tab.selected_cols.clone();
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return false;
        };
        let ordered_cols: Vec<usize> = visual_cols
            .into_iter()
            .filter(|c| selected_cols.contains(c))
            .collect();
        if ordered_cols.is_empty() {
            return false;
        }

        let mut lines = Vec::with_capacity(visual_rows.len() + 1);
        if with_headers || visual_rows.is_empty() {
            let hdr: Vec<&str> = ordered_cols
                .iter()
                .filter_map(|&c| result.columns.get(c).map(|col| col.name.as_str()))
                .collect();
            lines.push(hdr.join("\t"));
        }
        for &r_ix in &visual_rows {
            if let Some(row) = result.rows.get(r_ix) {
                let cells: Vec<String> = ordered_cols
                    .iter()
                    .map(|&c| {
                        row.get(c)
                            .map(|cell| cell.display_text())
                            .unwrap_or_default()
                    })
                    .collect();
                lines.push(cells.join("\t"));
            }
        }

        let col_count = ordered_cols.len();
        let row_count = visual_rows.len();
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
        let c_s = col_count.to_string();
        let r_s = row_count.to_string();
        let msg = self.workspace.locale.tf("copy_cols_rows", &[("cols", &c_s), ("rows", &r_s)]);
        self.set_copy_status(tab_id, msg, cx);
        true
    }

    pub(crate) fn copy_selected_rows_tsv(
        &mut self,
        with_headers: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let tab_id = tab.id;
        let (visual_rows, visual_cols) = self.tab_visual_order(tab, cx);
        let mut target_rows: HashSet<usize> = tab.selected_rows.clone();
        if target_rows.is_empty()
            && let Some((r, _)) = tab.selected_cell
        {
            target_rows.insert(r);
        }
        if target_rows.is_empty() {
            return false;
        }

        let QueryExecutionState::Success(result) = &tab.query_state else {
            return false;
        };
        let ordered_rows: Vec<usize> = visual_rows
            .into_iter()
            .filter(|r| target_rows.contains(r))
            .collect();
        if ordered_rows.is_empty() {
            return false;
        }

        let mut lines = Vec::with_capacity(ordered_rows.len() + usize::from(with_headers));
        if with_headers {
            let hdr: Vec<&str> = visual_cols
                .iter()
                .filter_map(|&c| result.columns.get(c).map(|col| col.name.as_str()))
                .collect();
            lines.push(hdr.join("\t"));
        }
        for &r_ix in &ordered_rows {
            if let Some(row) = result.rows.get(r_ix) {
                let cells: Vec<String> = visual_cols
                    .iter()
                    .map(|&c| {
                        row.get(c)
                            .map(|cell| cell.display_text())
                            .unwrap_or_default()
                    })
                    .collect();
                lines.push(cells.join("\t"));
            }
        }

        let row_count = ordered_rows.len();
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
        let r_s = row_count.to_string();
        let key = if with_headers { "copy_rows_with_headers" } else { "copy_rows_plain" };
        let msg = self.workspace.locale.tf(key, &[("rows", &r_s)]);
        self.set_copy_status(tab_id, msg, cx);
        true
    }

    pub(crate) fn copy_selected_cell(&mut self, cx: &mut Context<Self>) {
        self.copy_selected_cell_with_header(false, cx);
    }

    pub(crate) fn copy_selected_cell_with_header(
        &mut self,
        with_header: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let tab_id = tab.id;
        let Some((row_ix, col_ix)) = tab.selected_cell else {
            return false;
        };
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return false;
        };
        let Some(cell) = result.rows.get(row_ix).and_then(|r| r.get(col_ix)) else {
            return false;
        };

        let text = if with_header {
            if let Some(col) = result.columns.get(col_ix) {
                format!("{}\n{}", col.name, cell.display_text())
            } else {
                cell.display_text()
            }
        } else {
            cell.display_text()
        };

        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.set_copy_status(tab_id, locale.status_copied().to_string(), cx);
        true
    }

    pub(crate) fn copy_selected_row_json(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (visual_rows, visual_cols) = self.tab_visual_order(tab, cx);
        let mut target_rows = tab.selected_rows.clone();
        if target_rows.is_empty()
            && let Some((r, _)) = tab.selected_cell
        {
            target_rows.insert(r);
        }
        if target_rows.is_empty() {
            return;
        }
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let ordered_rows: Vec<usize> = visual_rows
            .into_iter()
            .filter(|r| target_rows.contains(r))
            .collect();
        if ordered_rows.is_empty() {
            return;
        }

        let build_obj = |row_ix: usize| -> Option<serde_json::Value> {
            let row = result.rows.get(row_ix)?;
            let mut map = serde_json::Map::new();
            for &c in &visual_cols {
                if let Some(col) = result.columns.get(c) {
                    let val = row
                        .get(c)
                        .map(json_value_from_cell)
                        .unwrap_or(serde_json::Value::Null);
                    map.insert(col.name.clone(), val);
                }
            }
            Some(serde_json::Value::Object(map))
        };

        let json_val = if ordered_rows.len() == 1 {
            let Some(obj) = build_obj(ordered_rows[0]) else {
                return;
            };
            obj
        } else {
            serde_json::Value::Array(ordered_rows.into_iter().filter_map(build_obj).collect())
        };

        if let Ok(pretty) = serde_json::to_string_pretty(&json_val) {
            cx.write_to_clipboard(ClipboardItem::new_string(pretty));
            self.set_copy_status(tab_id, locale.status_copied().to_string(), cx);
        }
    }

    pub(crate) fn copy_selected_row_insert(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (visual_rows, visual_cols) = self.tab_visual_order(tab, cx);
        let mut target_rows = tab.selected_rows.clone();
        if target_rows.is_empty()
            && let Some((r, _)) = tab.selected_cell
        {
            target_rows.insert(r);
        }
        if target_rows.is_empty() {
            return;
        }
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let ordered_rows: Vec<usize> = visual_rows
            .into_iter()
            .filter(|r| target_rows.contains(r))
            .collect();
        if ordered_rows.is_empty() {
            return;
        }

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

        let cols: Vec<String> = visual_cols
            .iter()
            .filter_map(|&c| result.columns.get(c).map(|col| kind.quote_ident(&col.name)))
            .collect();

        let mut stmts = Vec::with_capacity(ordered_rows.len());
        for row_ix in ordered_rows {
            if let Some(row) = result.rows.get(row_ix) {
                let vals: Vec<String> = visual_cols
                    .iter()
                    .map(|&c| {
                        row.get(c)
                            .map(sql_literal_from_cell)
                            .unwrap_or_else(|| "NULL".to_string())
                    })
                    .collect();
                stmts.push(format!(
                    "INSERT INTO {table_ref} ({}) VALUES ({});",
                    cols.join(", "),
                    vals.join(", ")
                ));
            }
        }

        cx.write_to_clipboard(ClipboardItem::new_string(stmts.join("\n")));
        self.set_copy_status(tab_id, locale.status_copied().to_string(), cx);
    }

    pub(crate) fn copy_cell_where_clause(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        cx: &mut Context<Self>,
    ) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(col) = result.columns.get(col_ix) else {
            return;
        };
        let Some(cell) = result.rows.get(row_ix).and_then(|r| r.get(col_ix)) else {
            return;
        };
        let kind = self
            .workspace
            .active_connection()
            .map(|c| c.kind)
            .unwrap_or(DatabaseKind::MySql);
        let col_ident = kind.quote_ident(&col.name);
        let lit = sql_literal_from_cell(cell);
        let clause = if lit == "NULL" {
            format!("{col_ident} IS NULL")
        } else {
            format!("{col_ident} = {lit}")
        };
        let col_name = col.name.clone();
        cx.write_to_clipboard(ClipboardItem::new_string(clause));
        let msg = locale.tf("status_copy_where", &[("col", &col_name)]);
        self.set_copy_status(tab_id, msg, cx);
    }

    pub(crate) fn copy_column_in_list(&mut self, orig_col: usize, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let (visual_rows, _) = self.tab_visual_order(tab, cx);
        let selected_rows = tab.selected_rows.clone();
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return;
        };
        let Some(col) = result.columns.get(orig_col) else {
            return;
        };
        let kind = self
            .workspace
            .active_connection()
            .map(|c| c.kind)
            .unwrap_or(DatabaseKind::MySql);
        let col_ident = kind.quote_ident(&col.name);
        let col_name = col.name.clone();

        let target_rows: Vec<usize> = if !selected_rows.is_empty() {
            visual_rows
                .into_iter()
                .filter(|r| selected_rows.contains(r))
                .collect()
        } else {
            visual_rows
        };

        let mut seen = HashSet::new();
        let mut vals = Vec::new();
        for r_ix in target_rows {
            if let Some(cell) = result.rows.get(r_ix).and_then(|r| r.get(orig_col)) {
                let lit = sql_literal_from_cell(cell);
                if lit != "NULL" && seen.insert(lit.clone()) {
                    vals.push(lit);
                }
            }
        }
        if vals.is_empty() {
            return;
        }
        let count_s = vals.len().to_string();
        let clause = format!("{col_ident} IN ({})", vals.join(", "));
        cx.write_to_clipboard(ClipboardItem::new_string(clause));
        let msg = locale.tf("status_copy_in_list", &[("col", &col_name), ("count", &count_s)]);
        self.set_copy_status(tab_id, msg, cx);
    }
}
