use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static NEXT_QUERY_ID: AtomicU64 = AtomicU64::new(1);

use dbm_core::{
    CellValue, DEFAULT_PAGE_SIZE, DatabaseKind, DbmError, QueryResult, SqlRisk, analyze_sql_risk,
    build_batch_insert_statements, export_query_result_csv, export_query_result_json,
    export_query_result_sql_inserts, export_query_result_xlsx, format_sql, parse_csv_for_import,
    parse_json_for_import, prepare_paginated_sql, split_sql_statements, statement_at_caret,
};
use gpui_kit::component::input::EditorState;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::runtime::spawn_tokio;
use crate::state::{PaginationState, QueryExecutionState};
use crate::ui::app_view::{
    DbmApp, QueryTab, ResultContextMenu, ResultDragMode, ResultSelectionMode, TabKind,
    ctx_menu_item,
};
use crate::ui::modals::{CellViewerModalState, DangerousSqlPrompt};

mod copy;
mod execution;
mod io_and_viewer;
mod mutation;
mod selection;

impl DbmApp {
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

    pub(super) fn tab_visual_order(&self, tab: &QueryTab, cx: &App) -> (Vec<usize>, Vec<usize>) {
        if let Some(tbl) = &tab.result_table {
            let table = tbl.read(cx);
            (
                table.delegate().visual_row_indices(),
                table.delegate().visual_col_order(),
            )
        } else if let QueryExecutionState::Success(res) = &tab.query_state {
            ((0..res.rows.len()).collect(), (0..res.columns.len()).collect())
        } else {
            (Vec::new(), Vec::new())
        }
    }

    pub(super) fn set_copy_status(&mut self, tab_id: u64, msg: String, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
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
