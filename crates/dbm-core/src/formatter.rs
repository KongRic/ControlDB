/// Lightweight, dialect-agnostic SQL pretty-printer that places major clauses on new lines
/// while preserving string literals, quoted identifiers, and comments intact.
pub fn format_sql(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let tokens = tokenize_sql(trimmed);
    let mut out = String::with_capacity(trimmed.len() + 64);
    let mut i = 0usize;
    let mut paren_depth = 0usize;
    let mut at_line_start = true;

    while i < tokens.len() {
        let tok = &tokens[i];

        if tok.is_comment {
            if !at_line_start {
                out.push(' ');
            }
            out.push_str(&tok.text);
            out.push('\n');
            at_line_start = true;
            i += 1;
            continue;
        }

        if tok.text == ";" {
            out.push(';');
            if i + 1 < tokens.len() {
                out.push_str("\n\n");
                at_line_start = true;
            }
            i += 1;
            continue;
        }

        if tok.text == "," {
            out.push(',');
            if paren_depth == 0 {
                out.push('\n');
                out.push_str("    ");
                at_line_start = false;
            } else {
                out.push(' ');
            }
            i += 1;
            continue;
        }

        if tok.text == "(" {
            if !at_line_start && !out.ends_with(' ') && !out.ends_with('(') {
                // Keep function calls like COUNT( tight, add space after keywords
                if i > 0 && is_space_before_paren(&tokens[i - 1].text) {
                    out.push(' ');
                }
            }
            out.push('(');
            paren_depth += 1;
            at_line_start = false;
            i += 1;
            continue;
        }

        if tok.text == ")" {
            paren_depth = paren_depth.saturating_sub(1);
            out.push(')');
            at_line_start = false;
            i += 1;
            continue;
        }

        // Check 2-word top-level SQL clauses (ORDER BY, GROUP BY, LEFT JOIN, etc.)
        if paren_depth == 0 && !tok.is_quoted && i + 1 < tokens.len() && !tokens[i + 1].is_quoted {
            let pair = format!(
                "{} {}",
                tok.text.to_ascii_uppercase(),
                tokens[i + 1].text.to_ascii_uppercase()
            );
            if matches!(
                pair.as_str(),
                "ORDER BY"
                    | "GROUP BY"
                    | "LEFT JOIN"
                    | "RIGHT JOIN"
                    | "INNER JOIN"
                    | "FULL JOIN"
                    | "CROSS JOIN"
                    | "UNION ALL"
                    | "INSERT INTO"
                    | "DELETE FROM"
            ) {
                if !at_line_start {
                    out.push('\n');
                }
                out.push_str(&pair);
                at_line_start = false;
                i += 2;
                continue;
            }
        }

        // Check 1-word top-level clauses
        if paren_depth == 0 && !tok.is_quoted {
            let upper = tok.text.to_ascii_uppercase();
            if matches!(
                upper.as_str(),
                "SELECT" | "FROM" | "WHERE" | "HAVING" | "LIMIT" | "OFFSET" | "JOIN" | "UNION"
                    | "SET" | "VALUES" | "UPDATE" | "WITH"
            ) {
                if !at_line_start {
                    out.push('\n');
                }
                out.push_str(&upper);
                if upper == "SELECT" {
                    out.push('\n');
                    out.push_str("    ");
                    at_line_start = false;
                } else {
                    at_line_start = false;
                }
                i += 1;
                continue;
            }
            if matches!(upper.as_str(), "AND" | "OR") {
                if !at_line_start {
                    out.push('\n');
                    out.push_str("  ");
                }
                out.push_str(&upper);
                at_line_start = false;
                i += 1;
                continue;
            }
        }

        if !at_line_start && !out.ends_with(' ') && !out.ends_with('(') && !out.ends_with('.') && tok.text != "." {
            out.push(' ');
        }
        out.push_str(&tok.text);
        at_line_start = false;
        i += 1;
    }

    out.trim().to_string()
}

fn is_space_before_paren(prev: &str) -> bool {
    matches!(
        prev.to_ascii_uppercase().as_str(),
        "IN" | "WHERE" | "AND" | "OR" | "FROM" | "JOIN" | "VALUES" | "AS" | "ON" | "EXISTS"
    )
}

struct SqlToken {
    text: String,
    is_quoted: bool,
    is_comment: bool,
}

fn tokenize_sql(sql: &str) -> Vec<SqlToken> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = Vec::new();

    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Line comment -- ...
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(SqlToken {
                text: sql[start..i].to_string(),
                is_quoted: false,
                is_comment: true,
            });
            continue;
        }

        // Block comment /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push(SqlToken {
                text: sql[start..i].to_string(),
                is_quoted: false,
                is_comment: true,
            });
            continue;
        }

        // Quoted string or identifier
        if b == b'\'' || b == b'"' || b == b'`' {
            let quote = b;
            let start = i;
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
            out.push(SqlToken {
                text: sql[start..i].to_string(),
                is_quoted: true,
                is_comment: false,
            });
            continue;
        }

        if matches!(b, b',' | b';' | b'(' | b')' | b'.') {
            out.push(SqlToken {
                text: (b as char).to_string(),
                is_quoted: false,
                is_comment: false,
            });
            i += 1;
            continue;
        }

        let start = i;
        while i < len
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b',' | b';' | b'(' | b')' | b'.' | b'\'' | b'"' | b'`')
        {
            i += 1;
        }
        out.push(SqlToken {
            text: sql[start..i].to_string(),
            is_quoted: false,
            is_comment: false,
        });
    }

    out
}

/// Split a multi-statement SQL script on top-level semicolons while respecting
/// single/double/backtick quotes and `--` / `/* */` comments.
pub fn split_sql_statements(input: &str) -> Vec<String> {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut statements = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];

        // Line comment -- ...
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

        // Quoted literal or identifier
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

        if b == b';' {
            let stmt = input[start..i].trim();
            if has_executable_sql(stmt) {
                statements.push(stmt.to_string());
            }
            i += 1;
            start = i;
            continue;
        }

        i += 1;
    }

    if start < len {
        let tail = input[start..].trim();
        if has_executable_sql(tail) {
            statements.push(tail.to_string());
        }
    }

    statements
}

fn has_executable_sql(stmt: &str) -> bool {
    tokenize_sql(stmt).iter().any(|t| !t.is_comment)
}

/// Return the single SQL statement surrounding `caret_byte` (or the nearest preceding statement
/// if the caret rests right after a semicolon or trailing whitespace).
pub fn statement_at_caret(input: &str, caret_byte: usize) -> Option<String> {
    let bytes = input.as_bytes();
    let len = bytes.len();
    if len == 0 {
        return None;
    }
    let caret = caret_byte.min(len);
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;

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
        if b == b';' {
            if has_executable_sql(input[start..i].trim()) {
                ranges.push((start, i));
            }
            i += 1;
            start = i;
            continue;
        }
        i += 1;
    }
    if start < len && has_executable_sql(input[start..].trim()) {
        ranges.push((start, len));
    }

    if ranges.is_empty() {
        return None;
    }

    for &(s, e) in &ranges {
        if caret >= s && caret <= (e + 1).min(len) {
            return Some(input[s..e].trim().to_string());
        }
    }
    if let Some(&(s, e)) = ranges.iter().rev().find(|&&(s, _)| s <= caret) {
        return Some(input[s..e].trim().to_string());
    }
    let (s, e) = ranges[0];
    Some(input[s..e].trim().to_string())
}
