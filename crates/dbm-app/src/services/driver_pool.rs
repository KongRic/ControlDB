use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use dbm_access::AccessDriver;
use dbm_core::{
    ColumnInfo, ConnectionConfig, DatabaseDriver, DatabaseKind, DbmError, DbmResult, QueryResult,
};
use dbm_mysql::MysqlDriver;
use dbm_postgres::PostgresDriver;
use dbm_redis::RedisDriver;
use dbm_sqlite::SqliteDriver;
use tokio::sync::RwLock as AsyncRwLock;

use crate::services::ssh_tunnel::SshTunnelDriver;

/// Thread-safe registry of live database drivers indexed by `ConnectionConfig::id`.
/// Centralizes driver creation across all supported engines (including transparent SSH tunneling
/// and automatic disconnect recovery for networked engines).
#[derive(Default, Clone)]
pub struct DriverPool {
    drivers: Arc<RwLock<HashMap<String, Arc<dyn DatabaseDriver>>>>,
}

impl DriverPool {
    pub fn new() -> Self {
        Self::default()
    }

    fn build_raw_driver(config: &ConnectionConfig) -> Arc<dyn DatabaseDriver> {
        match config.kind {
            DatabaseKind::MySql | DatabaseKind::Doris => Arc::new(MysqlDriver::new(config)),
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                Arc::new(PostgresDriver::new(config))
            }
            DatabaseKind::Redis => Arc::new(RedisDriver::new(config)),
            DatabaseKind::Sqlite => Arc::new(SqliteDriver::new(config)),
            DatabaseKind::Access => Arc::new(AccessDriver::new(config)),
        }
    }

    fn build_transport_driver(config: &ConnectionConfig) -> Arc<dyn DatabaseDriver> {
        if config.ssh_enabled && !config.kind.is_file_based() && !config.ssh_host.trim().is_empty()
        {
            Arc::new(SshTunnelDriver::new(config, Self::build_raw_driver))
        } else {
            Self::build_raw_driver(config)
        }
    }

    /// Build a standalone driver instance (e.g., for testing a connection before saving).
    pub fn build_driver(config: &ConnectionConfig) -> Arc<dyn DatabaseDriver> {
        if config.kind.is_file_based() {
            Self::build_raw_driver(config)
        } else {
            Arc::new(ReconnectingDriver::new(config.clone()))
        }
    }

    /// Return a cached driver for `config`, creating one if it does not exist yet.
    pub fn get_or_connect(&self, config: &ConnectionConfig) -> Arc<dyn DatabaseDriver> {
        if let Some(existing) = self
            .drivers
            .read()
            .expect("DriverPool RwLock poisoned")
            .get(&config.id)
            .cloned()
        {
            return existing;
        }

        let driver = Self::build_driver(config);
        self.drivers
            .write()
            .expect("DriverPool RwLock poisoned")
            .insert(config.id.clone(), driver.clone());
        driver
    }

    /// Remove a cached driver when its connection config is edited or deleted.
    pub fn invalidate(&self, connection_id: &str) -> Option<Arc<dyn DatabaseDriver>> {
        self.drivers
            .write()
            .expect("DriverPool RwLock poisoned")
            .remove(connection_id)
    }
}

/// Transparent auto-reconnecting wrapper for networked engines (MySQL, Doris, PostgreSQL,
/// Hologres, Redis, and SSH-tunneled connections).
///
/// When a stale/dropped connection error is detected:
/// - Automatically rebuilds the underlying driver / SSH tunnel and closes the dead handle.
/// - Automatically retries read-only / metadata operations once.
/// - For mutating queries, resets the dead connection without blindly re-executing writes.
struct ReconnectingDriver {
    config: ConnectionConfig,
    inner: AsyncRwLock<Arc<dyn DatabaseDriver>>,
}

impl ReconnectingDriver {
    fn new(config: ConnectionConfig) -> Self {
        let initial = DriverPool::build_transport_driver(&config);
        Self {
            config,
            inner: AsyncRwLock::new(initial),
        }
    }

    async fn current(&self) -> Arc<dyn DatabaseDriver> {
        self.inner.read().await.clone()
    }

    async fn rebuild(&self, failed_driver: &Arc<dyn DatabaseDriver>) -> Arc<dyn DatabaseDriver> {
        let mut guard = self.inner.write().await;
        // Another concurrent task may have already rebuilt the driver.
        if !Arc::ptr_eq(&*guard, failed_driver) {
            return guard.clone();
        }
        let fresh = DriverPool::build_transport_driver(&self.config);
        let old = std::mem::replace(&mut *guard, fresh.clone());
        tokio::spawn(async move {
            let _ = old.close().await;
        });
        fresh
    }
}

fn is_disconnect_error(err: &DbmError) -> bool {
    let msg = err.to_string().to_ascii_lowercase();
    const PATTERNS: &[&str] = &[
        "broken pipe",
        "connection reset",
        "connection closed",
        "connection aborted",
        "connection dropped",
        "connection refused",
        "unexpected eof",
        "early eof",
        "server has gone away",
        "lost connection",
        "not connected",
        "channel closed",
        "send failed",
        "cannot write",
        "timed out",
        "timeout",
        "io error",
        "socket",
        "closed",
        "eof",
    ];
    PATTERNS.iter().any(|p| msg.contains(p))
}

fn is_idempotent_query(kind: DatabaseKind, sql: &str) -> bool {
    let trimmed = sql
        .trim_start()
        .trim_start_matches(|c: char| c.is_whitespace() || c == ';');
    // Skip leading single-line `--` comments
    let mut rest = trimmed;
    while rest.starts_with("--") {
        match rest.find('\n') {
            Some(pos) => rest = rest[pos + 1..].trim_start(),
            None => return false,
        }
    }
    let first_word = rest
        .split(|c: char| c.is_whitespace() || c == '(' || c == ';')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();

    match kind {
        DatabaseKind::Redis => matches!(
            first_word.as_str(),
            "GET"
                | "MGET"
                | "HGET"
                | "HGETALL"
                | "HKEYS"
                | "HVALS"
                | "HLEN"
                | "LRANGE"
                | "LLEN"
                | "SMEMBERS"
                | "SCARD"
                | "ZRANGE"
                | "ZREVRANGE"
                | "ZCARD"
                | "SCAN"
                | "HSCAN"
                | "SSCAN"
                | "ZSCAN"
                | "KEYS"
                | "TYPE"
                | "TTL"
                | "PTTL"
                | "EXISTS"
                | "DBSIZE"
                | "INFO"
                | "PING"
                | "INSPECT"
        ),
        _ => matches!(
            first_word.as_str(),
            "SELECT" | "SHOW" | "EXPLAIN" | "DESC" | "DESCRIBE" | "PRAGMA" | "WITH" | "VALUES"
        ),
    }
}

#[async_trait]
impl DatabaseDriver for ReconnectingDriver {
    async fn ping(&self) -> DbmResult<()> {
        let driver = self.current().await;
        match driver.ping().await {
            Ok(()) => Ok(()),
            Err(err) if is_disconnect_error(&err) => {
                let fresh = self.rebuild(&driver).await;
                fresh.ping().await
            }
            Err(err) => Err(err),
        }
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        let driver = self.current().await;
        match driver.list_databases().await {
            Ok(v) => Ok(v),
            Err(err) if is_disconnect_error(&err) => {
                let fresh = self.rebuild(&driver).await;
                fresh.list_databases().await
            }
            Err(err) => Err(err),
        }
    }

    async fn list_tables(&self, database: &str) -> DbmResult<Vec<String>> {
        let driver = self.current().await;
        match driver.list_tables(database).await {
            Ok(v) => Ok(v),
            Err(err) if is_disconnect_error(&err) => {
                let fresh = self.rebuild(&driver).await;
                fresh.list_tables(database).await
            }
            Err(err) => Err(err),
        }
    }

    async fn list_database_columns(
        &self,
        database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        let driver = self.current().await;
        match driver.list_database_columns(database).await {
            Ok(v) => Ok(v),
            Err(err) if is_disconnect_error(&err) => {
                let fresh = self.rebuild(&driver).await;
                fresh.list_database_columns(database).await
            }
            Err(err) => Err(err),
        }
    }

    async fn primary_key_columns(&self, database: &str, table: &str) -> DbmResult<Vec<String>> {
        let driver = self.current().await;
        match driver.primary_key_columns(database, table).await {
            Ok(v) => Ok(v),
            Err(err) if is_disconnect_error(&err) => {
                let fresh = self.rebuild(&driver).await;
                fresh.primary_key_columns(database, table).await
            }
            Err(err) => Err(err),
        }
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
        let driver = self.current().await;
        match driver.execute_query_with_id(database, sql, query_id).await {
            Ok(res) => Ok(res),
            Err(err) if is_disconnect_error(&err) => {
                let fresh = self.rebuild(&driver).await;
                if is_idempotent_query(self.config.kind, sql) {
                    fresh.execute_query_with_id(database, sql, query_id).await
                } else {
                    Err(DbmError::Query(format!(
                        "连接已断开并已自动重置（写操作未自动重试以防重复提交，请重新执行）。原始错误: {err}"
                    )))
                }
            }
            Err(err) => Err(err),
        }
    }

    async fn cancel_query(&self, query_id: u64) -> DbmResult<()> {
        let driver = self.current().await;
        driver.cancel_query(query_id).await
    }

    async fn close(&self) -> DbmResult<()> {
        let driver = self.current().await;
        driver.close().await
    }
}
