use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use async_trait::async_trait;
use dbm_core::{
    CellValue, ColumnInfo, ColumnMeta, ConnectionConfig, DatabaseDriver, DbmError, DbmResult,
    QueryResult,
};
use rusqlite::types::ValueRef;
use rusqlite::Connection;

/// Pure-Rust / bundled-libsqlite3 local file driver backed by `rusqlite`.
pub struct SqliteDriver {
    file_path: PathBuf,
}

impl SqliteDriver {
    pub fn new(config: &ConnectionConfig) -> Self {
        let raw = config
            .file_path
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| config.host.clone());
        Self {
            file_path: expand_tilde(&raw),
        }
    }

    fn open_conn(path: &PathBuf) -> DbmResult<Connection> {
        Connection::open(path).map_err(|e| DbmError::Connection(e.to_string()))
    }
}

#[async_trait]
impl DatabaseDriver for SqliteDriver {
    async fn ping(&self) -> DbmResult<()> {
        let path = self.file_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::open_conn(&path)?;
            conn.query_row("SELECT 1", [], |_| Ok(()))
                .map_err(|e| DbmError::Connection(e.to_string()))
        })
        .await
        .map_err(|e| DbmError::Connection(e.to_string()))?
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        let path = self.file_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::open_conn(&path)?;
            let mut stmt = conn
                .prepare("PRAGMA database_list")
                .map_err(|e| DbmError::Query(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(1))
                .map_err(|e| DbmError::Query(e.to_string()))?;

            let mut dbs = Vec::new();
            for name in rows {
                if let Ok(db) = name {
                    dbs.push(db);
                }
            }
            if dbs.is_empty() {
                dbs.push("main".to_string());
            }
            Ok(dbs)
        })
        .await
        .map_err(|e| DbmError::Query(e.to_string()))?
    }

    async fn list_tables(&self, _database: &str) -> DbmResult<Vec<String>> {
        let path = self.file_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::open_conn(&path)?;
            let mut stmt = conn
                .prepare(
                    "SELECT name FROM sqlite_master \
                     WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' \
                     ORDER BY name",
                )
                .map_err(|e| DbmError::Query(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| DbmError::Query(e.to_string()))?;

            let mut tables = Vec::new();
            for t in rows {
                tables.push(t.map_err(|e| DbmError::Query(e.to_string()))?);
            }
            Ok(tables)
        })
        .await
        .map_err(|e| DbmError::Query(e.to_string()))?
    }

    async fn list_database_columns(
        &self,
        database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        let tables = self.list_tables(database).await?;
        let path = self.file_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::open_conn(&path)?;
            let mut by_table: HashMap<String, Vec<ColumnInfo>> = HashMap::new();
            for table in tables {
                let escaped = table.replace('"', "\"\"");
                let pragma = format!("PRAGMA table_info(\"{escaped}\")");
                if let Ok(mut stmt) = conn.prepare(&pragma)
                    && let Ok(rows) = stmt.query_map([], |row| {
                        Ok(ColumnInfo {
                            name: row.get::<_, String>(1)?,
                            data_type: row.get::<_, String>(2).unwrap_or_default(),
                            comment: String::new(),
                        })
                    })
                {
                    let cols: Vec<ColumnInfo> = rows.filter_map(Result::ok).collect();
                    by_table.insert(table, cols);
                }
            }
            Ok(by_table)
        })
        .await
        .map_err(|e| DbmError::Query(e.to_string()))?
    }

    async fn primary_key_columns(&self, _database: &str, table: &str) -> DbmResult<Vec<String>> {
        let path = self.file_path.clone();
        let table_owned = table.to_string();
        tokio::task::spawn_blocking(move || {
            let conn = Self::open_conn(&path)?;
            let escaped = table_owned.replace('"', "\"\"");
            let pragma = format!("PRAGMA table_info(\"{escaped}\")");
            let mut stmt = conn
                .prepare(&pragma)
                .map_err(|e| DbmError::Query(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(1)?, row.get::<_, i64>(5)?))
                })
                .map_err(|e| DbmError::Query(e.to_string()))?;
            let mut pks: Vec<(i64, String)> = rows
                .filter_map(Result::ok)
                .filter(|(_, pk)| *pk > 0)
                .map(|(name, pk)| (pk, name))
                .collect();
            pks.sort_by_key(|(pk, _)| *pk);
            Ok(pks.into_iter().map(|(_, name)| name).collect())
        })
        .await
        .map_err(|e| DbmError::Query(e.to_string()))?
    }

    async fn execute_query(&self, _database: Option<&str>, sql: &str) -> DbmResult<QueryResult> {
        let path = self.file_path.clone();
        let sql_owned = sql.to_string();
        tokio::task::spawn_blocking(move || {
            let started = Instant::now();
            let conn = Self::open_conn(&path)?;
            let mut stmt = conn
                .prepare(&sql_owned)
                .map_err(|e| DbmError::Query(e.to_string()))?;

            let col_count = stmt.column_count();
            if col_count == 0 {
                let affected = stmt
                    .execute([])
                    .map_err(|e| DbmError::Query(e.to_string()))?;
                return Ok(QueryResult {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    affected_rows: affected as u64,
                    elapsed_ms: started.elapsed().as_millis(),
                    executed_sql: sql_owned,
                });
            }

            let columns: Vec<ColumnMeta> = (0..col_count)
                .map(|idx| ColumnMeta {
                    name: stmt
                        .column_name(idx)
                        .map(ToString::to_string)
                        .unwrap_or_else(|_| format!("col_{idx}")),
                    type_name: "SQLITE".to_string(),
                })
                .collect();

            let mut rows_iter = stmt
                .query([])
                .map_err(|e| DbmError::Query(e.to_string()))?;

            let mut rows = Vec::new();
            while let Some(row) = rows_iter
                .next()
                .map_err(|e| DbmError::Query(e.to_string()))?
            {
                let mut cells = Vec::with_capacity(col_count);
                for idx in 0..col_count {
                    let val = row
                        .get_ref(idx)
                        .map_err(|e| DbmError::Query(e.to_string()))?;
                    cells.push(sqlite_value_to_cell(val));
                }
                rows.push(cells);
            }

            let affected_rows = rows.len() as u64;
            Ok(QueryResult {
                columns,
                rows,
                affected_rows,
                elapsed_ms: started.elapsed().as_millis(),
                executed_sql: sql_owned,
            })
        })
        .await
        .map_err(|e| DbmError::Query(e.to_string()))?
    }

    async fn close(&self) -> DbmResult<()> {
        Ok(())
    }
}

fn sqlite_value_to_cell(val: ValueRef<'_>) -> CellValue {
    match val {
        ValueRef::Null => CellValue::Null,
        ValueRef::Integer(i) => CellValue::Int(i),
        ValueRef::Real(f) => CellValue::Float(f),
        ValueRef::Text(bytes) => CellValue::Text(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => CellValue::Bytes(bytes.to_vec()),
    }
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(raw)
}
