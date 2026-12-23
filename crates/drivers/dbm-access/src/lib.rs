use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use async_trait::async_trait;
use dbm_core::{
    CellValue, ColumnInfo, ColumnMeta, ConnectionConfig, DatabaseDriver, DbmError, DbmResult,
    QueryResult,
};
use tokio::process::Command;

/// Read-only Microsoft Access (`.mdb` / `.accdb`) driver powered by local `mdbtools` CLI.
/// On macOS, install via: `brew install mdbtools`.
pub struct AccessDriver {
    file_path: PathBuf,
}

impl AccessDriver {
    pub fn new(config: &ConnectionConfig) -> Self {
        let raw = config
            .file_path
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| config.host.clone());
        Self {
            file_path: expand_tilde(&raw),
        }
    }

    fn resolve_tool(bin: &str) -> PathBuf {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
            let candidate = Path::new(dir).join(bin);
            if candidate.exists() {
                return candidate;
            }
        }
        PathBuf::from(bin)
    }

    async fn run_mdb_cmd(&self, bin: &str, args: &[&str]) -> DbmResult<String> {
        if !self.file_path.exists() {
            return Err(DbmError::Connection(format!(
                "Access 文件不存在: {}",
                self.file_path.display()
            )));
        }

        let tool = Self::resolve_tool(bin);
        let output = Command::new(&tool)
            .args(args)
            .output()
            .await
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    DbmError::Connection(format!(
                        "未检测到 `{bin}`（mdbtools），macOS 请先在终端执行: brew install mdbtools"
                    ))
                } else {
                    DbmError::Connection(format!("执行 `{bin}` 失败: {e}"))
                }
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(DbmError::Query(if stderr.is_empty() {
                format!("`{bin}` 返回非零状态码: {}", output.status)
            } else {
                stderr
            }));
        }

        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

#[async_trait]
impl DatabaseDriver for AccessDriver {
    async fn ping(&self) -> DbmResult<()> {
        let path_str = self.file_path.to_string_lossy().into_owned();
        let _ = self.run_mdb_cmd("mdb-tables", &["-1", &path_str]).await?;
        Ok(())
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        let stem = self
            .file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("access")
            .to_string();
        Ok(vec![stem])
    }

    async fn list_tables(&self, _database: &str) -> DbmResult<Vec<String>> {
        let path_str = self.file_path.to_string_lossy().into_owned();
        let stdout = self.run_mdb_cmd("mdb-tables", &["-1", &path_str]).await?;
        let mut tables: Vec<String> = stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToString::to_string)
            .collect();
        tables.sort();
        Ok(tables)
    }

    async fn list_database_columns(
        &self,
        _database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        Ok(HashMap::new())
    }

    async fn execute_query(&self, _database: Option<&str>, sql: &str) -> DbmResult<QueryResult> {
        let started = Instant::now();
        let Some((table_name, limit_opt)) = extract_access_table_and_limit(sql) else {
            return Err(DbmError::Query(
                "Access 只读模式支持 `SELECT * FROM \"表名\" [LIMIT N]` 或直接输入表名。".into(),
            ));
        };

        let path_str = self.file_path.to_string_lossy().into_owned();
        let csv_output = self
            .run_mdb_cmd("mdb-export", &[&path_str, &table_name])
            .await?;

        let mut records = parse_csv(&csv_output);
        if records.is_empty() {
            return Ok(QueryResult {
                columns: Vec::new(),
                rows: Vec::new(),
                affected_rows: 0,
                elapsed_ms: started.elapsed().as_millis(),
                executed_sql: sql.to_string(),
            });
        }

        let header = records.remove(0);
        let columns: Vec<ColumnMeta> = header
            .into_iter()
            .map(|name| ColumnMeta {
                name,
                type_name: "ACCESS".to_string(),
            })
            .collect();

        let max_rows = limit_opt.unwrap_or(1000);
        let rows: Vec<Vec<CellValue>> = records
            .into_iter()
            .take(max_rows)
            .map(|rec| {
                (0..columns.len())
                    .map(|idx| match rec.get(idx) {
                        Some(v) if !v.is_empty() => CellValue::Text(v.clone()),
                        _ => CellValue::Null,
                    })
                    .collect()
            })
            .collect();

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

fn extract_access_table_and_limit(sql: &str) -> Option<(String, Option<usize>)> {
    let trimmed = sql.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return None;
    }

    let upper = trimmed.to_ascii_uppercase();
    let limit = upper.rfind(" LIMIT ").and_then(|pos| {
        trimmed[pos + 7..]
            .split_whitespace()
            .next()
            .and_then(|n| n.parse::<usize>().ok())
    });

    if let Some(from_pos) = upper.find(" FROM ") {
        let after_from = trimmed[from_pos + 6..].trim();
        let table = parse_leading_identifier(after_from)?;
        return Some((table, limit));
    }

    // Allow typing a bare table name directly.
    let table = parse_leading_identifier(trimmed)?;
    Some((table, limit))
}

fn parse_leading_identifier(input: &str) -> Option<String> {
    let s = input.trim();
    if let Some(rest) = s.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(rest[..end].to_string());
    }
    if let Some(rest) = s.strip_prefix('`') {
        let end = rest.find('`')?;
        return Some(rest[..end].to_string());
    }
    if let Some(rest) = s.strip_prefix('[') {
        let end = rest.find(']')?;
        return Some(rest[..end].to_string());
    }
    let token = s.split_whitespace().next()?;
    let clean = token.trim_end_matches(';');
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

/// RFC-4180 CSV parser supporting quoted fields, embedded commas, escaped quotes, and newlines.
fn parse_csv(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                _ => field.push(ch),
            }
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(raw)
}
