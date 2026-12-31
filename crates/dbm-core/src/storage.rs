use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{DbmError, DbmResult};
use crate::model::{ConnectionConfig, QueryResult};

const KEYCHAIN_SERVICE: &str = "ControlDB";
const KEYCHAIN_SENTINEL: &str = "__KEYCHAIN__";

/// Cross-platform credential storage abstraction so connection passwords are stored in the OS
/// secret manager when available (macOS Keychain, Linux `secret-tool`) and fall back cleanly.
pub trait SecretStore: Send + Sync {
    fn set_secret(&self, account: &str, secret: &str) -> bool;
    fn get_secret(&self, account: &str) -> Option<String>;
    fn delete_secret(&self, account: &str);
}

#[cfg(target_os = "macos")]
struct MacOsKeychainStore;

#[cfg(target_os = "macos")]
impl SecretStore for MacOsKeychainStore {
    fn set_secret(&self, account: &str, secret: &str) -> bool {
        std::process::Command::new("/usr/bin/security")
            .args([
                "add-generic-password",
                "-U",
                "-s",
                KEYCHAIN_SERVICE,
                "-a",
                account,
                "-w",
                secret,
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn get_secret(&self, account: &str) -> Option<String> {
        let output = std::process::Command::new("/usr/bin/security")
            .args([
                "find-generic-password",
                "-s",
                KEYCHAIN_SERVICE,
                "-a",
                account,
                "-w",
            ])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let raw = String::from_utf8(output.stdout).ok()?;
        Some(raw.trim_end_matches(['\r', '\n']).to_string())
    }

    fn delete_secret(&self, account: &str) {
        let _ = std::process::Command::new("/usr/bin/security")
            .args([
                "delete-generic-password",
                "-s",
                KEYCHAIN_SERVICE,
                "-a",
                account,
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(target_os = "linux")]
struct LinuxSecretToolStore;

#[cfg(target_os = "linux")]
impl SecretStore for LinuxSecretToolStore {
    fn set_secret(&self, account: &str, secret: &str) -> bool {
        let Ok(mut child) = std::process::Command::new("secret-tool")
            .args([
                "store",
                "--label=ControlDB Connection Password",
                "service",
                KEYCHAIN_SERVICE,
                "account",
                account,
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(secret.as_bytes());
        }
        child.wait().map(|s| s.success()).unwrap_or(false)
    }

    fn get_secret(&self, account: &str) -> Option<String> {
        let output = std::process::Command::new("secret-tool")
            .args(["lookup", "service", KEYCHAIN_SERVICE, "account", account])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let raw = String::from_utf8(output.stdout).ok()?;
        Some(raw.trim_end_matches(['\r', '\n']).to_string())
    }

    fn delete_secret(&self, account: &str) {
        let _ = std::process::Command::new("secret-tool")
            .args(["clear", "service", KEYCHAIN_SERVICE, "account", account])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
struct NoopSecretStore;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
impl SecretStore for NoopSecretStore {
    fn set_secret(&self, _account: &str, _secret: &str) -> bool {
        false
    }
    fn get_secret(&self, _account: &str) -> Option<String> {
        None
    }
    fn delete_secret(&self, _account: &str) {}
}

/// Return the default platform-appropriate secret store backend.
pub fn default_secret_store() -> Box<dyn SecretStore> {
    #[cfg(target_os = "macos")]
    {
        Box::new(MacOsKeychainStore)
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(LinuxSecretToolStore)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Box::new(NoopSecretStore)
    }
}

pub fn delete_keychain_password(account: &str) {
    default_secret_store().delete_secret(account);
}

/// JSON file repository for saved connection profiles, storing passwords via the platform
/// `SecretStore` when available and falling back gracefully on other platforms.
pub struct ConnectionStore {
    file_path: PathBuf,
}

impl ConnectionStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("connections.json"),
        })
    }

    pub fn load_all(&self) -> DbmResult<Vec<ConnectionConfig>> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.file_path).map_err(|e| {
            DbmError::Storage(format!("Failed to read {}: {e}", self.file_path.display()))
        })?;
        let mut connections: Vec<ConnectionConfig> = serde_json::from_str(&raw)
            .map_err(|e| DbmError::Storage(format!("Failed to parse connections.json: {e}")))?;

        let secrets = default_secret_store();
        for conn in &mut connections {
            if conn.password == KEYCHAIN_SENTINEL {
                conn.password = secrets.get_secret(&conn.id).unwrap_or_default();
            }
        }

        Ok(connections)
    }

    pub fn save_all(&self, connections: &[ConnectionConfig]) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }

        let secrets = default_secret_store();
        let to_persist: Vec<ConnectionConfig> = connections
            .iter()
            .cloned()
            .map(|mut conn| {
                if !conn.password.is_empty() && conn.password != KEYCHAIN_SENTINEL {
                    if secrets.set_secret(&conn.id, &conn.password) {
                        conn.password = KEYCHAIN_SENTINEL.to_string();
                    }
                }
                conn
            })
            .collect();

        let json = serde_json::to_string_pretty(&to_persist)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize connections: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}

/// Export connection profiles to a sanitized JSON file in Downloads with all passwords redacted.
pub fn export_connections_sanitized_json(connections: &[ConnectionConfig]) -> DbmResult<PathBuf> {
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| DbmError::Storage("Cannot determine Downloads directory".into()))?;
    fs::create_dir_all(&dir)
        .map_err(|e| DbmError::Storage(format!("Failed to create export dir: {e}")))?;

    let sanitized: Vec<ConnectionConfig> = connections
        .iter()
        .cloned()
        .map(|mut c| {
            c.password.clear();
            c
        })
        .collect();

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("dbm_connections_{ts}.json"));
    let json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| DbmError::Storage(format!("Failed to serialize connections: {e}")))?;
    fs::write(&path, json).map_err(|e| {
        DbmError::Storage(format!("Failed to write {}: {e}", path.display()))
    })?;
    Ok(path)
}

/// Parse connection profiles from an imported JSON string, clearing any keychain sentinels
/// and ensuring every profile has a non-empty ID.
pub fn parse_imported_connections_json(raw: &str) -> DbmResult<Vec<ConnectionConfig>> {
    let mut items: Vec<ConnectionConfig> = serde_json::from_str(raw)
        .map_err(|e| DbmError::Storage(format!("Invalid connections JSON: {e}")))?;
    for conn in &mut items {
        if conn.id.trim().is_empty() {
            conn.id = uuid::Uuid::new_v4().to_string();
        }
        if conn.password == KEYCHAIN_SENTINEL {
            conn.password.clear();
        }
    }
    Ok(items)
}

/// Locally persisted metadata cache (databases and tables per connection) so expanding
/// servers with hundreds of databases is instantaneous across restarts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetadataCache {
    #[serde(default)]
    pub databases_by_conn: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub tables_by_db: HashMap<String, HashMap<String, Vec<String>>>,
}

pub struct MetadataCacheStore {
    file_path: PathBuf,
}

impl MetadataCacheStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("metadata_cache.json"),
        })
    }

    pub fn load(&self) -> DbmResult<MetadataCache> {
        if !self.file_path.exists() {
            return Ok(MetadataCache::default());
        }
        let raw = fs::read_to_string(&self.file_path).map_err(|e| {
            DbmError::Storage(format!("Failed to read {}: {e}", self.file_path.display()))
        })?;
        serde_json::from_str(&raw)
            .map_err(|e| DbmError::Storage(format!("Failed to parse metadata_cache.json: {e}")))
    }

    pub fn save(&self, cache: &MetadataCache) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string(cache)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize metadata cache: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}

/// Single persisted SQL / command execution history record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryHistoryEntry {
    pub connection_name: String,
    pub database: Option<String>,
    pub sql: String,
    pub elapsed_ms: u128,
    pub success: bool,
    pub timestamp_secs: u64,
}

/// Persistent FIFO history repository capped at 200 most recent queries (`history.json`).
pub struct QueryHistoryStore {
    file_path: PathBuf,
}

impl QueryHistoryStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("history.json"),
        })
    }

    pub fn load(&self) -> DbmResult<Vec<QueryHistoryEntry>> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.file_path).map_err(|e| {
            DbmError::Storage(format!("Failed to read {}: {e}", self.file_path.display()))
        })?;
        serde_json::from_str(&raw)
            .map_err(|e| DbmError::Storage(format!("Failed to parse history.json: {e}")))
    }

    pub fn save(&self, entries: &[QueryHistoryEntry]) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let capped = if entries.len() > 200 {
            &entries[..200]
        } else {
            entries
        };
        let json = serde_json::to_string_pretty(capped)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize history: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}

/// Export a tabular `QueryResult` as an Excel-compatible UTF-8 (with BOM) CSV file
/// inside the user's Downloads directory.
pub fn export_query_result_csv(prefix: &str, result: &QueryResult) -> DbmResult<PathBuf> {
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| DbmError::Storage("Cannot determine Downloads directory".into()))?;
    fs::create_dir_all(&dir)
        .map_err(|e| DbmError::Storage(format!("Failed to create export dir: {e}")))?;

    let safe_prefix: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_prefix = if safe_prefix.trim_matches('_').is_empty() {
        "query".to_string()
    } else {
        safe_prefix
    };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("dbm_{safe_prefix}_{ts}.csv"));

    let file = File::create(&path)
        .map_err(|e| DbmError::Storage(format!("Failed to create {}: {e}", path.display())))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    let map_err = |e: std::io::Error| {
        DbmError::Storage(format!("Failed to write {}: {e}", path.display()))
    };

    // UTF-8 BOM for Excel compatibility
    writer.write_all(&[0xEF, 0xBB, 0xBF]).map_err(&map_err)?;
    for (idx, col) in result.columns.iter().enumerate() {
        if idx > 0 {
            writer.write_all(b",").map_err(&map_err)?;
        }
        write_csv_field(&mut writer, &col.name).map_err(&map_err)?;
    }
    writer.write_all(b"\n").map_err(&map_err)?;

    for row in &result.rows {
        for (idx, cell) in row.iter().enumerate() {
            if idx > 0 {
                writer.write_all(b",").map_err(&map_err)?;
            }
            if !cell.is_null() {
                write_csv_field(&mut writer, &cell.display_text()).map_err(&map_err)?;
            }
        }
        writer.write_all(b"\n").map_err(&map_err)?;
    }

    writer.flush().map_err(&map_err)?;
    Ok(path)
}

fn write_csv_field<W: Write>(out: &mut W, value: &str) -> std::io::Result<()> {
    if value.contains([',', '"', '\n', '\r']) {
        out.write_all(b"\"")?;
        for ch in value.chars() {
            if ch == '"' {
                out.write_all(b"\"\"")?;
            } else {
                let mut buf = [0u8; 4];
                out.write_all(ch.encode_utf8(&mut buf).as_bytes())?;
            }
        }
        out.write_all(b"\"")
    } else {
        out.write_all(value.as_bytes())
    }
}

/// Reusable SQL / Redis snippet saved by the user or pre-seeded as a starter template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlSnippet {
    pub id: String,
    pub title: String,
    pub category: String,
    pub sql: String,
}

/// Persistent SQL snippet repository (`snippets.json`).
pub struct SnippetStore {
    file_path: PathBuf,
}

impl SnippetStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("snippets.json"),
        })
    }

    pub fn load_or_default(&self) -> Vec<SqlSnippet> {
        if self.file_path.exists()
            && let Ok(raw) = fs::read_to_string(&self.file_path)
            && let Ok(items) = serde_json::from_str::<Vec<SqlSnippet>>(&raw)
        {
            return items;
        }
        Self::starter_snippets()
    }

    pub fn save(&self, snippets: &[SqlSnippet]) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(snippets)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize snippets: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }

    pub fn starter_snippets() -> Vec<SqlSnippet> {
        vec![
            SqlSnippet {
                id: "builtin-mysql-processlist".into(),
                title: "MySQL 活跃连接与慢查询".into(),
                category: "MySQL".into(),
                sql: "SHOW FULL PROCESSLIST;".into(),
            },
            SqlSnippet {
                id: "builtin-mysql-table-sizes".into(),
                title: "MySQL 库内表体积 Top 20".into(),
                category: "MySQL".into(),
                sql: "SELECT table_name, table_rows,\n       ROUND((data_length + index_length) / 1024 / 1024, 2) AS size_mb\nFROM information_schema.tables\nWHERE table_schema = DATABASE()\nORDER BY (data_length + index_length) DESC\nLIMIT 20;".into(),
            },
            SqlSnippet {
                id: "builtin-pg-activity".into(),
                title: "PG / Hologres 活跃查询".into(),
                category: "PostgreSQL".into(),
                sql: "SELECT pid, usename, state, now() - query_start AS duration, query\nFROM pg_stat_activity\nWHERE state <> 'idle'\nORDER BY duration DESC;".into(),
            },
            SqlSnippet {
                id: "builtin-pg-table-sizes".into(),
                title: "PG / Hologres 表体积 Top 20".into(),
                category: "PostgreSQL".into(),
                sql: "SELECT schemaname, relname,\n       pg_size_pretty(pg_total_relation_size(relid)) AS total_size\nFROM pg_catalog.pg_statio_user_tables\nORDER BY pg_total_relation_size(relid) DESC\nLIMIT 20;".into(),
            },
            SqlSnippet {
                id: "builtin-redis-memory".into(),
                title: "Redis 内存使用概览".into(),
                category: "Redis".into(),
                sql: "INFO memory".into(),
            },
        ]
    }
}

/// Export SQL text to a `.sql` file in the user's Downloads directory.
pub fn export_sql_file(prefix: &str, sql: &str) -> DbmResult<PathBuf> {
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| DbmError::Storage("Cannot determine Downloads directory".into()))?;
    fs::create_dir_all(&dir)
        .map_err(|e| DbmError::Storage(format!("Failed to create export dir: {e}")))?;

    let safe_prefix: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_prefix = if safe_prefix.trim_matches('_').is_empty() {
        "query".to_string()
    } else {
        safe_prefix
    };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("dbm_{safe_prefix}_{ts}.sql"));
    fs::write(&path, sql)
        .map_err(|e| DbmError::Storage(format!("Failed to write {}: {e}", path.display())))?;
    Ok(path)
}

/// Bookmark target kind: either a quick-jump table or a saved SQL query bound to a connection/db.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BookmarkKind {
    Table {
        conn_id: String,
        database: String,
        table: String,
    },
    Query {
        conn_id: Option<String>,
        database: Option<String>,
        sql: String,
    },
}

/// Single persisted bookmark entry (`bookmarks.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub target: BookmarkKind,
}

/// Persistent bookmark repository (`bookmarks.json`).
pub struct BookmarkStore {
    file_path: PathBuf,
}

impl BookmarkStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("bookmarks.json"),
        })
    }

    pub fn load(&self) -> DbmResult<Vec<Bookmark>> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.file_path).map_err(|e| {
            DbmError::Storage(format!("Failed to read {}: {e}", self.file_path.display()))
        })?;
        serde_json::from_str(&raw)
            .map_err(|e| DbmError::Storage(format!("Failed to parse bookmarks.json: {e}")))
    }

    pub fn save(&self, bookmarks: &[Bookmark]) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(bookmarks)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize bookmarks: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}

pub const AI_API_KEY_ACCOUNT: &str = "ai_api_key";

pub fn load_ai_api_key() -> Option<String> {
    default_secret_store().get_secret(AI_API_KEY_ACCOUNT)
}

pub fn save_ai_api_key(key: &str) -> bool {
    default_secret_store().set_secret(AI_API_KEY_ACCOUNT, key)
}

pub fn delete_ai_api_key() {
    default_secret_store().delete_secret(AI_API_KEY_ACCOUNT);
}

/// Optional BYOK OpenAI-compatible HTTP API configuration (disabled by default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_ai_base_url")]
    pub base_url: String,
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default = "default_true")]
    pub readonly_only: bool,
}

fn default_ai_base_url() -> String {
    "https://api.openai.com/v1".to_string()
}

fn default_ai_model() -> String {
    "gpt-4o-mini".to_string()
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: default_ai_base_url(),
            model: default_ai_model(),
            readonly_only: true,
        }
    }
}

/// Persistent user preferences (`settings.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub dark_mode: bool,
    #[serde(default)]
    pub locale_en: bool,
    #[serde(default)]
    pub locale: String,
    #[serde(default = "default_page_size_value")]
    pub default_page_size: usize,
    #[serde(default = "default_true")]
    pub autocomplete_enabled: bool,
    #[serde(default = "default_true")]
    pub show_line_numbers: bool,
    #[serde(default = "default_accent_theme")]
    pub accent_theme: String,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default = "default_bg_opacity")]
    pub background_opacity: u8,
    #[serde(default = "default_bg_brightness")]
    pub background_brightness: u8,
    #[serde(default)]
    pub ai: AiSettings,
}

impl AppSettings {
    /// Resolve the active BCP-47 locale code, seamlessly migrating legacy `locale_en` configs.
    pub fn resolved_locale_code(&self) -> &str {
        let trimmed = self.locale.trim();
        if !trimmed.is_empty() {
            trimmed
        } else if self.locale_en {
            "en-US"
        } else {
            "zh-CN"
        }
    }
}

fn default_page_size_value() -> usize {
    crate::pagination::DEFAULT_PAGE_SIZE
}

fn default_true() -> bool {
    true
}

fn default_accent_theme() -> String {
    "default".to_string()
}

fn default_bg_opacity() -> u8 {
    30
}

fn default_bg_brightness() -> u8 {
    100
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            dark_mode: false,
            locale_en: false,
            locale: "zh-CN".to_string(),
            default_page_size: default_page_size_value(),
            autocomplete_enabled: true,
            show_line_numbers: true,
            accent_theme: default_accent_theme(),
            background_image: None,
            background_opacity: default_bg_opacity(),
            background_brightness: default_bg_brightness(),
            ai: AiSettings::default(),
        }
    }
}

/// Persistent settings repository (`settings.json`).
pub struct SettingsStore {
    file_path: PathBuf,
}

impl SettingsStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("settings.json"),
        })
    }

    pub fn load(&self) -> AppSettings {
        if self.file_path.exists()
            && let Ok(raw) = fs::read_to_string(&self.file_path)
            && let Ok(settings) = serde_json::from_str::<AppSettings>(&raw)
        {
            return settings;
        }
        AppSettings::default()
    }

    pub fn save(&self, settings: &AppSettings) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize settings: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}

/// Single persisted query tab restored across restarts (`session.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedTab {
    pub title: String,
    pub sql: String,
    #[serde(default)]
    pub connection_id: Option<String>,
    #[serde(default)]
    pub database: Option<String>,
}

/// Persisted workspace session state (`session.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSession {
    #[serde(default)]
    pub tabs: Vec<PersistedTab>,
    #[serde(default)]
    pub active_tab_index: usize,
    #[serde(default = "default_true")]
    pub sidebar_visible: bool,
    #[serde(default = "default_true")]
    pub result_panel_visible: bool,
    #[serde(default)]
    pub query_tab_counter: usize,
}

impl Default for WorkspaceSession {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab_index: 0,
            sidebar_visible: true,
            result_panel_visible: true,
            query_tab_counter: 0,
        }
    }
}

/// Persistent workspace session repository (`session.json`).
pub struct SessionStore {
    file_path: PathBuf,
}

impl SessionStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("session.json"),
        })
    }

    pub fn load(&self) -> WorkspaceSession {
        if self.file_path.exists()
            && let Ok(raw) = fs::read_to_string(&self.file_path)
            && let Ok(session) = serde_json::from_str::<WorkspaceSession>(&raw)
        {
            return session;
        }
        WorkspaceSession::default()
    }

    pub fn save(&self, session: &WorkspaceSession) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(session)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize session: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}


/// Kind of structured context chip attached to an AI user message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiContextKind {
    Sql,
    Error,
}

/// Structured context snippet (selected SQL or query error) attached to an AI prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiContextAttachment {
    pub kind: AiContextKind,
    pub title: String,
    pub content: String,
}

/// Single persisted message inside an AI assistant conversation (`ai_conversations.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiStoredMessage {
    pub is_user: bool,
    pub content: String,
    #[serde(default)]
    pub attachments: Vec<AiContextAttachment>,
    #[serde(default)]
    pub extracted_sql: Option<String>,
    #[serde(default)]
    pub safety_error: Option<String>,
}

/// Persistent AI assistant conversation thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiConversation {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub updated_at_secs: u64,
    #[serde(default)]
    pub messages: Vec<AiStoredMessage>,
}

/// Persistent repository for AI assistant conversations (`ai_conversations.json`).
pub struct AiConversationStore {
    file_path: PathBuf,
}

impl AiConversationStore {
    pub fn default_store() -> DbmResult<Self> {
        let base_dir = dirs::config_dir()
            .ok_or_else(|| DbmError::Storage("Cannot determine user config directory".into()))?;
        let app_dir = base_dir.join("dbm");
        Ok(Self {
            file_path: app_dir.join("ai_conversations.json"),
        })
    }

    pub fn load(&self) -> Vec<AiConversation> {
        if self.file_path.exists()
            && let Ok(raw) = fs::read_to_string(&self.file_path)
            && let Ok(items) = serde_json::from_str::<Vec<AiConversation>>(&raw)
        {
            return items;
        }
        Vec::new()
    }

    pub fn save(&self, conversations: &[AiConversation]) -> DbmResult<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| DbmError::Storage(format!("Failed to create config dir: {e}")))?;
        }
        let capped = if conversations.len() > 100 {
            &conversations[..100]
        } else {
            conversations
        };
        let json = serde_json::to_string_pretty(capped)
            .map_err(|e| DbmError::Storage(format!("Failed to serialize AI conversations: {e}")))?;
        fs::write(&self.file_path, json).map_err(|e| {
            DbmError::Storage(format!("Failed to write {}: {e}", self.file_path.display()))
        })
    }
}
