use crate::formatter::split_sql_statements;

/// Risk classification for SQL or Redis commands before execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlRisk {
    Safe,
    WriteOnReadOnly { verb: String },
    DropStatement { target: String },
    TruncateStatement,
    UpdateWithoutWhere,
    DeleteWithoutWhere,
    RedisFlush,
}

impl SqlRisk {
    pub fn is_safe(&self) -> bool {
        matches!(self, SqlRisk::Safe)
    }

    pub fn is_blocked_readonly(&self) -> bool {
        matches!(self, SqlRisk::WriteOnReadOnly { .. })
    }
}

/// Strict rejection reason returned by [`validate_agent_readonly_sql`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentSqlViolation {
    Empty,
    MultipleStatements,
    ConditionalComment,
    DisallowedVerb { verb: String },
    ForbiddenKeyword { keyword: String },
    ForbiddenClause { clause: &'static str },
}

impl std::fmt::Display for AgentSqlViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentSqlViolation::Empty => write!(f, "SQL statement is empty"),
            AgentSqlViolation::MultipleStatements => {
                write!(f, "multiple statements are not allowed for agent execution")
            }
            AgentSqlViolation::ConditionalComment => {
                write!(f, "executable conditional comments (/*!) are not allowed")
            }
            AgentSqlViolation::DisallowedVerb { verb } => {
                write!(f, "statement verb '{verb}' is not in the read-only allowlist")
            }
            AgentSqlViolation::ForbiddenKeyword { keyword } => {
                write!(f, "forbidden keyword '{keyword}' detected in agent SQL")
            }
            AgentSqlViolation::ForbiddenClause { clause } => {
                write!(f, "forbidden clause '{clause}' detected in agent SQL")
            }
        }
    }
}

impl std::error::Error for AgentSqlViolation {}

/// Strict read-only allowlist validator for AI-generated SQL / Redis commands.
///
/// Enforces:
/// 1. Exactly one non-empty statement (blocks `;`-chained injection).
/// 2. No MySQL executable conditional comments (`/*!`).
/// 3. Leading verb must be in the strict read-only allowlist.
/// 4. No write, DDL, permission, procedural, session-mutating, or DoS keywords anywhere.
/// 5. No file-export or locking clauses (`INTO OUTFILE`, `INTO DUMPFILE`, `FOR UPDATE`, `FOR SHARE`, `LOCK IN`).
pub fn validate_agent_readonly_sql(input: &str) -> Result<(), AgentSqlViolation> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AgentSqlViolation::Empty);
    }

    if has_conditional_comment(trimmed) {
        return Err(AgentSqlViolation::ConditionalComment);
    }

    let stmts = split_sql_statements(trimmed);
    let stmt = match stmts.as_slice() {
        [] => return Err(AgentSqlViolation::Empty),
        [only] => only.trim(),
        _ => return Err(AgentSqlViolation::MultipleStatements),
    };
    if stmt.is_empty() {
        return Err(AgentSqlViolation::Empty);
    }

    let tokens = scan_significant_words(stmt);
    let Some(first) = tokens.first() else {
        return Err(AgentSqlViolation::Empty);
    };
    let first_upper = first.to_ascii_uppercase();

    if !is_agent_allowed_verb(&first_upper) {
        return Err(AgentSqlViolation::DisallowedVerb { verb: first_upper });
    }

    let upper_tokens: Vec<String> = tokens.iter().map(|t| t.to_ascii_uppercase()).collect();

    for tok in &upper_tokens {
        if is_agent_forbidden_keyword(tok) {
            return Err(AgentSqlViolation::ForbiddenKeyword {
                keyword: tok.clone(),
            });
        }
    }

    for pair in upper_tokens.windows(2) {
        match (pair[0].as_str(), pair[1].as_str()) {
            ("INTO", "OUTFILE") => {
                return Err(AgentSqlViolation::ForbiddenClause {
                    clause: "INTO OUTFILE",
                });
            }
            ("INTO", "DUMPFILE") => {
                return Err(AgentSqlViolation::ForbiddenClause {
                    clause: "INTO DUMPFILE",
                });
            }
            ("FOR", "UPDATE") => {
                return Err(AgentSqlViolation::ForbiddenClause {
                    clause: "FOR UPDATE",
                });
            }
            ("FOR", "SHARE") => {
                return Err(AgentSqlViolation::ForbiddenClause {
                    clause: "FOR SHARE",
                });
            }
            ("LOCK", "IN") => {
                return Err(AgentSqlViolation::ForbiddenClause { clause: "LOCK IN" });
            }
            _ => {}
        }
    }

    Ok(())
}

fn is_agent_allowed_verb(verb_upper: &str) -> bool {
    matches!(
        verb_upper,
        // SQL read-only
        "SELECT"
            | "WITH"
            | "EXPLAIN"
            | "SHOW"
            | "DESCRIBE"
            | "DESC"
            | "VALUES"
            // Redis read-only
            | "GET"
            | "MGET"
            | "EXISTS"
            | "TYPE"
            | "TTL"
            | "PTTL"
            | "STRLEN"
            | "HGET"
            | "HMGET"
            | "HGETALL"
            | "HKEYS"
            | "HVALS"
            | "HLEN"
            | "HEXISTS"
            | "LRANGE"
            | "LLEN"
            | "LINDEX"
            | "SMEMBERS"
            | "SCARD"
            | "SISMEMBER"
            | "ZRANGE"
            | "ZREVRANGE"
            | "ZRANGEBYSCORE"
            | "ZCARD"
            | "ZSCORE"
            | "ZRANK"
            | "ZCOUNT"
            | "SCAN"
            | "HSCAN"
            | "SSCAN"
            | "ZSCAN"
            | "INFO"
            | "DBSIZE"
            | "PING"
            | "TIME"
            | "MEMORY"
            | "OBJECT"
    )
}

fn is_agent_forbidden_keyword(tok_upper: &str) -> bool {
    matches!(
        tok_upper,
        "INSERT"
            | "UPDATE"
            | "DELETE"
            | "REPLACE"
            | "MERGE"
            | "UPSERT"
            | "DROP"
            | "TRUNCATE"
            | "ALTER"
            | "CREATE"
            | "RENAME"
            | "GRANT"
            | "REVOKE"
            | "CALL"
            | "EXEC"
            | "EXECUTE"
            | "DO"
            | "SET"
            | "COPY"
            | "VACUUM"
            | "REINDEX"
            | "ATTACH"
            | "DETACH"
            | "PRAGMA"
            | "EVAL"
            | "EVALSHA"
            | "CONFIG"
            | "FLUSHDB"
            | "FLUSHALL"
            | "DEL"
            | "UNLINK"
            | "KEYS"
            | "KILL"
            | "SHUTDOWN"
            | "LOAD_FILE"
            | "BENCHMARK"
            | "SLEEP"
            | "PG_SLEEP"
            | "PG_TERMINATE_BACKEND"
            | "PG_CANCEL_BACKEND"
    )
}

/// Returns true if the SQL contains an unquoted MySQL conditional comment (`/*!`).
fn has_conditional_comment(sql: &str) -> bool {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        // Line comment --
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Quoted literal or identifier
        if b == b'\'' || b == b'"' || b == b'`' {
            let q = b;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && q != b'`' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == q {
                    if i + 1 < len && bytes[i + 1] == q {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // Block comment: flag executable /*! comments
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            if i + 2 < len && bytes[i + 2] == b'!' {
                return true;
            }
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        i += 1;
    }

    false
}

/// Analyze one or more SQL/Redis statements for read-only violations and destructive operations.
pub fn analyze_sql_risk(input: &str, read_only: bool) -> SqlRisk {
    let stmts = split_sql_statements(input);
    let candidates: Vec<&str> = if stmts.is_empty() {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return SqlRisk::Safe;
        }
        vec![trimmed]
    } else {
        stmts.iter().map(String::as_str).collect()
    };

    let mut worst_danger: Option<SqlRisk> = None;

    for stmt in candidates {
        let tokens = scan_significant_words(stmt);
        let Some(first) = tokens.first() else {
            continue;
        };
        let first_upper = first.to_ascii_uppercase();

        if read_only && is_write_verb(&first_upper, &tokens) {
            return SqlRisk::WriteOnReadOnly { verb: first_upper };
        }

        if worst_danger.is_none() {
            match first_upper.as_str() {
                "DROP" => {
                    let target = tokens
                        .get(1)
                        .map(|s| s.to_ascii_uppercase())
                        .unwrap_or_else(|| "OBJECT".to_string());
                    worst_danger = Some(SqlRisk::DropStatement { target });
                }
                "TRUNCATE" => {
                    worst_danger = Some(SqlRisk::TruncateStatement);
                }
                "DELETE" => {
                    if !has_top_level_where(stmt) {
                        worst_danger = Some(SqlRisk::DeleteWithoutWhere);
                    }
                }
                "UPDATE" => {
                    if !has_top_level_where(stmt) {
                        worst_danger = Some(SqlRisk::UpdateWithoutWhere);
                    }
                }
                "FLUSHDB" | "FLUSHALL" => {
                    worst_danger = Some(SqlRisk::RedisFlush);
                }
                _ => {}
            }
        }
    }

    worst_danger.unwrap_or(SqlRisk::Safe)
}

fn is_write_verb(first_upper: &str, tokens: &[String]) -> bool {
    if matches!(
        first_upper,
        "INSERT"
            | "UPDATE"
            | "DELETE"
            | "REPLACE"
            | "MERGE"
            | "UPSERT"
            | "DROP"
            | "TRUNCATE"
            | "ALTER"
            | "CREATE"
            | "RENAME"
            | "GRANT"
            | "REVOKE"
            | "VACUUM"
            | "REINDEX"
            | "LOAD"
            | "COPY"
            | "DEL"
            | "UNLINK"
            | "SET"
            | "MSET"
            | "SETEX"
            | "PSETEX"
            | "HSET"
            | "HDEL"
            | "LPUSH"
            | "RPUSH"
            | "LPOP"
            | "RPOP"
            | "SADD"
            | "SREM"
            | "ZADD"
            | "ZREM"
            | "INCR"
            | "DECR"
            | "EXPIRE"
            | "PERSIST"
            | "FLUSHDB"
            | "FLUSHALL"
    ) {
        return true;
    }
    // WITH ... INSERT / UPDATE / DELETE
    if first_upper == "WITH" {
        return tokens.iter().skip(1).any(|w| {
            matches!(
                w.to_ascii_uppercase().as_str(),
                "INSERT" | "UPDATE" | "DELETE" | "MERGE"
            )
        });
    }
    false
}

/// Extract non-comment words (unquoted identifiers/keywords) from a SQL statement.
fn scan_significant_words(sql: &str) -> Vec<String> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut words = Vec::new();

    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Line comment --
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        // Quoted literal or identifier: skip content so words inside quotes don't trigger
        if b == b'\'' || b == b'"' || b == b'`' {
            let q = b;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && q != b'`' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == q {
                    if i + 1 < len && bytes[i + 1] == q {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            words.push(sql[start..i].to_string());
            continue;
        }
        i += 1;
    }

    words
}

/// Returns true if the SQL statement contains a top-level (paren_depth == 0) `WHERE` keyword.
fn has_top_level_where(sql: &str) -> bool {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut paren_depth = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        if b == b'\'' || b == b'"' || b == b'`' {
            let q = b;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && q != b'`' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == q {
                    if i + 1 < len && bytes[i + 1] == q {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b'(' {
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if paren_depth == 0 && sql[start..i].eq_ignore_ascii_case("WHERE") {
                return true;
            }
            continue;
        }
        i += 1;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_blocks_writes_including_cte_and_redis() {
        assert_eq!(analyze_sql_risk("SELECT * FROM users;", true), SqlRisk::Safe);
        assert_eq!(analyze_sql_risk("GET session:1", true), SqlRisk::Safe);

        assert_eq!(
            analyze_sql_risk("INSERT INTO users (id) VALUES (1);", true),
            SqlRisk::WriteOnReadOnly {
                verb: "INSERT".to_string()
            }
        );
        assert_eq!(
            analyze_sql_risk(
                "WITH old AS (SELECT id FROM t) DELETE FROM t WHERE id IN (SELECT id FROM old);",
                true
            ),
            SqlRisk::WriteOnReadOnly {
                verb: "WITH".to_string()
            }
        );
        assert_eq!(
            analyze_sql_risk("SET session:1 ok", true),
            SqlRisk::WriteOnReadOnly {
                verb: "SET".to_string()
            }
        );
    }

    #[test]
    fn detects_drop_truncate_and_redis_flush() {
        assert_eq!(
            analyze_sql_risk("DROP TABLE users;", false),
            SqlRisk::DropStatement {
                target: "TABLE".to_string()
            }
        );
        assert_eq!(
            analyze_sql_risk("TRUNCATE TABLE audit_logs;", false),
            SqlRisk::TruncateStatement
        );
        assert_eq!(analyze_sql_risk("FLUSHALL", false), SqlRisk::RedisFlush);
        assert_eq!(analyze_sql_risk("flushdb", false), SqlRisk::RedisFlush);
    }

    #[test]
    fn detects_update_and_delete_without_top_level_where() {
        assert_eq!(
            analyze_sql_risk("UPDATE users SET status = 0;", false),
            SqlRisk::UpdateWithoutWhere
        );
        assert_eq!(
            analyze_sql_risk("DELETE FROM users;", false),
            SqlRisk::DeleteWithoutWhere
        );
        assert_eq!(
            analyze_sql_risk("UPDATE users SET status = 0 WHERE id = 42;", false),
            SqlRisk::Safe
        );
        assert_eq!(
            analyze_sql_risk("DELETE FROM users WHERE id = 42;", false),
            SqlRisk::Safe
        );
        // A WHERE clause inside a subquery must NOT satisfy top-level WHERE.
        assert_eq!(
            analyze_sql_risk(
                "UPDATE users SET cnt = (SELECT COUNT(*) FROM orders WHERE orders.uid = users.id);",
                false
            ),
            SqlRisk::UpdateWithoutWhere
        );
    }

    #[test]
    fn ignores_comments_and_quoted_keywords() {
        assert_eq!(
            analyze_sql_risk("-- DROP TABLE users\nSELECT 'DELETE FROM t' AS msg;", true),
            SqlRisk::Safe
        );
        assert_eq!(
            analyze_sql_risk(
                "/* leading comment */ DELETE FROM users /* WHERE id = 1 */;",
                false
            ),
            SqlRisk::DeleteWithoutWhere
        );
        assert_eq!(
            analyze_sql_risk("UPDATE users SET note = 'WHERE id = 1';", false),
            SqlRisk::UpdateWithoutWhere
        );
    }

    #[test]
    fn agent_readonly_allows_safe_queries_and_redis_reads() {
        assert_eq!(
            validate_agent_readonly_sql("SELECT id, name, created_at, updated_at, deleted_at FROM users WHERE status = 1 LIMIT 50;"),
            Ok(())
        );
        assert_eq!(
            validate_agent_readonly_sql("WITH top_users AS (SELECT id FROM orders GROUP BY id) SELECT * FROM top_users;"),
            Ok(())
        );
        assert_eq!(validate_agent_readonly_sql("EXPLAIN SELECT * FROM users;"), Ok(()));
        assert_eq!(validate_agent_readonly_sql("SHOW TABLES;"), Ok(()));
        assert_eq!(validate_agent_readonly_sql("DESCRIBE users;"), Ok(()));
        assert_eq!(validate_agent_readonly_sql("GET user:100"), Ok(()));
        assert_eq!(validate_agent_readonly_sql("HGETALL session:abc"), Ok(()));
    }

    #[test]
    fn agent_readonly_rejects_multi_statement_comments_and_dangers() {
        assert_eq!(validate_agent_readonly_sql("   "), Err(AgentSqlViolation::Empty));
        assert_eq!(
            validate_agent_readonly_sql("SELECT 1; DROP TABLE users;"),
            Err(AgentSqlViolation::MultipleStatements)
        );
        assert_eq!(
            validate_agent_readonly_sql("SELECT /*!50000 1 */;"),
            Err(AgentSqlViolation::ConditionalComment)
        );
        assert_eq!(
            validate_agent_readonly_sql("DROP TABLE users;"),
            Err(AgentSqlViolation::DisallowedVerb {
                verb: "DROP".to_string()
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("CALL dangerous_proc();"),
            Err(AgentSqlViolation::DisallowedVerb {
                verb: "CALL".to_string()
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("WITH x AS (DELETE FROM users RETURNING id) SELECT * FROM x;"),
            Err(AgentSqlViolation::ForbiddenKeyword {
                keyword: "DELETE".to_string()
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("EXPLAIN ANALYZE DELETE FROM users WHERE id = 1;"),
            Err(AgentSqlViolation::ForbiddenKeyword {
                keyword: "DELETE".to_string()
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("SELECT * FROM users INTO OUTFILE '/tmp/dump.csv';"),
            Err(AgentSqlViolation::ForbiddenClause {
                clause: "INTO OUTFILE"
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("SELECT * FROM users FOR UPDATE;"),
            Err(AgentSqlViolation::ForbiddenClause {
                clause: "FOR UPDATE"
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("SELECT BENCHMARK(1000000, MD5('x'));"),
            Err(AgentSqlViolation::ForbiddenKeyword {
                keyword: "BENCHMARK".to_string()
            })
        );
        assert_eq!(
            validate_agent_readonly_sql("KEYS *"),
            Err(AgentSqlViolation::DisallowedVerb {
                verb: "KEYS".to_string()
            })
        );
    }
}

