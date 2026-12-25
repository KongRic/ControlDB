use std::collections::{HashMap, HashSet};

use dbm_core::ColumnInfo;

use crate::state::WorkspaceState;

const MAX_SUGGESTIONS: usize = 30;
pub const COMPLETION_VISIBLE_ROWS: usize = 8;

const SQL_KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "AND",
    "OR",
    "NOT",
    "IN",
    "LIKE",
    "BETWEEN",
    "IS NULL",
    "IS NOT NULL",
    "ORDER BY",
    "GROUP BY",
    "HAVING",
    "LIMIT",
    "OFFSET",
    "ASC",
    "DESC",
    "DISTINCT",
    "AS",
    "JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "INNER JOIN",
    "ON",
    "UNION",
    "UNION ALL",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "COUNT(",
    "SUM(",
    "AVG(",
    "MIN(",
    "MAX(",
    "INSERT INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE FROM",
    "CREATE TABLE",
    "ALTER TABLE",
    "DROP TABLE",
    "SHOW DATABASES",
    "SHOW TABLES",
    "SHOW CREATE TABLE",
    "DESCRIBE",
    "EXPLAIN",
    "USE",
    "WITH",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Keyword,
    Database,
    Table,
    Column,
    Key,
}

impl CompletionKind {
    pub fn badge(self) -> &'static str {
        match self {
            CompletionKind::Keyword => "KW",
            CompletionKind::Database => "DB",
            CompletionKind::Table => "TBL",
            CompletionKind::Column => "COL",
            CompletionKind::Key => "KEY",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub detail: String,
    pub kind: CompletionKind,
}

#[derive(Debug, Clone)]
pub struct CompletionMatch {
    pub replace_start: usize,
    pub replace_end: usize,
    pub caret_line: usize,
    pub caret_col: usize,
    pub selected_index: usize,
    pub scroll_offset: usize,
    pub items: Vec<CompletionItem>,
}

/// Detect if the caret is currently after `<database_name>.` (with or without a table prefix)
/// so the app can lazily fetch that database's tables on demand for autocomplete.
pub fn detect_qualifier_database(
    sql: &str,
    caret_offset: usize,
    workspace: &WorkspaceState,
) -> Option<String> {
    let caret = clamp_to_char_boundary(sql, caret_offset);
    let before = &sql[..caret];
    let (qualifier, _prefix, _replace_start) = extract_token_at_caret(before);
    let qual_clean = qualifier?.trim_matches('`');
    if qual_clean.is_empty() {
        return None;
    }
    let conn_id = workspace.active_connection_id.as_deref()?;
    let databases = workspace.databases_by_conn.get(conn_id)?;
    databases
        .iter()
        .find(|db| db.eq_ignore_ascii_case(qual_clean))
        .cloned()
}

const REDIS_COMMANDS: &[&str] = &[
    "INSPECT",
    "GET",
    "SET",
    "DEL",
    "EXISTS",
    "EXPIRE",
    "TTL",
    "PTTL",
    "TYPE",
    "SCAN",
    "KEYS",
    "MGET",
    "INCR",
    "DECR",
    "HGET",
    "HSET",
    "HGETALL",
    "HDEL",
    "HKEYS",
    "HLEN",
    "LPUSH",
    "RPUSH",
    "LPOP",
    "RPOP",
    "LRANGE",
    "LLEN",
    "SADD",
    "SREM",
    "SMEMBERS",
    "SCARD",
    "ZADD",
    "ZRANGE",
    "ZREVRANGE",
    "ZSCORE",
    "ZCARD",
    "INFO",
    "DBSIZE",
    "PING",
];

/// Compute context-aware SQL (or Redis command) completion suggestions
/// for the given editor text and UTF-8 caret byte offset.
pub fn compute_completions(
    sql: &str,
    caret_offset: usize,
    workspace: &WorkspaceState,
) -> Option<CompletionMatch> {
    let caret = clamp_to_char_boundary(sql, caret_offset);
    let before = &sql[..caret];
    let conn_id = workspace.active_connection_id.as_deref();
    let active_db = workspace.active_database.as_deref();

    // Redis-specific command & cached key completion.
    // Redis keys commonly contain `:`, `-`, `.`, `{`, `}`, so extract the full
    // whitespace-delimited token rather than splitting on `:` to avoid duplicating prefixes.
    if workspace
        .active_connection()
        .is_some_and(|c| c.kind == dbm_core::DatabaseKind::Redis)
    {
        let (prefix, replace_start) = extract_redis_token_at_caret(before);
        if prefix.is_empty() {
            return None;
        }
        let prefix_lower = prefix.to_ascii_lowercase();
        let line_before_token = before[..replace_start]
            .rsplit('\n')
            .next()
            .unwrap_or("");
        let is_first_token = line_before_token.trim().is_empty();

        let mut items = Vec::new();
        let mut seen = HashSet::new();
        if is_first_token {
            for &cmd in REDIS_COMMANDS {
                if matches_query(cmd, &prefix_lower) && seen.insert(format!("rcmd:{cmd}")) {
                    items.push(CompletionItem {
                        label: cmd.to_string(),
                        insert_text: cmd.to_string(),
                        detail: "Redis".to_string(),
                        kind: CompletionKind::Keyword,
                    });
                }
            }
        }
        if let (Some(cid), Some(db)) = (conn_id, active_db)
            && let Some(keys) = workspace.tables_by_db.get(&(cid.to_string(), db.to_string()))
        {
            for k in keys {
                if matches_query(k, &prefix_lower) && seen.insert(format!("rkey:{k}")) {
                    items.push(CompletionItem {
                        label: k.clone(),
                        insert_text: k.clone(),
                        detail: db.to_string(),
                        kind: CompletionKind::Key,
                    });
                }
            }
        }
        if items.is_empty() {
            return None;
        }
        items.sort_by(|a, b| {
            let a_starts = a.label.to_ascii_lowercase().starts_with(&prefix_lower);
            let b_starts = b.label.to_ascii_lowercase().starts_with(&prefix_lower);
            b_starts
                .cmp(&a_starts)
                .then_with(|| a.label.len().cmp(&b.label.len()))
                .then_with(|| a.label.cmp(&b.label))
        });
        items.truncate(MAX_SUGGESTIONS);
        let (caret_line, caret_col) = compute_caret_position(before);
        return Some(CompletionMatch {
            replace_start,
            replace_end: caret,
            caret_line,
            caret_col,
            selected_index: 0,
            scroll_offset: 0,
            items,
        });
    }

    let (qualifier, prefix, replace_start) = extract_token_at_caret(before);

    // Require at least 1 character unless user just typed `something.`
    if qualifier.is_none() && prefix.is_empty() {
        return None;
    }

    let prefix_lower = prefix.to_ascii_lowercase();

    let databases: Vec<String> = conn_id
        .and_then(|cid| workspace.databases_by_conn.get(cid))
        .cloned()
        .unwrap_or_default();

    let active_tables: Vec<String> = match (conn_id, active_db) {
        (Some(cid), Some(db)) => workspace
            .tables_by_db
            .get(&(cid.to_string(), db.to_string()))
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    };

    let active_columns: Option<&HashMap<String, Vec<ColumnInfo>>> = match (conn_id, active_db) {
        (Some(cid), Some(db)) => workspace
            .columns_by_db
            .get(&(cid.to_string(), db.to_string())),
        _ => None,
    };

    let mut items = Vec::new();
    let mut seen = HashSet::new();

    if let Some(qual) = qualifier {
        let qual_clean = qual.trim_matches('`');

        // 1. Check if qualifier is a database name -> suggest tables in that database.
        if let Some(cid) = conn_id {
            if let Some(db_match) = databases
                .iter()
                .find(|db| db.eq_ignore_ascii_case(qual_clean))
            {
                if let Some(tables) = workspace
                    .tables_by_db
                    .get(&(cid.to_string(), db_match.clone()))
                {
                    push_tables(&mut items, &mut seen, tables, db_match, &prefix_lower);
                }
            }
        }

        // 2. Resolve qualifier as table name or table alias -> suggest columns of that table.
        let alias_map = extract_table_aliases(sql);
        let resolved_table = alias_map
            .get(&qual_clean.to_ascii_lowercase())
            .map(String::as_str)
            .unwrap_or(qual_clean);

        if let Some(cols_by_table) = active_columns {
            for (tbl_name, cols) in cols_by_table {
                if tbl_name.eq_ignore_ascii_case(resolved_table) {
                    push_columns(&mut items, &mut seen, tbl_name, cols, &prefix_lower);
                }
            }
        }

        // Also check other cached databases on this connection if user wrote `db.table.col` or cross-db table.
        if items.is_empty() {
            if let Some(cid) = conn_id {
                for ((c, _db), cols_by_table) in &workspace.columns_by_db {
                    if c == cid {
                        for (tbl_name, cols) in cols_by_table {
                            if tbl_name.eq_ignore_ascii_case(resolved_table) {
                                push_columns(&mut items, &mut seen, tbl_name, cols, &prefix_lower);
                            }
                        }
                    }
                }
            }
        }
    } else {
        let prev_kw = previous_keyword(&before[..replace_start]);
        let referenced_tables = extract_referenced_tables(sql);

        match prev_kw.as_deref() {
            Some("FROM" | "JOIN" | "INTO" | "UPDATE" | "TABLE" | "DESCRIBE" | "DESC") => {
                // Prioritize tables & databases after FROM / JOIN / INTO / UPDATE
                push_tables(
                    &mut items,
                    &mut seen,
                    &active_tables,
                    active_db.unwrap_or(""),
                    &prefix_lower,
                );
                push_databases(&mut items, &mut seen, &databases, &prefix_lower);
                push_keywords(&mut items, &mut seen, &prefix_lower);
            }
            Some("USE") => {
                push_databases(&mut items, &mut seen, &databases, &prefix_lower);
            }
            Some("SELECT" | "WHERE" | "ON" | "SET" | "AND" | "OR" | "BY" | "HAVING" | ",") => {
                // Prioritize columns of tables mentioned in the query first, then active DB columns, then keywords
                if let Some(cols_by_table) = active_columns {
                    for tbl in &referenced_tables {
                        if let Some((real_tbl, cols)) = cols_by_table
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(tbl))
                        {
                            push_columns(&mut items, &mut seen, real_tbl, cols, &prefix_lower);
                        }
                    }
                    if referenced_tables.is_empty() {
                        for (tbl, cols) in cols_by_table {
                            push_columns(&mut items, &mut seen, tbl, cols, &prefix_lower);
                        }
                    }
                }
                push_keywords(&mut items, &mut seen, &prefix_lower);
                push_tables(
                    &mut items,
                    &mut seen,
                    &active_tables,
                    active_db.unwrap_or(""),
                    &prefix_lower,
                );
            }
            _ => {
                push_keywords(&mut items, &mut seen, &prefix_lower);
                push_tables(
                    &mut items,
                    &mut seen,
                    &active_tables,
                    active_db.unwrap_or(""),
                    &prefix_lower,
                );
                push_databases(&mut items, &mut seen, &databases, &prefix_lower);
                if let Some(cols_by_table) = active_columns {
                    for tbl in &referenced_tables {
                        if let Some((real_tbl, cols)) = cols_by_table
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(tbl))
                        {
                            push_columns(&mut items, &mut seen, real_tbl, cols, &prefix_lower);
                        }
                    }
                }
            }
        }
    }

    if items.is_empty() {
        return None;
    }

    // Sort: exact prefix matches first, then shorter labels.
    items.sort_by(|a, b| {
        let a_starts = a.label.to_ascii_lowercase().starts_with(&prefix_lower);
        let b_starts = b.label.to_ascii_lowercase().starts_with(&prefix_lower);
        b_starts
            .cmp(&a_starts)
            .then_with(|| a.label.len().cmp(&b.label.len()))
            .then_with(|| a.label.cmp(&b.label))
    });
    items.truncate(MAX_SUGGESTIONS);

    let (caret_line, caret_col) = compute_caret_position(before);

    Some(CompletionMatch {
        replace_start,
        replace_end: caret,
        caret_line,
        caret_col,
        selected_index: 0,
        scroll_offset: 0,
        items,
    })
}

fn push_keywords(
    items: &mut Vec<CompletionItem>,
    seen: &mut HashSet<String>,
    prefix_lower: &str,
) {
    for &kw in SQL_KEYWORDS {
        if matches_query(kw, prefix_lower) && seen.insert(format!("kw:{kw}")) {
            items.push(CompletionItem {
                label: kw.to_string(),
                insert_text: kw.to_string(),
                detail: "SQL".to_string(),
                kind: CompletionKind::Keyword,
            });
        }
    }
}

fn push_databases(
    items: &mut Vec<CompletionItem>,
    seen: &mut HashSet<String>,
    databases: &[String],
    prefix_lower: &str,
) {
    for db in databases {
        if matches_query(db, prefix_lower) && seen.insert(format!("db:{db}")) {
            items.push(CompletionItem {
                label: db.clone(),
                insert_text: db.clone(),
                detail: "database".to_string(),
                kind: CompletionKind::Database,
            });
        }
    }
}

fn push_tables(
    items: &mut Vec<CompletionItem>,
    seen: &mut HashSet<String>,
    tables: &[String],
    db_name: &str,
    prefix_lower: &str,
) {
    for tbl in tables {
        if matches_query(tbl, prefix_lower) && seen.insert(format!("tbl:{tbl}")) {
            items.push(CompletionItem {
                label: tbl.clone(),
                insert_text: tbl.clone(),
                detail: if db_name.is_empty() {
                    "table".to_string()
                } else {
                    db_name.to_string()
                },
                kind: CompletionKind::Table,
            });
        }
    }
}

fn push_columns(
    items: &mut Vec<CompletionItem>,
    seen: &mut HashSet<String>,
    table_name: &str,
    columns: &[ColumnInfo],
    prefix_lower: &str,
) {
    for col in columns {
        if matches_query(&col.name, prefix_lower)
            && seen.insert(format!("col:{table_name}.{}", col.name))
        {
            let detail = if col.comment.is_empty() {
                format!("{table_name} · {}", col.data_type)
            } else {
                format!("{} · {}", col.data_type, col.comment)
            };
            items.push(CompletionItem {
                label: col.name.clone(),
                insert_text: col.name.clone(),
                detail,
                kind: CompletionKind::Column,
            });
        }
    }
}

fn matches_query(candidate: &str, prefix_lower: &str) -> bool {
    if prefix_lower.is_empty() {
        return true;
    }
    let cand_lower = candidate.to_ascii_lowercase();
    cand_lower.starts_with(prefix_lower) || cand_lower.contains(prefix_lower)
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'`'
}

/// Extract the full Redis token at the caret (splitting only on whitespace or quotes)
/// so keys containing `:`, `-`, `.`, `{`, `}` are replaced cleanly without prefix duplication.
fn extract_redis_token_at_caret(before: &str) -> (&str, usize) {
    let bytes = before.as_bytes();
    let mut start = bytes.len();
    while start > 0 {
        let b = bytes[start - 1];
        if b.is_ascii_whitespace() || b == b'"' || b == b'\'' {
            break;
        }
        start -= 1;
    }
    (&before[start..], start)
}

fn extract_token_at_caret(before: &str) -> (Option<&str>, &str, usize) {
    let bytes = before.as_bytes();
    let mut start = bytes.len();
    while start > 0 && is_ident_char(bytes[start - 1]) {
        start -= 1;
    }

    let prefix = before[start..].trim_start_matches('`');
    let replace_start = start;

    // Check if immediately preceded by '.' (e.g., `db.tbl` or `tbl.col`)
    if start > 0 && bytes[start - 1] == b'.' {
        let qual_end = start - 1;
        let mut qual_start = qual_end;
        while qual_start > 0 && is_ident_char(bytes[qual_start - 1]) {
            qual_start -= 1;
        }
        if qual_start < qual_end {
            return (Some(&before[qual_start..qual_end]), prefix, replace_start);
        }
    }

    (None, prefix, replace_start)
}

fn previous_keyword(before_token: &str) -> Option<String> {
    let trimmed = before_token.trim_end();
    if trimmed.ends_with(',') {
        return Some(",".to_string());
    }
    let bytes = trimmed.as_bytes();
    let mut start = bytes.len();
    while start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
        start -= 1;
    }
    if start < bytes.len() {
        Some(trimmed[start..].to_ascii_uppercase())
    } else {
        None
    }
}

fn extract_referenced_tables(sql: &str) -> Vec<String> {
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
        .filter(|t| !t.is_empty())
        .collect();
    let mut tables = Vec::new();
    for pair in tokens.windows(2) {
        if pair[0].eq_ignore_ascii_case("FROM")
            || pair[0].eq_ignore_ascii_case("JOIN")
            || pair[0].eq_ignore_ascii_case("UPDATE")
            || pair[0].eq_ignore_ascii_case("INTO")
        {
            let raw = pair[1].trim_matches('`');
            let tbl = raw.rsplit('.').next().unwrap_or(raw).trim_matches('`');
            if !tbl.is_empty() && !tables.iter().any(|t: &String| t.eq_ignore_ascii_case(tbl)) {
                tables.push(tbl.to_string());
            }
        }
    }
    tables
}

fn extract_table_aliases(sql: &str) -> HashMap<String, String> {
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
        .filter(|t| !t.is_empty())
        .collect();
    let mut aliases = HashMap::new();
    let mut i = 0;
    while i + 2 < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("FROM") || tokens[i].eq_ignore_ascii_case("JOIN") {
            let raw_tbl = tokens[i + 1].trim_matches('`');
            let tbl = raw_tbl.rsplit('.').next().unwrap_or(raw_tbl).trim_matches('`');
            let next = tokens[i + 2];
            if next.eq_ignore_ascii_case("AS") && i + 3 < tokens.len() {
                let alias = tokens[i + 3].trim_matches('`').to_ascii_lowercase();
                if !alias.is_empty() {
                    aliases.insert(alias, tbl.to_string());
                }
            } else if !is_clause_keyword(next) {
                let alias = next.trim_matches('`').to_ascii_lowercase();
                if !alias.is_empty() {
                    aliases.insert(alias, tbl.to_string());
                }
            }
        }
        i += 1;
    }
    aliases
}

fn is_clause_keyword(token: &str) -> bool {
    matches!(
        token.to_ascii_uppercase().as_str(),
        "WHERE"
            | "JOIN"
            | "LEFT"
            | "RIGHT"
            | "INNER"
            | "OUTER"
            | "ON"
            | "GROUP"
            | "ORDER"
            | "LIMIT"
            | "HAVING"
            | "UNION"
            | "SET"
            | "VALUES"
    )
}

fn compute_caret_position(before_caret: &str) -> (usize, usize) {
    let mut line = 0usize;
    let mut col = 0usize;
    for ch in before_caret.chars() {
        if ch == '\n' {
            line += 1;
            col = 0;
        } else if ch == '\t' {
            col += 4;
        } else if ch.is_ascii() {
            col += 1;
        } else {
            col += 2;
        }
    }
    (line, col)
}

fn clamp_to_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}
