use std::collections::{BTreeMap, HashMap, HashSet};

use crate::export::build_batch_insert_statements;
use crate::model::{
    CellValue, ColumnInfo, DatabaseKind, QueryResult, TableColumnDef, TableDesignSpec,
    TableIndexDef,
};

fn esc_sql_lit(s: &str) -> String {
    s.replace('\'', "''")
}

fn split_pg_table(table: &str) -> (&str, &str) {
    table.split_once('.').unwrap_or(("public", table))
}

fn cell_str(row: &[CellValue], idx: usize) -> String {
    match row.get(idx) {
        Some(CellValue::Null) | None => String::new(),
        Some(v) => v.display_text(),
    }
}

/// Parse a SQL type string like `varchar(255) unsigned` or `decimal(10,2)` into
/// `(base_type, length, decimals, unsigned, zerofill)`.
pub fn parse_column_type_parts(raw: &str) -> (String, String, String, bool, bool) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), String::new(), String::new(), false, false);
    }
    let upper = trimmed.to_ascii_uppercase();
    let unsigned = upper.contains("UNSIGNED");
    let zerofill = upper.contains("ZEROFILL");

    // Strip trailing modifiers
    let cleaned = trimmed
        .replace("unsigned", "")
        .replace("UNSIGNED", "")
        .replace("zerofill", "")
        .replace("ZEROFILL", "")
        .trim()
        .to_string();

    if let Some(open) = cleaned.find('(')
        && let Some(close) = cleaned[open + 1..].find(')')
    {
        let base = cleaned[..open].trim().to_ascii_uppercase();
        let inside = cleaned[open + 1..open + 1 + close].trim();
        if let Some((l, d)) = inside.split_once(',') {
            return (
                base,
                l.trim().to_string(),
                d.trim().to_string(),
                unsigned,
                zerofill,
            );
        }
        return (base, inside.to_string(), String::new(), unsigned, zerofill);
    }

    (
        cleaned.to_ascii_uppercase(),
        String::new(),
        String::new(),
        unsigned,
        zerofill,
    )
}

/// SQL to fetch full column definitions for an existing table (for Design Table / Schema Diff).
pub fn table_columns_detail_sql(
    kind: DatabaseKind,
    database: &str,
    table: &str,
) -> Option<String> {
    match kind {
        DatabaseKind::MySql | DatabaseKind::Doris => {
            let db = esc_sql_lit(database);
            let tbl = esc_sql_lit(table);
            Some(format!(
                "SELECT COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY, EXTRA, \
                 COLUMN_DEFAULT, COLUMN_COMMENT, CHARACTER_SET_NAME, COLLATION_NAME \
                 FROM information_schema.COLUMNS \
                 WHERE TABLE_SCHEMA = '{db}' AND TABLE_NAME = '{tbl}' \
                 ORDER BY ORDINAL_POSITION;"
            ))
        }
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
            let (schema, tbl) = split_pg_table(table);
            let s = esc_sql_lit(schema);
            let t = esc_sql_lit(tbl);
            Some(format!(
                "SELECT a.attname AS column_name, \
                 format_type(a.atttypid, a.atttypmod) AS column_type, \
                 CASE WHEN a.attnotnull THEN 'NO' ELSE 'YES' END AS is_nullable, \
                 CASE WHEN p.conname IS NOT NULL THEN 'PRI' ELSE '' END AS column_key, \
                 CASE WHEN a.attidentity != '' OR COALESCE(pg_get_expr(ad.adbin, ad.adrelid), '') LIKE 'nextval(%' THEN 'auto_increment' ELSE '' END AS extra, \
                 COALESCE(pg_get_expr(ad.adbin, ad.adrelid), '') AS column_default, \
                 COALESCE(col_description(a.attrelid, a.attnum), '') AS column_comment \
                 FROM pg_attribute a \
                 JOIN pg_class c ON a.attrelid = c.oid \
                 JOIN pg_namespace n ON c.relnamespace = n.oid \
                 LEFT JOIN pg_attrdef ad ON a.attrelid = ad.adrelid AND a.attnum = ad.adnum \
                 LEFT JOIN pg_constraint p ON p.conrelid = c.oid AND p.contype = 'p' AND a.attnum = ANY(p.conkey) \
                 WHERE n.nspname = '{s}' AND c.relname = '{t}' AND a.attnum > 0 AND NOT a.attisdropped \
                 ORDER BY a.attnum;"
            ))
        }
        DatabaseKind::Sqlite => {
            let t = table.replace('"', "\"\"");
            Some(format!("PRAGMA table_info(\"{t}\");"))
        }
        DatabaseKind::Redis | DatabaseKind::Access => None,
    }
}

/// Parse the result of `table_columns_detail_sql` into `TableColumnDef` rows.
pub fn parse_table_columns_result(kind: DatabaseKind, res: &QueryResult) -> Vec<TableColumnDef> {
    let mut cols = Vec::new();
    match kind {
        DatabaseKind::Sqlite => {
            // PRAGMA table_info: cid, name, type, notnull, dflt_value, pk
            for row in &res.rows {
                let name = cell_str(row, 1);
                if name.is_empty() {
                    continue;
                }
                let raw_type = cell_str(row, 2);
                let (base, len, dec, unsigned, zerofill) = parse_column_type_parts(&raw_type);
                let notnull = cell_str(row, 3) == "1";
                let default_val = cell_str(row, 4);
                let pk = cell_str(row, 5) != "0" && !cell_str(row, 5).is_empty();
                cols.push(TableColumnDef {
                    name,
                    data_type: if base.is_empty() { "TEXT".into() } else { base },
                    length: len,
                    decimals: dec,
                    nullable: !notnull && !pk,
                    primary_key: pk,
                    auto_increment: false,
                    unsigned,
                    zerofill,
                    on_update_current_timestamp: false,
                    default_value: default_val,
                    charset: String::new(),
                    collation: String::new(),
                    comment: String::new(),
                });
            }
        }
        _ => {
            // 0: name, 1: column_type, 2: is_nullable, 3: column_key, 4: extra, 5: default, 6: comment, 7: charset, 8: collation
            for row in &res.rows {
                let name = cell_str(row, 0);
                if name.is_empty() {
                    continue;
                }
                let raw_type = cell_str(row, 1);
                let (base, len, dec, unsigned, zerofill) = parse_column_type_parts(&raw_type);
                let is_nullable = cell_str(row, 2).eq_ignore_ascii_case("YES");
                let col_key = cell_str(row, 3).to_ascii_uppercase();
                let extra = cell_str(row, 4).to_ascii_lowercase();
                let default_val = cell_str(row, 5);
                let comment = cell_str(row, 6);
                let charset = cell_str(row, 7);
                let collation = cell_str(row, 8);
                let pk = col_key == "PRI";
                let auto_inc = extra.contains("auto_increment");
                let on_update_ts = extra.contains("on update current_timestamp");

                cols.push(TableColumnDef {
                    name,
                    data_type: base,
                    length: len,
                    decimals: dec,
                    nullable: is_nullable && !pk,
                    primary_key: pk,
                    auto_increment: auto_inc,
                    unsigned,
                    zerofill,
                    on_update_current_timestamp: on_update_ts,
                    default_value: default_val,
                    charset,
                    collation,
                    comment,
                });
            }
        }
    }
    cols
}

/// SQL to fetch non-primary indexes for an existing table.
pub fn table_indexes_sql(kind: DatabaseKind, database: &str, table: &str) -> Option<String> {
    match kind {
        DatabaseKind::MySql => {
            let db = esc_sql_lit(database);
            let tbl = esc_sql_lit(table);
            Some(format!(
                "SELECT INDEX_NAME, NON_UNIQUE, COLUMN_NAME, INDEX_TYPE, INDEX_COMMENT \
                 FROM information_schema.STATISTICS \
                 WHERE TABLE_SCHEMA = '{db}' AND TABLE_NAME = '{tbl}' AND INDEX_NAME <> 'PRIMARY' \
                 ORDER BY INDEX_NAME, SEQ_IN_INDEX;"
            ))
        }
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
            let (schema, tbl) = split_pg_table(table);
            let s = esc_sql_lit(schema);
            let t = esc_sql_lit(tbl);
            Some(format!(
                "SELECT i.relname AS index_name, ix.indisunique AS is_unique, \
                 pg_get_indexdef(i.oid) AS index_def \
                 FROM pg_class t \
                 JOIN pg_namespace n ON t.relnamespace = n.oid \
                 JOIN pg_index ix ON t.oid = ix.indrelid \
                 JOIN pg_class i ON i.oid = ix.indexrelid \
                 WHERE n.nspname = '{s}' AND t.relname = '{t}' AND NOT ix.indisprimary \
                 ORDER BY i.relname;"
            ))
        }
        DatabaseKind::Sqlite => {
            let t = table.replace('"', "\"\"");
            Some(format!("PRAGMA index_list(\"{t}\");"))
        }
        _ => None,
    }
}

/// Parse the result of `table_indexes_sql` into `TableIndexDef` rows.
pub fn parse_table_indexes_result(kind: DatabaseKind, res: &QueryResult) -> Vec<TableIndexDef> {
    match kind {
        DatabaseKind::MySql => {
            let mut order = Vec::new();
            let mut grouped: HashMap<String, (bool, Vec<String>, String, String)> = HashMap::new();
            for row in &res.rows {
                let name = cell_str(row, 0);
                if name.is_empty() || name.eq_ignore_ascii_case("PRIMARY") {
                    continue;
                }
                let non_unique = cell_str(row, 1) != "0";
                let col = cell_str(row, 2);
                let method = cell_str(row, 3);
                let comment = cell_str(row, 4);
                let entry = grouped.entry(name.clone()).or_insert_with(|| {
                    order.push(name.clone());
                    (non_unique, Vec::new(), method.clone(), comment.clone())
                });
                if !col.is_empty() {
                    entry.1.push(col);
                }
            }
            order
                .into_iter()
                .filter_map(|name| {
                    let (non_unique, cols, method, comment) = grouped.remove(&name)?;
                    let index_type = if method.eq_ignore_ascii_case("FULLTEXT") {
                        "FULLTEXT".to_string()
                    } else if !non_unique {
                        "UNIQUE".to_string()
                    } else {
                        "NORMAL".to_string()
                    };
                    Some(TableIndexDef {
                        name,
                        columns: cols.join(", "),
                        index_type,
                        index_method: method,
                        comment,
                    })
                })
                .collect()
        }
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
            let mut out = Vec::new();
            for row in &res.rows {
                let name = cell_str(row, 0);
                if name.is_empty() {
                    continue;
                }
                let is_unique = cell_str(row, 1).eq_ignore_ascii_case("true")
                    || cell_str(row, 1) == "t"
                    || cell_str(row, 1) == "1";
                let def = cell_str(row, 2);
                // Extract columns inside trailing `(...)`
                let cols = def
                    .rfind('(')
                    .and_then(|s| def[s + 1..].find(')').map(|e| def[s + 1..s + 1 + e].trim()))
                    .unwrap_or("")
                    .replace('"', "");
                let method = if def.to_ascii_lowercase().contains("using hash") {
                    "HASH"
                } else if def.to_ascii_lowercase().contains("using gin") {
                    "GIN"
                } else {
                    "BTREE"
                };
                out.push(TableIndexDef {
                    name,
                    columns: cols,
                    index_type: if is_unique { "UNIQUE" } else { "NORMAL" }.to_string(),
                    index_method: method.to_string(),
                    comment: String::new(),
                });
            }
            out
        }
        DatabaseKind::Sqlite => {
            let mut out = Vec::new();
            for row in &res.rows {
                let name = cell_str(row, 1);
                if name.is_empty() || name.starts_with("sqlite_autoindex_") {
                    continue;
                }
                let unique = cell_str(row, 2) == "1";
                out.push(TableIndexDef {
                    name,
                    columns: String::new(),
                    index_type: if unique { "UNIQUE" } else { "NORMAL" }.to_string(),
                    index_method: "BTREE".to_string(),
                    comment: String::new(),
                });
            }
            out
        }
        _ => Vec::new(),
    }
}

/// Generate incremental `ALTER TABLE` DDL comparing `original` and `updated` table specs.
/// Handles column drops/adds/modifications, MySQL column reordering (`FIRST` / `AFTER`),
/// charset/collation/on-update modifiers, primary key changes (safely stripping `AUTO_INCREMENT`
/// before `DROP PRIMARY KEY` on MySQL), PostgreSQL/Hologres `USING` casts, indexes, foreign keys,
/// and table options.
pub fn diff_table_specs_ddl(
    kind: DatabaseKind,
    database: &str,
    original: &TableDesignSpec,
    updated: &TableDesignSpec,
) -> Vec<String> {
    if !kind.supports_ddl() {
        return Vec::new();
    }
    let mut stmts = Vec::new();
    let orig_name = original.table_name.trim();
    let new_name = updated.table_name.trim();
    if orig_name.is_empty() || new_name.is_empty() {
        return stmts;
    }

    if orig_name != new_name
        && let Some(rename_sql) = kind.rename_table_sql(database, orig_name, new_name)
    {
        stmts.push(rename_sql);
    }

    let target = kind.qualified_table(database, new_name);
    let orig_cols: HashMap<String, &TableColumnDef> = original
        .columns
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .map(|c| (c.name.trim().to_ascii_lowercase(), c))
        .collect();
    let new_cols: HashMap<String, &TableColumnDef> = updated
        .columns
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .map(|c| (c.name.trim().to_ascii_lowercase(), c))
        .collect();

    // Track original relative order of surviving columns for MySQL FIRST / AFTER detection.
    let orig_surviving_order: Vec<String> = original
        .columns
        .iter()
        .map(|c| c.name.trim().to_ascii_lowercase())
        .filter(|k| !k.is_empty() && new_cols.contains_key(k))
        .collect();
    let new_surviving_order: Vec<String> = updated
        .columns
        .iter()
        .map(|c| c.name.trim().to_ascii_lowercase())
        .filter(|k| !k.is_empty() && orig_cols.contains_key(k))
        .collect();
    let order_changed = orig_surviving_order != new_surviving_order;

    // Primary key comparison
    let orig_pks: Vec<String> = original
        .columns
        .iter()
        .filter(|c| c.primary_key && !c.name.trim().is_empty())
        .map(|c| c.name.trim().to_string())
        .collect();
    let new_pks: Vec<String> = updated
        .columns
        .iter()
        .filter(|c| c.primary_key && !c.name.trim().is_empty())
        .map(|c| c.name.trim().to_string())
        .collect();
    let pk_changed = orig_pks
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect::<Vec<_>>()
        != new_pks
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect::<Vec<_>>();

    // 0. If MySQL primary key is changing and an old PK column had AUTO_INCREMENT,
    // strip AUTO_INCREMENT first so `DROP PRIMARY KEY` does not fail with Error 1075.
    if pk_changed && !orig_pks.is_empty() && kind == DatabaseKind::MySql {
        for old_col in &original.columns {
            if old_col.primary_key && old_col.auto_increment {
                let cname = old_col.name.trim();
                let dtype = old_col.formatted_type(kind);
                let null_clause = if old_col.nullable { "NULL" } else { "NOT NULL" };
                stmts.push(format!(
                    "ALTER TABLE {target} MODIFY COLUMN {} {dtype} {null_clause};",
                    kind.quote_ident(cname)
                ));
            }
        }
        stmts.push(format!("ALTER TABLE {target} DROP PRIMARY KEY;"));
    }

    // 1. Dropped columns
    for col in &original.columns {
        let key = col.name.trim().to_ascii_lowercase();
        if !key.is_empty() && !new_cols.contains_key(&key) {
            stmts.push(format!(
                "ALTER TABLE {target} DROP COLUMN {};",
                kind.quote_ident(col.name.trim())
            ));
        }
    }

    // 2. Added & modified columns
    let valid_updated: Vec<&TableColumnDef> = updated
        .columns
        .iter()
        .filter(|c| !c.name.trim().is_empty() && !c.data_type.trim().is_empty())
        .collect();

    for (pos_idx, col) in valid_updated.iter().enumerate() {
        let cname = col.name.trim();
        let key = cname.to_ascii_lowercase();
        let position_clause = if matches!(kind, DatabaseKind::MySql | DatabaseKind::Doris) {
            if pos_idx == 0 {
                " FIRST".to_string()
            } else {
                format!(
                    " AFTER {}",
                    kind.quote_ident(valid_updated[pos_idx - 1].name.trim())
                )
            }
        } else {
            String::new()
        };

        let Some(old) = orig_cols.get(&key) else {
            if let Some(mut add_sql) = kind.add_column_sql(database, new_name, col) {
                if matches!(kind, DatabaseKind::MySql | DatabaseKind::Doris)
                    && pos_idx + 1 < valid_updated.len()
                    && add_sql.ends_with(';')
                {
                    add_sql.pop();
                    add_sql.push_str(&position_clause);
                    add_sql.push(';');
                }
                stmts.push(add_sql);
            }
            continue;
        };

        let old_type = old.formatted_type(kind);
        let new_type = col.formatted_type(kind);
        let type_changed = !old_type.eq_ignore_ascii_case(&new_type);
        let null_changed = old.nullable != col.nullable;
        let default_changed = old.default_value.trim() != col.default_value.trim();
        let comment_changed = old.comment.trim() != col.comment.trim();
        let ai_changed = old.auto_increment != col.auto_increment;
        let on_update_changed =
            old.on_update_current_timestamp != col.on_update_current_timestamp;
        let charset_changed = !old.charset.trim().eq_ignore_ascii_case(col.charset.trim());
        let collation_changed = !old
            .collation
            .trim()
            .eq_ignore_ascii_case(col.collation.trim());
        let moved_in_mysql =
            matches!(kind, DatabaseKind::MySql | DatabaseKind::Doris) && order_changed;
        let need_reapply_ai = pk_changed && kind == DatabaseKind::MySql && col.auto_increment;

        if !(type_changed
            || null_changed
            || default_changed
            || comment_changed
            || ai_changed
            || on_update_changed
            || charset_changed
            || collation_changed
            || moved_in_mysql
            || need_reapply_ai)
        {
            continue;
        }

        match kind {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                let mut sql = format!(
                    "ALTER TABLE {target} MODIFY COLUMN {} {new_type}",
                    kind.quote_ident(cname)
                );
                if kind == DatabaseKind::MySql && !col.charset.trim().is_empty() {
                    sql.push_str(&format!(" CHARACTER SET {}", col.charset.trim()));
                }
                if kind == DatabaseKind::MySql && !col.collation.trim().is_empty() {
                    sql.push_str(&format!(" COLLATE {}", col.collation.trim()));
                }
                if !col.nullable || col.primary_key {
                    sql.push_str(" NOT NULL");
                } else {
                    sql.push_str(" NULL");
                }
                // Defer AUTO_INCREMENT until after ADD PRIMARY KEY when PK is changing
                if col.auto_increment && !pk_changed {
                    sql.push_str(" AUTO_INCREMENT");
                }
                if !col.default_value.trim().is_empty() {
                    sql.push_str(&format!(" DEFAULT {}", col.default_value.trim()));
                }
                if kind == DatabaseKind::MySql && col.on_update_current_timestamp {
                    sql.push_str(" ON UPDATE CURRENT_TIMESTAMP");
                }
                if !col.comment.trim().is_empty() {
                    sql.push_str(&format!(" COMMENT '{}'", esc_sql_lit(col.comment.trim())));
                } else if comment_changed {
                    sql.push_str(" COMMENT ''");
                }
                if moved_in_mysql {
                    sql.push_str(&position_clause);
                }
                sql.push(';');
                stmts.push(sql);
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                let qcol = kind.quote_ident(cname);
                if type_changed {
                    let old_base = old.data_type.trim().to_ascii_uppercase();
                    let new_base = col.data_type.trim().to_ascii_uppercase();
                    if old_base != new_base {
                        stmts.push(format!(
                            "ALTER TABLE {target} ALTER COLUMN {qcol} TYPE {new_type} USING {qcol}::{new_type};"
                        ));
                    } else {
                        stmts.push(format!(
                            "ALTER TABLE {target} ALTER COLUMN {qcol} TYPE {new_type};"
                        ));
                    }
                }
                if null_changed {
                    let act = if col.nullable && !col.primary_key {
                        "DROP NOT NULL"
                    } else {
                        "SET NOT NULL"
                    };
                    stmts.push(format!("ALTER TABLE {target} ALTER COLUMN {qcol} {act};"));
                }
                if default_changed {
                    if col.default_value.trim().is_empty() {
                        stmts.push(format!(
                            "ALTER TABLE {target} ALTER COLUMN {qcol} DROP DEFAULT;"
                        ));
                    } else {
                        stmts.push(format!(
                            "ALTER TABLE {target} ALTER COLUMN {qcol} SET DEFAULT {};",
                            col.default_value.trim()
                        ));
                    }
                }
                if comment_changed {
                    stmts.push(format!(
                        "COMMENT ON COLUMN {target}.{qcol} IS '{}';",
                        esc_sql_lit(col.comment.trim())
                    ));
                }
            }
            DatabaseKind::Sqlite => {
                stmts.push(format!(
                    "-- SQLite 不支持直接修改列 `{cname}` ({old_type} -> {new_type})，请使用重建表方式迁移。"
                ));
            }
            DatabaseKind::Redis | DatabaseKind::Access => {}
        }
    }

    // 2.5 Apply new Primary Key (and restore AUTO_INCREMENT on MySQL if needed)
    if pk_changed {
        let pk_cols_sql = new_pks
            .iter()
            .map(|c| kind.quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ");
        match kind {
            DatabaseKind::MySql => {
                if !new_pks.is_empty() {
                    stmts.push(format!(
                        "ALTER TABLE {target} ADD PRIMARY KEY ({pk_cols_sql});"
                    ));
                    for col in &valid_updated {
                        if col.primary_key && col.auto_increment {
                            let cname = col.name.trim();
                            let dtype = col.formatted_type(kind);
                            stmts.push(format!(
                                "ALTER TABLE {target} MODIFY COLUMN {} {dtype} NOT NULL AUTO_INCREMENT;",
                                kind.quote_ident(cname)
                            ));
                        }
                    }
                }
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                if !orig_pks.is_empty() {
                    let (_, short_tbl) = split_pg_table(new_name);
                    let pk_constraint = kind.quote_ident(&format!("{short_tbl}_pkey"));
                    stmts.push(format!(
                        "ALTER TABLE {target} DROP CONSTRAINT IF EXISTS {pk_constraint};"
                    ));
                }
                if !new_pks.is_empty() {
                    stmts.push(format!(
                        "ALTER TABLE {target} ADD PRIMARY KEY ({pk_cols_sql});"
                    ));
                }
            }
            DatabaseKind::Sqlite => {
                stmts.push(
                    "-- SQLite 不支持通过 ALTER TABLE 修改主键，请使用重建表方式迁移。"
                        .to_string(),
                );
            }
            _ => {}
        }
    }

    // 3. Indexes diff
    let orig_idx: HashMap<String, &TableIndexDef> = original
        .indexes
        .iter()
        .filter(|i| !i.name.trim().is_empty())
        .map(|i| (i.name.trim().to_ascii_lowercase(), i))
        .collect();
    let new_idx: HashMap<String, &TableIndexDef> = updated
        .indexes
        .iter()
        .filter(|i| !i.name.trim().is_empty())
        .map(|i| (i.name.trim().to_ascii_lowercase(), i))
        .collect();

    for idx in &original.indexes {
        let key = idx.name.trim().to_ascii_lowercase();
        let changed = new_idx
            .get(&key)
            .map(|n| {
                n.columns.trim() != idx.columns.trim()
                    || n.index_type != idx.index_type
                    || !n
                        .index_method
                        .trim()
                        .eq_ignore_ascii_case(idx.index_method.trim())
                    || n.comment.trim() != idx.comment.trim()
            })
            .unwrap_or(true);
        if !key.is_empty() && changed {
            match kind {
                DatabaseKind::MySql => {
                    stmts.push(format!(
                        "ALTER TABLE {target} DROP INDEX {};",
                        kind.quote_ident(idx.name.trim())
                    ));
                }
                DatabaseKind::PostgreSql | DatabaseKind::Hologres | DatabaseKind::Sqlite => {
                    stmts.push(format!(
                        "DROP INDEX IF EXISTS {};",
                        kind.quote_ident(idx.name.trim())
                    ));
                }
                _ => {}
            }
        }
    }

    for idx in &updated.indexes {
        let name = idx.name.trim();
        let cols_vec: Vec<String> = idx
            .columns
            .split([',', '，'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|c| kind.quote_ident(c))
            .collect();
        if name.is_empty() || cols_vec.is_empty() {
            continue;
        }
        let key = name.to_ascii_lowercase();
        let unchanged = orig_idx
            .get(&key)
            .map(|o| {
                o.columns.trim() == idx.columns.trim()
                    && o.index_type == idx.index_type
                    && o.index_method
                        .trim()
                        .eq_ignore_ascii_case(idx.index_method.trim())
                    && o.comment.trim() == idx.comment.trim()
            })
            .unwrap_or(false);
        if unchanged {
            continue;
        }
        let unique = if idx.index_type.eq_ignore_ascii_case("UNIQUE") {
            "UNIQUE "
        } else {
            ""
        };
        let method = idx.index_method.trim();
        match kind {
            DatabaseKind::MySql => {
                let prefix = if idx.index_type.eq_ignore_ascii_case("FULLTEXT") {
                    "FULLTEXT INDEX"
                } else if !unique.is_empty() {
                    "UNIQUE INDEX"
                } else {
                    "INDEX"
                };
                let using = if !method.is_empty() && !idx.index_type.eq_ignore_ascii_case("FULLTEXT")
                {
                    format!(" USING {}", method.to_ascii_uppercase())
                } else {
                    String::new()
                };
                let comment = if !idx.comment.trim().is_empty() {
                    format!(" COMMENT '{}'", esc_sql_lit(idx.comment.trim()))
                } else {
                    String::new()
                };
                stmts.push(format!(
                    "ALTER TABLE {target} ADD {prefix} {} ({}){using}{comment};",
                    kind.quote_ident(name),
                    cols_vec.join(", ")
                ));
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                let using = if !method.is_empty() {
                    format!(" USING {}", method.to_ascii_lowercase())
                } else {
                    String::new()
                };
                stmts.push(format!(
                    "CREATE {unique}INDEX {} ON {target}{using} ({});",
                    kind.quote_ident(name),
                    cols_vec.join(", ")
                ));
            }
            DatabaseKind::Sqlite => {
                stmts.push(format!(
                    "CREATE {unique}INDEX {} ON {target} ({});",
                    kind.quote_ident(name),
                    cols_vec.join(", ")
                ));
            }
            _ => {}
        }
    }

    // 3.5 Foreign keys diff
    let orig_fks: HashMap<String, _> = original
        .foreign_keys
        .iter()
        .filter(|f| !f.name.trim().is_empty())
        .map(|f| (f.name.trim().to_ascii_lowercase(), f))
        .collect();
    let new_fks: HashMap<String, _> = updated
        .foreign_keys
        .iter()
        .filter(|f| !f.name.trim().is_empty())
        .map(|f| (f.name.trim().to_ascii_lowercase(), f))
        .collect();

    for fk in &original.foreign_keys {
        let key = fk.name.trim().to_ascii_lowercase();
        let changed = new_fks.get(&key).map(|n| *n != fk).unwrap_or(true);
        if !key.is_empty() && changed {
            match kind {
                DatabaseKind::MySql => {
                    stmts.push(format!(
                        "ALTER TABLE {target} DROP FOREIGN KEY {};",
                        kind.quote_ident(fk.name.trim())
                    ));
                }
                DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                    stmts.push(format!(
                        "ALTER TABLE {target} DROP CONSTRAINT IF EXISTS {};",
                        kind.quote_ident(fk.name.trim())
                    ));
                }
                _ => {}
            }
        }
    }

    for fk in &updated.foreign_keys {
        let name = fk.name.trim();
        let cols: Vec<String> = fk
            .column
            .split([',', '，'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|c| kind.quote_ident(c))
            .collect();
        let ref_cols: Vec<String> = fk
            .ref_column
            .split([',', '，'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|c| kind.quote_ident(c))
            .collect();
        if name.is_empty()
            || cols.is_empty()
            || fk.ref_table.trim().is_empty()
            || ref_cols.is_empty()
        {
            continue;
        }
        let key = name.to_ascii_lowercase();
        if orig_fks.get(&key).is_some_and(|o| *o == fk) {
            continue;
        }
        if matches!(
            kind,
            DatabaseKind::MySql | DatabaseKind::PostgreSql | DatabaseKind::Hologres
        ) {
            let mut sql = format!(
                "ALTER TABLE {target} ADD CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {} ({})",
                kind.quote_ident(name),
                cols.join(", "),
                kind.quote_ident(fk.ref_table.trim()),
                ref_cols.join(", ")
            );
            if !fk.on_delete.trim().is_empty() {
                sql.push_str(&format!(" ON DELETE {}", fk.on_delete.trim()));
            }
            if !fk.on_update.trim().is_empty() {
                sql.push_str(&format!(" ON UPDATE {}", fk.on_update.trim()));
            }
            sql.push(';');
            stmts.push(sql);
        }
    }

    // 4. Table options & comment diff
    if original.options.comment.trim() != updated.options.comment.trim() {
        let escaped = esc_sql_lit(updated.options.comment.trim());
        match kind {
            DatabaseKind::MySql | DatabaseKind::Doris => {
                stmts.push(format!("ALTER TABLE {target} COMMENT = '{escaped}';"));
            }
            DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
                stmts.push(format!("COMMENT ON TABLE {target} IS '{escaped}';"));
            }
            _ => {}
        }
    }
    if kind == DatabaseKind::MySql {
        if !updated.options.engine.trim().is_empty()
            && !original
                .options
                .engine
                .trim()
                .eq_ignore_ascii_case(updated.options.engine.trim())
        {
            stmts.push(format!(
                "ALTER TABLE {target} ENGINE = {};",
                updated.options.engine.trim()
            ));
        }
        if !updated.options.charset.trim().is_empty()
            && (!original
                .options
                .charset
                .trim()
                .eq_ignore_ascii_case(updated.options.charset.trim())
                || !original
                    .options
                    .collation
                    .trim()
                    .eq_ignore_ascii_case(updated.options.collation.trim()))
        {
            let mut sql = format!(
                "ALTER TABLE {target} DEFAULT CHARACTER SET = {}",
                updated.options.charset.trim()
            );
            if !updated.options.collation.trim().is_empty() {
                sql.push_str(&format!(" COLLATE = {}", updated.options.collation.trim()));
            }
            sql.push(';');
            stmts.push(sql);
        }
        if !updated.options.auto_increment_start.trim().is_empty()
            && original.options.auto_increment_start.trim()
                != updated.options.auto_increment_start.trim()
            && updated
                .options
                .auto_increment_start
                .trim()
                .chars()
                .all(|c| c.is_ascii_digit())
        {
            stmts.push(format!(
                "ALTER TABLE {target} AUTO_INCREMENT = {};",
                updated.options.auto_increment_start.trim()
            ));
        }
    }

    stmts
}

/// SQL to list views in a database (Feature 2: Sidebar Object Tree).
pub fn list_views_sql(kind: DatabaseKind, database: &str) -> Option<String> {
    match kind {
        DatabaseKind::MySql | DatabaseKind::Doris => Some(format!(
            "SELECT TABLE_NAME FROM information_schema.VIEWS WHERE TABLE_SCHEMA = '{}' ORDER BY TABLE_NAME;",
            esc_sql_lit(database)
        )),
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => Some(
            "SELECT table_schema || '.' || table_name AS view_name \
             FROM information_schema.views \
             WHERE table_schema NOT IN ('pg_catalog', 'information_schema') \
             ORDER BY 1;"
                .to_string(),
        ),
        DatabaseKind::Sqlite => {
            Some("SELECT name FROM sqlite_master WHERE type = 'view' ORDER BY name;".to_string())
        }
        DatabaseKind::Redis | DatabaseKind::Access => None,
    }
}

/// SQL to list functions / stored procedures in a database.
pub fn list_routines_sql(kind: DatabaseKind, database: &str) -> Option<String> {
    match kind {
        DatabaseKind::MySql => Some(format!(
            "SELECT ROUTINE_NAME, ROUTINE_TYPE FROM information_schema.ROUTINES \
             WHERE ROUTINE_SCHEMA = '{}' ORDER BY ROUTINE_NAME;",
            esc_sql_lit(database)
        )),
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => Some(
            "SELECT n.nspname || '.' || p.proname AS routine_name \
             FROM pg_proc p JOIN pg_namespace n ON p.pronamespace = n.oid \
             WHERE n.nspname NOT IN ('pg_catalog', 'information_schema') \
             ORDER BY 1 LIMIT 200;"
                .to_string(),
        ),
        _ => None,
    }
}

/// SQL to list triggers in a database.
pub fn list_triggers_sql(kind: DatabaseKind, database: &str) -> Option<String> {
    match kind {
        DatabaseKind::MySql => Some(format!(
            "SELECT TRIGGER_NAME, EVENT_OBJECT_TABLE FROM information_schema.TRIGGERS \
             WHERE TRIGGER_SCHEMA = '{}' ORDER BY TRIGGER_NAME;",
            esc_sql_lit(database)
        )),
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => Some(
            "SELECT trigger_name, event_object_table FROM information_schema.triggers \
             WHERE trigger_schema NOT IN ('pg_catalog', 'information_schema') \
             ORDER BY trigger_name LIMIT 200;"
                .to_string(),
        ),
        DatabaseKind::Sqlite => Some(
            "SELECT name, tbl_name FROM sqlite_master WHERE type = 'trigger' ORDER BY name;"
                .to_string(),
        ),
        _ => None,
    }
}

/// SQL to fetch active server sessions / processlist (Feature 6).
pub fn processlist_sql(kind: DatabaseKind) -> Option<String> {
    match kind {
        DatabaseKind::MySql | DatabaseKind::Doris => Some("SHOW FULL PROCESSLIST;".to_string()),
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => Some(
            "SELECT pid AS id, usename AS user, COALESCE(client_addr::text, 'local') AS host, \
             datname AS db, COALESCE(state, '') AS state, \
             COALESCE(EXTRACT(EPOCH FROM (now() - query_start))::bigint, 0) AS time_sec, \
             LEFT(COALESCE(query, ''), 240) AS info \
             FROM pg_stat_activity \
             WHERE pid <> pg_backend_pid() \
             ORDER BY query_start ASC NULLS LAST LIMIT 200;"
                .to_string(),
        ),
        _ => None,
    }
}

/// SQL to terminate a running server session by ID (Feature 6).
pub fn kill_session_sql(kind: DatabaseKind, session_id: &str) -> Option<String> {
    let clean = session_id.trim();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match kind {
        DatabaseKind::MySql | DatabaseKind::Doris => Some(format!("KILL {clean};")),
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => {
            Some(format!("SELECT pg_terminate_backend({clean});"))
        }
        _ => None,
    }
}

/// SQL to fetch declared foreign keys across a database (Feature 9: ER Diagram).
pub fn foreign_keys_sql(kind: DatabaseKind, database: &str) -> Option<String> {
    match kind {
        DatabaseKind::MySql => Some(format!(
            "SELECT TABLE_NAME, COLUMN_NAME, REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME \
             FROM information_schema.KEY_COLUMN_USAGE \
             WHERE TABLE_SCHEMA = '{}' AND REFERENCED_TABLE_NAME IS NOT NULL;",
            esc_sql_lit(database)
        )),
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => Some(
            "SELECT tc.table_schema || '.' || tc.table_name, kcu.column_name, \
             ccu.table_schema || '.' || ccu.table_name, ccu.column_name \
             FROM information_schema.table_constraints tc \
             JOIN information_schema.key_column_usage kcu \
               ON tc.constraint_name = kcu.constraint_name AND tc.table_schema = kcu.table_schema \
             JOIN information_schema.constraint_column_usage ccu \
               ON ccu.constraint_name = tc.constraint_name AND ccu.table_schema = tc.table_schema \
             WHERE tc.constraint_type = 'FOREIGN KEY' \
               AND tc.table_schema NOT IN ('pg_catalog', 'information_schema');"
                .to_string(),
        ),
        _ => None,
    }
}

pub fn parse_foreign_keys_result(res: &QueryResult) -> Vec<(String, String, String, String)> {
    res.rows
        .iter()
        .filter_map(|row| {
            let t1 = cell_str(row, 0);
            let c1 = cell_str(row, 1);
            let t2 = cell_str(row, 2);
            let c2 = cell_str(row, 3);
            if t1.is_empty() || c1.is_empty() || t2.is_empty() || c2.is_empty() {
                None
            } else {
                Some((t1, c1, t2, c2))
            }
        })
        .collect()
}

/// Options controlling SQL dump generation for a single table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableDumpOptions {
    pub include_structure: bool,
    pub include_data: bool,
    pub include_drop_table: bool,
    pub batch_size: usize,
}

impl Default for TableDumpOptions {
    fn default() -> Self {
        Self {
            include_structure: true,
            include_data: true,
            include_drop_table: true,
            batch_size: 200,
        }
    }
}

/// Build a `.sql` dump for a single table (structure + optional batched INSERT data).
pub fn build_table_dump_sql(
    kind: DatabaseKind,
    database: &str,
    table: &str,
    create_ddl: Option<&str>,
    data_result: Option<&QueryResult>,
) -> String {
    build_table_dump_sql_with_options(
        kind,
        database,
        table,
        create_ddl,
        data_result,
        TableDumpOptions {
            include_structure: true,
            include_data: data_result.is_some(),
            include_drop_table: true,
            batch_size: 200,
        },
    )
}

/// Build a `.sql` dump for a single table with fine-grained structure/data/DROP options.
pub fn build_table_dump_sql_with_options(
    kind: DatabaseKind,
    database: &str,
    table: &str,
    create_ddl: Option<&str>,
    data_result: Option<&QueryResult>,
    options: TableDumpOptions,
) -> String {
    let mut out = String::new();
    let target = kind.qualified_table(database, table);

    if options.include_structure {
        out.push_str(&format!(
            "-- ----------------------------\n\
             -- Table structure for {table}\n\
             -- ----------------------------\n"
        ));
        if options.include_drop_table {
            out.push_str(&format!("DROP TABLE IF EXISTS {target};\n"));
        }
        if let Some(ddl) = create_ddl.map(str::trim).filter(|s| !s.is_empty()) {
            out.push_str(ddl);
            if !ddl.ends_with(';') {
                out.push(';');
            }
            out.push_str("\n\n");
        } else {
            out.push_str("-- (DDL not available for this engine)\n\n");
        }
    }

    if options.include_data
        && let Some(res) = data_result
        && !res.rows.is_empty()
        && !res.columns.is_empty()
    {
        out.push_str(&format!(
            "-- ----------------------------\n\
             -- Records of {table} ({} rows)\n\
             -- ----------------------------\n",
            res.rows.len()
        ));
        let col_names: Vec<String> = res.columns.iter().map(|c| c.name.clone()).collect();
        let str_rows: Vec<Vec<Option<String>>> = res
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| {
                        if cell.is_null() {
                            None
                        } else {
                            Some(cell.display_text())
                        }
                    })
                    .collect()
            })
            .collect();
        let batch = options.batch_size.max(1);
        let inserts = build_batch_insert_statements(kind, &target, &col_names, &str_rows, batch);
        for stmt in inserts {
            out.push_str(&stmt);
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

/// Quick summary statistics for a selected column in a query result grid (Feature 9).
#[derive(Debug, Clone)]
pub struct ColumnStats {
    pub column_name: String,
    pub total_rows: usize,
    pub non_null_count: usize,
    pub null_count: usize,
    pub distinct_count: usize,
    pub numeric_count: usize,
    pub sum: f64,
    pub avg: f64,
    pub min_num: Option<f64>,
    pub max_num: Option<f64>,
}

pub fn compute_column_stats(result: &QueryResult, col_ix: usize) -> Option<ColumnStats> {
    let col = result.columns.get(col_ix)?;
    let total_rows = result.rows.len();
    let mut non_null_count = 0usize;
    let mut null_count = 0usize;
    let mut distinct: HashSet<String> = HashSet::new();
    let mut numeric_count = 0usize;
    let mut sum = 0.0f64;
    let mut min_num: Option<f64> = None;
    let mut max_num: Option<f64> = None;

    for row in &result.rows {
        match row.get(col_ix) {
            None | Some(CellValue::Null) => {
                null_count += 1;
            }
            Some(cell) => {
                non_null_count += 1;
                let text = cell.display_text();
                distinct.insert(text.clone());
                let maybe_num = match cell {
                    CellValue::Int(v) => Some(*v as f64),
                    CellValue::UInt(v) => Some(*v as f64),
                    CellValue::Float(v) if v.is_finite() => Some(*v),
                    CellValue::Text(s) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
                    _ => None,
                };
                if let Some(n) = maybe_num {
                    numeric_count += 1;
                    sum += n;
                    min_num = Some(min_num.map_or(n, |m| m.min(n)));
                    max_num = Some(max_num.map_or(n, |m| m.max(n)));
                }
            }
        }
    }

    let avg = if numeric_count > 0 {
        sum / numeric_count as f64
    } else {
        0.0
    };

    Some(ColumnStats {
        column_name: col.name.clone(),
        total_rows,
        non_null_count,
        null_count,
        distinct_count: distinct.len(),
        numeric_count,
        sum,
        avg,
        min_num,
        max_num,
    })
}

/// Foreign key or inferred relationship edge for the ER Relationship Diagram (Feature 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErRelation {
    pub from_table: String,
    pub from_col: String,
    pub to_table: String,
    pub to_col: String,
    pub inferred: bool,
}

/// Combine declared foreign keys with heuristic `*_id` column-to-table inference.
pub fn infer_er_relations(
    tables_cols: &HashMap<String, Vec<ColumnInfo>>,
    explicit_fks: &[(String, String, String, String)],
) -> Vec<ErRelation> {
    let mut relations = Vec::new();
    let mut seen: HashSet<(String, String, String, String)> = HashSet::new();

    for (ft, fc, tt, tc) in explicit_fks {
        let key = (
            ft.to_ascii_lowercase(),
            fc.to_ascii_lowercase(),
            tt.to_ascii_lowercase(),
            tc.to_ascii_lowercase(),
        );
        if seen.insert(key) {
            relations.push(ErRelation {
                from_table: ft.clone(),
                from_col: fc.clone(),
                to_table: tt.clone(),
                to_col: tc.clone(),
                inferred: false,
            });
        }
    }

    // Build lookup from short table name (lowercase & singular/plural) -> full table name
    let mut table_lookup: HashMap<String, String> = HashMap::new();
    for tbl in tables_cols.keys() {
        let short = tbl.rsplit('.').next().unwrap_or(tbl).to_ascii_lowercase();
        table_lookup.insert(short.clone(), tbl.clone());
        if let Some(stem) = short.strip_suffix('s')
            && !stem.is_empty()
        {
            table_lookup.entry(stem.to_string()).or_insert_with(|| tbl.clone());
        }
    }

    for (tbl, cols) in tables_cols {
        for col in cols {
            let lower = col.name.to_ascii_lowercase();
            let Some(prefix) = lower.strip_suffix("_id") else {
                continue;
            };
            if prefix.is_empty() {
                continue;
            }
            if let Some(target_tbl) = table_lookup.get(prefix)
                && target_tbl != tbl
            {
                // Verify target table has an `id` or `<prefix>_id` column
                let target_col = tables_cols
                    .get(target_tbl)
                    .and_then(|tcols| {
                        tcols
                            .iter()
                            .find(|c| c.name.eq_ignore_ascii_case("id"))
                            .or_else(|| tcols.iter().find(|c| c.name.eq_ignore_ascii_case(&col.name)))
                            .map(|c| c.name.clone())
                    })
                    .unwrap_or_else(|| "id".to_string());
                let key = (
                    tbl.to_ascii_lowercase(),
                    lower.clone(),
                    target_tbl.to_ascii_lowercase(),
                    target_col.to_ascii_lowercase(),
                );
                if seen.insert(key) {
                    relations.push(ErRelation {
                        from_table: tbl.clone(),
                        from_col: col.name.clone(),
                        to_table: target_tbl.clone(),
                        to_col: target_col,
                        inferred: true,
                    });
                }
            }
        }
    }

    relations.sort_by(|a, b| {
        a.inferred
            .cmp(&b.inferred)
            .then_with(|| a.from_table.cmp(&b.from_table))
            .then_with(|| a.from_col.cmp(&b.from_col))
    });
    relations
}

/// Group flat Redis keys by their first delimiter prefix (e.g. `user:1001` -> group `user`).
#[derive(Debug, Clone)]
pub struct RedisKeyGroup {
    pub prefix: String,
    pub keys: Vec<String>,
}

pub fn group_redis_keys(keys: &[String], delimiter: char) -> Vec<RedisKeyGroup> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for k in keys {
        let prefix = match k.split_once(delimiter) {
            Some((p, _)) if !p.is_empty() => p.to_string(),
            _ => "(root)".to_string(),
        };
        map.entry(prefix).or_default().push(k.clone());
    }
    map.into_iter()
        .map(|(prefix, mut ks)| {
            ks.sort();
            RedisKeyGroup { prefix, keys: ks }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ColumnMeta, TableOptionsDef};

    fn col(name: &str, data_type: &str) -> TableColumnDef {
        TableColumnDef {
            name: name.to_string(),
            data_type: data_type.to_string(),
            nullable: true,
            ..Default::default()
        }
    }

    #[test]
    fn parse_column_type_parts_handles_modifiers_and_precision() {
        assert_eq!(
            parse_column_type_parts("decimal(10, 2) unsigned"),
            (
                "DECIMAL".to_string(),
                "10".to_string(),
                "2".to_string(),
                true,
                false
            )
        );
        assert_eq!(
            parse_column_type_parts("int(11) UNSIGNED ZEROFILL"),
            (
                "INT".to_string(),
                "11".to_string(),
                String::new(),
                true,
                true
            )
        );
        assert_eq!(
            parse_column_type_parts("varchar(255)"),
            (
                "VARCHAR".to_string(),
                "255".to_string(),
                String::new(),
                false,
                false
            )
        );
        assert_eq!(
            parse_column_type_parts("text"),
            (
                "TEXT".to_string(),
                String::new(),
                String::new(),
                false,
                false
            )
        );
    }

    #[test]
    fn diff_mysql_pk_auto_increment_change_strips_ai_before_drop_pk() {
        let mut id_orig = col("id", "BIGINT");
        id_orig.nullable = false;
        id_orig.primary_key = true;
        id_orig.auto_increment = true;

        let mut code_orig = col("code", "VARCHAR");
        code_orig.length = "32".to_string();
        code_orig.nullable = false;

        let original = TableDesignSpec {
            table_name: "users".to_string(),
            columns: vec![id_orig, code_orig],
            ..Default::default()
        };

        let mut id_new = col("id", "BIGINT");
        id_new.nullable = false;
        id_new.primary_key = false;
        id_new.auto_increment = false;

        let mut code_new = col("code", "VARCHAR");
        code_new.length = "32".to_string();
        code_new.nullable = false;
        code_new.primary_key = true;

        let updated = TableDesignSpec {
            table_name: "users".to_string(),
            columns: vec![id_new, code_new],
            ..Default::default()
        };

        let ddl = diff_table_specs_ddl(DatabaseKind::MySql, "app", &original, &updated);
        let strip_pos = ddl
            .iter()
            .position(|s| s.contains("MODIFY COLUMN `id` BIGINT NOT NULL;") && !s.contains("AUTO_INCREMENT"))
            .expect("should strip AUTO_INCREMENT before DROP PRIMARY KEY");
        let drop_pk_pos = ddl
            .iter()
            .position(|s| s == "ALTER TABLE `app`.`users` DROP PRIMARY KEY;")
            .expect("should drop old primary key");
        let add_pk_pos = ddl
            .iter()
            .position(|s| s == "ALTER TABLE `app`.`users` ADD PRIMARY KEY (`code`);")
            .expect("should add new primary key");

        assert!(strip_pos < drop_pk_pos);
        assert!(drop_pk_pos < add_pk_pos);
    }

    #[test]
    fn diff_mysql_add_drop_modify_columns() {
        let mut name_orig = col("name", "VARCHAR");
        name_orig.length = "50".to_string();

        let original = TableDesignSpec {
            table_name: "users".to_string(),
            columns: vec![col("id", "BIGINT"), col("legacy", "INT"), name_orig],
            ..Default::default()
        };

        let mut name_new = col("name", "VARCHAR");
        name_new.length = "100".to_string();
        name_new.nullable = false;
        name_new.comment = "display name".to_string();

        let mut email_new = col("email", "VARCHAR");
        email_new.length = "120".to_string();

        let updated = TableDesignSpec {
            table_name: "users".to_string(),
            columns: vec![col("id", "BIGINT"), name_new, email_new],
            options: TableOptionsDef::default(),
            ..Default::default()
        };

        let ddl = diff_table_specs_ddl(DatabaseKind::MySql, "app", &original, &updated);
        assert!(ddl.contains(&"ALTER TABLE `app`.`users` DROP COLUMN `legacy`;".to_string()));
        assert!(ddl.contains(
            &"ALTER TABLE `app`.`users` MODIFY COLUMN `name` VARCHAR(100) NOT NULL COMMENT 'display name';".to_string()
        ));
        assert!(ddl.contains(
            &"ALTER TABLE `app`.`users` ADD COLUMN `email` VARCHAR(120);".to_string()
        ));
    }

    #[test]
    fn diff_postgres_type_cast_nullability_and_comment() {
        let mut score_orig = col("score", "VARCHAR");
        score_orig.length = "32".to_string();

        let original = TableDesignSpec {
            table_name: "public.scores".to_string(),
            columns: vec![score_orig],
            ..Default::default()
        };

        let mut score_new = col("score", "INTEGER");
        score_new.nullable = false;
        score_new.comment = "points".to_string();

        let updated = TableDesignSpec {
            table_name: "public.scores".to_string(),
            columns: vec![score_new],
            ..Default::default()
        };

        let ddl = diff_table_specs_ddl(DatabaseKind::PostgreSql, "app", &original, &updated);
        assert!(ddl.contains(
            &"ALTER TABLE \"public\".\"scores\" ALTER COLUMN \"score\" TYPE INTEGER USING \"score\"::INTEGER;".to_string()
        ));
        assert!(ddl.contains(
            &"ALTER TABLE \"public\".\"scores\" ALTER COLUMN \"score\" SET NOT NULL;".to_string()
        ));
        assert!(ddl.contains(
            &"COMMENT ON COLUMN \"public\".\"scores\".\"score\" IS 'points';".to_string()
        ));
    }

    #[test]
    fn compute_column_stats_distinguishes_numeric_and_mixed_text() {
        let result = QueryResult {
            columns: vec![
                ColumnMeta {
                    name: "amount".to_string(),
                    type_name: "INT".to_string(),
                },
                ColumnMeta {
                    name: "contact_name".to_string(),
                    type_name: "VARCHAR".to_string(),
                },
            ],
            rows: vec![
                vec![CellValue::Int(10), CellValue::Text("Alice".to_string())],
                vec![CellValue::Int(20), CellValue::Text("1".to_string())],
                vec![CellValue::Null, CellValue::Text("Bob".to_string())],
                vec![CellValue::Int(30), CellValue::Null],
            ],
            affected_rows: 0,
            elapsed_ms: 1,
            executed_sql: "SELECT amount, contact_name FROM t;".to_string(),
        };

        let num_stats = compute_column_stats(&result, 0).expect("amount stats");
        assert_eq!(num_stats.total_rows, 4);
        assert_eq!(num_stats.non_null_count, 3);
        assert_eq!(num_stats.null_count, 1);
        assert_eq!(num_stats.distinct_count, 3);
        assert_eq!(num_stats.numeric_count, 3);
        assert!((num_stats.sum - 60.0).abs() < 1e-9);
        assert!((num_stats.avg - 20.0).abs() < 1e-9);
        assert_eq!(num_stats.min_num, Some(10.0));
        assert_eq!(num_stats.max_num, Some(30.0));

        let text_stats = compute_column_stats(&result, 1).expect("contact_name stats");
        assert_eq!(text_stats.non_null_count, 3);
        assert_eq!(text_stats.null_count, 1);
        assert_eq!(text_stats.numeric_count, 1);
        assert!(text_stats.numeric_count < text_stats.non_null_count);
    }

    #[test]
    fn infer_er_relations_combines_explicit_and_inferred_without_duplicates() {
        let mut tables_cols = HashMap::new();
        tables_cols.insert(
            "orders".to_string(),
            vec![
                ColumnInfo {
                    name: "id".to_string(),
                    data_type: "BIGINT".to_string(),
                    comment: String::new(),
                },
                ColumnInfo {
                    name: "user_id".to_string(),
                    data_type: "BIGINT".to_string(),
                    comment: String::new(),
                },
                ColumnInfo {
                    name: "company_id".to_string(),
                    data_type: "BIGINT".to_string(),
                    comment: String::new(),
                },
            ],
        );
        tables_cols.insert(
            "users".to_string(),
            vec![ColumnInfo {
                name: "id".to_string(),
                data_type: "BIGINT".to_string(),
                comment: String::new(),
            }],
        );
        tables_cols.insert(
            "company".to_string(),
            vec![ColumnInfo {
                name: "id".to_string(),
                data_type: "BIGINT".to_string(),
                comment: String::new(),
            }],
        );

        let explicit = vec![(
            "orders".to_string(),
            "user_id".to_string(),
            "users".to_string(),
            "id".to_string(),
        )];
        let rels = infer_er_relations(&tables_cols, &explicit);
        assert_eq!(rels.len(), 2);
        assert_eq!(
            rels[0],
            ErRelation {
                from_table: "orders".to_string(),
                from_col: "user_id".to_string(),
                to_table: "users".to_string(),
                to_col: "id".to_string(),
                inferred: false,
            }
        );
        assert_eq!(
            rels[1],
            ErRelation {
                from_table: "orders".to_string(),
                from_col: "company_id".to_string(),
                to_table: "company".to_string(),
                to_col: "id".to_string(),
                inferred: true,
            }
        );
    }

    #[test]
    fn group_redis_keys_groups_by_prefix_and_root() {
        let keys = vec![
            "user:2".to_string(),
            "user:1".to_string(),
            "plain_key".to_string(),
            "cache:a".to_string(),
        ];
        let groups = group_redis_keys(&keys, ':');
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].prefix, "(root)");
        assert_eq!(groups[0].keys, vec!["plain_key"]);
        assert_eq!(groups[1].prefix, "cache");
        assert_eq!(groups[1].keys, vec!["cache:a"]);
        assert_eq!(groups[2].prefix, "user");
        assert_eq!(groups[2].keys, vec!["user:1", "user:2"]);
    }
}

