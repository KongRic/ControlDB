use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use dbm_core::{ColumnInfo, ConnectionConfig, MetadataCache, QueryResult};

use crate::i18n::Locale;
use crate::services::CompletionMatch;

/// Lifecycle state of the current SQL execution.
#[derive(Debug, Clone)]
pub enum QueryExecutionState {
    Idle,
    Running,
    Success(Arc<QueryResult>),
    Error(String),
}

/// Pagination metadata for auto-paginated SELECT queries (default 1000 rows/page).
#[derive(Debug, Clone)]
pub struct PaginationState {
    /// Original SQL submitted by the user (without auto-injected LIMIT/OFFSET).
    pub base_sql: String,
    /// Target database active when the query started.
    pub database: Option<String>,
    /// 1-based current page number.
    pub page: usize,
    /// Rows per page.
    pub page_size: usize,
    /// Whether auto-pagination was applied to this query.
    pub enabled: bool,
    /// True when the database returned `page_size + 1` rows.
    pub has_next_page: bool,
}

/// Pure application state decoupled from GPUI widgets.
pub struct WorkspaceState {
    pub locale: Locale,
    pub connections: Vec<ConnectionConfig>,
    pub active_connection_id: Option<String>,
    pub active_database: Option<String>,

    /// Real-time sidebar filter string for databases and tables.
    pub sidebar_filter: String,
    /// Connection IDs that have explicitly loaded fresh server databases via `SHOW DATABASES` in this session.
    pub loaded_all_dbs_conns: HashSet<String>,

    /// Connection IDs currently expanded in the sidebar.
    pub expanded_connections: HashSet<String>,
    /// `(connection_id, database_name)` pairs currently expanded in the sidebar.
    pub expanded_databases: HashSet<(String, String)>,
    /// `(connection_id, database_name, table_name)` triples expanded to show child columns.
    pub expanded_tables: HashSet<(String, String, String)>,
    /// `(connection_id, database_name, folder_kind)` triples expanded (`"views"`, `"routines"`, `"triggers"`).
    pub expanded_db_folders: HashSet<(String, String, String)>,
    /// `(connection_id, database_name, prefix_path)` triples expanded in the Navicat-style Redis key tree.
    pub expanded_redis_folders: HashSet<(String, String, String)>,

    /// Cached database names per connection ID.
    pub databases_by_conn: HashMap<String, Vec<String>>,
    /// Cached table names per `(connection_id, database_name)`.
    pub tables_by_db: HashMap<(String, String), Vec<String>>,
    /// Cached columns grouped by table name per `(connection_id, database_name)`.
    pub columns_by_db: HashMap<(String, String), HashMap<String, Vec<ColumnInfo>>>,
    /// Cached views per `(connection_id, database_name)`.
    pub views_by_db: HashMap<(String, String), Vec<String>>,
    /// Cached routines (functions/procedures) per `(connection_id, database_name)`.
    pub routines_by_db: HashMap<(String, String), Vec<String>>,
    /// Cached triggers per `(connection_id, database_name)`.
    pub triggers_by_db: HashMap<(String, String), Vec<String>>,

    /// Connection IDs currently loading their database list (blocking initial load).
    pub loading_connections: HashSet<String>,
    /// `(connection_id, database_name)` pairs currently loading their table list.
    pub loading_databases: HashSet<(String, String)>,
    /// `(connection_id, database_name)` pairs currently loading column metadata in the background.
    pub loading_columns: HashSet<(String, String)>,

    /// Active SQL autocomplete suggestions for the editor.
    pub completions: Option<CompletionMatch>,

    pub status_message: Option<String>,
}

impl WorkspaceState {
    pub fn new(connections: Vec<ConnectionConfig>) -> Self {
        let locale = Locale::default();
        let active_connection_id = connections.first().map(|c| c.id.clone());
        Self {
            locale,
            connections,
            active_connection_id,
            active_database: None,
            sidebar_filter: String::new(),
            loaded_all_dbs_conns: HashSet::new(),
            expanded_connections: HashSet::new(),
            expanded_databases: HashSet::new(),
            expanded_tables: HashSet::new(),
            expanded_db_folders: HashSet::new(),
            expanded_redis_folders: HashSet::new(),
            databases_by_conn: HashMap::new(),
            tables_by_db: HashMap::new(),
            columns_by_db: HashMap::new(),
            views_by_db: HashMap::new(),
            routines_by_db: HashMap::new(),
            triggers_by_db: HashMap::new(),
            loading_connections: HashSet::new(),
            loading_databases: HashSet::new(),
            loading_columns: HashSet::new(),
            completions: None,
            status_message: Some(locale.status_ready().into()),
        }
    }

    /// Hydrate databases and tables from local disk cache so expanding a server is instant.
    pub fn apply_metadata_cache(&mut self, cache: MetadataCache) {
        let valid_ids: HashSet<&str> = self.connections.iter().map(|c| c.id.as_str()).collect();
        for (conn_id, dbs) in cache.databases_by_conn {
            if valid_ids.contains(conn_id.as_str()) && !dbs.is_empty() {
                self.databases_by_conn.insert(conn_id, dbs);
            }
        }
        for (conn_id, db_map) in cache.tables_by_db {
            if valid_ids.contains(conn_id.as_str()) {
                for (db, tables) in db_map {
                    if !tables.is_empty() {
                        self.tables_by_db.insert((conn_id.clone(), db), tables);
                    }
                }
            }
        }
    }

    pub fn to_metadata_cache(&self) -> MetadataCache {
        let mut tables_by_db: HashMap<String, HashMap<String, Vec<String>>> = HashMap::new();
        for ((conn_id, db), tables) in &self.tables_by_db {
            tables_by_db
                .entry(conn_id.clone())
                .or_default()
                .insert(db.clone(), tables.clone());
        }
        MetadataCache {
            databases_by_conn: self.databases_by_conn.clone(),
            tables_by_db,
        }
    }

    pub fn active_connection(&self) -> Option<&ConnectionConfig> {
        let id = self.active_connection_id.as_deref()?;
        self.connections.iter().find(|c| c.id == id)
    }

    pub fn connection_by_id(&self, id: &str) -> Option<&ConnectionConfig> {
        self.connections.iter().find(|c| c.id == id)
    }

    pub fn toggle_pin_database(&mut self, conn_id: &str, database: &str) -> bool {
        let Some(conn) = self.connections.iter_mut().find(|c| c.id == conn_id) else {
            return false;
        };
        if let Some(pos) = conn.pinned_databases.iter().position(|d| d == database) {
            conn.pinned_databases.remove(pos);
            false
        } else {
            conn.pinned_databases.push(database.to_string());
            true
        }
    }

    pub fn upsert_connection(&mut self, mut config: ConnectionConfig) {
        if let Some(existing) = self.connections.iter_mut().find(|c| c.id == config.id) {
            // Preserve previously pinned databases when editing connection settings.
            if config.pinned_databases.is_empty() {
                config.pinned_databases = existing.pinned_databases.clone();
            }
            *existing = config.clone();
        } else {
            self.connections.push(config.clone());
        }
        self.active_connection_id = Some(config.id.clone());
        self.databases_by_conn.remove(&config.id);
        self.loaded_all_dbs_conns.remove(&config.id);
        self.tables_by_db.retain(|(cid, _), _| cid != &config.id);
        self.columns_by_db.retain(|(cid, _), _| cid != &config.id);
        self.views_by_db.retain(|(cid, _), _| cid != &config.id);
        self.routines_by_db.retain(|(cid, _), _| cid != &config.id);
        self.triggers_by_db.retain(|(cid, _), _| cid != &config.id);
    }

    pub fn remove_connection(&mut self, id: &str) {
        self.connections.retain(|c| c.id != id);
        self.expanded_connections.remove(id);
        self.expanded_databases.retain(|(cid, _)| cid != id);
        self.expanded_tables.retain(|(cid, _, _)| cid != id);
        self.expanded_db_folders.retain(|(cid, _, _)| cid != id);
        self.expanded_redis_folders.retain(|(cid, _, _)| cid != id);
        self.databases_by_conn.remove(id);
        self.loaded_all_dbs_conns.remove(id);
        self.tables_by_db.retain(|(cid, _), _| cid != id);
        self.columns_by_db.retain(|(cid, _), _| cid != id);
        self.views_by_db.retain(|(cid, _), _| cid != id);
        self.routines_by_db.retain(|(cid, _), _| cid != id);
        self.triggers_by_db.retain(|(cid, _), _| cid != id);
        self.loading_connections.remove(id);
        self.loading_databases.retain(|(cid, _)| cid != id);
        self.loading_columns.retain(|(cid, _)| cid != id);

        if self.active_connection_id.as_deref() == Some(id) {
            self.active_connection_id = self.connections.first().map(|c| c.id.clone());
            self.active_database = None;
        }
    }
}
