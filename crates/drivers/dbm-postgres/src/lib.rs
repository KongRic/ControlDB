use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use async_trait::async_trait;
use dbm_core::{
    CellValue, ColumnInfo, ColumnMeta, ConnectionConfig, DatabaseDriver, DbmError, DbmResult,
    QueryResult,
};
use tokio_postgres::{CancelToken, Client, Config, NoTls, SimpleQueryMessage};

/// Pure-Rust asynchronous PostgreSQL / Hologres driver backed by `tokio-postgres`.
pub struct PostgresDriver {
    config: ConnectionConfig,
    active_queries: Mutex<HashMap<u64, CancelToken>>,
}

struct ActivePgQueryGuard<'a> {
    map: &'a Mutex<HashMap<u64, CancelToken>>,
    query_id: u64,
}

impl Drop for ActivePgQueryGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.map.lock() {
            guard.remove(&self.query_id);
        }
    }
}

impl PostgresDriver {
    pub fn new(config: &ConnectionConfig) -> Self {
        Self {
            config: config.clone(),
            active_queries: Mutex::new(HashMap::new()),
        }
    }

    async fn connect(&self, database: Option<&str>) -> DbmResult<Client> {
        let target_db = database
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string)
            .or_else(|| self.config.default_database())
            .unwrap_or_else(|| "postgres".to_string());

        let mut pg_cfg = Config::new();
        pg_cfg
            .host(&self.config.host)
            .port(self.config.port)
            .dbname(&target_db);

        if !self.config.username.is_empty() {
            pg_cfg.user(&self.config.username);
        }
        if !self.config.password.is_empty() {
            pg_cfg.password(&self.config.password);
        }

        let (client, connection) = pg_cfg
            .connect(NoTls)
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;

        tokio::spawn(async move {
            let _ = connection.await;
        });

        Ok(client)
    }
}

#[async_trait]
impl DatabaseDriver for PostgresDriver {
    async fn ping(&self) -> DbmResult<()> {
        let client = self.connect(None).await?;
        client
            .simple_query("SELECT 1")
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        Ok(())
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        let client = self.connect(None).await?;
        let rows = client
            .query(
                "SELECT datname FROM pg_database WHERE datistemplate = false ORDER BY datname",
                &[],
            )
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let mut dbs = Vec::with_capacity(rows.len());
        for row in rows {
            let name: String = row.get(0);
            dbs.push(name);
        }
        Ok(dbs)
    }

    async fn list_tables(&self, database: &str) -> DbmResult<Vec<String>> {
        let client = self.connect(Some(database)).await?;
        let rows = client
            .query(
                "SELECT table_schema, table_name \
                 FROM information_schema.tables \
                 WHERE table_schema NOT IN ('pg_catalog', 'information_schema') \
                 ORDER BY CASE WHEN table_schema = 'public' THEN 0 ELSE 1 END, table_schema, table_name",
                &[],
            )
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let mut tables = Vec::with_capacity(rows.len());
        for row in rows {
            let schema: String = row.get(0);
            let table: String = row.get(1);
            if schema == "public" {
                tables.push(table);
            } else {
                tables.push(format!("{schema}.{table}"));
            }
        }
        Ok(tables)
    }

    async fn list_database_columns(
        &self,
        database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        let client = self.connect(Some(database)).await?;
        let rows = client
            .query(
                "SELECT n.nspname, c.relname, a.attname, format_type(a.atttypid, a.atttypmod), \
                        COALESCE(col_description(a.attrelid, a.attnum), '') \
                 FROM pg_attribute a \
                 JOIN pg_class c ON a.attrelid = c.oid \
                 JOIN pg_namespace n ON c.relnamespace = n.oid \
                 WHERE n.nspname NOT IN ('pg_catalog', 'information_schema') \
                   AND c.relkind IN ('r', 'p', 'v', 'm', 'f') \
                   AND a.attnum > 0 \
                   AND NOT a.attisdropped \
                 ORDER BY n.nspname, c.relname, a.attnum",
                &[],
            )
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let mut by_table: HashMap<String, Vec<ColumnInfo>> = HashMap::new();
        for row in rows {
            let schema: String = row.get(0);
            let table: String = row.get(1);
            let col_name: String = row.get(2);
            let data_type: String = row.get(3);
            let comment: String = row.get(4);
            let key = if schema == "public" {
                table
            } else {
                format!("{schema}.{table}")
            };
            by_table.entry(key).or_default().push(ColumnInfo {
                name: col_name,
                data_type,
                comment: comment.trim().to_string(),
            });
        }
        Ok(by_table)
    }

    async fn primary_key_columns(&self, database: &str, table: &str) -> DbmResult<Vec<String>> {
        let client = self.connect(Some(database)).await?;
        let (schema, tbl) = table.split_once('.').unwrap_or(("public", table));
        let rows = client
            .query(
                "SELECT kcu.column_name \
                 FROM information_schema.table_constraints tc \
                 JOIN information_schema.key_column_usage kcu \
                   ON tc.constraint_name = kcu.constraint_name \
                  AND tc.table_schema = kcu.table_schema \
                 WHERE tc.constraint_type = 'PRIMARY KEY' \
                   AND tc.table_schema = $1 \
                   AND tc.table_name = $2 \
                 ORDER BY kcu.ordinal_position",
                &[&schema, &tbl],
            )
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;
        Ok(rows.into_iter().map(|r| r.get::<_, String>(0)).collect())
    }

    async fn execute_query(&self, database: Option<&str>, sql: &str) -> DbmResult<QueryResult> {
        self.execute_query_with_id(database, sql, 0).await
    }

    async fn execute_query_with_id(
        &self,
        database: Option<&str>,
        sql: &str,
        query_id: u64,
    ) -> DbmResult<QueryResult> {
        let started = Instant::now();
        let client = self.connect(database).await?;
        let _active_guard = if query_id != 0 {
            let token = client.cancel_token();
            if let Ok(mut guard) = self.active_queries.lock() {
                guard.insert(query_id, token);
            }
            Some(ActivePgQueryGuard {
                map: &self.active_queries,
                query_id,
            })
        } else {
            None
        };
        let messages = client
            .simple_query(sql)
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let mut columns: Vec<ColumnMeta> = Vec::new();
        let mut rows: Vec<Vec<CellValue>> = Vec::new();
        let mut affected_rows: u64 = 0;

        for msg in messages {
            match msg {
                SimpleQueryMessage::RowDescription(desc) => {
                    columns = desc
                        .iter()
                        .map(|c| ColumnMeta {
                            name: c.name().to_string(),
                            type_name: "TEXT".to_string(),
                        })
                        .collect();
                }
                SimpleQueryMessage::Row(row) => {
                    if columns.is_empty() {
                        columns = row
                            .columns()
                            .iter()
                            .map(|c| ColumnMeta {
                                name: c.name().to_string(),
                                type_name: "TEXT".to_string(),
                            })
                            .collect();
                    }
                    let mut cells = Vec::with_capacity(row.len());
                    for idx in 0..row.len() {
                        match row.get(idx) {
                            Some(val) => cells.push(CellValue::Text(val.to_string())),
                            None => cells.push(CellValue::Null),
                        }
                    }
                    rows.push(cells);
                }
                SimpleQueryMessage::CommandComplete(count) => {
                    affected_rows = count;
                }
                _ => {}
            }
        }

        if !rows.is_empty() {
            affected_rows = rows.len() as u64;
        }

        Ok(QueryResult {
            columns,
            rows,
            affected_rows,
            elapsed_ms: started.elapsed().as_millis(),
            executed_sql: sql.to_string(),
        })
    }

    async fn cancel_query(&self, query_id: u64) -> DbmResult<()> {
        let token = self
            .active_queries
            .lock()
            .ok()
            .and_then(|guard| guard.get(&query_id).cloned());
        if let Some(token) = token {
            let _ = token.cancel_query(NoTls).await;
        }
        Ok(())
    }

    async fn close(&self) -> DbmResult<()> {
        Ok(())
    }
}
