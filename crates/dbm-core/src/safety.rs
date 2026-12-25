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
}

