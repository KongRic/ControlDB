use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct AiRequestConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[derive(Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: &'a [AiChatMessage],
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stream: bool,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    choices: Option<Vec<ChatChoice>>,
    error: Option<ApiErrorBody>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Deserialize)]
struct ChatChoiceMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct ChatStreamChunk {
    choices: Option<Vec<ChatStreamChoice>>,
    error: Option<ApiErrorBody>,
}

#[derive(Deserialize)]
struct ChatStreamChoice {
    delta: Option<ChatStreamDelta>,
}

#[derive(Deserialize)]
struct ChatStreamDelta {
    content: Option<String>,
}

#[derive(Deserialize)]
struct ApiErrorBody {
    message: Option<String>,
}

/// Normalize an OpenAI-compatible base URL to its `/chat/completions` endpoint.
pub fn resolve_chat_endpoint(base_url: &str) -> Result<String, String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("API Base URL is empty".to_string());
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("API Base URL must start with http:// or https://".to_string());
    }
    if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/chat/completions"))
    }
}

/// Send a chat completion request using system `curl` with `-K -` stdin config so the API key
/// never appears in process command-line arguments.
pub async fn chat_completion(
    cfg: &AiRequestConfig,
    messages: &[AiChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
) -> Result<String, String> {
    let endpoint = resolve_chat_endpoint(&cfg.base_url)?;
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err("Model name is empty".to_string());
    }

    let req = ChatCompletionRequest {
        model,
        messages,
        temperature,
        max_tokens,
        stream: false,
    };
    let payload = serde_json::to_vec(&req)
        .map_err(|e| format!("Failed to serialize request: {e}"))?;

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let temp_path = std::env::temp_dir().join(format!("controldb_ai_{pid}_{nonce}.json"));
    std::fs::write(&temp_path, payload)
        .map_err(|e| format!("Failed to write temp request file: {e}"))?;
    let _guard = TempFileGuard(temp_path.clone());

    let mut curl_cfg = String::new();
    curl_cfg.push_str(&format!("url = \"{}\"\n", escape_curl_cfg(&endpoint)));
    curl_cfg.push_str("request = \"POST\"\n");
    curl_cfg.push_str("header = \"Content-Type: application/json\"\n");
    let key = cfg.api_key.trim();
    if !key.is_empty() {
        curl_cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            escape_curl_cfg(key)
        ));
    }
    curl_cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        escape_curl_cfg(&temp_path.to_string_lossy())
    ));

    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };

    let mut child = Command::new(curl_bin)
        .args(["-sS", "--max-time", "60", "-w", "\n%{http_code}", "-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to launch curl: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(curl_cfg.as_bytes())
            .await
            .map_err(|e| format!("Failed to send curl config: {e}"))?;
        let _ = stdin.shutdown().await;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Request execution failed: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("curl exited with status {}", output.status)
        } else {
            stderr
        });
    }

    let raw = String::from_utf8_lossy(&output.stdout);
    let (body, status_str) = match raw.rsplit_once('\n') {
        Some((b, s)) => (b.trim(), s.trim()),
        None => (raw.trim(), ""),
    };
    let status: u16 = status_str.parse().unwrap_or(0);

    let parsed: Result<ChatCompletionResponse, _> = serde_json::from_str(body);
    if !(200..300).contains(&status) {
        if let Ok(resp) = parsed
            && let Some(msg) = resp.error.and_then(|e| e.message)
        {
            return Err(format!("HTTP {status}: {msg}"));
        }
        let snippet: String = body.chars().take(240).collect();
        return Err(format!("HTTP {status}: {snippet}"));
    }

    let resp = parsed.map_err(|e| format!("Invalid API JSON response: {e}"))?;
    let content = resp
        .choices
        .and_then(|mut c| c.drain(..).next())
        .and_then(|c| c.message.content)
        .unwrap_or_default();
    if content.trim().is_empty() {
        return Err("API returned an empty message".to_string());
    }
    Ok(content)
}

/// Stream a chat completion request using system `curl -N` (SSE `data: ...` lines).
/// Falls back cleanly if an OpenAI-compatible gateway returns a single JSON body instead of SSE.
pub async fn chat_completion_stream<F>(
    cfg: &AiRequestConfig,
    messages: &[AiChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
    mut on_delta: F,
) -> Result<String, String>
where
    F: FnMut(&str) + Send,
{
    let endpoint = resolve_chat_endpoint(&cfg.base_url)?;
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err("Model name is empty".to_string());
    }

    let req = ChatCompletionRequest {
        model,
        messages,
        temperature,
        max_tokens,
        stream: true,
    };
    let payload = serde_json::to_vec(&req)
        .map_err(|e| format!("Failed to serialize request: {e}"))?;

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let temp_path = std::env::temp_dir().join(format!("controldb_ai_stream_{pid}_{nonce}.json"));
    std::fs::write(&temp_path, payload)
        .map_err(|e| format!("Failed to write temp request file: {e}"))?;
    let _guard = TempFileGuard(temp_path.clone());

    let mut curl_cfg = String::new();
    curl_cfg.push_str(&format!("url = \"{}\"\n", escape_curl_cfg(&endpoint)));
    curl_cfg.push_str("request = \"POST\"\n");
    curl_cfg.push_str("header = \"Content-Type: application/json\"\n");
    curl_cfg.push_str("header = \"Accept: text/event-stream\"\n");
    let key = cfg.api_key.trim();
    if !key.is_empty() {
        curl_cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            escape_curl_cfg(key)
        ));
    }
    curl_cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        escape_curl_cfg(&temp_path.to_string_lossy())
    ));

    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };

    let mut child = Command::new(curl_bin)
        .args(["-sS", "-N", "--max-time", "120", "-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to launch curl: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(curl_cfg.as_bytes())
            .await
            .map_err(|e| format!("Failed to send curl config: {e}"))?;
        let _ = stdin.shutdown().await;
    }

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture curl stdout".to_string())?;
    let mut lines = BufReader::new(stdout).lines();

    let mut full = String::new();
    let mut raw_non_sse = String::new();
    let mut sse_error: Option<String> = None;

    while let Some(line) = lines
        .next_line()
        .await
        .map_err(|e| format!("Stream read failed: {e}"))?
    {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(':') {
            continue;
        }
        if let Some(data) = trimmed.strip_prefix("data:") {
            let payload = data.trim();
            if payload == "[DONE]" {
                break;
            }
            match serde_json::from_str::<ChatStreamChunk>(payload) {
                Ok(chunk) => {
                    if let Some(msg) = chunk.error.and_then(|e| e.message) {
                        sse_error = Some(msg);
                        break;
                    }
                    if let Some(delta) = chunk
                        .choices
                        .and_then(|mut c| c.drain(..).next())
                        .and_then(|c| c.delta)
                        .and_then(|d| d.content)
                        && !delta.is_empty()
                    {
                        full.push_str(&delta);
                        on_delta(&delta);
                    }
                }
                Err(_) => {
                    // Ignore malformed keepalive chunks mid-stream
                }
            }
        } else {
            raw_non_sse.push_str(trimmed);
        }
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Request execution failed: {e}"))?;

    if let Some(err_msg) = sse_error {
        return Err(err_msg);
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if !stderr.is_empty() {
            stderr
        } else if !raw_non_sse.is_empty() {
            let snippet: String = raw_non_sse.chars().take(240).collect();
            snippet
        } else {
            format!("curl exited with status {}", output.status)
        });
    }

    if full.is_empty() && !raw_non_sse.is_empty() {
        if let Ok(resp) = serde_json::from_str::<ChatCompletionResponse>(&raw_non_sse) {
            if let Some(msg) = resp.error.and_then(|e| e.message) {
                return Err(msg);
            }
            if let Some(content) = resp
                .choices
                .and_then(|mut c| c.drain(..).next())
                .and_then(|c| c.message.content)
                && !content.trim().is_empty()
            {
                on_delta(&content);
                return Ok(content);
            }
        }
        let snippet: String = raw_non_sse.chars().take(240).collect();
        return Err(format!("Unexpected API response: {snippet}"));
    }

    if full.trim().is_empty() {
        return Err("API returned an empty message".to_string());
    }
    Ok(full)
}

/// Quick connectivity probe sending a minimal prompt.
pub async fn test_ai_connection(cfg: &AiRequestConfig) -> Result<String, String> {
    let ping = vec![AiChatMessage {
        role: "user".to_string(),
        content: "Reply OK".to_string(),
    }];
    let reply = chat_completion(cfg, &ping, 0.0, Some(16)).await?;
    Ok(reply.trim().to_string())
}

/// Build a concise system prompt grounded in the active connection/database schema.
/// Enables automatic read-only SQL execution via a structured ```action JSON block.
/// How `write_editor` should update the active SQL editor tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorWriteMode {
    Append,
    InsertAtCursor,
    Replace,
}

impl EditorWriteMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            EditorWriteMode::Append => "末尾追加",
            EditorWriteMode::InsertAtCursor => "光标处插入",
            EditorWriteMode::Replace => "替换全文",
        }
    }
}

/// Parsed tool action emitted by the AI agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentAction {
    ExecuteSql {
        sql: String,
        connection: Option<String>,
        database: Option<String>,
    },
    ReadEditor,
    WriteEditor {
        mode: EditorWriteMode,
        sql: String,
    },
}

/// Parsed `execute_sql` action emitted by the AI agent, with optional cross-connection routing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSqlAction {
    pub sql: String,
    pub connection: Option<String>,
    pub database: Option<String>,
}

pub fn build_schema_system_prompt(
    engine: Option<&str>,
    database: Option<&str>,
    tables: &[String],
    available_connections: &[String],
    editor_sql: Option<&str>,
    editor_selection: Option<&str>,
    editor_error: Option<&str>,
    _readonly_only: bool,
) -> String {
    let mut s = String::from(
        "You are a concise SQL agent embedded inside ControlDB.\n\
         When you need to call a tool to fulfill the user's request, output ONLY a single fenced action block.\n\
         Available tools:\n\
         1. `execute_sql` — run SQL (read-only queries run automatically with a 25s timeout; write/DDL/delete/multi-statement SQL pauses and asks the user for explicit approval):\n\
         ```action\n\
         {\"tool\": \"execute_sql\", \"sql\": \"SHOW TABLES;\"}\n\
         ```\n\
         Optional cross-connection targeting on `execute_sql`:\n\
         - Include optional `\"connection\"` (exact name from Available connections below) and `\"database\"` fields to run SQL on another configured connection or database without switching the UI, e.g.:\n\
         ```action\n\
         {\"tool\": \"execute_sql\", \"connection\": \"本地 MySQL\", \"database\": \"test\", \"sql\": \"SHOW TABLES;\"}\n\
         ```\n\
         - Always set `\"connection\"` explicitly whenever the user names a different connection/server than the current active connection.\n\
         2. `read_editor` — read the latest SQL and selection from the active SQL editor tab:\n\
         ```action\n\
         {\"tool\": \"read_editor\"}\n\
         ```\n\
         3. `write_editor` — modify the active SQL editor tab directly (`\"mode\"` is `\"append\"`, `\"insert_at_cursor\"`, or `\"replace\"`). Prefer `\"append\"` or `\"insert_at_cursor\"` when adding new SQL; use `\"replace\"` only when rewriting/fixing the existing editor SQL as requested:\n\
         ```action\n\
         {\"tool\": \"write_editor\", \"mode\": \"replace\", \"sql\": \"SELECT ...;\"}\n\
         ```\n\
         Performance rule for large tables:\n\
         - Always inspect schema/indexes/approximate row counts (`information_schema.tables` `table_rows`, `DESCRIBE`, `SHOW INDEX`) before running aggregations on large tables.\n\
         - Avoid unbounded full-table scans (`COUNT(*)`, wide `GROUP BY`, `SELECT *` without `LIMIT`) on multi-million-row tables; prefer indexed filters, recent time windows, or `LIMIT` sampling. If a query times out, immediately retry with a lighter query and clearly note approximate/sampled metrics.\n\
         Do NOT tell the user to copy/paste or run SQL manually when an ```action block can complete the task.\n\
         Once all steps are done (or if the user rejected an action), answer directly and concisely in Markdown.",
    );
    if let Some(eng) = engine {
        s.push_str(&format!("\nActive Engine: {eng}"));
    }
    if let Some(db) = database {
        s.push_str(&format!("\nActive Database: {db}"));
    }
    if !available_connections.is_empty() {
        s.push_str(&format!(
            "\nAvailable connections: {}",
            available_connections.join(", ")
        ));
    }
    if !tables.is_empty() {
        let preview: Vec<&str> = tables.iter().take(80).map(String::as_str).collect();
        s.push_str(&format!("\nTables: {}", preview.join(", ")));
        if tables.len() > 80 {
            s.push_str(&format!(" ... (+{} more)", tables.len() - 80));
        }
    }
    if let Some(sel) = editor_selection.filter(|t| !t.trim().is_empty()) {
        let clipped: String = sel.chars().take(4000).collect();
        s.push_str(&format!(
            "\n\nActive SQL Editor Selection:\n```sql\n{clipped}\n```"
        ));
    }
    if let Some(ed) = editor_sql.filter(|t| !t.trim().is_empty()) {
        let clipped: String = ed.chars().take(8000).collect();
        let suffix = if ed.chars().count() > 8000 {
            "\n-- ...(truncated; call read_editor if needed)"
        } else {
            ""
        };
        s.push_str(&format!(
            "\n\nActive SQL Editor Content:\n```sql\n{clipped}{suffix}\n```"
        ));
    }
    if let Some(err) = editor_error.filter(|t| !t.trim().is_empty()) {
        let clipped: String = err.chars().take(2000).collect();
        s.push_str(&format!(
            "\n\nActive SQL Editor Last Error:\n{clipped}"
        ));
    }
    s
}

/// Extract an `execute_sql` tool call from an ```action / ```tool fenced JSON block
/// or an XML-style `<action>...</action>` / `<tool>...</tool>` JSON block.
pub fn parse_agent_action(reply: &str) -> Option<AgentAction> {
    let cleaned = strip_think_blocks(reply);
    let mut rest = cleaned.as_str();
    while let Some(start) = rest.find("```") {
        let after_open = &rest[start + 3..];
        let Some(nl) = after_open.find('\n') else {
            break;
        };
        let lang = after_open[..nl].trim().to_ascii_lowercase();
        let body_start = &after_open[nl + 1..];
        let Some(end) = body_start.find("```") else {
            break;
        };
        let body = body_start[..end].trim();
        if matches!(lang.as_str(), "action" | "tool")
            && let Some(action) = parse_agent_action_json(body)
        {
            return Some(action);
        }
        rest = &body_start[end + 3..];
    }

    for (open_tag, close_tag) in [("<action>", "</action>"), ("<tool>", "</tool>")] {
        let mut s = cleaned.as_str();
        while let Some(start) = s.find(open_tag) {
            let after_open = &s[start + open_tag.len()..];
            let Some(end) = after_open.find(close_tag) else {
                break;
            };
            let body = after_open[..end].trim();
            if let Some(action) = parse_agent_action_json(body) {
                return Some(action);
            }
            s = &after_open[end + close_tag.len()..];
        }
    }

    if let Some(action) = parse_dsml_action(&cleaned) {
        return Some(action);
    }

    None
}

/// Parse leaked DeepSeek DSML tool-call markup, e.g.:
/// `<｜DSML｜calls><｜DSML｜invoke name="execute_sql"><｜DSML｜parameter name="sql" string="true">...</｜DSML｜parameter></｜DSML｜invoke></｜DSML｜calls>`
fn parse_dsml_action(cleaned: &str) -> Option<AgentAction> {
    if !cleaned.contains("DSML") {
        return None;
    }
    // Normalize fullwidth vertical bar `｜` (U+FF5C) and collapse spaces inside DSML tag tokens
    // without touching spaces inside SQL bodies.
    let norm = normalize_dsml_tags(cleaned);
    let invoke_marker = "<|DSML|invoke";
    let start = norm.find(invoke_marker)?;
    let after_invoke = &norm[start + invoke_marker.len()..];
    let tag_end = after_invoke.find('>')?;
    let header = &after_invoke[..tag_end];
    let tool = extract_xml_attr(header, "name")?;

    let body_start = &after_invoke[tag_end + 1..];
    let body_end = body_start
        .find("</|DSML|invoke>")
        .unwrap_or(body_start.len());
    let body = &body_start[..body_end];

    let mut params = std::collections::HashMap::<String, String>::new();
    let param_open = "<|DSML|parameter";
    let param_close = "</|DSML|parameter>";
    let mut s = body;
    while let Some(ps) = s.find(param_open) {
        let after_p = &s[ps + param_open.len()..];
        let Some(p_tag_end) = after_p.find('>') else {
            break;
        };
        let p_header = &after_p[..p_tag_end];
        let val_start = &after_p[p_tag_end + 1..];
        let Some(p_close_idx) = val_start.find(param_close) else {
            break;
        };
        if let Some(name) = extract_xml_attr(p_header, "name") {
            let val = val_start[..p_close_idx].trim().to_string();
            params.insert(name, val);
        }
        s = &val_start[p_close_idx + param_close.len()..];
    }

    match tool.as_str() {
        "execute_sql" => {
            let sql = params.remove("sql")?.trim().to_string();
            if sql.is_empty() {
                return None;
            }
            let connection = params
                .remove("connection")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty());
            let database = params
                .remove("database")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty());
            Some(AgentAction::ExecuteSql {
                sql,
                connection,
                database,
            })
        }
        "read_editor" => Some(AgentAction::ReadEditor),
        "write_editor" => {
            let sql = params.remove("sql")?;
            if sql.trim().is_empty() {
                return None;
            }
            let mode = match params
                .remove("mode")
                .unwrap_or_else(|| "append".to_string())
                .trim()
                .to_ascii_lowercase()
                .as_str()
            {
                "replace" | "overwrite" => EditorWriteMode::Replace,
                "insert" | "insert_at_cursor" | "cursor" => EditorWriteMode::InsertAtCursor,
                _ => EditorWriteMode::Append,
            };
            Some(AgentAction::WriteEditor { mode, sql })
        }
        _ => None,
    }
}

fn normalize_dsml_tags(input: &str) -> String {
    let mut s = input.replace('\u{ff5c}', "|");
    // Normalize common spaced variants such as `< | DSML | invoke` and `</ | DSML | parameter>`
    for (from, to) in [
        ("< | DSML | ", "<|DSML|"),
        ("< | DSML |", "<|DSML|"),
        ("</ | DSML | ", "</|DSML|"),
        ("</ | DSML |", "</|DSML|"),
        ("<| DSML |", "<|DSML|"),
        ("</| DSML |", "</|DSML|"),
        ("< |DSML| ", "<|DSML|"),
        ("</ |DSML| ", "</|DSML|"),
        ("<|DSML| ", "<|DSML|"),
        ("</|DSML| ", "</|DSML|"),
    ] {
        s = s.replace(from, to);
    }
    s
}

fn extract_xml_attr(header: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=\"");
    let pos = header.find(&needle)?;
    let rest = &header[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].trim().to_string())
}

pub fn parse_agent_sql_action(reply: &str) -> Option<AgentSqlAction> {
    match parse_agent_action(reply) {
        Some(AgentAction::ExecuteSql {
            sql,
            connection,
            database,
        }) => Some(AgentSqlAction {
            sql,
            connection,
            database,
        }),
        _ => None,
    }
}

fn parse_agent_action_json(body: &str) -> Option<AgentAction> {
    let val = serde_json::from_str::<serde_json::Value>(body).ok()?;
    let tool = val.get("tool").and_then(|v| v.as_str()).unwrap_or("");
    match tool {
        "execute_sql" => {
            let sql = val.get("sql").and_then(|v| v.as_str()).unwrap_or("").trim();
            if sql.is_empty() {
                return None;
            }
            let connection = val
                .get("connection")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let database = val
                .get("database")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            Some(AgentAction::ExecuteSql {
                sql: sql.to_string(),
                connection,
                database,
            })
        }
        "read_editor" => Some(AgentAction::ReadEditor),
        "write_editor" => {
            let sql = val.get("sql").and_then(|v| v.as_str()).unwrap_or("");
            if sql.trim().is_empty() {
                return None;
            }
            let mode = match val
                .get("mode")
                .and_then(|v| v.as_str())
                .unwrap_or("append")
                .trim()
                .to_ascii_lowercase()
                .as_str()
            {
                "replace" | "overwrite" => EditorWriteMode::Replace,
                "insert" | "insert_at_cursor" | "cursor" => EditorWriteMode::InsertAtCursor,
                _ => EditorWriteMode::Append,
            };
            Some(AgentAction::WriteEditor {
                mode,
                sql: sql.to_string(),
            })
        }
        _ => None,
    }
}

/// Format a `QueryResult` compactly for feeding back into the LLM context.
pub fn format_query_result_for_llm(
    result: &dbm_core::QueryResult,
    max_rows: usize,
    max_chars: usize,
) -> String {
    if !result.is_tabular() {
        return format!(
            "OK (affected_rows={}, elapsed={}ms)",
            result.affected_rows, result.elapsed_ms
        );
    }

    let total_rows = result.rows.len();
    let mut out = format!(
        "Returned {} row(s), {} column(s) in {}ms.\n",
        total_rows,
        result.columns.len(),
        result.elapsed_ms
    );

    let header: Vec<&str> = result.columns.iter().map(|c| c.name.as_str()).collect();
    out.push_str(&header.join(" | "));
    out.push('\n');

    let limit = total_rows.min(max_rows);
    let mut shown = 0usize;
    for row in result.rows.iter().take(limit) {
        let cells: Vec<String> = row
            .iter()
            .map(|c| {
                let txt = c.display_text().replace(['\r', '\n'], " ");
                if txt.chars().count() > 120 {
                    let s: String = txt.chars().take(117).collect();
                    format!("{s}...")
                } else {
                    txt
                }
            })
            .collect();
        let line = format!("{}\n", cells.join(" | "));
        if out.len() + line.len() > max_chars {
            break;
        }
        out.push_str(&line);
        shown += 1;
    }

    if shown < total_rows {
        out.push_str(&format!("... ({} more row(s) omitted)\n", total_rows - shown));
    }
    out
}

fn is_sql_or_redis_block(lang: &str, content: &str) -> bool {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return false;
    }
    if matches!(
        lang,
        "sql" | "mysql" | "postgres" | "postgresql" | "sqlite" | "redis" | "clickhouse" | "doris" | "hive"
    ) {
        return true;
    }
    if !lang.is_empty() {
        return false;
    }
    let first_word = trimmed
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    matches!(
        first_word.as_str(),
        "SELECT"
            | "WITH"
            | "EXPLAIN"
            | "SHOW"
            | "DESCRIBE"
            | "DESC"
            | "INSERT"
            | "UPDATE"
            | "DELETE"
            | "CREATE"
            | "ALTER"
            | "DROP"
            | "TRUNCATE"
            | "SET"
            | "USE"
            | "GET"
            | "MGET"
            | "HGETALL"
            | "SCAN"
            | "INFO"
    )
}

/// Strip optional `<think>...</think>` blocks and extract the first SQL/Redis query from a reply.
pub fn extract_sql_from_reply(reply: &str) -> Option<String> {
    let cleaned = strip_think_blocks(reply);
    let trimmed = cleaned.trim();

    let mut rest = trimmed;
    while let Some(start) = rest.find("```") {
        let after_open = &rest[start + 3..];
        let Some(nl) = after_open.find('\n') else {
            break;
        };
        let lang = after_open[..nl].trim().to_ascii_lowercase();
        let body_start = &after_open[nl + 1..];
        let Some(end) = body_start.find("```") else {
            break;
        };
        let candidate = body_start[..end].trim();
        if is_sql_or_redis_block(&lang, candidate) {
            return Some(candidate.to_string());
        }
        rest = &body_start[end + 3..];
    }

    if is_sql_or_redis_block("", trimmed) {
        return Some(trimmed.to_string());
    }

    None
}

fn strip_think_blocks(input: &str) -> String {
    let mut out = input.to_string();
    while let (Some(start), Some(end_rel)) = (out.find("<think>"), out.find("</think>")) {
        if end_rel >= start {
            let end = end_rel + "</think>".len();
            out.replace_range(start..end, "");
        } else {
            break;
        }
    }
    out = out
        .replace("<response>", "")
        .replace("</response>", "");
    out
}

fn escape_curl_cfg(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
}
