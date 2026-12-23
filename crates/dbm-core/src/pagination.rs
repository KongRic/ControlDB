/// Default number of rows returned per page when a SELECT query omits `LIMIT`.
pub const DEFAULT_PAGE_SIZE: usize = 1000;

/// Result of preparing a user SQL query for optional auto-pagination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedQuery {
    /// Actual SQL sent to the database server.
    pub sql: String,
    /// Whether automatic `LIMIT/OFFSET` pagination was injected.
    pub auto_paginated: bool,
    /// Requested page size (when `auto_paginated` is true, `sql` fetches `page_size + 1` rows
    /// so the caller can detect whether a next page exists without running `COUNT(*)`).
    pub page_size: usize,
}

/// Prepare a SQL statement for execution at 1-based `page` with `page_size` rows per page.
///
/// Auto-pagination is applied only when:
/// 1. The query starts with `SELECT` or `WITH` (ignoring leading comments/whitespace).
/// 2. There is no top-level `LIMIT` clause (outside parentheses, strings, and comments).
/// 3. The statement does not contain multiple `;`-separated queries.
pub fn prepare_paginated_sql(raw_sql: &str, page: usize, page_size: usize) -> PreparedQuery {
    let trimmed = raw_sql.trim();
    let without_trailing_semi = trimmed.trim_end_matches(|c: char| c.is_whitespace() || c == ';');

    if !should_auto_paginate(without_trailing_semi) {
        return PreparedQuery {
            sql: trimmed.to_string(),
            auto_paginated: false,
            page_size,
        };
    }

    let page_index = page.saturating_sub(1);
    let offset = page_index.saturating_mul(page_size);
    let fetch_limit = page_size.saturating_add(1);

    let sql = if offset == 0 {
        format!("{without_trailing_semi} LIMIT {fetch_limit}")
    } else {
        format!("{without_trailing_semi} LIMIT {fetch_limit} OFFSET {offset}")
    };

    PreparedQuery {
        sql,
        auto_paginated: true,
        page_size,
    }
}

fn should_auto_paginate(sql: &str) -> bool {
    let tokens = scan_top_level_tokens(sql);
    let Some(first) = tokens.first() else {
        return false;
    };

    if !first.eq_ignore_ascii_case("SELECT") && !first.eq_ignore_ascii_case("WITH") {
        return false;
    }

    // Skip multi-statement scripts and queries that already declare a top-level LIMIT.
    for token in &tokens {
        if token == ";" || token.eq_ignore_ascii_case("LIMIT") {
            return false;
        }
    }

    true
}

/// Lightweight SQL lexer that collects top-level (paren depth == 0) keywords and `;`
/// while ignoring string literals, quoted identifiers, and SQL comments.
fn scan_top_level_tokens(sql: &str) -> Vec<String> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut depth: usize = 0;
    let mut tokens = Vec::new();

    while i < len {
        let b = bytes[i];

        // Whitespace
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Line comment: -- ... or # ...
        if (b == b'-' && i + 1 < len && bytes[i + 1] == b'-') || b == b'#' {
            i += if b == b'-' { 2 } else { 1 };
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Block comment: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }

        // Quoted string or identifier: '...', "...", `...`
        if b == b'\'' || b == b'"' || b == b'`' {
            let quote = b;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && quote != b'`' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == quote {
                    if i + 1 < len && bytes[i + 1] == quote {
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
            depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }

        if b == b';' {
            if depth == 0 {
                tokens.push(";".to_string());
            }
            i += 1;
            continue;
        }

        // Identifier / keyword
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if depth == 0 {
                tokens.push(sql[start..i].to_string());
            }
            continue;
        }

        i += 1;
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_default_limit_on_select_without_limit() {
        let p1 = prepare_paginated_sql("SELECT * FROM users;", 1, DEFAULT_PAGE_SIZE);
        assert!(p1.auto_paginated);
        assert_eq!(p1.sql, "SELECT * FROM users LIMIT 1001");

        let p2 = prepare_paginated_sql("SELECT * FROM users;", 2, DEFAULT_PAGE_SIZE);
        assert!(p2.auto_paginated);
        assert_eq!(p2.sql, "SELECT * FROM users LIMIT 1001 OFFSET 1000");
    }

    #[test]
    fn preserves_explicit_top_level_limit() {
        let p = prepare_paginated_sql("SELECT * FROM users LIMIT 50;", 1, DEFAULT_PAGE_SIZE);
        assert!(!p.auto_paginated);
        assert_eq!(p.sql, "SELECT * FROM users LIMIT 50;");
    }

    #[test]
    fn ignores_limit_inside_subquery() {
        let p = prepare_paginated_sql(
            "SELECT * FROM (SELECT * FROM users LIMIT 5) t",
            1,
            DEFAULT_PAGE_SIZE,
        );
        assert!(p.auto_paginated);
        assert_eq!(
            p.sql,
            "SELECT * FROM (SELECT * FROM users LIMIT 5) t LIMIT 1001"
        );
    }

    #[test]
    fn skips_non_select_queries() {
        let p = prepare_paginated_sql("SHOW TABLES;", 1, DEFAULT_PAGE_SIZE);
        assert!(!p.auto_paginated);
        assert_eq!(p.sql, "SHOW TABLES;");
    }
}
