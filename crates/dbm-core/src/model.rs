use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Supported database engines across traditional RDBMS, cloud OLAP, KV, and local file DBs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DatabaseKind {
    MySql,
    PostgreSql,
    Hologres,
    Doris,
    Redis,
    Sqlite,
    Access,
}

impl DatabaseKind {
    pub const ALL: &'static [DatabaseKind] = &[
        DatabaseKind::MySql,
        DatabaseKind::PostgreSql,
        DatabaseKind::Hologres,
        DatabaseKind::Doris,
        DatabaseKind::Redis,
        DatabaseKind::Sqlite,
        DatabaseKind::Access,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            DatabaseKind::MySql => "MySQL",
            DatabaseKind::PostgreSql => "PostgreSQL",
            DatabaseKind::Hologres => "Hologres",
            DatabaseKind::Doris => "Doris",
            DatabaseKind::Redis => "Redis",
            DatabaseKind::Sqlite => "SQLite",
            DatabaseKind::Access => "Access",
        }
    }

    pub fn short_badge(&self) -> &'static str {
        match self {
            DatabaseKind::MySql => "MY",
            DatabaseKind::PostgreSql => "PG",
            DatabaseKind::Hologres => "HG",
            DatabaseKind::Doris => "DR",
            DatabaseKind::Redis => "RD",
            DatabaseKind::Sqlite => "SL",
            DatabaseKind::Access => "AC",
        }
    }

    pub fn default_port(&self) -> u16 {
        match self {
            DatabaseKind::MySql => 3306,
            DatabaseKind::PostgreSql => 5432,
            DatabaseKind::Hologres => 80,
            DatabaseKind::Doris => 9030,
            DatabaseKind::Redis => 6379,
            DatabaseKind::Sqlite | DatabaseKind::Access => 0,
        }
    }

    pub fn default_username(&self) -> &'static str {
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => "root",
            DatabaseKind::PostgreSql => "postgres",
            DatabaseKind::Hologres
            | DatabaseKind::Redis
            | DatabaseKind::Sqlite
            | DatabaseKind::Access => "",
        }
    }

    pub fn is_file_based(&self) -> bool {
        matches!(self, DatabaseKind::Sqlite | DatabaseKind::Access)
    }

    pub fn requires_username(&self) -> bool {
        !matches!(
            self,
            DatabaseKind::Redis | DatabaseKind::Sqlite | DatabaseKind::Access
        )
    }

    pub fn supports_sql_pagination(&self) -> bool {
        !matches!(self, DatabaseKind::Redis | DatabaseKind::Access)
    }

    /// Build a dialect-appropriate preview statement when clicking a table or key in the sidebar.
    pub fn preview_query(&self, database: &str, table_or_key: &str) -> String {
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                let db = database.replace('`', "``");
                let tbl = table_or_key.replace('`', "``");
                format!("SELECT * FROM `{db}`.`{tbl}`;")
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                if let Some((schema, tbl)) = table_or_key.split_once('.') {
                    let s = schema.replace('"', "\"\"");
                    let t = tbl.replace('"', "\"\"");
                    format!("SELECT * FROM \"{s}\".\"{t}\";")
                } else {
                    let t = table_or_key.replace('"', "\"\"");
                    format!("SELECT * FROM \"{t}\";")
                }
            }
            DatabaseKind::Sqlite | DatabaseKind::Access => {
                let t = table_or_key.replace('"', "\"\"");
                format!("SELECT * FROM \"{t}\";")
            }
            DatabaseKind::Redis => {
                if table_or_key.contains(char::is_whitespace) || table_or_key.contains('"') {
                    let escaped = table_or_key.replace('\\', "\\\\").replace('"', "\\\"");
                    format!("INSPECT \"{escaped}\"")
                } else {
                    format!("INSPECT {table_or_key}")
                }
            }
        }
    }
    /// Build a dialect-appropriate table structure / DDL inspection query.
    pub fn structure_query(&self, database: &str, table: &str) -> Option<String> {
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                let db = database.replace('`', "``");
                let tbl = table.replace('`', "``");
                Some(format!("SHOW CREATE TABLE `{db}`.`{tbl}`;"))
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                let (schema, tbl) = table.split_once('.').unwrap_or(("public", table));
                let s = schema.replace('\'', "''");
                let t = tbl.replace('\'', "''");
                Some(format!(
                    "SELECT column_name, data_type, is_nullable, column_default \
                     FROM information_schema.columns \
                     WHERE table_schema = '{s}' AND table_name = '{t}' \
                     ORDER BY ordinal_position;"
                ))
            }
            DatabaseKind::Sqlite => {
                let t = table.replace('\'', "''");
                Some(format!(
                    "SELECT name, type, sql AS create_ddl FROM sqlite_master WHERE name = '{t}';"
                ))
            }
            DatabaseKind::Redis | DatabaseKind::Access => None,
        }
    }

    /// Build a dialect-appropriate quoted table reference (for UPDATE / INSERT generation).
    pub fn qualified_table(&self, database: &str, table: &str) -> String {
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                let db = database.replace('`', "``");
                let tbl = table.replace('`', "``");
                format!("`{db}`.`{tbl}`")
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                if let Some((schema, tbl)) = table.split_once('.') {
                    format!(
                        "\"{}\".\"{}\"",
                        schema.replace('"', "\"\""),
                        tbl.replace('"', "\"\"")
                    )
                } else {
                    format!("\"{}\"", table.replace('"', "\"\""))
                }
            }
            DatabaseKind::Sqlite | DatabaseKind::Access => {
                format!("\"{}\"", table.replace('"', "\"\""))
            }
            DatabaseKind::Redis => table.to_string(),
        }
    }

    /// Quote a single column identifier according to engine dialect.
    pub fn quote_ident(&self, ident: &str) -> String {
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                format!("`{}`", ident.replace('`', "``"))
            }
            _ => format!("\"{}\"", ident.replace('"', "\"\"")),
        }
    }

    pub fn supports_ddl(&self) -> bool {
        !matches!(self, DatabaseKind::Redis | DatabaseKind::Access)
    }

    /// Build a dialect-appropriate `SELECT *` query with optional server-side `WHERE` and `ORDER BY`.
    pub fn preview_query_filtered(
        &self,
        database: &str,
        table: &str,
        where_clause: Option<&str>,
        order_by: Option<(&str, bool)>,
    ) -> String {
        if *self == DatabaseKind::Redis {
            return self.preview_query(database, table);
        }
        let target = self.qualified_table(database, table);
        let mut sql = format!("SELECT * FROM {target}");
        if let Some(w) = where_clause.map(str::trim).filter(|s| !s.is_empty()) {
            sql.push_str(" WHERE ");
            sql.push_str(w);
        }
        if let Some((col, desc)) = order_by
            && !col.trim().is_empty()
        {
            let dir = if desc { "DESC" } else { "ASC" };
            sql.push_str(&format!(" ORDER BY {} {dir}", self.quote_ident(col.trim())));
        }
        sql.push(';');
        sql
    }

    /// Wrap a SQL statement with the engine's `EXPLAIN` syntax.
    pub fn explain_query(&self, sql: &str, analyze: bool) -> Option<String> {
        let trimmed = sql.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            return None;
        }
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                if analyze {
                    Some(format!("EXPLAIN ANALYZE {trimmed};"))
                } else {
                    Some(format!("EXPLAIN {trimmed};"))
                }
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                if analyze {
                    Some(format!("EXPLAIN (ANALYZE, BUFFERS) {trimmed};"))
                } else {
                    Some(format!("EXPLAIN {trimmed};"))
                }
            }
            DatabaseKind::Sqlite => Some(format!("EXPLAIN QUERY PLAN {trimmed};")),
            DatabaseKind::Redis | DatabaseKind::Access => None,
        }
    }

    pub fn truncate_table_sql(&self, database: &str, table: &str) -> Option<String> {
        match self {
            DatabaseKind::MySql
            | DatabaseKind::Doris
            | DatabaseKind::PostgreSql
            | DatabaseKind::Hologres => {
                Some(format!("TRUNCATE TABLE {};", self.qualified_table(database, table)))
            }
            DatabaseKind::Sqlite => {
                Some(format!("DELETE FROM {};", self.qualified_table(database, table)))
            }
            DatabaseKind::Redis | DatabaseKind::Access => None,
        }
    }

    pub fn drop_table_sql(&self, database: &str, table: &str) -> Option<String> {
        if !self.supports_ddl() {
            return None;
        }
        Some(format!("DROP TABLE {};", self.qualified_table(database, table)))
    }

    pub fn rename_table_sql(&self, database: &str, old_table: &str, new_name: &str) -> Option<String> {
        let clean_new = new_name.trim();
        if clean_new.is_empty() || !self.supports_ddl() {
            return None;
        }
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => Some(format!(
                "RENAME TABLE {} TO {};",
                self.qualified_table(database, old_table),
                self.qualified_table(database, clean_new)
            )),
            DatabaseKind::PostgreSql | DatabaseKind::Hologres | DatabaseKind::Sqlite => Some(format!(
                "ALTER TABLE {} RENAME TO {};",
                self.qualified_table(database, old_table),
                self.quote_ident(clean_new)
            )),
            DatabaseKind::Redis | DatabaseKind::Access => None,
        }
    }

    pub fn duplicate_table_sql(
        &self,
        database: &str,
        source_table: &str,
        new_name: &str,
        with_data: bool,
    ) -> Option<String> {
        let clean_new = new_name.trim();
        if clean_new.is_empty() || !self.supports_ddl() {
            return None;
        }
        let src = self.qualified_table(database, source_table);
        let dst = match self {
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                if let Some((schema, _)) = source_table.split_once('.') {
                    if clean_new.contains('.') {
                        self.qualified_table(database, clean_new)
                    } else {
                        self.qualified_table(database, &format!("{schema}.{clean_new}"))
                    }
                } else {
                    self.qualified_table(database, clean_new)
                }
            }
            _ => self.qualified_table(database, clean_new),
        };
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                if with_data {
                    Some(format!("CREATE TABLE {dst} AS SELECT * FROM {src};"))
                } else {
                    Some(format!("CREATE TABLE {dst} LIKE {src};"))
                }
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres | DatabaseKind::Sqlite => {
                if with_data {
                    Some(format!("CREATE TABLE {dst} AS SELECT * FROM {src};"))
                } else {
                    Some(format!("CREATE TABLE {dst} AS SELECT * FROM {src} WHERE 1 = 0;"))
                }
            }
            DatabaseKind::Redis | DatabaseKind::Access => None,
        }
    }

    pub fn create_database_sql(&self, db_name: &str) -> Option<String> {
        let clean = db_name.trim();
        if clean.is_empty() {
            return None;
        }
        match self {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                Some(format!("CREATE DATABASE {};", self.quote_ident(clean)))
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                Some(format!("CREATE DATABASE {};", self.quote_ident(clean)))
            }
            DatabaseKind::Sqlite | DatabaseKind::Redis | DatabaseKind::Access => None,
        }
    }

    /// Common column data types for quick-pick presets in the Navicat-style Table Designer.
    pub fn common_column_types(&self) -> &'static [&'static str] {
        match self {
            DatabaseKind::MySql => &[
                "BIGINT",
                "INT",
                "TINYINT",
                "VARCHAR",
                "CHAR",
                "TEXT",
                "DECIMAL",
                "DOUBLE",
                "DATETIME",
                "TIMESTAMP",
                "DATE",
                "JSON",
                "BLOB",
            ],
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => &[
                "BIGINT",
                "INTEGER",
                "SMALLINT",
                "VARCHAR",
                "TEXT",
                "NUMERIC",
                "DOUBLE PRECISION",
                "BOOLEAN",
                "TIMESTAMPTZ",
                "TIMESTAMP",
                "DATE",
                "JSONB",
                "UUID",
                "BYTEA",
            ],
            DatabaseKind::Doris => &[
                "BIGINT",
                "INT",
                "TINYINT",
                "VARCHAR",
                "STRING",
                "DECIMAL",
                "DOUBLE",
                "BOOLEAN",
                "DATETIME",
                "DATE",
                "JSON",
            ],
            DatabaseKind::Sqlite => &["INTEGER", "TEXT", "REAL", "NUMERIC", "BLOB"],
            DatabaseKind::Redis | DatabaseKind::Access => &["TEXT", "INTEGER"],
        }
    }

    /// Generate complete dialect-aware DDL for the Navicat-style Visual Table Designer.
    pub fn create_table_ddl(&self, database: &str, spec: &TableDesignSpec) -> Option<String> {
        let clean_table = spec.table_name.trim();
        if clean_table.is_empty() || spec.columns.is_empty() || !self.supports_ddl() {
            return None;
        }
        let target = self.qualified_table(database, clean_table);
        let valid_cols: Vec<&TableColumnDef> = spec
            .columns
            .iter()
            .filter(|c| !c.name.trim().is_empty() && !c.data_type.trim().is_empty())
            .collect();
        if valid_cols.is_empty() {
            return None;
        }

        let pk_cols: Vec<&TableColumnDef> =
            valid_cols.iter().copied().filter(|c| c.primary_key).collect();
        let single_sqlite_rowid_pk = *self == DatabaseKind::Sqlite
            && pk_cols.len() == 1
            && pk_cols[0].auto_increment;

        let mut body_lines = Vec::new();
        for col in &valid_cols {
            let col_name = self.quote_ident(col.name.trim());
            let mut def = if single_sqlite_rowid_pk && col.primary_key {
                format!("  {col_name} INTEGER PRIMARY KEY AUTOINCREMENT")
            } else {
                let dtype = col.formatted_type(*self);
                format!("  {col_name} {dtype}")
            };

            if !single_sqlite_rowid_pk {
                if matches!(self, DatabaseKind::MySql) && !col.charset.trim().is_empty() {
                    def.push_str(&format!(" CHARACTER SET {}", col.charset.trim()));
                }
                if matches!(self, DatabaseKind::MySql) && !col.collation.trim().is_empty() {
                    def.push_str(&format!(" COLLATE {}", col.collation.trim()));
                }
                if !col.nullable {
                    def.push_str(" NOT NULL");
                }
                if col.auto_increment {
                    match self {
                        DatabaseKind::MySql | DatabaseKind::Doris => {
                            def.push_str(" AUTO_INCREMENT");
                        }
                        DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                            def.push_str(" GENERATED BY DEFAULT AS IDENTITY");
                        }
                        DatabaseKind::Sqlite | DatabaseKind::Redis | DatabaseKind::Access => {}
                    }
                }
                if !col.default_value.trim().is_empty() {
                    def.push_str(&format!(" DEFAULT {}", col.default_value.trim()));
                }
                if matches!(self, DatabaseKind::MySql) && col.on_update_current_timestamp {
                    def.push_str(" ON UPDATE CURRENT_TIMESTAMP");
                }
                if matches!(self, DatabaseKind::MySql | DatabaseKind::Doris)
                    && !col.comment.trim().is_empty()
                {
                    let escaped = col.comment.trim().replace('\'', "''");
                    def.push_str(&format!(" COMMENT '{escaped}'"));
                }
            }
            body_lines.push(def);
        }

        // Primary Key constraint (skip for Doris which uses KEY model, and SQLite inline AUTOINCREMENT)
        if !pk_cols.is_empty()
            && !single_sqlite_rowid_pk
            && *self != DatabaseKind::Doris
        {
            let pk_list = pk_cols
                .iter()
                .map(|c| self.quote_ident(c.name.trim()))
                .collect::<Vec<_>>()
                .join(", ");
            body_lines.push(format!("  PRIMARY KEY ({pk_list})"));
        }

        // Inline indexes for MySQL
        if *self == DatabaseKind::MySql {
            for idx in &spec.indexes {
                let cols_vec: Vec<String> = idx
                    .columns
                    .split([',', '，'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|c| self.quote_ident(c))
                    .collect();
                if cols_vec.is_empty() {
                    continue;
                }
                let idx_name = if idx.name.trim().is_empty() {
                    format!("idx_{}", idx.columns.split([',', '，']).next().unwrap_or("col").trim())
                } else {
                    idx.name.trim().to_string()
                };
                let prefix = match idx.index_type.to_ascii_uppercase().as_str() {
                    "UNIQUE" => "UNIQUE INDEX",
                    "FULLTEXT" => "FULLTEXT INDEX",
                    _ => "INDEX",
                };
                let mut line = format!(
                    "  {prefix} {} ({})",
                    self.quote_ident(&idx_name),
                    cols_vec.join(", ")
                );
                if !idx.index_method.trim().is_empty()
                    && !idx.index_type.eq_ignore_ascii_case("FULLTEXT")
                {
                    line.push_str(&format!(" USING {}", idx.index_method.trim()));
                }
                if !idx.comment.trim().is_empty() {
                    let escaped = idx.comment.trim().replace('\'', "''");
                    line.push_str(&format!(" COMMENT '{escaped}'"));
                }
                body_lines.push(line);
            }
        }

        // Foreign Keys (MySQL, PostgreSQL, SQLite)
        if matches!(
            self,
            DatabaseKind::MySql | DatabaseKind::PostgreSql | DatabaseKind::Sqlite
        ) {
            for fk in &spec.foreign_keys {
                let col = fk.column.trim();
                let ref_tbl = fk.ref_table.trim();
                let ref_col = fk.ref_column.trim();
                if col.is_empty() || ref_tbl.is_empty() || ref_col.is_empty() {
                    continue;
                }
                let ref_target = if fk.ref_database.trim().is_empty() {
                    self.quote_ident(ref_tbl)
                } else {
                    self.qualified_table(fk.ref_database.trim(), ref_tbl)
                };
                let mut line = if fk.name.trim().is_empty() {
                    format!(
                        "  FOREIGN KEY ({}) REFERENCES {ref_target} ({})",
                        self.quote_ident(col),
                        self.quote_ident(ref_col)
                    )
                } else {
                    format!(
                        "  CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {ref_target} ({})",
                        self.quote_ident(fk.name.trim()),
                        self.quote_ident(col),
                        self.quote_ident(ref_col)
                    )
                };
                if !fk.on_delete.trim().is_empty() {
                    line.push_str(&format!(" ON DELETE {}", fk.on_delete.trim()));
                }
                if !fk.on_update.trim().is_empty() {
                    line.push_str(&format!(" ON UPDATE {}", fk.on_update.trim()));
                }
                body_lines.push(line);
            }
        }

        let mut statements = Vec::new();
        let opts = &spec.options;

        match self {
            DatabaseKind::MySql => {
                let mut tail = Vec::new();
                if !opts.engine.trim().is_empty() {
                    tail.push(format!("ENGINE={}", opts.engine.trim()));
                }
                if !opts.auto_increment_start.trim().is_empty() {
                    tail.push(format!("AUTO_INCREMENT={}", opts.auto_increment_start.trim()));
                }
                if !opts.charset.trim().is_empty() {
                    tail.push(format!("DEFAULT CHARSET={}", opts.charset.trim()));
                }
                if !opts.collation.trim().is_empty() {
                    tail.push(format!("COLLATE={}", opts.collation.trim()));
                }
                if !opts.comment.trim().is_empty() {
                    let escaped = opts.comment.trim().replace('\'', "''");
                    tail.push(format!("COMMENT='{escaped}'"));
                }
                let suffix = if tail.is_empty() {
                    String::new()
                } else {
                    format!(" {}", tail.join(" "))
                };
                statements.push(format!(
                    "CREATE TABLE {target} (\n{}\n){suffix};",
                    body_lines.join(",\n")
                ));
            }
            DatabaseKind::Doris => {
                let mut extra = Vec::new();
                let key_cols = if !opts.doris_key_columns.trim().is_empty() {
                    opts.doris_key_columns
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|c| self.quote_ident(c))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else if !pk_cols.is_empty() {
                    pk_cols
                        .iter()
                        .map(|c| self.quote_ident(c.name.trim()))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    self.quote_ident(valid_cols[0].name.trim())
                };
                let model = if opts.doris_key_model.trim().is_empty() {
                    "DUPLICATE KEY"
                } else {
                    opts.doris_key_model.trim()
                };
                extra.push(format!("{model}({key_cols})"));
                if !opts.comment.trim().is_empty() {
                    let escaped = opts.comment.trim().replace('\'', "''");
                    extra.push(format!("COMMENT '{escaped}'"));
                }
                let dist_cols = if !opts.doris_distributed_by.trim().is_empty() {
                    opts.doris_distributed_by
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|c| self.quote_ident(c))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    self.quote_ident(valid_cols[0].name.trim())
                };
                let buckets = if opts.doris_buckets.trim().is_empty() {
                    "AUTO"
                } else {
                    opts.doris_buckets.trim()
                };
                extra.push(format!("DISTRIBUTED BY HASH({dist_cols}) BUCKETS {buckets}"));
                let repl = if opts.doris_replication_num.trim().is_empty() {
                    "1"
                } else {
                    opts.doris_replication_num.trim()
                };
                extra.push(format!("PROPERTIES (\n  \"replication_num\" = \"{repl}\"\n)"));
                statements.push(format!(
                    "CREATE TABLE {target} (\n{}\n)\n{};",
                    body_lines.join(",\n"),
                    extra.join("\n")
                ));
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                let unlogged = if *self == DatabaseKind::PostgreSql && opts.pg_unlogged {
                    "UNLOGGED "
                } else {
                    ""
                };
                statements.push(format!(
                    "CREATE {unlogged}TABLE {target} (\n{}\n);",
                    body_lines.join(",\n")
                ));
                // Standalone indexes
                for idx in &spec.indexes {
                    let cols_vec: Vec<String> = idx
                        .columns
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|c| self.quote_ident(c))
                        .collect();
                    if cols_vec.is_empty() {
                        continue;
                    }
                    let idx_name = if idx.name.trim().is_empty() {
                        format!(
                            "idx_{}_{}",
                            clean_table.replace('.', "_"),
                            idx.columns.split([',', '，']).next().unwrap_or("col").trim()
                        )
                    } else {
                        idx.name.trim().to_string()
                    };
                    let unique = if idx.index_type.eq_ignore_ascii_case("UNIQUE") {
                        "UNIQUE "
                    } else {
                        ""
                    };
                    let using = if idx.index_method.trim().is_empty() {
                        String::new()
                    } else {
                        format!(" USING {}", idx.index_method.trim())
                    };
                    statements.push(format!(
                        "CREATE {unique}INDEX {} ON {target}{using} ({});",
                        self.quote_ident(&idx_name),
                        cols_vec.join(", ")
                    ));
                }
                // Hologres table properties
                if *self == DatabaseKind::Hologres {
                    let prop_target = clean_table.replace('\'', "''");
                    let mut holo_props: Vec<(&str, &str)> = Vec::new();
                    if !opts.holo_orientation.trim().is_empty() {
                        holo_props.push(("orientation", opts.holo_orientation.trim()));
                    }
                    if !opts.holo_distribution_key.trim().is_empty() {
                        holo_props.push(("distribution_key", opts.holo_distribution_key.trim()));
                    }
                    if !opts.holo_clustering_key.trim().is_empty() {
                        holo_props.push(("clustering_key", opts.holo_clustering_key.trim()));
                    }
                    if !opts.holo_event_time_column.trim().is_empty() {
                        holo_props.push(("event_time_column", opts.holo_event_time_column.trim()));
                    }
                    if !opts.holo_bitmap_columns.trim().is_empty() {
                        holo_props.push(("bitmap_columns", opts.holo_bitmap_columns.trim()));
                    }
                    if !opts.holo_ttl_seconds.trim().is_empty() {
                        holo_props.push(("time_to_live_in_seconds", opts.holo_ttl_seconds.trim()));
                    }
                    for (k, v) in holo_props {
                        let ev = v.replace('\'', "''");
                        statements.push(format!(
                            "CALL set_table_property('{prop_target}', '{k}', '{ev}');"
                        ));
                    }
                }
                // Table & column comments
                if !opts.comment.trim().is_empty() {
                    let escaped = opts.comment.trim().replace('\'', "''");
                    statements.push(format!("COMMENT ON TABLE {target} IS '{escaped}';"));
                }
                for col in &valid_cols {
                    if !col.comment.trim().is_empty() {
                        let escaped = col.comment.trim().replace('\'', "''");
                        statements.push(format!(
                            "COMMENT ON COLUMN {target}.{} IS '{escaped}';",
                            self.quote_ident(col.name.trim())
                        ));
                    }
                }
            }
            DatabaseKind::Sqlite => {
                statements.push(format!(
                    "CREATE TABLE {target} (\n{}\n);",
                    body_lines.join(",\n")
                ));
                for idx in &spec.indexes {
                    let cols_vec: Vec<String> = idx
                        .columns
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|c| self.quote_ident(c))
                        .collect();
                    if cols_vec.is_empty() {
                        continue;
                    }
                    let idx_name = if idx.name.trim().is_empty() {
                        format!(
                            "idx_{}_{}",
                            clean_table,
                            idx.columns.split([',', '，']).next().unwrap_or("col").trim()
                        )
                    } else {
                        idx.name.trim().to_string()
                    };
                    let unique = if idx.index_type.eq_ignore_ascii_case("UNIQUE") {
                        "UNIQUE "
                    } else {
                        ""
                    };
                    statements.push(format!(
                        "CREATE {unique}INDEX {} ON {target} ({});",
                        self.quote_ident(&idx_name),
                        cols_vec.join(", ")
                    ));
                }
            }
            DatabaseKind::Redis | DatabaseKind::Access => return None,
        }

        Some(statements.join("\n"))
    }

    pub fn add_column_sql(
        &self,
        database: &str,
        table_name: &str,
        col: &TableColumnDef,
    ) -> Option<String> {
        let name = col.name.trim();
        let dtype = col.formatted_type(*self);
        if table_name.trim().is_empty() || name.is_empty() || dtype.is_empty() || !self.supports_ddl()
        {
            return None;
        }
        let target = self.qualified_table(database, table_name);
        let mut sql = format!(
            "ALTER TABLE {target} ADD COLUMN {} {dtype}",
            self.quote_ident(name)
        );
        if !col.nullable {
            sql.push_str(" NOT NULL");
        }
        if !col.default_value.trim().is_empty() {
            sql.push_str(&format!(" DEFAULT {}", col.default_value.trim()));
        }
        if matches!(self, DatabaseKind::MySql | DatabaseKind::Doris)
            && !col.comment.trim().is_empty()
        {
            let escaped = col.comment.trim().replace('\'', "''");
            sql.push_str(&format!(" COMMENT '{escaped}'"));
        }
        sql.push(';');
        Some(sql)
    }
}

/// Column definition used by the Navicat-style Visual Table Designer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableColumnDef {
    pub name: String,
    pub data_type: String,
    pub length: String,
    pub decimals: String,
    pub nullable: bool,
    pub primary_key: bool,
    pub auto_increment: bool,
    pub unsigned: bool,
    pub zerofill: bool,
    pub on_update_current_timestamp: bool,
    pub default_value: String,
    pub charset: String,
    pub collation: String,
    pub comment: String,
}

impl TableColumnDef {
    /// Combine base type, length, decimals, unsigned, and zerofill into a dialect SQL type string.
    pub fn formatted_type(&self, kind: DatabaseKind) -> String {
        let base = self.data_type.trim();
        if base.is_empty() {
            return String::new();
        }
        let mut out = if base.contains('(') {
            base.to_string()
        } else {
            let len = self.length.trim();
            let dec = self.decimals.trim();
            if !len.is_empty() && !dec.is_empty() {
                format!("{base}({len},{dec})")
            } else if !len.is_empty() {
                format!("{base}({len})")
            } else {
                base.to_string()
            }
        };
        if matches!(kind, DatabaseKind::MySql | DatabaseKind::Doris) && self.unsigned {
            out.push_str(" UNSIGNED");
        }
        if kind == DatabaseKind::MySql && self.zerofill {
            out.push_str(" ZEROFILL");
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableIndexDef {
    pub name: String,
    pub columns: String,
    pub index_type: String,
    pub index_method: String,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableForeignKeyDef {
    pub name: String,
    pub column: String,
    pub ref_database: String,
    pub ref_table: String,
    pub ref_column: String,
    pub on_delete: String,
    pub on_update: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableOptionsDef {
    pub comment: String,
    pub engine: String,
    pub charset: String,
    pub collation: String,
    pub auto_increment_start: String,
    pub holo_orientation: String,
    pub holo_distribution_key: String,
    pub holo_clustering_key: String,
    pub holo_event_time_column: String,
    pub holo_bitmap_columns: String,
    pub holo_ttl_seconds: String,
    pub doris_key_model: String,
    pub doris_key_columns: String,
    pub doris_distributed_by: String,
    pub doris_buckets: String,
    pub doris_replication_num: String,
    pub pg_unlogged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableDesignSpec {
    pub table_name: String,
    pub columns: Vec<TableColumnDef>,
    pub indexes: Vec<TableIndexDef>,
    pub foreign_keys: Vec<TableForeignKeyDef>,
    pub options: TableOptionsDef,
}

fn default_ssh_port() -> u16 {
    22
}

/// Persisted connection profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: String,
    pub name: String,
    pub kind: DatabaseKind,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    /// Optional default or comma-separated list of designated databases (e.g. `order_db, user_db`).
    pub database: Option<String>,
    /// Local file path for file-based databases (`SQLite`, `Access`).
    #[serde(default)]
    pub file_path: Option<String>,
    /// Databases pinned to the top of this connection in the sidebar.
    #[serde(default)]
    pub pinned_databases: Vec<String>,
    /// Enable TLS / SSL encryption where supported by the engine.
    #[serde(default)]
    pub use_tls: bool,
    /// Tunnel TCP traffic through an SSH jump host (`ssh -N -L`).
    #[serde(default)]
    pub ssh_enabled: bool,
    #[serde(default)]
    pub ssh_host: String,
    #[serde(default = "default_ssh_port")]
    pub ssh_port: u16,
    #[serde(default)]
    pub ssh_user: String,
    #[serde(default)]
    pub ssh_key_path: Option<String>,
    /// Protect against accidental writes/DDL on production databases.
    #[serde(default)]
    pub read_only: bool,
    /// Optional environment badge: `"prod"`, `"staging"`, or `"dev"`.
    #[serde(default)]
    pub env_tag: Option<String>,
    /// Optional sidebar folder/group name for organizing connections.
    #[serde(default)]
    pub group: String,
}

impl ConnectionConfig {
    pub fn new_server(
        kind: DatabaseKind,
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        username: impl Into<String>,
        password: impl Into<String>,
        database: Option<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            kind,
            host: host.into(),
            port,
            username: username.into(),
            password: password.into(),
            database: database.filter(|s| !s.trim().is_empty()),
            file_path: None,
            pinned_databases: Vec::new(),
            use_tls: false,
            ssh_enabled: false,
            ssh_host: String::new(),
            ssh_port: 22,
            ssh_user: String::new(),
            ssh_key_path: None,
            read_only: false,
            env_tag: None,
            group: String::new(),
        }
    }

    pub fn new_file(
        kind: DatabaseKind,
        name: impl Into<String>,
        file_path: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            kind,
            host: String::new(),
            port: 0,
            username: String::new(),
            password: String::new(),
            database: None,
            file_path: Some(file_path.into()),
            pinned_databases: Vec::new(),
            use_tls: false,
            ssh_enabled: false,
            ssh_host: String::new(),
            ssh_port: 22,
            ssh_user: String::new(),
            ssh_key_path: None,
            read_only: false,
            env_tag: None,
            group: String::new(),
        }
    }

    pub fn new_mysql(
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        username: impl Into<String>,
        password: impl Into<String>,
        database: Option<String>,
    ) -> Self {
        Self::new_server(
            DatabaseKind::MySql,
            name,
            host,
            port,
            username,
            password,
            database,
        )
    }

    /// Human-readable endpoint string for the top status bar.
    pub fn endpoint_label(&self) -> String {
        if self.kind.is_file_based() {
            self.file_path.clone().unwrap_or_default()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// Parse comma-separated designated databases (supports both ASCII `,` and Chinese `，`).
    pub fn designated_databases(&self) -> Vec<String> {
        let Some(raw) = self.database.as_deref() else {
            return Vec::new();
        };
        raw.split([',', '，'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect()
    }

    /// Return the first designated database (if any) to use as the default SQL target.
    pub fn default_database(&self) -> Option<String> {
        self.designated_databases().into_iter().next()
    }
}

/// Normalized cell value across all database drivers.
#[derive(Debug, Clone, PartialEq)]
pub enum CellValue {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Text(String),
    DateTime(String),
    Bytes(Vec<u8>),
}

impl CellValue {
    pub fn is_null(&self) -> bool {
        matches!(self, CellValue::Null)
    }

    pub fn display_text(&self) -> String {
        match self {
            CellValue::Null => "NULL".to_string(),
            CellValue::Bool(v) => v.to_string(),
            CellValue::Int(v) => v.to_string(),
            CellValue::UInt(v) => v.to_string(),
            CellValue::Float(v) => v.to_string(),
            CellValue::Text(s) => s.clone(),
            CellValue::DateTime(s) => s.clone(),
            CellValue::Bytes(bytes) => {
                if bytes.len() <= 16 {
                    format!("0x{}", hex_encode(bytes))
                } else {
                    format!("0x{}... ({} bytes)", hex_encode(&bytes[..16]), bytes.len())
                }
            }
        }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Column metadata returned by a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnMeta {
    pub name: String,
    pub type_name: String,
}

/// Table column schema metadata used for SQL autocomplete and schema browsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub comment: String,
}

/// Unified query execution result.
#[derive(Debug, Clone)]
pub struct QueryResult {
    pub columns: Vec<ColumnMeta>,
    pub rows: Vec<Vec<CellValue>>,
    pub affected_rows: u64,
    pub elapsed_ms: u128,
    pub executed_sql: String,
}

impl QueryResult {
    pub fn is_tabular(&self) -> bool {
        !self.columns.is_empty()
    }
}
