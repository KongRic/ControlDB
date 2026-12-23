use std::collections::HashMap;
use std::time::Instant;

use async_trait::async_trait;
use dbm_core::{
    CellValue, ColumnInfo, ColumnMeta, ConnectionConfig, DatabaseDriver, DbmError, DbmResult,
    QueryResult,
};
use mysql_async::prelude::Queryable;
use mysql_async::{OptsBuilder, Pool, PoolConstraints, PoolOpts, Row};

use crate::convert::mysql_value_to_cell;

/// Pure-Rust asynchronous MySQL driver backed by `mysql_async`.
pub struct MysqlDriver {
    pool: Pool,
}

impl MysqlDriver {
    pub fn new(config: &ConnectionConfig) -> Self {
        let pool_opts = PoolOpts::default()
            .with_constraints(PoolConstraints::new(1, 8).expect("valid pool constraints"));

        let mut builder = OptsBuilder::default()
            .ip_or_hostname(config.host.clone())
            .tcp_port(config.port)
            .user(Some(config.username.clone()))
            .tcp_nodelay(true)
            .prefer_socket(false)
            .pool_opts(pool_opts);

        if !config.password.is_empty() {
            builder = builder.pass(Some(config.password.clone()));
        }
        if let Some(db) = config.default_database() {
            builder = builder.db_name(Some(db));
        }
        if config.use_tls {
            builder = builder.ssl_opts(mysql_async::SslOpts::default());
        }

        Self {
            pool: Pool::new(builder),
        }
    }

    fn escape_ident(ident: &str) -> String {
        ident.replace('`', "``")
    }
}

#[async_trait]
impl DatabaseDriver for MysqlDriver {
    async fn ping(&self) -> DbmResult<()> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        conn.ping()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        let dbs: Vec<String> = conn
            .query("SHOW DATABASES")
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;
        Ok(dbs)
    }

    async fn list_tables(&self, database: &str) -> DbmResult<Vec<String>> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        let sql = format!("SHOW TABLES FROM `{}`", Self::escape_ident(database));
        let tables: Vec<String> = conn
            .query(sql)
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;
        Ok(tables)
    }

    async fn list_database_columns(
        &self,
        database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        let rows: Vec<(String, String, String)> = conn
            .exec(
                "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE \
                 FROM information_schema.COLUMNS \
                 WHERE TABLE_SCHEMA = ? \
                 ORDER BY TABLE_NAME, ORDINAL_POSITION",
                (database,),
            )
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let mut by_table: HashMap<String, Vec<ColumnInfo>> = HashMap::new();
        for (table_name, column_name, data_type) in rows {
            by_table.entry(table_name).or_default().push(ColumnInfo {
                name: column_name,
                data_type,
            });
        }
        Ok(by_table)
    }

    async fn primary_key_columns(&self, database: &str, table: &str) -> DbmResult<Vec<String>> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        let cols: Vec<String> = conn
            .exec(
                "SELECT COLUMN_NAME \
                 FROM information_schema.KEY_COLUMN_USAGE \
                 WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? AND CONSTRAINT_NAME = 'PRIMARY' \
                 ORDER BY ORDINAL_POSITION",
                (database, table),
            )
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;
        Ok(cols)
    }

    async fn execute_query(&self, database: Option<&str>, sql: &str) -> DbmResult<QueryResult> {
        let started = Instant::now();
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;

        if let Some(db) = database.filter(|s| !s.trim().is_empty()) {
            let use_sql = format!("USE `{}`", Self::escape_ident(db));
            conn.query_drop(use_sql)
                .await
                .map_err(|e| DbmError::Query(e.to_string()))?;
        }

        let mut result = conn
            .query_iter(sql)
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let columns: Vec<ColumnMeta> = result
            .columns_ref()
            .iter()
            .map(|col| ColumnMeta {
                name: col.name_str().into_owned(),
                type_name: format!("{:?}", col.column_type()),
            })
            .collect();

        if columns.is_empty() {
            result
                .drop_result()
                .await
                .map_err(|e| DbmError::Query(e.to_string()))?;
            let affected_rows = conn.affected_rows();
            return Ok(QueryResult {
                columns,
                rows: Vec::new(),
                affected_rows,
                elapsed_ms: started.elapsed().as_millis(),
                executed_sql: sql.to_string(),
            });
        }

        let raw_rows: Vec<Row> = result
            .collect()
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let affected_rows = raw_rows.len() as u64;
        let rows = raw_rows
            .into_iter()
            .map(|row| {
                (0..row.len())
                    .map(|idx| match row.as_ref(idx) {
                        Some(val) => mysql_value_to_cell(val),
                        None => CellValue::Null,
                    })
                    .collect()
            })
            .collect();

        Ok(QueryResult {
            columns,
            rows,
            affected_rows,
            elapsed_ms: started.elapsed().as_millis(),
            executed_sql: sql.to_string(),
        })
    }

    async fn close(&self) -> DbmResult<()> {
        self.pool
            .clone()
            .disconnect()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))
    }
}
