use std::collections::HashMap;

use async_trait::async_trait;

use crate::error::DbmResult;
use crate::model::{ColumnInfo, QueryResult};

/// Unified asynchronous database driver trait.
/// Each database engine (MySQL, PostgreSQL, SQLite, etc.) implements this trait.
#[async_trait]
pub trait DatabaseDriver: Send + Sync {
    /// Verify connectivity to the database server.
    async fn ping(&self) -> DbmResult<()>;

    /// List accessible databases / schemas.
    async fn list_databases(&self) -> DbmResult<Vec<String>>;

    /// List tables in a given database.
    async fn list_tables(&self, database: &str) -> DbmResult<Vec<String>>;

    /// List columns grouped by table name for a given database (used for SQL autocomplete).
    async fn list_database_columns(
        &self,
        database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>>;

    /// Return the table's primary key column names in ordinal order (empty if none / unsupported).
    async fn primary_key_columns(&self, _database: &str, _table: &str) -> DbmResult<Vec<String>> {
        Ok(Vec::new())
    }

    /// Execute a SQL statement, optionally scoped to a specific database.
    async fn execute_query(&self, database: Option<&str>, sql: &str) -> DbmResult<QueryResult>;

    /// Execute a SQL statement tagged with a caller-assigned `query_id` so that
    /// `cancel_query(query_id)` can abort the running statement on the database server.
    async fn execute_query_with_id(
        &self,
        database: Option<&str>,
        sql: &str,
        _query_id: u64,
    ) -> DbmResult<QueryResult> {
        self.execute_query(database, sql).await
    }

    /// Request server-side cancellation for an in-flight query started with `query_id`
    /// (e.g., `KILL QUERY` on MySQL/Doris or `CancelToken` on PostgreSQL/Hologres).
    async fn cancel_query(&self, _query_id: u64) -> DbmResult<()> {
        Ok(())
    }

    /// Close pooled resources cleanly.
    async fn close(&self) -> DbmResult<()>;
}
