pub mod driver;
pub mod error;
pub mod export;
pub mod formatter;
pub mod model;
pub mod pagination;
pub mod params;
pub mod safety;
pub mod storage;
pub mod tools;

pub use driver::DatabaseDriver;
pub use error::{DbmError, DbmResult};
pub use export::{
    build_batch_insert_statements, export_query_result_json, export_query_result_sql_inserts,
    export_query_result_xlsx, parse_csv_for_import, parse_json_for_import,
};
pub use formatter::{format_sql, split_sql_statements, statement_at_caret};
pub use model::{
    CellValue, ColumnInfo, ColumnMeta, ConnectionConfig, DatabaseKind, QueryResult, TableColumnDef,
    TableDesignSpec, TableForeignKeyDef, TableIndexDef, TableOptionsDef,
};
pub use pagination::{DEFAULT_PAGE_SIZE, PreparedQuery, prepare_paginated_sql};
pub use params::{
    ExplainInsight, ExplainWarningKind, analyze_explain_result, extract_sql_params,
    parse_sql_error_line, substitute_sql_params,
};
pub use safety::{AgentSqlViolation, SqlRisk, analyze_sql_risk, validate_agent_readonly_sql};
pub use storage::{
    AI_API_KEY_ACCOUNT, AiContextAttachment, AiContextKind, AiConversation, AiConversationStore,
    AiSettings, AiStoredMessage, AppSettings, Bookmark, BookmarkKind, BookmarkStore,
    ConnectionStore, MetadataCache, MetadataCacheStore, PersistedTab, QueryHistoryEntry,
    QueryHistoryStore, SecretStore, SessionStore, SettingsStore, SnippetStore, SqlSnippet,
    WorkspaceSession, default_secret_store, delete_ai_api_key, delete_keychain_password,
    export_connections_sanitized_json, export_query_result_csv, export_sql_file, load_ai_api_key,
    parse_imported_connections_json, save_ai_api_key,
};
pub use tools::{
    ColumnStats, ErRelation, RedisKeyGroup, TableDumpOptions, build_table_dump_sql,
    build_table_dump_sql_with_options, compute_column_stats, diff_table_specs_ddl,
    foreign_keys_sql, group_redis_keys, infer_er_relations, kill_session_sql, list_routines_sql,
    list_triggers_sql, list_views_sql, parse_column_type_parts, parse_foreign_keys_result,
    parse_table_columns_result, parse_table_indexes_result, processlist_sql,
    table_columns_detail_sql, table_indexes_sql,
};
