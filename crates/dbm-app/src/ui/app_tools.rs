use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use dbm_core::{
    DatabaseKind, DbmError, TableDesignSpec, TableDumpOptions, TableOptionsDef,
    build_batch_insert_statements, build_table_dump_sql_with_options, diff_table_specs_ddl,
    foreign_keys_sql, infer_er_relations, kill_session_sql, list_routines_sql, list_triggers_sql,
    list_views_sql, parse_foreign_keys_result, parse_table_columns_result,
    parse_table_indexes_result, processlist_sql, split_sql_statements, table_columns_detail_sql,
    table_indexes_sql,
};
use gpui_kit::component::input::InputState;
use gpui_kit::*;

use crate::runtime::spawn_tokio;
use crate::services::file_dialog;
use crate::state::QueryExecutionState;
use crate::ui::app_view::{DbmApp, InlineAddRowState, TabKind};
use crate::ui::dump_modal::{DumpContentMode, DumpOutputMode, DumpSqlModalState};
use crate::ui::modals::{SimplePromptKind, SimplePromptState};
use crate::ui::table_designer::{
    DesignerColumnRow, DesignerIndexRow, DesignerOptionsState, DesignerSubTab, TableDesignerMode,
    TableDesignerState,
};
use crate::ui::tools_modals::{ErDiagramState, ProcesslistState, QuickSearchTarget};

impl DbmApp {
    pub(crate) fn open_table_designer(
        &mut self,
        conn_id: String,
        database: String,
        existing_table: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let locale = self.workspace.locale;
        let (mode, table_default, tab_title, columns) = match existing_table {
            None => (
                TableDesignerMode::CreateTable,
                "new_table".to_string(),
                locale.tf("td_tab_new_table", &[("db", database.as_str())]),
                vec![
                    DesignerColumnRow::new(
                        "id",
                        if cfg.kind == DatabaseKind::Sqlite { "INTEGER" } else { "BIGINT" },
                        "",
                        "",
                        false,
                        true,
                        true,
                        "",
                        "主键 ID",
                        window,
                        cx,
                    ),
                    DesignerColumnRow::new(
                        "name",
                        "VARCHAR",
                        "255",
                        "",
                        false,
                        false,
                        false,
                        "''",
                        "名称",
                        window,
                        cx,
                    ),
                    DesignerColumnRow::new(
                        "created_at",
                        if matches!(cfg.kind, DatabaseKind::PostgreSql | DatabaseKind::Hologres) {
                            "TIMESTAMPTZ"
                        } else {
                            "DATETIME"
                        },
                        "",
                        "",
                        false,
                        false,
                        false,
                        "CURRENT_TIMESTAMP",
                        "创建时间",
                        window,
                        cx,
                    ),
                ],
            ),
            Some(tbl) => (
                TableDesignerMode::AddColumn,
                tbl.clone(),
                locale.tf("td_tab_add_col", &[("table", tbl.as_str())]),
                vec![DesignerColumnRow::new(
                    "new_column",
                    "VARCHAR",
                    "255",
                    "",
                    true,
                    false,
                    false,
                    "",
                    "",
                    window,
                    cx,
                )],
            ),
        };
        let table_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("table_name")
                .default_value(table_default)
        });
        let options = DesignerOptionsState::new(cfg.kind, window, cx);
        let designer_state = TableDesignerState {
            conn_id: conn_id.clone(),
            database: database.clone(),
            kind: cfg.kind,
            mode,
            original_spec: None,
            active_subtab: DesignerSubTab::Fields,
            selected_field_idx: 0,
            selected_index_idx: 0,
            selected_fk_idx: 0,
            table_name_input,
            columns,
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
            options,
        };
        let tab_id = self.create_tab(
            tab_title,
            TabKind::Designer {
                conn_id: conn_id.clone(),
                database: database.clone(),
                mode,
            },
            String::new(),
            window,
            cx,
        );
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.designer = Some(designer_state);
        }
        self.workspace.active_connection_id = Some(conn_id);
        self.workspace.active_database = Some(database);
        self.activate_tab(tab_id, false, window, cx);
        cx.notify();
    }

    pub(crate) fn load_sql_into_new_query_tab(
        &mut self,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.query_tab_counter += 1;
        let title = self.workspace.locale.query_tab_title(self.query_tab_counter);
        let tab_id = self.create_tab(title, TabKind::Query, sql, window, cx);
        self.activate_tab(tab_id, true, window, cx);
        cx.notify();
    }

    pub(crate) fn execute_active_designer_ddl(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab_id = self.active_tab_id;
        let Some((ddl, conn_id, database)) = self
            .active_tab()
            .and_then(|t| t.designer.as_ref())
            .map(|d| (d.preview_ddl(cx), d.conn_id.clone(), d.database.clone()))
        else {
            return;
        };
        if ddl.trim_start().starts_with("--") {
            self.workspace.status_message = Some(ddl);
            cx.notify();
            return;
        }
        self.workspace.active_connection_id = Some(conn_id.clone());
        self.workspace.active_database = Some(database.clone());
        let stmts = split_sql_statements(&ddl);
        if stmts.len() > 1 {
            self.execute_multi_sql_inner(
                tab_id,
                stmts,
                Some(database.clone()),
                false,
                Some((conn_id, Some(database))),
                window,
                cx,
            );
        } else {
            self.execute_sql_page_inner(
                tab_id,
                ddl,
                Some(database.clone()),
                1,
                self.settings.default_page_size,
                false,
                Some((conn_id, Some(database))),
                window,
                cx,
            );
        }
    }

    pub(crate) fn open_simple_prompt(
        &mut self,
        kind: SimplePromptKind,
        title: String,
        field_label: String,
        default_val: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(default_val));
        input.update(cx, |inp, cx| inp.focus(window, cx));
        self.simple_prompt = Some(SimplePromptState {
            kind,
            title,
            field_label,
            input,
        });
        cx.notify();
    }

    pub(crate) fn submit_simple_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.simple_prompt.take() else {
            return;
        };
        let val = prompt.input.read(cx).value().trim().to_string();
        if val.is_empty() {
            cx.notify();
            return;
        }
        let tab_id = self.active_tab_id;
        let page_size = self.settings.default_page_size;
        match prompt.kind {
            SimplePromptKind::CreateDatabase { conn_id } => {
                let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
                    return;
                };
                let Some(sql) = cfg.kind.create_database_sql(&val) else {
                    return;
                };
                self.workspace.active_connection_id = Some(conn_id.clone());
                self.execute_sql_page_inner(
                    tab_id,
                    sql,
                    None,
                    1,
                    page_size,
                    false,
                    Some((conn_id, None)),
                    window,
                    cx,
                );
            }
            SimplePromptKind::RenameTable {
                conn_id,
                database,
                old_table,
            } => {
                let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
                    return;
                };
                let Some(sql) = cfg.kind.rename_table_sql(&database, &old_table, &val) else {
                    return;
                };
                self.workspace.active_connection_id = Some(conn_id.clone());
                self.workspace.active_database = Some(database.clone());
                self.execute_sql_page_inner(
                    tab_id,
                    sql,
                    Some(database.clone()),
                    1,
                    page_size,
                    false,
                    Some((conn_id, Some(database))),
                    window,
                    cx,
                );
            }
            SimplePromptKind::DuplicateTable {
                conn_id,
                database,
                source_table,
                with_data,
            } => {
                let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
                    return;
                };
                let Some(sql) = cfg
                    .kind
                    .duplicate_table_sql(&database, &source_table, &val, with_data)
                else {
                    return;
                };
                self.workspace.active_connection_id = Some(conn_id.clone());
                self.workspace.active_database = Some(database.clone());
                self.execute_sql_page_inner(
                    tab_id,
                    sql,
                    Some(database.clone()),
                    1,
                    page_size,
                    false,
                    Some((conn_id, Some(database))),
                    window,
                    cx,
                );
            }
            SimplePromptKind::RenameTab { tab_id: target_id } => {
                if let Some(tab) = self.tab_by_id_mut(target_id) {
                    tab.title = val;
                }
                self.persist_session(cx);
                cx.notify();
            }
        }
    }

    pub(crate) fn run_table_destructive_ddl(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        is_truncate: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let sql_opt = if is_truncate {
            cfg.kind.truncate_table_sql(&database, &table)
        } else {
            cfg.kind.drop_table_sql(&database, &table)
        };
        let Some(sql) = sql_opt else {
            return;
        };
        self.workspace.active_connection_id = Some(conn_id.clone());
        self.workspace.active_database = Some(database.clone());
        let tab_id = self.active_tab_id;
        self.execute_sql_page_inner(
            tab_id,
            sql,
            Some(database.clone()),
            1,
            self.settings.default_page_size,
            false,
            Some((conn_id, Some(database))),
            window,
            cx,
        );
    }

    pub(crate) fn generate_table_sql_template(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        kind_op: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        self.workspace.active_connection_id = Some(conn_id.clone());
        self.workspace.active_database = Some(database.clone());
        let qualified = cfg.kind.qualified_table(&database, &table);
        let cols: Vec<String> = self
            .workspace
            .columns_by_db
            .get(&(conn_id, database))
            .and_then(|m| m.get(&table))
            .map(|cs| cs.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default();
        let sql = match kind_op {
            "SELECT" => {
                if cols.is_empty() {
                    format!("SELECT *\nFROM {qualified}\nLIMIT 100;")
                } else {
                    let col_list = cols
                        .iter()
                        .map(|c| format!("    {}", cfg.kind.quote_ident(c)))
                        .collect::<Vec<_>>()
                        .join(",\n");
                    format!("SELECT\n{col_list}\nFROM {qualified}\nLIMIT 100;")
                }
            }
            "INSERT" => {
                if cols.is_empty() {
                    format!("INSERT INTO {qualified} (col1, col2)\nVALUES ('val1', 'val2');")
                } else {
                    let c_list = cols
                        .iter()
                        .map(|c| cfg.kind.quote_ident(c))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let v_list = cols
                        .iter()
                        .map(|c| format!("'<{c}>'"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("INSERT INTO {qualified} ({c_list})\nVALUES ({v_list});")
                }
            }
            "UPDATE" => {
                let set_col = cols
                    .get(1)
                    .or_else(|| cols.first())
                    .map(|c| cfg.kind.quote_ident(c))
                    .unwrap_or_else(|| cfg.kind.quote_ident("col1"));
                let pk_col = cols
                    .first()
                    .map(|c| cfg.kind.quote_ident(c))
                    .unwrap_or_else(|| cfg.kind.quote_ident("id"));
                format!("UPDATE {qualified}\nSET {set_col} = '<new_value>'\nWHERE {pk_col} = '<id>';")
            }
            _ => {
                let pk_col = cols
                    .first()
                    .map(|c| cfg.kind.quote_ident(c))
                    .unwrap_or_else(|| cfg.kind.quote_ident("id"));
                format!("DELETE FROM {qualified}\nWHERE {pk_col} = '<id>';")
            }
        };
        let title = format!("{kind_op} · {table}");
        let tab_id = self.create_tab(title, TabKind::Query, sql, window, cx);
        self.activate_tab(tab_id, true, window, cx);
        cx.notify();
    }

    // =========================================================================
    // Feature 1: Design Existing Table (ALTER TABLE)
    // =========================================================================

    pub(crate) fn open_alter_table_designer(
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
        let Some(cols_sql) = table_columns_detail_sql(cfg.kind, &database, &table) else {
            return;
        };
        let idx_sql = table_indexes_sql(cfg.kind, &database, &table);
        let locale = self.workspace.locale;
        let tab_title = locale.tf("td_tab_design_table", &[("table", table.as_str())]);
        let table_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("table_name")
                .default_value(table.clone())
        });
        let options = DesignerOptionsState::new(cfg.kind, window, cx);
        let designer_state = TableDesignerState {
            conn_id: conn_id.clone(),
            database: database.clone(),
            kind: cfg.kind,
            mode: TableDesignerMode::AlterTable,
            original_spec: None,
            active_subtab: DesignerSubTab::Fields,
            selected_field_idx: 0,
            selected_index_idx: 0,
            selected_fk_idx: 0,
            table_name_input,
            columns: Vec::new(),
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
            options,
        };
        let tab_id = self.create_tab(
            tab_title,
            TabKind::Designer {
                conn_id: conn_id.clone(),
                database: database.clone(),
                mode: TableDesignerMode::AlterTable,
            },
            String::new(),
            window,
            cx,
        );
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.designer = Some(designer_state);
            tab.status_message = Some(locale.tf("td_status_loading", &[("table", table.as_str())]));
        }
        self.workspace.active_connection_id = Some(conn_id);
        self.workspace.active_database = Some(database.clone());
        self.activate_tab(tab_id, false, window, cx);
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&cfg);
        let kind = cfg.kind;
        let db_task = database.clone();
        let tbl_task = table.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let cols_res = driver.execute_query(Some(db_task.as_str()), &cols_sql).await?;
                let col_defs = parse_table_columns_result(kind, &cols_res);
                let idx_defs = if let Some(isql) = idx_sql {
                    driver
                        .execute_query(Some(db_task.as_str()), &isql)
                        .await
                        .map(|r| parse_table_indexes_result(kind, &r))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                Ok::<_, DbmError>((col_defs, idx_defs))
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                match outcome {
                    Ok((col_defs, idx_defs)) => {
                        let col_rows: Vec<DesignerColumnRow> = col_defs
                            .iter()
                            .map(|d| DesignerColumnRow::from_def(d, window, cx))
                            .collect();
                        let idx_rows: Vec<DesignerIndexRow> = idx_defs
                            .iter()
                            .map(|d| DesignerIndexRow::from_def(d, window, cx))
                            .collect();
                        let orig_opts = this
                            .tabs
                            .iter()
                            .find(|t| t.id == tab_id)
                            .and_then(|t| t.designer.as_ref())
                            .map(|d| d.options.to_def(cx))
                            .unwrap_or_default();
                        let orig_spec = TableDesignSpec {
                            table_name: tbl_task.clone(),
                            columns: col_defs,
                            indexes: idx_defs,
                            foreign_keys: Vec::new(),
                            options: orig_opts,
                        };
                        let locale = this.workspace.locale;
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            if let Some(d) = tab.designer.as_mut() {
                                d.columns = col_rows;
                                d.indexes = idx_rows;
                                d.original_spec = Some(orig_spec);
                            }
                            tab.status_message = Some(locale.tf("td_status_loaded", &[("table", tbl_task.as_str())]));
                        }
                    }
                    Err(err) => {
                        let err_s = err.to_string();
                        let msg = this.workspace.locale.tf("td_status_load_failed", &[("err", err_s.as_str())]);
                        if let Some(tab) = this.tab_by_id_mut(tab_id) {
                            tab.status_message = Some(msg);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // =========================================================================
    // Feature 2: Sidebar Object Tree (Table Columns + Views/Routines/Triggers)
    // =========================================================================

    pub(crate) fn toggle_table_columns(
        &mut self,
        conn_id: String,
        database: String,
        table: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = (conn_id.clone(), database.clone(), table);
        if !self.workspace.expanded_tables.remove(&key) {
            self.workspace.expanded_tables.insert(key);
            let db_key = (conn_id.clone(), database.clone());
            if !self.workspace.columns_by_db.contains_key(&db_key)
                && !self.workspace.loading_columns.contains(&db_key)
                && let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned()
            {
                self.workspace.loading_columns.insert(db_key.clone());
                let driver = self.driver_pool.get_or_connect(&cfg);
                let db_task = database;
                cx.spawn_in(window, async move |this, cx| {
                    let outcome = spawn_tokio(async move {
                        driver.list_database_columns(&db_task).await
                    })
                    .await;
                    let _ = this.update_in(cx, |this, _, cx| {
                        this.workspace.loading_columns.remove(&db_key);
                        if let Ok(cols) = outcome {
                            this.workspace.columns_by_db.insert(db_key, cols);
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_db_object_folder(
        &mut self,
        conn_id: String,
        database: String,
        folder_key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tuple = (conn_id.clone(), database.clone(), folder_key.clone());
        if self.workspace.expanded_db_folders.remove(&tuple) {
            cx.notify();
            return;
        }
        self.workspace.expanded_db_folders.insert(tuple);
        let db_key = (conn_id.clone(), database.clone());
        let already_loaded = match folder_key.as_str() {
            "views" => self.workspace.views_by_db.contains_key(&db_key),
            "routines" => self.workspace.routines_by_db.contains_key(&db_key),
            "triggers" => self.workspace.triggers_by_db.contains_key(&db_key),
            _ => true,
        };
        if already_loaded {
            cx.notify();
            return;
        }
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            cx.notify();
            return;
        };
        let sql_opt = match folder_key.as_str() {
            "views" => list_views_sql(cfg.kind, &database),
            "routines" => list_routines_sql(cfg.kind, &database),
            "triggers" => list_triggers_sql(cfg.kind, &database),
            _ => None,
        };
        let Some(sql) = sql_opt else {
            cx.notify();
            return;
        };
        let driver = self.driver_pool.get_or_connect(&cfg);
        let db_task = database;
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                driver.execute_query(Some(db_task.as_str()), &sql).await
            })
            .await;
            let _ = this.update_in(cx, |this, _, cx| {
                let names: Vec<String> = match outcome {
                    Ok(res) => res
                        .rows
                        .into_iter()
                        .filter_map(|r| r.first().map(|c| c.display_text()))
                        .filter(|s| !s.is_empty())
                        .collect(),
                    Err(_) => Vec::new(),
                };
                match folder_key.as_str() {
                    "views" => {
                        this.workspace.views_by_db.insert(db_key, names);
                    }
                    "routines" => {
                        this.workspace.routines_by_db.insert(db_key, names);
                    }
                    "triggers" => {
                        this.workspace.triggers_by_db.insert(db_key, names);
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // =========================================================================
    // Feature 3: Inline Cell Double-Click Edit, Set NULL & Inline Add Row
    // =========================================================================

    pub(crate) fn focus_cell_inline_edit(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab_id == tab_id {
            self.cell_edit_input
                .update(cx, |inp, cx| inp.focus(window, cx));
            cx.notify();
        }
    }

    pub(crate) fn set_selected_cell_null(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cell_edit_input
            .update(cx, |inp, cx| inp.set_value("NULL", window, cx));
        self.stage_update_selected_cell(cx);
    }

    pub(crate) fn toggle_inline_add_row(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.inline_add_row.is_some() {
            self.inline_add_row = None;
            cx.notify();
            return;
        }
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
        let mut col_names: Vec<String> = match &tab.query_state {
            QueryExecutionState::Success(res) if !res.columns.is_empty() => {
                res.columns.iter().map(|c| c.name.clone()).collect()
            }
            _ => Vec::new(),
        };
        if col_names.is_empty()
            && let Some(cols) = self
                .workspace
                .columns_by_db
                .get(&(conn_id, database))
                .and_then(|m| m.get(&table))
        {
            col_names = cols.iter().map(|c| c.name.clone()).collect();
        }
        if col_names.is_empty() {
            self.insert_row_template(window, cx);
            return;
        }
        let fields = col_names
            .into_iter()
            .take(24)
            .map(|cname| {
                let ph = cname.clone();
                let inp = cx.new(|cx| InputState::new(window, cx).placeholder(ph));
                (cname, inp)
            })
            .collect();
        self.inline_add_row = Some(InlineAddRowState { fields });
        cx.notify();
    }

    pub(crate) fn submit_inline_add_row(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(add_row) = self.inline_add_row.take() else {
            return;
        };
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

        let mut cols_sql = Vec::new();
        let mut vals_sql = Vec::new();
        for (cname, inp) in add_row.fields {
            let raw = inp.read(cx).value().to_string();
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            cols_sql.push(cfg.kind.quote_ident(&cname));
            if trimmed.eq_ignore_ascii_case("NULL") {
                vals_sql.push("NULL".to_string());
            } else {
                vals_sql.push(format!("'{}'", raw.replace('\'', "''")));
            }
        }
        if cols_sql.is_empty() {
            self.workspace.status_message = Some(self.workspace.locale.t("err_inline_insert_empty"));
            cx.notify();
            return;
        }
        let qualified = cfg.kind.qualified_table(&database, &table);
        let sql = format!(
            "INSERT INTO {qualified} ({}) VALUES ({});",
            cols_sql.join(", "),
            vals_sql.join(", ")
        );
        self.execute_table_mutation_and_refresh(sql, "插入失败", window, cx);
    }

    // =========================================================================
    // Feature 4: Interactive Dump SQL Modal (Path / Tables / Single vs Per-Table)
    // =========================================================================

    pub(crate) fn open_dump_sql_modal(
        &mut self,
        conn_id: String,
        database: String,
        initial_table: Option<String>,
        content_mode: DumpContentMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        let locale = self.workspace.locale;
        let cached_tables = self
            .workspace
            .tables_by_db
            .get(&(conn_id.clone(), database.clone()))
            .cloned()
            .unwrap_or_default();
        let need_fetch = cached_tables.is_empty();

        let mut tables = cached_tables;
        let mut selected_tables: HashSet<String> = HashSet::new();
        if let Some(ref tbl) = initial_table {
            if !tables.contains(tbl) {
                tables.push(tbl.clone());
            }
            selected_tables.insert(tbl.clone());
        } else {
            for t in &tables {
                selected_tables.insert(t.clone());
            }
        }

        let default_stem = match &initial_table {
            Some(tbl) => format!("{}_{}", sanitize_filename(&database), sanitize_filename(tbl)),
            None => sanitize_filename(&database),
        };
        let default_path = file_dialog::default_downloads_dir()
            .join(format!("{default_stem}.sql"))
            .to_string_lossy()
            .to_string();

        let filter_ph = locale.t("dump_modal_filter_ph");
        let row_limit_ph = locale.t("dump_modal_row_limit_ph");
        let table_filter_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(filter_ph)
                .clean_on_escape()
        });
        let output_path_input = cx.new(|cx| {
            InputState::new(window, cx).default_value(default_path)
        });
        let row_limit_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(row_limit_ph)
                .default_value("0".to_string())
        });

        self.dump_sql_modal = Some(DumpSqlModalState {
            conn_id: conn_id.clone(),
            conn_name: cfg.name.clone(),
            database: database.clone(),
            kind: cfg.kind,
            content_mode,
            output_mode: DumpOutputMode::SingleFile,
            include_drop_table: true,
            tables,
            selected_tables,
            loading_tables: need_fetch,
            table_filter_input,
            output_path_input,
            row_limit_input,
            picking_path: false,
            running: false,
            progress_text: None,
            error: None,
        });
        cx.notify();

        if need_fetch {
            let driver = self.driver_pool.get_or_connect(&cfg);
            let db_task = database.clone();
            let conn_id_task = conn_id.clone();
            let initial_tbl_task = initial_table;
            cx.spawn(async move |this, cx| {
                let outcome = spawn_tokio(async move { driver.list_tables(&db_task).await }).await;
                let _ = this.update(cx, |this, cx| {
                    match outcome {
                        Ok(fetched) => {
                            this.workspace
                                .tables_by_db
                                .insert((conn_id_task.clone(), database.clone()), fetched.clone());
                            if let Some(m) = this.dump_sql_modal.as_mut()
                                && m.conn_id == conn_id_task
                                && m.database == database
                            {
                                m.loading_tables = false;
                                m.tables = fetched.clone();
                                if let Some(ref tbl) = initial_tbl_task {
                                    m.selected_tables.clear();
                                    m.selected_tables.insert(tbl.clone());
                                } else {
                                    m.selected_tables = fetched.into_iter().collect();
                                }
                            }
                        }
                        Err(err) => {
                            if let Some(m) = this.dump_sql_modal.as_mut() {
                                m.loading_tables = false;
                                m.error = Some(err.to_string());
                            }
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub(crate) fn switch_dump_output_mode(
        &mut self,
        mode: DumpOutputMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((cur_mode, path_input, db)) = self
            .dump_sql_modal
            .as_ref()
            .map(|m| (m.output_mode, m.output_path_input.clone(), m.database.clone()))
        else {
            return;
        };
        if cur_mode == mode {
            return;
        }
        let cur_path = path_input.read(cx).value().trim().to_string();
        let next_path = match mode {
            DumpOutputMode::OneFilePerTable => {
                if let Some(stripped) = cur_path.strip_suffix(".sql") {
                    stripped.to_string()
                } else if cur_path.is_empty() {
                    file_dialog::default_downloads_dir()
                        .join(sanitize_filename(&db))
                        .to_string_lossy()
                        .to_string()
                } else {
                    cur_path
                }
            }
            DumpOutputMode::SingleFile => {
                if cur_path.is_empty() {
                    file_dialog::default_downloads_dir()
                        .join(format!("{}.sql", sanitize_filename(&db)))
                        .to_string_lossy()
                        .to_string()
                } else if cur_path.ends_with(".sql") {
                    cur_path
                } else {
                    format!("{}.sql", cur_path.trim_end_matches(['/', '\\']))
                }
            }
        };
        if let Some(m) = self.dump_sql_modal.as_mut() {
            m.output_mode = mode;
        }
        path_input.update(cx, |inp, cx| inp.set_value(next_path, window, cx));
        cx.notify();
    }

    pub(crate) fn browse_dump_output_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((mode, path_input, db, already_picking)) = self
            .dump_sql_modal
            .as_ref()
            .map(|m| (
                m.output_mode,
                m.output_path_input.clone(),
                m.database.clone(),
                m.picking_path,
            ))
        else {
            return;
        };
        if already_picking {
            return;
        }
        if let Some(m) = self.dump_sql_modal.as_mut() {
            m.picking_path = true;
        }
        cx.notify();

        let locale = self.workspace.locale;
        let cur_val = path_input.read(cx).value().trim().to_string();
        let default_name = PathBuf::from(&cur_val)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("{}.sql", sanitize_filename(&db)));
        let prompt = match mode {
            DumpOutputMode::SingleFile => locale.t("dump_modal_pick_file_prompt"),
            DumpOutputMode::OneFilePerTable => locale.t("dump_modal_pick_folder_prompt"),
        };

        cx.spawn_in(window, async move |this, cx| {
            let chosen = spawn_tokio(async move {
                match mode {
                    DumpOutputMode::SingleFile => file_dialog::pick_save_file(&prompt, &default_name).await,
                    DumpOutputMode::OneFilePerTable => file_dialog::pick_folder(&prompt).await,
                }
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(m) = this.dump_sql_modal.as_mut() {
                    m.picking_path = false;
                    if let Some(mut path) = chosen {
                        if mode == DumpOutputMode::SingleFile && path.extension().is_none() {
                            path.set_extension("sql");
                        }
                        let path_str = path.to_string_lossy().to_string();
                        m.output_path_input
                            .update(cx, |inp, cx| inp.set_value(path_str, window, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn execute_dump_sql_modal(&mut self, cx: &mut Context<Self>) {
        let Some((conn_id, database, kind, content_mode, output_mode, include_drop, selected_tables, path_str, row_limit_str)) = self
            .dump_sql_modal
            .as_ref()
            .map(|m| {
                let mut ordered: Vec<String> = m
                    .tables
                    .iter()
                    .filter(|t| m.selected_tables.contains(*t))
                    .cloned()
                    .collect();
                if ordered.is_empty() {
                    ordered = m.selected_tables.iter().cloned().collect();
                    ordered.sort();
                }
                (
                    m.conn_id.clone(),
                    m.database.clone(),
                    m.kind,
                    m.content_mode,
                    m.output_mode,
                    m.include_drop_table,
                    ordered,
                    m.output_path_input.read(cx).value().trim().to_string(),
                    m.row_limit_input.read(cx).value().trim().to_string(),
                )
            })
        else {
            return;
        };

        let locale = self.workspace.locale;
        if selected_tables.is_empty() {
            if let Some(m) = self.dump_sql_modal.as_mut() {
                m.error = Some(locale.t("dump_modal_err_no_tables"));
            }
            cx.notify();
            return;
        }
        if path_str.is_empty() {
            if let Some(m) = self.dump_sql_modal.as_mut() {
                m.error = Some(locale.t("dump_modal_err_no_path"));
            }
            cx.notify();
            return;
        }
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };

        let row_limit: Option<usize> = row_limit_str
            .parse::<usize>()
            .ok()
            .filter(|&n| n > 0);
        let dump_opts = TableDumpOptions {
            include_structure: content_mode.include_structure(),
            include_data: content_mode.include_data(),
            include_drop_table: include_drop && content_mode.include_structure(),
            batch_size: 200,
        };

        let total_count = selected_tables.len();
        let total_s = total_count.to_string();
        if let Some(m) = self.dump_sql_modal.as_mut() {
            m.running = true;
            m.error = None;
            m.progress_text = Some(locale.tf(
                "dump_modal_progress",
                &[("count", total_s.as_str()), ("db", database.as_str())],
            ));
        }
        self.workspace.status_message = Some(locale.tf("dump_db_start", &[("db", database.as_str())]));
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&cfg);
        let db_task = database.clone();
        let mut dest_path = PathBuf::from(&path_str);
        if output_mode == DumpOutputMode::SingleFile && dest_path.extension().is_none() {
            dest_path.set_extension("sql");
        }
        let dest_for_task = dest_path.clone();

        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move {
                match output_mode {
                    DumpOutputMode::SingleFile => {
                        if let Some(parent) = dest_for_task.parent()
                            && !parent.as_os_str().is_empty()
                        {
                            std::fs::create_dir_all(parent).map_err(|e| {
                                DbmError::Storage(format!("Failed to create directory: {e}"))
                            })?;
                        }
                        let mut sql = format!(
                            "-- ControlDB SQL Dump\n-- Database: {db_task} ({} tables)\n\n",
                            selected_tables.len()
                        );
                        for tbl in &selected_tables {
                            let ddl = if dump_opts.include_structure {
                                fetch_single_table_ddl(&driver, kind, &db_task, tbl).await
                            } else {
                                None
                            };
                            let data_res = if dump_opts.include_data {
                                let qualified = kind.qualified_table(&db_task, tbl);
                                let q = match row_limit {
                                    Some(lim) => format!("SELECT * FROM {qualified} LIMIT {lim};"),
                                    None => format!("SELECT * FROM {qualified};"),
                                };
                                driver.execute_query(Some(db_task.as_str()), &q).await.ok()
                            } else {
                                None
                            };
                            sql.push_str(&build_table_dump_sql_with_options(
                                kind,
                                &db_task,
                                tbl,
                                ddl.as_deref(),
                                data_res.as_ref(),
                                dump_opts,
                            ));
                        }
                        std::fs::write(&dest_for_task, sql)
                            .map_err(|e| DbmError::Storage(format!("Failed to write file: {e}")))?;
                        Ok::<_, DbmError>((dest_for_task, selected_tables.len()))
                    }
                    DumpOutputMode::OneFilePerTable => {
                        std::fs::create_dir_all(&dest_for_task).map_err(|e| {
                            DbmError::Storage(format!("Failed to create directory: {e}"))
                        })?;
                        for tbl in &selected_tables {
                            let ddl = if dump_opts.include_structure {
                                fetch_single_table_ddl(&driver, kind, &db_task, tbl).await
                            } else {
                                None
                            };
                            let data_res = if dump_opts.include_data {
                                let qualified = kind.qualified_table(&db_task, tbl);
                                let q = match row_limit {
                                    Some(lim) => format!("SELECT * FROM {qualified} LIMIT {lim};"),
                                    None => format!("SELECT * FROM {qualified};"),
                                };
                                driver.execute_query(Some(db_task.as_str()), &q).await.ok()
                            } else {
                                None
                            };
                            let mut sql = format!(
                                "-- ControlDB SQL Dump\n-- Database: {db_task}\n-- Table: {tbl}\n\n"
                            );
                            sql.push_str(&build_table_dump_sql_with_options(
                                kind,
                                &db_task,
                                tbl,
                                ddl.as_deref(),
                                data_res.as_ref(),
                                dump_opts,
                            ));
                            let file_path = dest_for_task
                                .join(format!("{}.sql", sanitize_filename(tbl)));
                            std::fs::write(&file_path, sql).map_err(|e| {
                                DbmError::Storage(format!("Failed to write {}: {e}", file_path.display()))
                            })?;
                        }
                        Ok::<_, DbmError>((dest_for_task, selected_tables.len()))
                    }
                }
            })
            .await;

            let _ = this.update(cx, |this, cx| {
                let locale = this.workspace.locale;
                match outcome {
                    Ok((saved_path, count)) => {
                        let count_s = count.to_string();
                        let path_disp = saved_path.to_string_lossy().to_string();
                        let msg = match output_mode {
                            DumpOutputMode::SingleFile => locale.tf(
                                "dump_modal_done_single",
                                &[("count", count_s.as_str()), ("path", path_disp.as_str())],
                            ),
                            DumpOutputMode::OneFilePerTable => locale.tf(
                                "dump_modal_done_per_table",
                                &[("count", count_s.as_str()), ("path", path_disp.as_str())],
                            ),
                        };
                        this.dump_sql_modal = None;
                        this.workspace.status_message = Some(msg);
                    }
                    Err(err) => {
                        let err_s = err.to_string();
                        if let Some(m) = this.dump_sql_modal.as_mut() {
                            m.running = false;
                            m.progress_text = None;
                            m.error = Some(err_s.clone());
                        }
                        this.workspace.status_message =
                            Some(locale.tf("dump_failed", &[("err", err_s.as_str())]));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // =========================================================================
    // Feature 5: Global Quick Search (⌘K)
    // =========================================================================

    pub(crate) fn open_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_search_visible = !self.quick_search_visible;
        if self.quick_search_visible {
            self.quick_search_input.update(cx, |inp, cx| {
                inp.set_value("", window, cx);
                inp.focus(window, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn execute_quick_search_target(
        &mut self,
        target: QuickSearchTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            QuickSearchTarget::Table {
                conn_id,
                database,
                table,
            } => {
                self.preview_table(conn_id, database, table, window, cx);
            }
            QuickSearchTarget::Database { conn_id, database } => {
                self.toggle_database(conn_id, database, window, cx);
            }
            QuickSearchTarget::Connection { conn_id } => {
                self.toggle_connection(conn_id, window, cx);
            }
            QuickSearchTarget::Bookmark(idx) => {
                self.open_bookmark(idx, window, cx);
            }
            QuickSearchTarget::Snippet(sql) | QuickSearchTarget::HistorySql(sql) => {
                self.load_sql_into_new_query_tab(sql, window, cx);
            }
            QuickSearchTarget::Action(act) => match act {
                "processlist" => self.open_processlist(None, cx),
                "schema_diff" => self.open_schema_diff(window, cx),
                "data_transfer" => self.open_data_transfer(window, cx),
                "er_diagram" => self.open_er_diagram(None, cx),
                "redis_explorer" => self.open_redis_explorer(None, cx),
                "new_query" => self.new_query_tab(window, cx),
                _ => {}
            },
        }
    }

    // =========================================================================
    // Feature 6: Session Monitor / Processlist
    // =========================================================================

    pub(crate) fn open_processlist(
        &mut self,
        conn_id_opt: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let cid = conn_id_opt.or_else(|| self.workspace.active_connection_id.clone());
        let Some(cfg) = cid
            .as_deref()
            .and_then(|id| self.workspace.connection_by_id(id))
            .cloned()
        else {
            self.workspace.status_message =
                Some(self.workspace.locale.status_select_conn_first().into());
            cx.notify();
            return;
        };
        self.processlist = ProcesslistState {
            visible: true,
            loading: false,
            conn_id: Some(cfg.id.clone()),
            conn_name: cfg.name.clone(),
            kind: Some(cfg.kind),
            read_only: cfg.read_only,
            result: None,
            error: None,
        };
        self.refresh_processlist(cx);
    }

    pub(crate) fn refresh_processlist(&mut self, cx: &mut Context<Self>) {
        let Some(cid) = self.processlist.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        let Some(sql) = processlist_sql(cfg.kind) else {
            self.processlist.error = Some(self.workspace.locale.tf("pl_unsupported", &[("engine", cfg.kind.label())]));
            cx.notify();
            return;
        };
        self.processlist.loading = true;
        self.processlist.error = None;
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&cfg);
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move { driver.execute_query(None, &sql).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.processlist.loading = false;
                match outcome {
                    Ok(res) => this.processlist.result = Some(res),
                    Err(err) => this.processlist.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn kill_processlist_session(
        &mut self,
        session_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.processlist.read_only {
            return;
        }
        let Some(cid) = self.processlist.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        let Some(sql) = kill_session_sql(cfg.kind, &session_id) else {
            return;
        };
        let driver = self.driver_pool.get_or_connect(&cfg);
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move { driver.execute_query(None, &sql).await }).await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok(_) => this.refresh_processlist(cx),
                Err(err) => {
                    let err_s = err.to_string(); this.processlist.error = Some(this.workspace.locale.tf("pl_kill_failed", &[("err", err_s.as_str())]));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // =========================================================================
    // Feature 7: Schema Diff & Cross-Connection Data Transfer
    // =========================================================================

    pub(crate) fn open_schema_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active_idx = self
            .workspace
            .active_connection_id
            .as_deref()
            .and_then(|id| self.workspace.connections.iter().position(|c| c.id == id))
            .unwrap_or(0);
        self.schema_diff.visible = true;
        self.schema_diff.src_conn_idx = active_idx;
        self.schema_diff.dst_conn_idx = active_idx;
        self.schema_diff.error = None;
        if let Some(db) = self.workspace.active_database.clone() {
            self.schema_diff
                .src_db_input
                .update(cx, |inp, cx| inp.set_value(db.clone(), window, cx));
            self.schema_diff
                .dst_db_input
                .update(cx, |inp, cx| inp.set_value(db, window, cx));
        }
        if let Some((_, _, tbl)) = self.selected_sidebar_table.clone() {
            self.schema_diff
                .src_table_input
                .update(cx, |inp, cx| inp.set_value(tbl.clone(), window, cx));
            self.schema_diff
                .dst_table_input
                .update(cx, |inp, cx| inp.set_value(tbl, window, cx));
        }
        cx.notify();
    }

    pub(crate) fn run_schema_diff(&mut self, cx: &mut Context<Self>) {
        let Some(src_cfg) = self
            .workspace
            .connections
            .get(self.schema_diff.src_conn_idx)
            .cloned()
        else {
            return;
        };
        let Some(dst_cfg) = self
            .workspace
            .connections
            .get(self.schema_diff.dst_conn_idx)
            .cloned()
        else {
            return;
        };
        let src_db = self
            .schema_diff
            .src_db_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let src_tbl = self
            .schema_diff
            .src_table_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let dst_db = self
            .schema_diff
            .dst_db_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let dst_tbl = self
            .schema_diff
            .dst_table_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if src_db.is_empty() || src_tbl.is_empty() || dst_db.is_empty() || dst_tbl.is_empty() {
            self.schema_diff.error = Some(self.workspace.locale.t("sdiff_err_empty"));
            cx.notify();
            return;
        }
        let (Some(src_col_sql), Some(dst_col_sql)) = (
            table_columns_detail_sql(src_cfg.kind, &src_db, &src_tbl),
            table_columns_detail_sql(dst_cfg.kind, &dst_db, &dst_tbl),
        ) else {
            self.schema_diff.error = Some(self.workspace.locale.t("sdiff_err_unsupported"));
            cx.notify();
            return;
        };
        let src_idx_sql = table_indexes_sql(src_cfg.kind, &src_db, &src_tbl);
        let dst_idx_sql = table_indexes_sql(dst_cfg.kind, &dst_db, &dst_tbl);
        self.schema_diff.loading = true;
        self.schema_diff.error = None;
        cx.notify();

        let src_driver = self.driver_pool.get_or_connect(&src_cfg);
        let dst_driver = self.driver_pool.get_or_connect(&dst_cfg);
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let src_res = src_driver
                    .execute_query(Some(src_db.as_str()), &src_col_sql)
                    .await?;
                let dst_res = dst_driver
                    .execute_query(Some(dst_db.as_str()), &dst_col_sql)
                    .await?;
                let src_cols = parse_table_columns_result(src_cfg.kind, &src_res);
                let dst_cols = parse_table_columns_result(dst_cfg.kind, &dst_res);
                let src_idxs = if let Some(s) = src_idx_sql {
                    src_driver
                        .execute_query(Some(src_db.as_str()), &s)
                        .await
                        .map(|r| parse_table_indexes_result(src_cfg.kind, &r))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let dst_idxs = if let Some(s) = dst_idx_sql {
                    dst_driver
                        .execute_query(Some(dst_db.as_str()), &s)
                        .await
                        .map(|r| parse_table_indexes_result(dst_cfg.kind, &r))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let src_spec = TableDesignSpec {
                    table_name: dst_tbl.clone(),
                    columns: src_cols,
                    indexes: src_idxs,
                    foreign_keys: Vec::new(),
                    options: TableOptionsDef::default(),
                };
                let dst_spec = TableDesignSpec {
                    table_name: dst_tbl.clone(),
                    columns: dst_cols,
                    indexes: dst_idxs,
                    foreign_keys: Vec::new(),
                    options: TableOptionsDef::default(),
                };
                let stmts = diff_table_specs_ddl(dst_cfg.kind, &dst_db, &dst_spec, &src_spec);
                Ok::<_, DbmError>(stmts)
            })
            .await;

            let _ = this.update(cx, |this, cx| {
                this.schema_diff.loading = false;
                match outcome {
                    Ok(stmts) => {
                        if stmts.is_empty() {
                            this.schema_diff.summary = this.workspace.locale.t("sdiff_identical");
                            this.schema_diff.diff_sql = "-- OK".into();
                        } else {
                            let cnt = stmts.len().to_string();
                            this.schema_diff.summary = this.workspace.locale.tf("sdiff_diff_count", &[("count", cnt.as_str())]);
                            this.schema_diff.diff_sql = stmts.join("\n");
                        }
                    }
                    Err(err) => {
                        this.schema_diff.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_data_transfer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active_idx = self
            .workspace
            .active_connection_id
            .as_deref()
            .and_then(|id| self.workspace.connections.iter().position(|c| c.id == id))
            .unwrap_or(0);
        self.data_transfer.visible = true;
        self.data_transfer.src_conn_idx = active_idx;
        self.data_transfer.dst_conn_idx = active_idx;
        self.data_transfer.error = None;
        self.data_transfer.status.clear();
        if let Some(db) = self.workspace.active_database.clone() {
            self.data_transfer
                .src_db_input
                .update(cx, |inp, cx| inp.set_value(db.clone(), window, cx));
            self.data_transfer
                .dst_db_input
                .update(cx, |inp, cx| inp.set_value(db, window, cx));
        }
        if let Some((_, _, tbl)) = self.selected_sidebar_table.clone() {
            self.data_transfer
                .src_table_input
                .update(cx, |inp, cx| inp.set_value(tbl.clone(), window, cx));
            self.data_transfer
                .dst_table_input
                .update(cx, |inp, cx| inp.set_value(tbl, window, cx));
        }
        cx.notify();
    }

    pub(crate) fn run_data_transfer(&mut self, cx: &mut Context<Self>) {
        let Some(src_cfg) = self
            .workspace
            .connections
            .get(self.data_transfer.src_conn_idx)
            .cloned()
        else {
            return;
        };
        let Some(dst_cfg) = self
            .workspace
            .connections
            .get(self.data_transfer.dst_conn_idx)
            .cloned()
        else {
            return;
        };
        if dst_cfg.read_only {
            self.data_transfer.error = Some(self.workspace.locale.t("dt_err_readonly"));
            cx.notify();
            return;
        }
        let src_db = self
            .data_transfer
            .src_db_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let src_tbl = self
            .data_transfer
            .src_table_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let dst_db = self
            .data_transfer
            .dst_db_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let dst_tbl = self
            .data_transfer
            .dst_table_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let limit: usize = self
            .data_transfer
            .limit_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(1000)
            .clamp(1, 100_000);
        if src_db.is_empty() || src_tbl.is_empty() || dst_db.is_empty() || dst_tbl.is_empty() {
            self.data_transfer.error = Some(self.workspace.locale.t("dt_err_empty"));
            cx.notify();
            return;
        }
        self.data_transfer.running = true;
        self.data_transfer.error = None;
        self.data_transfer.status = self.workspace.locale.t("dt_reading");
        cx.notify();

        let src_driver = self.driver_pool.get_or_connect(&src_cfg);
        let dst_driver = self.driver_pool.get_or_connect(&dst_cfg);
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let src_sql = format!(
                    "SELECT * FROM {} LIMIT {limit};",
                    src_cfg.kind.qualified_table(&src_db, &src_tbl)
                );
                let res = src_driver
                    .execute_query(Some(src_db.as_str()), &src_sql)
                    .await?;
                let row_count = res.rows.len();
                if row_count == 0 {
                    return Ok::<_, DbmError>((0usize, 0usize));
                }
                let cols: Vec<String> = res.columns.iter().map(|c| c.name.clone()).collect();
                let str_rows: Vec<Vec<Option<String>>> = res
                    .rows
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|c| {
                                if c.is_null() {
                                    None
                                } else {
                                    Some(c.display_text())
                                }
                            })
                            .collect()
                    })
                    .collect();
                let dst_qualified = dst_cfg.kind.qualified_table(&dst_db, &dst_tbl);
                let batches = build_batch_insert_statements(
                    dst_cfg.kind,
                    &dst_qualified,
                    &cols,
                    &str_rows,
                    100,
                );
                let batch_count = batches.len();
                for stmt in batches {
                    dst_driver
                        .execute_query(Some(dst_db.as_str()), &stmt)
                        .await?;
                }
                Ok((row_count, batch_count))
            })
            .await;

            let _ = this.update(cx, |this, cx| {
                this.data_transfer.running = false;
                match outcome {
                    Ok((rows, batches)) => {
                        let r_s = rows.to_string();
                        let b_s = batches.to_string();
                        this.data_transfer.status = this.workspace.locale.tf("dt_done", &[("rows", r_s.as_str()), ("batches", b_s.as_str())]);
                    }
                    Err(err) => {
                        this.data_transfer.error = Some(err.to_string());
                        this.data_transfer.status.clear();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // =========================================================================
    // Feature 8: Redis Dedicated Key Explorer
    // =========================================================================

    pub(crate) fn open_redis_explorer(
        &mut self,
        conn_id_opt: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let cfg_opt = conn_id_opt
            .as_deref()
            .and_then(|id| self.workspace.connection_by_id(id))
            .filter(|c| c.kind == DatabaseKind::Redis)
            .or_else(|| {
                self.workspace
                    .active_connection()
                    .filter(|c| c.kind == DatabaseKind::Redis)
            })
            .or_else(|| {
                self.workspace
                    .connections
                    .iter()
                    .find(|c| c.kind == DatabaseKind::Redis)
            })
            .cloned();

        let Some(cfg) = cfg_opt else {
            self.workspace.status_message = Some(self.workspace.locale.t("redis_no_conn"));
            cx.notify();
            return;
        };
        let db = self
            .workspace
            .active_database
            .clone()
            .filter(|d| d.starts_with("db"))
            .unwrap_or_else(|| "db0".to_string());
        self.redis_explorer.visible = true;
        self.redis_explorer.conn_id = Some(cfg.id);
        self.redis_explorer.conn_name = cfg.name;
        self.redis_explorer.database = db;
        self.redis_explorer.error = None;
        self.refresh_redis_explorer_keys(cx);
    }

    pub(crate) fn refresh_redis_explorer_keys(&mut self, cx: &mut Context<Self>) {
        let Some(cid) = self.redis_explorer.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        self.redis_explorer.loading = true;
        self.redis_explorer.error = None;
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&cfg);
        let db = self.redis_explorer.database.clone();
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move { driver.list_tables(&db).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.redis_explorer.loading = false;
                match outcome {
                    Ok(keys) => this.redis_explorer.keys = keys,
                    Err(err) => this.redis_explorer.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn inspect_redis_key(
        &mut self,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cid) = self.redis_explorer.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        self.redis_explorer.selected_key = Some(key.clone());
        self.redis_explorer.error = None;
        cx.notify();

        let driver = self.driver_pool.get_or_connect(&cfg);
        let db = self.redis_explorer.database.clone();
        let key_cmd = quote_redis_arg(&key);
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let type_res = driver
                    .execute_query(Some(db.as_str()), &format!("TYPE {key_cmd}"))
                    .await
                    .ok();
                let ktype = type_res
                    .and_then(|r| {
                        r.rows
                            .first()
                            .and_then(|row| row.first())
                            .map(|c| c.display_text())
                    })
                    .unwrap_or_else(|| "string".to_string());
                let ttl_res = driver
                    .execute_query(Some(db.as_str()), &format!("TTL {key_cmd}"))
                    .await
                    .ok();
                let ttl = ttl_res
                    .and_then(|r| {
                        r.rows
                            .first()
                            .and_then(|row| row.first())
                            .map(|c| c.display_text())
                    })
                    .unwrap_or_else(|| "-1".to_string());
                let val_cmd = match ktype.to_ascii_lowercase().as_str() {
                    "hash" => format!("HGETALL {key_cmd}"),
                    "list" => format!("LRANGE {key_cmd} 0 100"),
                    "set" => format!("SMEMBERS {key_cmd}"),
                    "zset" => format!("ZRANGE {key_cmd} 0 100 WITHSCORES"),
                    _ => format!("GET {key_cmd}"),
                };
                let val_res = driver.execute_query(Some(db.as_str()), &val_cmd).await?;
                let preview = val_res
                    .rows
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|c| c.display_text())
                            .collect::<Vec<_>>()
                            .join("  |  ")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                Ok::<_, DbmError>((ktype, ttl, preview))
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                match outcome {
                    Ok((ktype, ttl, preview)) => {
                        this.redis_explorer.selected_type = ktype;
                        this.redis_explorer.selected_ttl = ttl.clone();
                        this.redis_explorer.raw_preview = preview;
                        this.redis_explorer
                            .ttl_input
                            .update(cx, |inp, cx| inp.set_value(ttl, window, cx));
                    }
                    Err(err) => {
                        this.redis_explorer.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn redis_explorer_set_key(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cid) = self.redis_explorer.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        if cfg.read_only {
            self.redis_explorer.error = Some(self.workspace.locale.t("redis_err_readonly_set"));
            cx.notify();
            return;
        }
        let key_in = self
            .redis_explorer
            .new_key_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let key = if !key_in.is_empty() {
            key_in
        } else if let Some(sel) = self.redis_explorer.selected_key.clone() {
            sel
        } else {
            return;
        };
        let val = self.redis_explorer.value_input.read(cx).value().to_string();
        let cmd = format!("SET {} {}", quote_redis_arg(&key), quote_redis_arg(&val));
        let driver = self.driver_pool.get_or_connect(&cfg);
        let db = self.redis_explorer.database.clone();
        let key_after = key.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                driver.execute_query(Some(db.as_str()), &cmd).await
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(_) => {
                    this.refresh_redis_explorer_keys(cx);
                    this.inspect_redis_key(key_after, window, cx);
                }
                Err(err) => {
                    this.redis_explorer.error = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn redis_explorer_update_ttl(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cid) = self.redis_explorer.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        if cfg.read_only {
            self.redis_explorer.error = Some(self.workspace.locale.t("redis_err_readonly_ttl"));
            cx.notify();
            return;
        }
        let Some(key) = self.redis_explorer.selected_key.clone() else {
            return;
        };
        let Ok(ttl_secs) = self
            .redis_explorer
            .ttl_input
            .read(cx)
            .value()
            .trim()
            .parse::<i64>()
        else {
            self.redis_explorer.error = Some(self.workspace.locale.t("redis_err_invalid_ttl"));
            cx.notify();
            return;
        };
        let kq = quote_redis_arg(&key);
        let cmd = if ttl_secs < 0 {
            format!("PERSIST {kq}")
        } else {
            format!("EXPIRE {kq} {ttl_secs}")
        };
        let driver = self.driver_pool.get_or_connect(&cfg);
        let db = self.redis_explorer.database.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = spawn_tokio(async move {
                driver.execute_query(Some(db.as_str()), &cmd).await
            })
            .await;
            let _ = this.update_in(cx, |this, window, cx| match outcome {
                Ok(_) => this.inspect_redis_key(key, window, cx),
                Err(err) => {
                    this.redis_explorer.error = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn redis_explorer_delete_key(&mut self, key: String, cx: &mut Context<Self>) {
        let Some(cid) = self.redis_explorer.conn_id.clone() else {
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&cid).cloned() else {
            return;
        };
        if cfg.read_only {
            self.redis_explorer.error = Some(self.workspace.locale.t("redis_err_readonly_del"));
            cx.notify();
            return;
        }
        let cmd = format!("DEL {}", quote_redis_arg(&key));
        let driver = self.driver_pool.get_or_connect(&cfg);
        let db = self.redis_explorer.database.clone();
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move {
                driver.execute_query(Some(db.as_str()), &cmd).await
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                match outcome {
                    Ok(_) => {
                        this.redis_explorer.keys.retain(|k| k != &key);
                        if this.redis_explorer.selected_key.as_deref() == Some(key.as_str()) {
                            this.redis_explorer.selected_key = None;
                            this.redis_explorer.raw_preview.clear();
                        }
                    }
                    Err(err) => {
                        this.redis_explorer.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // =========================================================================
    // Feature 9: ER Relationship Diagram
    // =========================================================================

    pub(crate) fn open_er_diagram(
        &mut self,
        target: Option<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        let resolved = target.or_else(|| {
            let cid = self.workspace.active_connection_id.clone()?;
            let db = self.workspace.active_database.clone()?;
            Some((cid, db))
        });
        let Some((conn_id, database)) = resolved else {
            self.workspace.status_message = Some(self.workspace.locale.t("er_select_db"));
            cx.notify();
            return;
        };
        let Some(cfg) = self.workspace.connection_by_id(&conn_id).cloned() else {
            return;
        };
        self.er_diagram = ErDiagramState {
            visible: true,
            loading: true,
            conn_id: Some(conn_id.clone()),
            database: database.clone(),
            tables: Vec::new(),
            relations: Vec::new(),
            selected_table: None,
            error: None,
        };
        cx.notify();

        let cached_cols = self
            .workspace
            .columns_by_db
            .get(&(conn_id.clone(), database.clone()))
            .cloned();
        let fk_sql = foreign_keys_sql(cfg.kind, &database);
        let driver = self.driver_pool.get_or_connect(&cfg);
        let db_task = database.clone();
        cx.spawn(async move |this, cx| {
            let outcome = spawn_tokio(async move {
                let cols_map = match cached_cols {
                    Some(m) if !m.is_empty() => m,
                    _ => driver.list_database_columns(&db_task).await?,
                };
                let explicit_fks = if let Some(sql) = fk_sql {
                    driver
                        .execute_query(Some(db_task.as_str()), &sql)
                        .await
                        .map(|r| parse_foreign_keys_result(&r))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                let relations = infer_er_relations(&cols_map, &explicit_fks);
                let mut tables: Vec<_> = cols_map.into_iter().collect();
                tables.sort_by(|a, b| a.0.cmp(&b.0));
                Ok::<_, DbmError>((tables, relations))
            })
            .await;

            let _ = this.update(cx, |this, cx| {
                this.er_diagram.loading = false;
                match outcome {
                    Ok((tables, relations)) => {
                        this.er_diagram.tables = tables;
                        this.er_diagram.relations = relations;
                    }
                    Err(err) => {
                        this.er_diagram.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

async fn fetch_single_table_ddl(
    driver: &Arc<dyn dbm_core::DatabaseDriver>,
    kind: DatabaseKind,
    database: &str,
    table: &str,
) -> Option<String> {
    let sql = kind.structure_query(database, table)?;
    let res = driver.execute_query(Some(database), &sql).await.ok()?;
    if res.rows.len() == 1 {
        let candidate = if res.columns.len() >= 2 {
            res.rows[0].get(1).map(|c| c.display_text())
        } else {
            res.rows[0].first().map(|c| c.display_text())
        }?;
        if candidate.trim_start().to_ascii_uppercase().starts_with("CREATE") {
            return Some(candidate);
        }
    }
    None
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "dump".to_string()
    } else {
        trimmed.to_string()
    }
}

fn quote_redis_arg(s: &str) -> String {
    if s.is_empty()
        || s.chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '\'' || c == '\\')
    {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        s.to_string()
    }
}
