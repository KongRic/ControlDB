use std::collections::{HashMap, HashSet};

use crate::model::QueryResult;

/// Extract unique named SQL parameter placeholders (`:param` or `${var}`) in order of first
/// appearance, ignoring single/double/backtick-quoted literals, comments, and Postgres `::cast`.
pub fn extract_sql_params(sql: &str) -> Vec<String> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut seen = HashSet::new();
    let mut params = Vec::new();

    while i < len {
        let b = bytes[i];

        // Single-quoted string literal
        if b == b'\'' {
            i += 1;
            while i < len {
                if bytes[i] == b'\'' {
                    if i + 1 < len && bytes[i + 1] == b'\'' {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            continue;
        }

        // Double-quoted or backtick identifier
        if b == b'"' || b == b'`' {
            let quote = b;
            i += 1;
            while i < len {
                if bytes[i] == quote {
                    if i + 1 < len && bytes[i + 1] == quote {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            continue;
        }

        // Line comment `-- ...`
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Block comment `/* ... */`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }

        // `${var_name}` syntax
        if b == b'$' && i + 1 < len && bytes[i + 1] == b'{' {
            let start = i + 2;
            if start < len && is_ident_start(bytes[start]) {
                let mut end = start + 1;
                while end < len && is_ident_cont(bytes[end]) {
                    end += 1;
                }
                if end < len && bytes[end] == b'}' {
                    let name = sql[start..end].to_string();
                    if seen.insert(name.clone()) {
                        params.push(name);
                    }
                    i = end + 1;
                    continue;
                }
            }
        }

        // `:param_name` syntax (skip `::` Postgres cast and `:=` assignment)
        if b == b':' {
            let prev_ok = i == 0
                || (!bytes[i - 1].is_ascii_alphanumeric()
                    && bytes[i - 1] != b'_'
                    && bytes[i - 1] != b':');
            let next_is_colon = i + 1 < len && bytes[i + 1] == b':';
            if next_is_colon {
                i += 2;
                continue;
            }
            if prev_ok && i + 1 < len && is_ident_start(bytes[i + 1]) {
                let start = i + 1;
                let mut end = start + 1;
                while end < len && is_ident_cont(bytes[end]) {
                    end += 1;
                }
                let name = sql[start..end].to_string();
                if seen.insert(name.clone()) {
                    params.push(name);
                }
                i = end;
                continue;
            }
        }

        i += 1;
    }

    params
}

/// Substitute `:param` and `${var}` placeholders outside strings/comments using SQL-safe literals.
pub fn substitute_sql_params(sql: &str, values: &HashMap<String, String>) -> String {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = String::with_capacity(sql.len() + 32);

    while i < len {
        let b = bytes[i];

        if b == b'\'' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\'' {
                    if i + 1 < len && bytes[i + 1] == b'\'' {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push_str(&sql[start..i]);
            continue;
        }

        if b == b'"' || b == b'`' {
            let quote = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == quote {
                    if i + 1 < len && bytes[i + 1] == quote {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push_str(&sql[start..i]);
            continue;
        }

        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push_str(&sql[start..i]);
            continue;
        }

        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push_str(&sql[start..i]);
            continue;
        }

        if b == b'$' && i + 1 < len && bytes[i + 1] == b'{' {
            let start = i + 2;
            if start < len && is_ident_start(bytes[start]) {
                let mut end = start + 1;
                while end < len && is_ident_cont(bytes[end]) {
                    end += 1;
                }
                if end < len && bytes[end] == b'}' {
                    let name = &sql[start..end];
                    if let Some(raw) = values.get(name) {
                        out.push_str(&format_param_literal(raw));
                    } else {
                        out.push_str(&sql[i..=end]);
                    }
                    i = end + 1;
                    continue;
                }
            }
        }

        if b == b':' {
            let prev_ok = i == 0
                || (!bytes[i - 1].is_ascii_alphanumeric()
                    && bytes[i - 1] != b'_'
                    && bytes[i - 1] != b':');
            if i + 1 < len && bytes[i + 1] == b':' {
                out.push_str("::");
                i += 2;
                continue;
            }
            if prev_ok && i + 1 < len && is_ident_start(bytes[i + 1]) {
                let start = i + 1;
                let mut end = start + 1;
                while end < len && is_ident_cont(bytes[end]) {
                    end += 1;
                }
                let name = &sql[start..end];
                if let Some(raw) = values.get(name) {
                    out.push_str(&format_param_literal(raw));
                } else {
                    out.push_str(&sql[i..end]);
                }
                i = end;
                continue;
            }
        }

        // Safe UTF-8 character copy
        let ch = sql[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn format_param_literal(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NULL") {
        return "NULL".to_string();
    }
    if trimmed.eq_ignore_ascii_case("TRUE") || trimmed.eq_ignore_ascii_case("FALSE") {
        return trimmed.to_ascii_uppercase();
    }
    if is_numeric_literal(trimmed) {
        return trimmed.to_string();
    }
    if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        return trimmed.to_string();
    }
    format!("'{}'", trimmed.replace('\'', "''"))
}

fn is_numeric_literal(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    let mut seen_dot = false;
    let mut digits = 0;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            digits += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
        } else {
            return false;
        }
    }
    digits > 0
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Extract a 1-based SQL error line number from MySQL, PostgreSQL, Hologres, Doris, or SQLite error text.
pub fn parse_sql_error_line(err: &str) -> Option<usize> {
    let lower = err.to_ascii_lowercase();
    for marker in ["at line ", "line "] {
        if let Some(pos) = lower.find(marker) {
            let rest = &lower[pos + marker.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(line) = digits.parse::<usize>()
                && line > 0
            {
                return Some(line);
            }
        }
    }
    None
}

/// Severity/category of an automated `EXPLAIN` plan warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplainWarningKind {
    FullTableScan,
    Filesort,
    TempTable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainInsight {
    pub kind: ExplainWarningKind,
    pub detail: String,
    pub row_index: usize,
}

/// Inspect a tabular `EXPLAIN` result and surface high-cost execution plan warnings
/// (Full Table Scan / Seq Scan, Filesort, Temporary Table) across MySQL, PostgreSQL, Hologres, Doris, and SQLite.
pub fn analyze_explain_result(result: &QueryResult) -> Vec<ExplainInsight> {
    let sql_upper = result.executed_sql.trim_start().to_ascii_uppercase();
    if !sql_upper.starts_with("EXPLAIN") || !result.is_tabular() {
        return Vec::new();
    }

    let mut insights: Vec<ExplainInsight> = Vec::new();
    let mut seen_kinds: HashSet<(u8, String)> = HashSet::new();

    let type_col = result
        .columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case("type"));
    let table_col = result
        .columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case("table"));
    let extra_col = result
        .columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case("extra"));

    for (row_index, row) in result.rows.iter().enumerate() {
        // MySQL / Doris structured EXPLAIN columns
        if let Some(ti) = type_col
            && let Some(cell) = row.get(ti)
        {
            let val = cell.display_text();
            if val.eq_ignore_ascii_case("ALL") {
                let tbl = table_col
                    .and_then(|ci| row.get(ci))
                    .map(|c| c.display_text())
                    .unwrap_or_default();
                let detail = if tbl.is_empty() || tbl == "NULL" {
                    "type=ALL".to_string()
                } else {
                    format!("{tbl} (type=ALL)")
                };
                if seen_kinds.insert((0, detail.clone())) {
                    insights.push(ExplainInsight {
                        kind: ExplainWarningKind::FullTableScan,
                        detail,
                        row_index,
                    });
                }
            }
        }
        if let Some(ei) = extra_col
            && let Some(cell) = row.get(ei)
        {
            let val = cell.display_text();
            let lower = val.to_ascii_lowercase();
            if lower.contains("using filesort") && seen_kinds.insert((1, "Using filesort".into())) {
                insights.push(ExplainInsight {
                    kind: ExplainWarningKind::Filesort,
                    detail: "Using filesort".into(),
                    row_index,
                });
            }
            if lower.contains("using temporary") && seen_kinds.insert((2, "Using temporary".into())) {
                insights.push(ExplainInsight {
                    kind: ExplainWarningKind::TempTable,
                    detail: "Using temporary".into(),
                    row_index,
                });
            }
        }

        // PostgreSQL / Hologres / SQLite text plan rows
        for cell in row {
            let text = cell.display_text();
            if text.contains("Seq Scan") {
                let snippet = text.trim().chars().take(48).collect::<String>();
                if seen_kinds.insert((0, snippet.clone())) {
                    insights.push(ExplainInsight {
                        kind: ExplainWarningKind::FullTableScan,
                        detail: snippet,
                        row_index,
                    });
                }
            } else if text.starts_with("SCAN ") && !text.contains("USING INDEX") {
                let snippet = text.trim().chars().take(48).collect::<String>();
                if seen_kinds.insert((0, snippet.clone())) {
                    insights.push(ExplainInsight {
                        kind: ExplainWarningKind::FullTableScan,
                        detail: snippet,
                        row_index,
                    });
                }
            }
            if (text.contains("->  Sort") || text.trim_start().starts_with("Sort "))
                && seen_kinds.insert((1, "Sort".into()))
            {
                insights.push(ExplainInsight {
                    kind: ExplainWarningKind::Filesort,
                    detail: "Sort".into(),
                    row_index,
                });
            }
        }
    }

    insights
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CellValue, ColumnMeta};

    #[test]
    fn extracts_colon_and_brace_params_skipping_casts_and_literals() {
        let sql = "SELECT ':ignored', col::text FROM orders WHERE user_id = :uid AND status = ${status} -- :comment\nAND amount > :min_amt AND user_id = :uid";
        assert_eq!(extract_sql_params(sql), vec!["uid", "status", "min_amt"]);
    }

    #[test]
    fn substitutes_numbers_null_and_escaped_strings() {
        let sql = "SELECT * FROM users WHERE id = :id AND name = ${name} AND deleted_at IS :del AND col::int = 1";
        let mut vals = HashMap::new();
        vals.insert("id".into(), "42".into());
        vals.insert("name".into(), "O'Reilly".into());
        vals.insert("del".into(), "null".into());
        assert_eq!(
            substitute_sql_params(sql, &vals),
            "SELECT * FROM users WHERE id = 42 AND name = 'O''Reilly' AND deleted_at IS NULL AND col::int = 1"
        );
    }

    #[test]
    fn parses_error_line_across_engines() {
        assert_eq!(
            parse_sql_error_line("You have an error in your SQL syntax near 'FROM' at line 4"),
            Some(4)
        );
        assert_eq!(
            parse_sql_error_line("ERROR: syntax error at or near \"SELECT\"\nLINE 12: SELECT *"),
            Some(12)
        );
        assert_eq!(parse_sql_error_line("connection refused"), None);
    }

    #[test]
    fn detects_explain_full_scan_and_filesort() {
        let res = QueryResult {
            columns: vec![
                ColumnMeta { name: "table".into(), type_name: "TEXT".into() },
                ColumnMeta { name: "type".into(), type_name: "TEXT".into() },
                ColumnMeta { name: "Extra".into(), type_name: "TEXT".into() },
            ],
            rows: vec![vec![
                CellValue::Text("orders".into()),
                CellValue::Text("ALL".into()),
                CellValue::Text("Using where; Using temporary; Using filesort".into()),
            ]],
            affected_rows: 1,
            elapsed_ms: 3,
            executed_sql: "EXPLAIN SELECT * FROM orders ORDER BY created_at;".into(),
        };
        let insights = analyze_explain_result(&res);
        assert_eq!(insights.len(), 3);
        assert_eq!(insights[0].kind, ExplainWarningKind::FullTableScan);
        assert_eq!(insights[1].kind, ExplainWarningKind::Filesort);
        assert_eq!(insights[2].kind, ExplainWarningKind::TempTable);
    }
}
