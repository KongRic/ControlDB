use std::collections::HashMap;
use std::time::Instant;

use async_trait::async_trait;
use dbm_core::{
    CellValue, ColumnInfo, ColumnMeta, ConnectionConfig, DatabaseDriver, DbmError, DbmResult,
    QueryResult,
};
use redis::Value;

/// Pure-Rust asynchronous Redis driver backed by `redis-rs` + Tokio.
pub struct RedisDriver {
    config: ConnectionConfig,
}

impl RedisDriver {
    pub fn new(config: &ConnectionConfig) -> Self {
        Self {
            config: config.clone(),
        }
    }

    fn build_url(&self, db_index: i64) -> String {
        let host = &self.config.host;
        let port = self.config.port;
        let user = &self.config.username;
        let pass = &self.config.password;

        let auth = if !user.is_empty() && !pass.is_empty() {
            format!("{}:{}@", percent_encode(user), percent_encode(pass))
        } else if !pass.is_empty() {
            format!(":{}@", percent_encode(pass))
        } else {
            String::new()
        };

        let scheme = if self.config.use_tls { "rediss" } else { "redis" };
        format!("{scheme}://{auth}{host}:{port}/{db_index}")
    }

    fn parse_db_index(database: Option<&str>) -> i64 {
        let Some(raw) = database else {
            return 0;
        };
        let trimmed = raw.trim();
        let digits = trimmed
            .strip_prefix("db")
            .or_else(|| trimmed.strip_prefix("DB"))
            .unwrap_or(trimmed);
        digits.parse::<i64>().unwrap_or(0)
    }

    async fn connect(&self, database: Option<&str>) -> DbmResult<redis::aio::MultiplexedConnection> {
        let db_idx = Self::parse_db_index(database.or_else(|| self.config.database.as_deref()));
        let url = self.build_url(db_idx);
        let client =
            redis::Client::open(url).map_err(|e| DbmError::Connection(e.to_string()))?;
        client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))
    }

    async fn inspect_key(
        &self,
        conn: &mut redis::aio::MultiplexedConnection,
        key: &str,
        started: Instant,
        executed_sql: &str,
    ) -> DbmResult<QueryResult> {
        let key_type: String = redis::cmd("TYPE")
            .arg(key)
            .query_async(conn)
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let ttl: i64 = redis::cmd("TTL")
            .arg(key)
            .query_async(conn)
            .await
            .unwrap_or(-1);
        let ttl_label = match ttl {
            -1 => "Permanent (-1)".to_string(),
            -2 => "Not Found (-2)".to_string(),
            s => format!("{s}s"),
        };

        let (columns, rows) = match key_type.as_str() {
            "string" => {
                let val: Value = redis::cmd("GET")
                    .arg(key)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbmError::Query(e.to_string()))?;
                (
                    vec![
                        col("key"),
                        col("type"),
                        col("ttl"),
                        col("value"),
                    ],
                    vec![vec![
                        CellValue::Text(key.to_string()),
                        CellValue::Text(key_type),
                        CellValue::Text(ttl_label),
                        redis_value_to_cell(&val),
                    ]],
                )
            }
            "hash" => {
                let val: Value = redis::cmd("HGETALL")
                    .arg(key)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbmError::Query(e.to_string()))?;
                let mut rows = Vec::new();
                if let Value::Array(items) = val {
                    for pair in items.chunks(2) {
                        let f = pair.first().map(redis_value_to_cell).unwrap_or(CellValue::Null);
                        let v = pair.get(1).map(redis_value_to_cell).unwrap_or(CellValue::Null);
                        rows.push(vec![f, v, CellValue::Text(ttl_label.clone())]);
                    }
                } else if let Value::Map(entries) = val {
                    for (k, v) in entries {
                        rows.push(vec![
                            redis_value_to_cell(&k),
                            redis_value_to_cell(&v),
                            CellValue::Text(ttl_label.clone()),
                        ]);
                    }
                }
                (vec![col("field"), col("value"), col("ttl")], rows)
            }
            "list" => {
                let val: Value = redis::cmd("LRANGE")
                    .arg(key)
                    .arg(0)
                    .arg(499)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbmError::Query(e.to_string()))?;
                let mut rows = Vec::new();
                if let Value::Array(items) = val {
                    for (idx, item) in items.iter().enumerate() {
                        rows.push(vec![
                            CellValue::Int(idx as i64),
                            redis_value_to_cell(item),
                            CellValue::Text(ttl_label.clone()),
                        ]);
                    }
                }
                (vec![col("index"), col("value"), col("ttl")], rows)
            }
            "set" => {
                let val: Value = redis::cmd("SMEMBERS")
                    .arg(key)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbmError::Query(e.to_string()))?;
                let mut rows = Vec::new();
                let items = match val {
                    Value::Array(v) | Value::Set(v) => v,
                    other => vec![other],
                };
                for (idx, item) in items.iter().enumerate() {
                    rows.push(vec![
                        CellValue::Int(idx as i64),
                        redis_value_to_cell(item),
                        CellValue::Text(ttl_label.clone()),
                    ]);
                }
                (vec![col("index"), col("member"), col("ttl")], rows)
            }
            "zset" => {
                let val: Value = redis::cmd("ZRANGE")
                    .arg(key)
                    .arg(0)
                    .arg(499)
                    .arg("WITHSCORES")
                    .query_async(conn)
                    .await
                    .map_err(|e| DbmError::Query(e.to_string()))?;
                let mut rows = Vec::new();
                if let Value::Array(items) = val {
                    for pair in items.chunks(2) {
                        let m = pair.first().map(redis_value_to_cell).unwrap_or(CellValue::Null);
                        let s = pair.get(1).map(redis_value_to_cell).unwrap_or(CellValue::Null);
                        rows.push(vec![m, s, CellValue::Text(ttl_label.clone())]);
                    }
                }
                (vec![col("member"), col("score"), col("ttl")], rows)
            }
            "none" => (
                vec![col("key"), col("status")],
                vec![vec![
                    CellValue::Text(key.to_string()),
                    CellValue::Text("Key does not exist or has expired".to_string()),
                ]],
            ),
            other => (
                vec![col("key"), col("type"), col("ttl")],
                vec![vec![
                    CellValue::Text(key.to_string()),
                    CellValue::Text(other.to_string()),
                    CellValue::Text(ttl_label),
                ]],
            ),
        };

        let affected_rows = rows.len() as u64;
        Ok(QueryResult {
            columns,
            rows,
            affected_rows,
            elapsed_ms: started.elapsed().as_millis(),
            executed_sql: executed_sql.to_string(),
        })
    }
}

#[async_trait]
impl DatabaseDriver for RedisDriver {
    async fn ping(&self) -> DbmResult<()> {
        let mut conn = self.connect(None).await?;
        let _: Value = redis::cmd("PING")
            .query_async(&mut conn)
            .await
            .map_err(|e| DbmError::Connection(e.to_string()))?;
        Ok(())
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        let mut conn = self.connect(None).await?;
        let count: usize = match redis::cmd("CONFIG")
            .arg("GET")
            .arg("databases")
            .query_async::<Vec<String>>(&mut conn)
            .await
        {
            Ok(items) if items.len() >= 2 => items[1].parse::<usize>().unwrap_or(16).clamp(1, 64),
            _ => 16,
        };
        Ok((0..count).map(|i| format!("db{i}")).collect())
    }

    async fn list_tables(&self, database: &str) -> DbmResult<Vec<String>> {
        let mut conn = self.connect(Some(database)).await?;
        let mut keys: Vec<String> = Vec::new();
        let mut cursor: u64 = 0;

        // Non-blocking SCAN up to 500 keys so production Redis is never stalled.
        for _ in 0..10 {
            let (next_cursor, batch): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("COUNT")
                .arg(100)
                .query_async(&mut conn)
                .await
                .map_err(|e| DbmError::Query(e.to_string()))?;

            keys.extend(batch);
            cursor = next_cursor;
            if cursor == 0 || keys.len() >= 500 {
                break;
            }
        }

        keys.sort();
        keys.dedup();
        Ok(keys)
    }

    async fn list_database_columns(
        &self,
        _database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        Ok(HashMap::new())
    }

    async fn execute_query(&self, database: Option<&str>, sql: &str) -> DbmResult<QueryResult> {
        let started = Instant::now();
        let tokens = parse_redis_command(sql);
        let Some((cmd_name, args)) = tokens.split_first() else {
            return Err(DbmError::Query("Redis command is empty".into()));
        };

        let mut conn = self.connect(database).await?;

        if cmd_name.eq_ignore_ascii_case("INSPECT") {
            let Some(key) = args.first() else {
                return Err(DbmError::Query("Usage: INSPECT <key>".into()));
            };
            return self.inspect_key(&mut conn, key, started, sql).await;
        }

        let mut command = redis::cmd(cmd_name);
        for arg in args {
            command.arg(arg);
        }

        let value: Value = command
            .query_async(&mut conn)
            .await
            .map_err(|e| DbmError::Query(e.to_string()))?;

        let (columns, rows) = redis_result_to_table(value);
        let affected_rows = rows.len() as u64;
        Ok(QueryResult {
            columns,
            rows,
            affected_rows,
            elapsed_ms: started.elapsed().as_millis(),
            executed_sql: sql.to_string(),
        })
    }

    async fn close(&self) -> DbmResult<()> {
        Ok(())
    }
}

fn col(name: &str) -> ColumnMeta {
    ColumnMeta {
        name: name.to_string(),
        type_name: "REDIS".to_string(),
    }
}

fn redis_value_to_cell(val: &Value) -> CellValue {
    match val {
        Value::Nil => CellValue::Null,
        Value::Int(i) => CellValue::Int(*i),
        Value::Double(f) => CellValue::Float(*f),
        Value::Boolean(b) => CellValue::Bool(*b),
        Value::Okay => CellValue::Text("OK".to_string()),
        Value::SimpleString(s) => CellValue::Text(s.clone()),
        Value::BulkString(bytes) => match String::from_utf8(bytes.clone()) {
            Ok(s) => CellValue::Text(s),
            Err(_) => CellValue::Bytes(bytes.clone()),
        },
        other => CellValue::Text(format!("{other:?}")),
    }
}

fn redis_result_to_table(val: Value) -> (Vec<ColumnMeta>, Vec<Vec<CellValue>>) {
    match val {
        Value::Array(items) | Value::Set(items) => {
            let rows = items
                .iter()
                .enumerate()
                .map(|(idx, item)| vec![CellValue::Int(idx as i64), redis_value_to_cell(item)])
                .collect();
            (vec![col("index"), col("value")], rows)
        }
        Value::Map(entries) => {
            let rows = entries
                .iter()
                .map(|(k, v)| vec![redis_value_to_cell(k), redis_value_to_cell(v)])
                .collect();
            (vec![col("field"), col("value")], rows)
        }
        other => (vec![col("result")], vec![vec![redis_value_to_cell(&other)]]),
    }
}

fn parse_redis_command(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quote: Option<char> = None;
    let mut chars = input.trim().chars().peekable();

    while let Some(ch) = chars.next() {
        if let Some(q) = in_quote {
            if ch == '\\' && q == '"' {
                if let Some(escaped) = chars.next() {
                    current.push(escaped);
                }
            } else if ch == q {
                in_quote = None;
            } else {
                current.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
        } else if ch.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
