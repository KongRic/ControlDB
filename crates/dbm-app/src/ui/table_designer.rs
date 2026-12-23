use dbm_core::{
    DatabaseKind, TableColumnDef, TableDesignSpec, TableForeignKeyDef, TableIndexDef,
    TableOptionsDef, diff_table_specs_ddl,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::resizable::{resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::ui::app_view::DbmApp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableDesignerMode {
    CreateTable,
    AlterTable,
    AddColumn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignerSubTab {
    Fields,
    Indexes,
    ForeignKeys,
    Options,
    SqlPreview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignerDropdownTarget {
    FieldType(usize),
    FieldCharset(usize),
    FieldCollation(usize),
    IndexType(usize),
    IndexMethod(usize),
    FkOnDelete(usize),
    FkOnUpdate(usize),
    OptionEngine,
    OptionCharset,
    OptionCollation,
    OptionHoloOrientation,
    OptionDorisKeyModel,
}

#[derive(Debug, Clone)]
pub struct DesignerDropdownState {
    pub tab_id: u64,
    pub target: DesignerDropdownTarget,
    pub position: Point<Pixels>,
    pub width: Pixels,
    pub options: Vec<(String, String)>,
    pub current: String,
}

const MYSQL_ENGINES: &[&str] = &[
    "InnoDB",
    "MyISAM",
    "MEMORY",
    "ARCHIVE",
    "CSV",
    "BLACKHOLE",
];

const MYSQL_CHARSETS: &[&str] = &[
    "",
    "utf8mb4",
    "utf8mb3",
    "utf8",
    "latin1",
    "gbk",
    "gb2312",
    "gb18030",
    "ascii",
    "binary",
];

const INDEX_TYPES: &[&str] = &["NORMAL", "UNIQUE", "FULLTEXT"];
const INDEX_METHODS: &[&str] = &["BTREE", "HASH"];
const FK_ACTIONS: &[&str] = &["RESTRICT", "CASCADE", "SET NULL", "NO ACTION"];
const HOLO_ORIENTATIONS: &[&str] = &["column", "row", "row,column"];
const DORIS_KEY_MODELS: &[&str] = &["DUPLICATE KEY", "UNIQUE KEY", "AGGREGATE KEY"];

fn designer_column_types(kind: DatabaseKind) -> &'static [&'static str] {
    match kind {
        DatabaseKind::MySql => &[
            "BIGINT",
            "INT",
            "MEDIUMINT",
            "SMALLINT",
            "TINYINT",
            "VARCHAR",
            "CHAR",
            "TEXT",
            "MEDIUMTEXT",
            "LONGTEXT",
            "DECIMAL",
            "DOUBLE",
            "FLOAT",
            "DATETIME",
            "TIMESTAMP",
            "DATE",
            "TIME",
            "YEAR",
            "JSON",
            "BLOB",
            "BINARY",
            "VARBINARY",
            "BIT",
            "BOOLEAN",
        ],
        DatabaseKind::PostgreSql | DatabaseKind::Hologres => &[
            "BIGINT",
            "INTEGER",
            "SMALLINT",
            "BIGSERIAL",
            "SERIAL",
            "VARCHAR",
            "TEXT",
            "CHAR",
            "NUMERIC",
            "DOUBLE PRECISION",
            "REAL",
            "BOOLEAN",
            "TIMESTAMPTZ",
            "TIMESTAMP",
            "DATE",
            "TIME",
            "JSONB",
            "JSON",
            "UUID",
            "BYTEA",
        ],
        DatabaseKind::Doris => &[
            "BIGINT",
            "INT",
            "SMALLINT",
            "TINYINT",
            "LARGEINT",
            "VARCHAR",
            "CHAR",
            "STRING",
            "DECIMAL",
            "DOUBLE",
            "FLOAT",
            "BOOLEAN",
            "DATETIME",
            "DATE",
            "JSON",
            "BITMAP",
            "HLL",
        ],
        DatabaseKind::Sqlite => &["INTEGER", "TEXT", "REAL", "BLOB", "NUMERIC"],
        _ => &["BIGINT", "INT", "VARCHAR", "TEXT", "DECIMAL", "DATETIME", "JSON"],
    }
}

fn mysql_collations_for_charset(charset: &str) -> &'static [&'static str] {
    match charset {
        "utf8mb4" => &[
            "utf8mb4_unicode_ci",
            "utf8mb4_general_ci",
            "utf8mb4_0900_ai_ci",
            "utf8mb4_0900_as_cs",
            "utf8mb4_bin",
        ],
        "utf8mb3" => &[
            "utf8mb3_general_ci",
            "utf8mb3_unicode_ci",
            "utf8mb3_bin",
        ],
        "utf8" => &["utf8_general_ci", "utf8_unicode_ci", "utf8_bin"],
        "latin1" => &["latin1_swedish_ci", "latin1_general_ci", "latin1_bin"],
        "gbk" => &["gbk_chinese_ci", "gbk_bin"],
        "gb2312" => &["gb2312_chinese_ci", "gb2312_bin"],
        "gb18030" => &["gb18030_chinese_ci", "gb18030_bin"],
        "ascii" => &["ascii_general_ci", "ascii_bin"],
        "binary" => &["binary"],
        _ => &[
            "",
            "utf8mb4_unicode_ci",
            "utf8mb4_general_ci",
            "utf8mb4_0900_ai_ci",
            "utf8mb4_bin",
            "utf8_general_ci",
            "gbk_chinese_ci",
            "latin1_swedish_ci",
        ],
    }
}

fn default_collation_for_charset(charset: &str) -> &'static str {
    match charset {
        "utf8mb4" => "utf8mb4_unicode_ci",
        "utf8mb3" => "utf8mb3_general_ci",
        "utf8" => "utf8_general_ci",
        "latin1" => "latin1_swedish_ci",
        "gbk" => "gbk_chinese_ci",
        "gb2312" => "gb2312_chinese_ci",
        "gb18030" => "gb18030_chinese_ci",
        "ascii" => "ascii_general_ci",
        "binary" => "binary",
        _ => "",
    }
}

fn plain_options(items: &[&str], empty_label: Option<&str>) -> Vec<(String, String)> {
    items
        .iter()
        .map(|&v| {
            let label = if v.is_empty() {
                empty_label.unwrap_or("(Default)").to_string()
            } else {
                v.to_string()
            };
            (v.to_string(), label)
        })
        .collect()
}

/// Navicat-style column row in the Fields grid + bottom Field Properties Inspector.
pub struct DesignerColumnRow {
    pub name_input: Entity<InputState>,
    pub data_type: String,
    pub length_input: Entity<InputState>,
    pub decimals_input: Entity<InputState>,
    pub default_input: Entity<InputState>,
    pub charset: String,
    pub collation: String,
    pub comment_input: Entity<InputState>,
    pub nullable: bool,
    pub primary_key: bool,
    pub auto_increment: bool,
    pub unsigned: bool,
    pub zerofill: bool,
    pub on_update_current_timestamp: bool,
}

impl DesignerColumnRow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        default_name: &str,
        default_type: &str,
        default_length: &str,
        default_decimals: &str,
        nullable: bool,
        primary_key: bool,
        auto_increment: bool,
        default_val: &str,
        comment: &str,
        window: &mut Window,
        cx: &mut Context<DbmApp>,
    ) -> Self {
        let name_val = default_name.to_string();
        let len_val = default_length.to_string();
        let dec_val = default_decimals.to_string();
        let def_val = default_val.to_string();
        let cmt_val = comment.to_string();

        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("field_name")
                .default_value(name_val)
        });
        let length_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("长度")
                .default_value(len_val)
        });
        let decimals_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("小数")
                .default_value(dec_val)
        });
        let default_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("NULL / 0 / '' / CURRENT_TIMESTAMP")
                .default_value(def_val)
        });
        let comment_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("字段注释")
                .default_value(cmt_val)
        });

        Self {
            name_input,
            data_type: default_type.to_string(),
            length_input,
            decimals_input,
            default_input,
            charset: String::new(),
            collation: String::new(),
            comment_input,
            nullable,
            primary_key,
            auto_increment,
            unsigned: false,
            zerofill: false,
            on_update_current_timestamp: false,
        }
    }

    pub fn from_def(def: &TableColumnDef, window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        let mut row = Self::new(
            &def.name,
            &def.data_type,
            &def.length,
            &def.decimals,
            def.nullable,
            def.primary_key,
            def.auto_increment,
            &def.default_value,
            &def.comment,
            window,
            cx,
        );
        row.charset = def.charset.clone();
        row.collation = def.collation.clone();
        row.unsigned = def.unsigned;
        row.zerofill = def.zerofill;
        row.on_update_current_timestamp = def.on_update_current_timestamp;
        row
    }

    pub fn to_def(&self, cx: &App) -> TableColumnDef {
        TableColumnDef {
            name: self.name_input.read(cx).value().to_string(),
            data_type: self.data_type.clone(),
            length: self.length_input.read(cx).value().to_string(),
            decimals: self.decimals_input.read(cx).value().to_string(),
            nullable: self.nullable,
            primary_key: self.primary_key,
            auto_increment: self.auto_increment,
            unsigned: self.unsigned,
            zerofill: self.zerofill,
            on_update_current_timestamp: self.on_update_current_timestamp,
            default_value: self.default_input.read(cx).value().to_string(),
            charset: self.charset.clone(),
            collation: self.collation.clone(),
            comment: self.comment_input.read(cx).value().to_string(),
        }
    }
}

pub struct DesignerIndexRow {
    pub name_input: Entity<InputState>,
    pub columns_input: Entity<InputState>,
    pub index_type: String,
    pub index_method: String,
    pub comment_input: Entity<InputState>,
}

impl DesignerIndexRow {
    pub fn new(idx_num: usize, window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        let default_name = format!("idx_{idx_num}");
        Self {
            name_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("idx_name")
                    .default_value(default_name)
            }),
            columns_input: cx.new(|cx| {
                InputState::new(window, cx).placeholder("col1, col2")
            }),
            index_type: "NORMAL".to_string(),
            index_method: "BTREE".to_string(),
            comment_input: cx.new(|cx| InputState::new(window, cx).placeholder("索引注释")),
        }
    }

    pub fn from_def(def: &TableIndexDef, window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        let name_v = def.name.clone();
        let cols_v = def.columns.clone();
        let cmt_v = def.comment.clone();
        Self {
            name_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("idx_name")
                    .default_value(name_v)
            }),
            columns_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("col1, col2")
                    .default_value(cols_v)
            }),
            index_type: if def.index_type.is_empty() {
                "NORMAL".to_string()
            } else {
                def.index_type.clone()
            },
            index_method: if def.index_method.is_empty() {
                "BTREE".to_string()
            } else {
                def.index_method.clone()
            },
            comment_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("索引注释")
                    .default_value(cmt_v)
            }),
        }
    }

    pub fn to_def(&self, cx: &App) -> TableIndexDef {
        TableIndexDef {
            name: self.name_input.read(cx).value().to_string(),
            columns: self.columns_input.read(cx).value().to_string(),
            index_type: self.index_type.clone(),
            index_method: self.index_method.clone(),
            comment: self.comment_input.read(cx).value().to_string(),
        }
    }
}

pub struct DesignerFkRow {
    pub name_input: Entity<InputState>,
    pub column_input: Entity<InputState>,
    pub ref_db_input: Entity<InputState>,
    pub ref_table_input: Entity<InputState>,
    pub ref_col_input: Entity<InputState>,
    pub on_delete: String,
    pub on_update: String,
}

impl DesignerFkRow {
    pub fn new(
        fk_num: usize,
        default_db: &str,
        window: &mut Window,
        cx: &mut Context<DbmApp>,
    ) -> Self {
        let default_name = format!("fk_{fk_num}");
        let db_val = default_db.to_string();
        Self {
            name_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("fk_name")
                    .default_value(default_name)
            }),
            column_input: cx.new(|cx| InputState::new(window, cx).placeholder("user_id")),
            ref_db_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("database")
                    .default_value(db_val)
            }),
            ref_table_input: cx.new(|cx| InputState::new(window, cx).placeholder("users")),
            ref_col_input: cx.new(|cx| InputState::new(window, cx).placeholder("id")),
            on_delete: "RESTRICT".to_string(),
            on_update: "RESTRICT".to_string(),
        }
    }

    pub fn to_def(&self, cx: &App) -> TableForeignKeyDef {
        TableForeignKeyDef {
            name: self.name_input.read(cx).value().to_string(),
            column: self.column_input.read(cx).value().to_string(),
            ref_database: self.ref_db_input.read(cx).value().to_string(),
            ref_table: self.ref_table_input.read(cx).value().to_string(),
            ref_column: self.ref_col_input.read(cx).value().to_string(),
            on_delete: self.on_delete.clone(),
            on_update: self.on_update.clone(),
        }
    }
}

pub struct DesignerOptionsState {
    pub comment_input: Entity<InputState>,
    pub engine: String,
    pub charset: String,
    pub collation: String,
    pub auto_inc_start_input: Entity<InputState>,
    pub holo_orientation: String,
    pub holo_distribution_input: Entity<InputState>,
    pub holo_clustering_input: Entity<InputState>,
    pub holo_event_time_input: Entity<InputState>,
    pub holo_bitmap_input: Entity<InputState>,
    pub holo_ttl_input: Entity<InputState>,
    pub doris_key_model: String,
    pub doris_key_cols_input: Entity<InputState>,
    pub doris_dist_input: Entity<InputState>,
    pub doris_buckets_input: Entity<InputState>,
    pub doris_repl_input: Entity<InputState>,
    pub pg_unlogged: bool,
}

impl DesignerOptionsState {
    pub fn new(kind: DatabaseKind, window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        let default_engine = if kind == DatabaseKind::MySql {
            "InnoDB"
        } else {
            ""
        };
        let default_charset = if kind == DatabaseKind::MySql {
            "utf8mb4"
        } else {
            ""
        };
        let default_collation = if kind == DatabaseKind::MySql {
            "utf8mb4_unicode_ci"
        } else {
            ""
        };
        Self {
            comment_input: cx.new(|cx| InputState::new(window, cx).placeholder("表注释")),
            engine: default_engine.to_string(),
            charset: default_charset.to_string(),
            collation: default_collation.to_string(),
            auto_inc_start_input: cx.new(|cx| InputState::new(window, cx).placeholder("1")),
            holo_orientation: "column".to_string(),
            holo_distribution_input: cx.new(|cx| {
                InputState::new(window, cx).placeholder("例如: id 或 user_id")
            }),
            holo_clustering_input: cx.new(|cx| {
                InputState::new(window, cx).placeholder("例如: created_at:desc")
            }),
            holo_event_time_input: cx.new(|cx| {
                InputState::new(window, cx).placeholder("例如: created_at")
            }),
            holo_bitmap_input: cx.new(|cx| {
                InputState::new(window, cx).placeholder("例如: status, region")
            }),
            holo_ttl_input: cx.new(|cx| {
                InputState::new(window, cx).placeholder("例如: 2592000 (30天)")
            }),
            doris_key_model: "DUPLICATE KEY".to_string(),
            doris_key_cols_input: cx.new(|cx| InputState::new(window, cx).placeholder("id")),
            doris_dist_input: cx.new(|cx| InputState::new(window, cx).placeholder("id")),
            doris_buckets_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("AUTO")
                    .default_value("AUTO".to_string())
            }),
            doris_repl_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("1")
                    .default_value("1".to_string())
            }),
            pg_unlogged: false,
        }
    }

    pub fn to_def(&self, cx: &App) -> TableOptionsDef {
        TableOptionsDef {
            comment: self.comment_input.read(cx).value().to_string(),
            engine: self.engine.clone(),
            charset: self.charset.clone(),
            collation: self.collation.clone(),
            auto_increment_start: self.auto_inc_start_input.read(cx).value().to_string(),
            holo_orientation: self.holo_orientation.clone(),
            holo_distribution_key: self.holo_distribution_input.read(cx).value().to_string(),
            holo_clustering_key: self.holo_clustering_input.read(cx).value().to_string(),
            holo_event_time_column: self.holo_event_time_input.read(cx).value().to_string(),
            holo_bitmap_columns: self.holo_bitmap_input.read(cx).value().to_string(),
            holo_ttl_seconds: self.holo_ttl_input.read(cx).value().to_string(),
            doris_key_model: self.doris_key_model.clone(),
            doris_key_columns: self.doris_key_cols_input.read(cx).value().to_string(),
            doris_distributed_by: self.doris_dist_input.read(cx).value().to_string(),
            doris_buckets: self.doris_buckets_input.read(cx).value().to_string(),
            doris_replication_num: self.doris_repl_input.read(cx).value().to_string(),
            pg_unlogged: self.pg_unlogged,
        }
    }
}

/// Complete Navicat-style Table Designer state embedded inside a workspace tab.
pub struct TableDesignerState {
    pub conn_id: String,
    pub database: String,
    pub kind: DatabaseKind,
    pub mode: TableDesignerMode,
    /// Original table schema snapshot when `mode == TableDesignerMode::AlterTable`.
    pub original_spec: Option<TableDesignSpec>,
    pub active_subtab: DesignerSubTab,
    pub selected_field_idx: usize,
    pub selected_index_idx: usize,
    pub selected_fk_idx: usize,
    pub table_name_input: Entity<InputState>,
    pub columns: Vec<DesignerColumnRow>,
    pub indexes: Vec<DesignerIndexRow>,
    pub foreign_keys: Vec<DesignerFkRow>,
    pub options: DesignerOptionsState,
}

impl TableDesignerState {
    pub fn build_spec(&self, cx: &App) -> TableDesignSpec {
        TableDesignSpec {
            table_name: self.table_name_input.read(cx).value().to_string(),
            columns: self.columns.iter().map(|c| c.to_def(cx)).collect(),
            indexes: self.indexes.iter().map(|i| i.to_def(cx)).collect(),
            foreign_keys: self.foreign_keys.iter().map(|f| f.to_def(cx)).collect(),
            options: self.options.to_def(cx),
        }
    }

    pub fn preview_ddl(&self, cx: &App) -> String {
        let spec = self.build_spec(cx);
        match self.mode {
            TableDesignerMode::CreateTable => self
                .kind
                .create_table_ddl(&self.database, &spec)
                .unwrap_or_else(|| "-- 请输入表名和至少一个有效字段".to_string()),
            TableDesignerMode::AlterTable => {
                if let Some(orig) = &self.original_spec {
                    let stmts = diff_table_specs_ddl(self.kind, &self.database, orig, &spec);
                    if stmts.is_empty() {
                        "-- 当前表结构无变更".to_string()
                    } else {
                        stmts.join("\n")
                    }
                } else {
                    "-- 正在加载表结构...".to_string()
                }
            }
            TableDesignerMode::AddColumn => {
                let stmts: Vec<String> = spec
                    .columns
                    .iter()
                    .filter_map(|d| self.kind.add_column_sql(&self.database, &spec.table_name, d))
                    .collect();
                if stmts.is_empty() {
                    "-- 请输入字段名和数据类型".to_string()
                } else {
                    stmts.join("\n")
                }
            }
        }
    }
}

impl DbmApp {
    pub(crate) fn open_designer_dropdown(
        &mut self,
        tab_id: u64,
        target: DesignerDropdownTarget,
        position: Point<Pixels>,
        width: Pixels,
        options: Vec<(String, String)>,
        current: String,
        cx: &mut Context<Self>,
    ) {
        if let DesignerDropdownTarget::FieldType(idx) = target
            && let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
        {
            d.selected_field_idx = idx;
        }
        self.designer_dropdown = Some(DesignerDropdownState {
            tab_id,
            target,
            position,
            width,
            options,
            current,
        });
        cx.notify();
    }

    pub(crate) fn apply_designer_dropdown_selection(
        &mut self,
        tab_id: u64,
        target: DesignerDropdownTarget,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.designer_dropdown = None;
        let len_dec_sync = if let Some(d) = self
            .tab_by_id_mut(tab_id)
            .and_then(|t| t.designer.as_mut())
        {
            match target {
                DesignerDropdownTarget::FieldType(idx) => {
                    if let Some(row) = d.columns.get_mut(idx) {
                        row.data_type = value.clone();
                        let (def_len, def_dec) = match value.as_str() {
                            "VARCHAR" => ("255", ""),
                            "CHAR" => ("32", ""),
                            "VARBINARY" | "BINARY" => ("64", ""),
                            "DECIMAL" | "NUMERIC" => ("10", "2"),
                            _ => ("", ""),
                        };
                        Some((
                            row.length_input.clone(),
                            row.decimals_input.clone(),
                            def_len,
                            def_dec,
                        ))
                    } else {
                        None
                    }
                }
                DesignerDropdownTarget::FieldCharset(idx) => {
                    if let Some(row) = d.columns.get_mut(idx) {
                        row.charset = value.clone();
                        row.collation = default_collation_for_charset(&value).to_string();
                    }
                    None
                }
                DesignerDropdownTarget::FieldCollation(idx) => {
                    if let Some(row) = d.columns.get_mut(idx) {
                        row.collation = value;
                    }
                    None
                }
                DesignerDropdownTarget::IndexType(idx) => {
                    if let Some(row) = d.indexes.get_mut(idx) {
                        row.index_type = value;
                    }
                    None
                }
                DesignerDropdownTarget::IndexMethod(idx) => {
                    if let Some(row) = d.indexes.get_mut(idx) {
                        row.index_method = value;
                    }
                    None
                }
                DesignerDropdownTarget::FkOnDelete(idx) => {
                    if let Some(row) = d.foreign_keys.get_mut(idx) {
                        row.on_delete = value;
                    }
                    None
                }
                DesignerDropdownTarget::FkOnUpdate(idx) => {
                    if let Some(row) = d.foreign_keys.get_mut(idx) {
                        row.on_update = value;
                    }
                    None
                }
                DesignerDropdownTarget::OptionEngine => {
                    d.options.engine = value;
                    None
                }
                DesignerDropdownTarget::OptionCharset => {
                    d.options.charset = value.clone();
                    d.options.collation = default_collation_for_charset(&value).to_string();
                    None
                }
                DesignerDropdownTarget::OptionCollation => {
                    d.options.collation = value;
                    None
                }
                DesignerDropdownTarget::OptionHoloOrientation => {
                    d.options.holo_orientation = value;
                    None
                }
                DesignerDropdownTarget::OptionDorisKeyModel => {
                    d.options.doris_key_model = value;
                    None
                }
            }
        } else {
            None
        };

        if let Some((l_in, d_in, def_len, def_dec)) = len_dec_sync {
            l_in.update(cx, |inp, cx| inp.set_value(def_len, window, cx));
            d_in.update(cx, |inp, cx| inp.set_value(def_dec, window, cx));
        }
        cx.notify();
    }

    pub(crate) fn render_designer_dropdown_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dd = self.designer_dropdown.clone()?;
        let tab_id = dd.tab_id;
        let target = dd.target.clone();
        let current = dd.current;
        let menu_w = dd.width.max(px(150.));

        let open_upward = matches!(
            dd.target,
            DesignerDropdownTarget::FieldCharset(_) | DesignerDropdownTarget::FieldCollation(_)
        );
        let card_h = px((dd.options.len().min(10) as f32) * 26.0 + 10.0);
        let top_y = if open_upward {
            (dd.position.y - card_h - px(16.)).max(px(40.))
        } else {
            dd.position.y + px(14.)
        };
        let left_x = (dd.position.x - px(24.)).max(px(12.));

        let card = div()
            .id("td-dropdown-card")
            .absolute()
            .left(left_x)
            .top(top_y)
            .w(menu_w)
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("td-dropdown-scroll")
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(dd.options.into_iter().enumerate().map(|(oi, (val, label))| {
                        let is_selected = val == current;
                        let target_c = target.clone();
                        div()
                            .id(SharedString::from(format!("td-dd-opt-{oi}")))
                            .mx_1()
                            .h(px(26.))
                            .px_2p5()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .bg(if is_selected {
                                cx.theme().accent
                            } else {
                                gpui_kit::transparent_black()
                            })
                            .hover(|s| s.bg(cx.theme().accent))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .text_color(if is_selected {
                                cx.theme().blue
                            } else {
                                cx.theme().foreground
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_designer_dropdown_selection(
                                    tab_id,
                                    target_c.clone(),
                                    val.clone(),
                                    window,
                                    cx,
                                );
                            }))
                            .child(label)
                            .when(is_selected, |el| el.child("✓"))
                    })),
            );

        Some(
            div()
                .id("td-dropdown-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.designer_dropdown = None;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    /// Render the full Navicat-style Table Designer inside the active workspace tab.
    pub(crate) fn render_table_designer_workspace(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locale = self.workspace.locale;
        let is_zh = locale == Locale::ZhCn;
        let tab_id = self.active_tab_id;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let kind = designer.kind;
        let database = designer.database.clone();
        let mode = designer.mode;
        let is_create = matches!(
            mode,
            TableDesignerMode::CreateTable | TableDesignerMode::AlterTable
        );
        let active_subtab = designer.active_subtab;
        let selected_field_idx = designer
            .selected_field_idx
            .min(designer.columns.len().saturating_sub(1));
        let col_count = designer.columns.len();
        let idx_count = designer.indexes.len();
        let fk_count = designer.foreign_keys.len();
        let table_name_input = designer.table_name_input.clone();
        let ddl_preview = designer.preview_ddl(cx);
        let tab_status = self
            .active_tab()
            .and_then(|t| t.status_message.clone())
            .or_else(|| self.workspace.status_message.clone())
            .unwrap_or_else(|| locale.status_ready_short().to_string());

        let supports_fk = matches!(
            kind,
            DatabaseKind::MySql | DatabaseKind::PostgreSql | DatabaseKind::Sqlite
        );

        let subtab_body: AnyElement = match active_subtab {
            DesignerSubTab::Fields => self.render_designer_fields_pane(tab_id, cx),
            DesignerSubTab::Indexes => self.render_designer_indexes_pane(tab_id, cx),
            DesignerSubTab::ForeignKeys => self.render_designer_fks_pane(tab_id, cx),
            DesignerSubTab::Options => self.render_designer_options_pane(tab_id, cx),
            DesignerSubTab::SqlPreview => {
                self.render_designer_sql_preview_pane(ddl_preview.clone(), cx)
            }
        };

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(cx.theme().background)
            // 1. Navicat Top Designer Toolbar
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("td-save-btn")
                                    .small()
                                    .primary()
                                    .label(if is_zh { "保存 (⌘S)" } else { "Save (⌘S)" })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.execute_active_designer_ddl(window, cx);
                                    })),
                            )
                            .when(active_subtab == DesignerSubTab::Fields, |el| {
                                el.child(
                                    Button::new("td-add-field-btn")
                                        .small()
                                        .outline()
                                        .label(if is_zh { "+ 添加字段" } else { "+ Add Field" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_field(tab_id, false, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-insert-field-btn")
                                        .small()
                                        .ghost()
                                        .label(if is_zh { "插入字段" } else { "Insert" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_field(tab_id, true, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-del-field-btn")
                                        .small()
                                        .ghost()
                                        .label(if is_zh { "删除字段" } else { "Delete" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.designer_delete_selected_field(tab_id, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-move-up-btn")
                                        .small()
                                        .ghost()
                                        .label("↑")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.designer_move_field(tab_id, -1, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-move-down-btn")
                                        .small()
                                        .ghost()
                                        .label("↓")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.designer_move_field(tab_id, 1, cx);
                                        })),
                                )
                                .when(is_create, |el| {
                                    el.child(
                                        Button::new("td-toggle-pk-btn")
                                            .small()
                                            .outline()
                                            .label(if is_zh { "主键" } else { "Primary Key" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(tab) = this.tab_by_id_mut(tab_id)
                                                    && let Some(d) = tab.designer.as_mut()
                                                    && let Some(row) =
                                                        d.columns.get_mut(selected_field_idx)
                                                {
                                                    row.primary_key = !row.primary_key;
                                                    if row.primary_key {
                                                        row.nullable = false;
                                                    }
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                })
                            })
                            .when(active_subtab == DesignerSubTab::Indexes, |el| {
                                el.child(
                                    Button::new("td-add-idx-btn")
                                        .small()
                                        .outline()
                                        .label(if is_zh { "+ 添加索引" } else { "+ Add Index" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_index(tab_id, window, cx);
                                        })),
                                )
                            })
                            .when(active_subtab == DesignerSubTab::ForeignKeys, |el| {
                                el.child(
                                    Button::new("td-add-fk-btn")
                                        .small()
                                        .outline()
                                        .label(if is_zh { "+ 添加外键" } else { "+ Add FK" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_fk(tab_id, window, cx);
                                        })),
                                )
                            }),
                    )
                    // Right side: Table Name input + Engine & DB badge
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if is_zh { "表名:" } else { "Table:" }),
                            )
                            .child(div().w(px(200.)).child(Input::new(&table_name_input).small()))
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(cx.theme().blue.opacity(0.12))
                                    .text_xs()
                                    .text_color(cx.theme().blue)
                                    .child(format!("{} · {database}", kind.label())),
                            ),
                    ),
            )
            // 2. Navicat Sub-Tab Bar (字段 | 索引 | 外键 | 选项 | SQL 预览)
            .child(
                div()
                    .px_3()
                    .pt_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(designer_subtab_pill(
                        "td-sub-fields",
                        format!("{} ({col_count})", if is_zh { "字段" } else { "Fields" }),
                        active_subtab == DesignerSubTab::Fields,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.designer_dropdown = None;
                            if let Some(d) =
                                this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                            {
                                d.active_subtab = DesignerSubTab::Fields;
                                cx.notify();
                            }
                        }),
                    ))
                    .when(is_create, |el| {
                        el.child(designer_subtab_pill(
                            "td-sub-indexes",
                            format!("{} ({idx_count})", if is_zh { "索引" } else { "Indexes" }),
                            active_subtab == DesignerSubTab::Indexes,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.designer_dropdown = None;
                                if let Some(d) =
                                    this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                                {
                                    d.active_subtab = DesignerSubTab::Indexes;
                                    cx.notify();
                                }
                            }),
                        ))
                        .when(supports_fk, |el| {
                            el.child(designer_subtab_pill(
                                "td-sub-fks",
                                format!(
                                    "{} ({fk_count})",
                                    if is_zh { "外键" } else { "Foreign Keys" }
                                ),
                                active_subtab == DesignerSubTab::ForeignKeys,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    this.designer_dropdown = None;
                                    if let Some(d) = this
                                        .tab_by_id_mut(tab_id)
                                        .and_then(|t| t.designer.as_mut())
                                    {
                                        d.active_subtab = DesignerSubTab::ForeignKeys;
                                        cx.notify();
                                    }
                                }),
                            ))
                        })
                        .child(designer_subtab_pill(
                            "td-sub-options",
                            if is_zh { "选项" } else { "Options" }.to_string(),
                            active_subtab == DesignerSubTab::Options,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.designer_dropdown = None;
                                if let Some(d) =
                                    this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                                {
                                    d.active_subtab = DesignerSubTab::Options;
                                    cx.notify();
                                }
                            }),
                        ))
                    })
                    .child(designer_subtab_pill(
                        "td-sub-sql",
                        if is_zh { "SQL 预览" } else { "SQL Preview" }.to_string(),
                        active_subtab == DesignerSubTab::SqlPreview,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.designer_dropdown = None;
                            if let Some(d) =
                                this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                            {
                                d.active_subtab = DesignerSubTab::SqlPreview;
                                cx.notify();
                            }
                        }),
                    )),
            )
            // 3. Active Sub-Tab Body
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(subtab_body),
            )
            // 4. Compact Bottom Status Bar
            .child(
                div()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(tab_status),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("td-open-in-sql-btn")
                                    .xsmall()
                                    .ghost()
                                    .label(if is_zh {
                                        "在新查询中打开 SQL"
                                    } else {
                                        "Open SQL in Query Tab"
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let ddl = ddl_preview.clone();
                                        this.load_sql_into_new_query_tab(ddl, window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_designer_fields_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let kind = designer.kind;
        let is_create = matches!(
            designer.mode,
            TableDesignerMode::CreateTable | TableDesignerMode::AlterTable
        );
        let sel_idx = designer
            .selected_field_idx
            .min(designer.columns.len().saturating_sub(1));

        let rows_snapshot: Vec<_> = designer
            .columns
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    i,
                    r.name_input.clone(),
                    r.data_type.clone(),
                    r.length_input.clone(),
                    r.decimals_input.clone(),
                    r.comment_input.clone(),
                    r.nullable,
                    r.primary_key,
                    r.auto_increment,
                )
            })
            .collect();

        // Snapshot selected field for the lower Navicat Inspector panel
        let selected_inspector = designer.columns.get(sel_idx).map(|r| {
            (
                r.name_input.read(cx).value().to_string(),
                r.default_input.clone(),
                r.charset.clone(),
                r.collation.clone(),
                r.nullable,
                r.primary_key,
                r.auto_increment,
                r.unsigned,
                r.zerofill,
                r.on_update_current_timestamp,
            )
        });

        let type_options = plain_options(designer_column_types(kind), None);

        let fields_grid = div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            // Grid Header
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(div().w(px(28.)).text_center().child("#"))
                    .child(div().w(px(160.)).child(if is_zh { "名称" } else { "Name" }))
                    .child(div().w(px(145.)).child(if is_zh { "类型" } else { "Type" }))
                    .child(div().w(px(72.)).child(if is_zh { "长度" } else { "Length" }))
                    .child(div().w(px(64.)).child(if is_zh { "小数点" } else { "Dec" }))
                    .child(div().w(px(62.)).text_center().child(if is_zh {
                        "不是 null"
                    } else {
                        "Not Null"
                    }))
                    .when(is_create, |el| {
                        el.child(div().w(px(50.)).text_center().child(if is_zh {
                            "主键"
                        } else {
                            "Key"
                        }))
                    })
                    .child(div().w(px(50.)).text_center().child(if is_zh { "自增" } else { "AI" }))
                    .child(div().flex_1().child(if is_zh { "注释" } else { "Comment" })),
            )
            // Scrollable Field Rows
            .child(
                div()
                    .id("td-fields-grid-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows_snapshot.into_iter().map(
                        |(idx, name_in, dtype, len_in, dec_in, cmt_in, nullable, is_pk, ai)| {
                            let is_sel = idx == sel_idx;
                            let not_null = !nullable;
                            let opts_for_row = type_options.clone();
                            let dtype_for_dd = dtype.clone();
                            div()
                                .id(SharedString::from(format!("td-field-row-{idx}")))
                                .px_3()
                                .py_1()
                                .border_b_1()
                                .border_color(cx.theme().border.opacity(0.5))
                                .bg(if is_sel {
                                    cx.theme().accent.opacity(0.65)
                                } else {
                                    gpui_kit::transparent_black()
                                })
                                .hover(|s| {
                                    if is_sel {
                                        s
                                    } else {
                                        s.bg(cx.theme().accent.opacity(0.3))
                                    }
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = this
                                        .tab_by_id_mut(tab_id)
                                        .and_then(|t| t.designer.as_mut())
                                    {
                                        d.selected_field_idx = idx;
                                        cx.notify();
                                    }
                                }))
                                .child(
                                    div()
                                        .w(px(28.))
                                        .text_center()
                                        .text_xs()
                                        .text_color(if is_sel {
                                            cx.theme().blue
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .child(format!("{}", idx + 1)),
                                )
                                .child(div().w(px(160.)).child(Input::new(&name_in).small()))
                                // Type Dropdown Select
                                .child(designer_select_box(
                                    SharedString::from(format!("td-type-sel-{idx}")),
                                    px(145.),
                                    dtype,
                                    "VARCHAR",
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::FieldType(idx),
                                            event.position,
                                            px(168.),
                                            opts_for_row.clone(),
                                            dtype_for_dd.clone(),
                                            cx,
                                        );
                                    }),
                                ))
                                .child(div().w(px(72.)).child(Input::new(&len_in).small()))
                                .child(div().w(px(64.)).child(Input::new(&dec_in).small()))
                                // Not Null checkbox
                                .child(div().w(px(62.)).flex().justify_center().child(
                                    designer_checkbox(
                                        SharedString::from(format!("td-nn-{idx}")),
                                        not_null,
                                        cx,
                                        cx.listener(move |this, _, _, cx| {
                                            if let Some(d) = this
                                                .tab_by_id_mut(tab_id)
                                                .and_then(|t| t.designer.as_mut())
                                                && let Some(row) = d.columns.get_mut(idx)
                                            {
                                                row.nullable = !row.nullable;
                                                d.selected_field_idx = idx;
                                                cx.notify();
                                            }
                                        }),
                                    ),
                                ))
                                // Primary Key checkbox (same clean style)
                                .when(is_create, |el| {
                                    el.child(div().w(px(50.)).flex().justify_center().child(
                                        designer_checkbox(
                                            SharedString::from(format!("td-pk-{idx}")),
                                            is_pk,
                                            cx,
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(d) = this
                                                    .tab_by_id_mut(tab_id)
                                                    .and_then(|t| t.designer.as_mut())
                                                    && let Some(row) = d.columns.get_mut(idx)
                                                {
                                                    row.primary_key = !row.primary_key;
                                                    if row.primary_key {
                                                        row.nullable = false;
                                                    }
                                                    d.selected_field_idx = idx;
                                                    cx.notify();
                                                }
                                            }),
                                        ),
                                    ))
                                })
                                // Auto Increment checkbox (same clean style)
                                .child(div().w(px(50.)).flex().justify_center().child(
                                    designer_checkbox(
                                        SharedString::from(format!("td-ai-{idx}")),
                                        ai,
                                        cx,
                                        cx.listener(move |this, _, _, cx| {
                                            if let Some(d) = this
                                                .tab_by_id_mut(tab_id)
                                                .and_then(|t| t.designer.as_mut())
                                                && let Some(row) = d.columns.get_mut(idx)
                                            {
                                                row.auto_increment = !row.auto_increment;
                                                d.selected_field_idx = idx;
                                                cx.notify();
                                            }
                                        }),
                                    ),
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(100.))
                                        .child(Input::new(&cmt_in).small()),
                                )
                        },
                    )),
            );

        // Lower Navicat Field Properties Inspector Panel (scrollable & resizable)
        let inspector_opt: Option<AnyElement> = selected_inspector.map(
            |(
                field_name,
                def_in,
                charset,
                collation,
                nullable,
                pk,
                ai,
                unsigned,
                zerofill,
                on_update_ts,
            )| {
                let is_mysql = kind == DatabaseKind::MySql;
                let supports_unsigned = matches!(kind, DatabaseKind::MySql | DatabaseKind::Doris);
                let title = if is_zh {
                    format!("字段属性 — 第 {} 行 ({field_name})", sel_idx + 1)
                } else {
                    format!("Field Properties — Row {} ({field_name})", sel_idx + 1)
                };
                let default_lbl = if is_zh { "(默认)" } else { "(Default)" };
                let charset_opts = plain_options(MYSQL_CHARSETS, Some(default_lbl));
                let collation_opts =
                    plain_options(mysql_collations_for_charset(&charset), Some(default_lbl));
                let charset_for_dd = charset.clone();
                let collation_for_dd = collation.clone();

                div()
                    .id("td-field-inspector-scroll")
                    .size_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(cx.theme().sidebar)
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(title),
                    )
                    // Default Value + Quick Presets
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(76.))
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if is_zh { "默认值:" } else { "Default:" }),
                            )
                            .child(div().w(px(240.)).child(Input::new(&def_in).small()))
                            .children(
                                [
                                    (if is_zh { "无" } else { "None" }, ""),
                                    ("NULL", "NULL"),
                                    ("空串 ''", "''"),
                                    ("0", "0"),
                                    ("CURRENT_TIMESTAMP", "CURRENT_TIMESTAMP"),
                                ]
                                .into_iter()
                                .enumerate()
                                .map(|(di, (lbl, val))| {
                                    let d_in = def_in.clone();
                                    div()
                                        .id(SharedString::from(format!("td-qdef-{di}")))
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(cx.theme().background)
                                        .hover(|s| s.bg(cx.theme().accent))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .on_click(cx.listener(move |_, _, window, cx| {
                                            d_in.update(cx, |inp, cx| {
                                                inp.set_value(val, window, cx)
                                            });
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                            ),
                    )
                    // Field Flags Row
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(76.))
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if is_zh { "约束属性:" } else { "Flags:" }),
                            )
                            .child(flag_toggle_pill(
                                "td-flag-nn",
                                if is_zh { "不是 null" } else { "Not Null" },
                                !nullable,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(row) = this
                                        .tab_by_id_mut(tab_id)
                                        .and_then(|t| t.designer.as_mut())
                                        .and_then(|d| d.columns.get_mut(sel_idx))
                                    {
                                        row.nullable = !row.nullable;
                                        cx.notify();
                                    }
                                }),
                            ))
                            .when(is_create, |el| {
                                el.child(flag_toggle_pill(
                                    "td-flag-pk",
                                    if is_zh { "主键" } else { "Primary Key" },
                                    pk,
                                    cx,
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this
                                            .tab_by_id_mut(tab_id)
                                            .and_then(|t| t.designer.as_mut())
                                            .and_then(|d| d.columns.get_mut(sel_idx))
                                        {
                                            row.primary_key = !row.primary_key;
                                            if row.primary_key {
                                                row.nullable = false;
                                            }
                                            cx.notify();
                                        }
                                    }),
                                ))
                            })
                            .child(flag_toggle_pill(
                                "td-flag-ai",
                                if is_zh { "自动递增" } else { "Auto Increment" },
                                ai,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(row) = this
                                        .tab_by_id_mut(tab_id)
                                        .and_then(|t| t.designer.as_mut())
                                        .and_then(|d| d.columns.get_mut(sel_idx))
                                    {
                                        row.auto_increment = !row.auto_increment;
                                        cx.notify();
                                    }
                                }),
                            ))
                            .when(supports_unsigned, |el| {
                                el.child(flag_toggle_pill(
                                    "td-flag-unsigned",
                                    if is_zh { "无符号 (UNSIGNED)" } else { "Unsigned" },
                                    unsigned,
                                    cx,
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this
                                            .tab_by_id_mut(tab_id)
                                            .and_then(|t| t.designer.as_mut())
                                            .and_then(|d| d.columns.get_mut(sel_idx))
                                        {
                                            row.unsigned = !row.unsigned;
                                            cx.notify();
                                        }
                                    }),
                                ))
                            })
                            .when(is_mysql, |el| {
                                el.child(flag_toggle_pill(
                                    "td-flag-zerofill",
                                    if is_zh { "填充零 (ZEROFILL)" } else { "Zerofill" },
                                    zerofill,
                                    cx,
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this
                                            .tab_by_id_mut(tab_id)
                                            .and_then(|t| t.designer.as_mut())
                                            .and_then(|d| d.columns.get_mut(sel_idx))
                                        {
                                            row.zerofill = !row.zerofill;
                                            cx.notify();
                                        }
                                    }),
                                ))
                                .child(flag_toggle_pill(
                                    "td-flag-onupdate",
                                    if is_zh {
                                        "根据当前时间戳更新"
                                    } else {
                                        "ON UPDATE CURRENT_TIMESTAMP"
                                    },
                                    on_update_ts,
                                    cx,
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this
                                            .tab_by_id_mut(tab_id)
                                            .and_then(|t| t.designer.as_mut())
                                            .and_then(|d| d.columns.get_mut(sel_idx))
                                        {
                                            row.on_update_current_timestamp =
                                                !row.on_update_current_timestamp;
                                            cx.notify();
                                        }
                                    }),
                                ))
                            }),
                    )
                    // Charset / Collation Dropdowns (MySQL)
                    .when(is_mysql, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(76.))
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh { "字符集:" } else { "Charset:" }),
                                )
                                .child(designer_select_box(
                                    SharedString::from("td-field-charset-sel"),
                                    px(150.),
                                    charset,
                                    default_lbl,
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::FieldCharset(sel_idx),
                                            event.position,
                                            px(160.),
                                            charset_opts.clone(),
                                            charset_for_dd.clone(),
                                            cx,
                                        );
                                    }),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if is_zh { "排序规则:" } else { "Collation:" }),
                                )
                                .child(designer_select_box(
                                    SharedString::from("td-field-collation-sel"),
                                    px(210.),
                                    collation,
                                    default_lbl,
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::FieldCollation(sel_idx),
                                            event.position,
                                            px(210.),
                                            collation_opts.clone(),
                                            collation_for_dd.clone(),
                                            cx,
                                        );
                                    }),
                                )),
                        )
                    })
                    .into_any_element()
            },
        );

        if let Some(inspector_el) = inspector_opt {
            v_resizable("td-fields-inspector-split")
                .child(
                    resizable_panel()
                        .size_range(px(120.)..Pixels::MAX)
                        .child(fields_grid),
                )
                .child(
                    resizable_panel()
                        .size(px(185.))
                        .size_range(px(96.)..px(520.))
                        .child(inspector_el),
                )
                .into_any_element()
        } else {
            fields_grid.into_any_element()
        }
    }

    fn render_designer_indexes_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let sel_idx = designer
            .selected_index_idx
            .min(designer.indexes.len().saturating_sub(1));
        let col_names: Vec<String> = designer
            .columns
            .iter()
            .map(|c| c.name_input.read(cx).value().trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let rows: Vec<_> = designer
            .indexes
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    i,
                    r.name_input.clone(),
                    r.columns_input.clone(),
                    r.index_type.clone(),
                    r.index_method.clone(),
                    r.comment_input.clone(),
                )
            })
            .collect();

        let sel_cols_input = designer.indexes.get(sel_idx).map(|r| r.columns_input.clone());
        let idx_type_opts = plain_options(INDEX_TYPES, None);
        let idx_method_opts = plain_options(INDEX_METHODS, None);

        let indexes_grid = div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(div().w(px(180.)).child(if is_zh { "索引名" } else { "Name" }))
                    .child(div().w(px(220.)).child(if is_zh {
                        "字段 (逗号分隔)"
                    } else {
                        "Columns"
                    }))
                    .child(div().w(px(110.)).child(if is_zh {
                        "索引类型"
                    } else {
                        "Index Type"
                    }))
                    .child(div().w(px(95.)).child(if is_zh { "索引方法" } else { "Method" }))
                    .child(div().flex_1().child(if is_zh { "注释" } else { "Comment" }))
                    .child(div().w(px(36.))),
            )
            .child(
                div()
                    .id("td-indexes-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .when(rows.is_empty(), |el| {
                        el.child(
                            div()
                                .p_6()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(if is_zh {
                                    "暂无索引，点击顶部「+ 添加索引」创建普通索引、唯一索引或全文索引。"
                                } else {
                                    "No indexes yet. Click '+ Add Index' above to add one."
                                }),
                        )
                    })
                    .children(rows.into_iter().map(
                        |(i, name_in, cols_in, idx_type, idx_method, cmt_in)| {
                            let is_sel = i == sel_idx;
                            let type_opts = idx_type_opts.clone();
                            let method_opts = idx_method_opts.clone();
                            let idx_type_dd = idx_type.clone();
                            let idx_method_dd = idx_method.clone();
                            div()
                                .id(SharedString::from(format!("td-idx-row-{i}")))
                                .px_3()
                                .py_1p5()
                                .border_b_1()
                                .border_color(cx.theme().border.opacity(0.5))
                                .bg(if is_sel {
                                    cx.theme().accent.opacity(0.6)
                                } else {
                                    gpui_kit::transparent_black()
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = this
                                        .tab_by_id_mut(tab_id)
                                        .and_then(|t| t.designer.as_mut())
                                    {
                                        d.selected_index_idx = i;
                                        cx.notify();
                                    }
                                }))
                                .child(div().w(px(180.)).child(Input::new(&name_in).small()))
                                .child(div().w(px(220.)).child(Input::new(&cols_in).small()))
                                .child(designer_select_box(
                                    SharedString::from(format!("td-idx-type-{i}")),
                                    px(110.),
                                    idx_type,
                                    "NORMAL",
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::IndexType(i),
                                            event.position,
                                            px(140.),
                                            type_opts.clone(),
                                            idx_type_dd.clone(),
                                            cx,
                                        );
                                    }),
                                ))
                                .child(designer_select_box(
                                    SharedString::from(format!("td-idx-method-{i}")),
                                    px(95.),
                                    idx_method,
                                    "BTREE",
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::IndexMethod(i),
                                            event.position,
                                            px(120.),
                                            method_opts.clone(),
                                            idx_method_dd.clone(),
                                            cx,
                                        );
                                    }),
                                ))
                                .child(div().flex_1().child(Input::new(&cmt_in).small()))
                                .child(
                                    Button::new(SharedString::from(format!("td-idx-del-{i}")))
                                        .xsmall()
                                        .ghost()
                                        .label("×")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(d) = this
                                                .tab_by_id_mut(tab_id)
                                                .and_then(|t| t.designer.as_mut())
                                                && i < d.indexes.len()
                                            {
                                                d.indexes.remove(i);
                                                cx.notify();
                                            }
                                        })),
                                )
                        },
                    )),
            );

        // Quick-append field pills to selected index (resizable split)
        if let Some(target_input) = sel_cols_input {
            let quick_bar = div()
                .id("td-idx-quickcols-scroll")
                .size_full()
                .min_h_0()
                .overflow_y_scroll()
                .bg(cx.theme().sidebar)
                .px_4()
                .py_2p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(if is_zh {
                                    "点击字段快速添加到当前索引:"
                                } else {
                                    "Click a field to append to selected index:"
                                }),
                        )
                        .children(col_names.into_iter().enumerate().map(|(ci, cname)| {
                            let inp = target_input.clone();
                            let label = format!("+ {cname}");
                            div()
                                .id(SharedString::from(format!("td-idx-addcol-{ci}")))
                                .px_2()
                                .py_0p5()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().background)
                                .hover(|s| s.bg(cx.theme().accent))
                                .cursor_pointer()
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .on_click(cx.listener(move |_, _, window, cx| {
                                    let cur = inp.read(cx).value().trim().to_string();
                                    let next = if cur.is_empty() {
                                        cname.clone()
                                    } else {
                                        format!("{cur}, {cname}")
                                    };
                                    inp.update(cx, |s, cx| s.set_value(next, window, cx));
                                    cx.notify();
                                }))
                                .child(label)
                        })),
                );

            v_resizable("td-indexes-quickcols-split")
                .child(
                    resizable_panel()
                        .size_range(px(100.)..Pixels::MAX)
                        .child(indexes_grid),
                )
                .child(
                    resizable_panel()
                        .size(px(76.))
                        .size_range(px(44.)..px(260.))
                        .child(quick_bar),
                )
                .into_any_element()
        } else {
            indexes_grid.into_any_element()
        }
    }

    fn render_designer_fks_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let rows: Vec<_> = designer
            .foreign_keys
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    i,
                    r.name_input.clone(),
                    r.column_input.clone(),
                    r.ref_db_input.clone(),
                    r.ref_table_input.clone(),
                    r.ref_col_input.clone(),
                    r.on_delete.clone(),
                    r.on_update.clone(),
                )
            })
            .collect();

        let fk_opts = plain_options(FK_ACTIONS, None);

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(div().w(px(130.)).child(if is_zh { "外键名" } else { "Name" }))
                    .child(div().w(px(110.)).child(if is_zh { "本表字段" } else { "Field" }))
                    .child(div().w(px(110.)).child(if is_zh { "参考库" } else { "Ref DB" }))
                    .child(div().w(px(120.)).child(if is_zh {
                        "参考表"
                    } else {
                        "Ref Table"
                    }))
                    .child(div().w(px(110.)).child(if is_zh {
                        "参考字段"
                    } else {
                        "Ref Field"
                    }))
                    .child(div().w(px(108.)).child(if is_zh {
                        "删除时"
                    } else {
                        "On Delete"
                    }))
                    .child(div().w(px(108.)).child(if is_zh {
                        "更新时"
                    } else {
                        "On Update"
                    }))
                    .child(div().w(px(32.))),
            )
            .child(
                div()
                    .id("td-fks-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .when(rows.is_empty(), |el| {
                        el.child(
                            div()
                                .p_6()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(if is_zh {
                                    "暂无外键约束，点击顶部「+ 添加外键」进行配置。"
                                } else {
                                    "No foreign keys yet. Click '+ Add FK' above to add one."
                                }),
                        )
                    })
                    .children(rows.into_iter().map(
                        |(i, name_in, col_in, ref_db, ref_tbl, ref_col, on_del, on_upd)| {
                            let del_opts = fk_opts.clone();
                            let upd_opts = fk_opts.clone();
                            let on_del_dd = on_del.clone();
                            let on_upd_dd = on_upd.clone();
                            div()
                                .px_3()
                                .py_1p5()
                                .border_b_1()
                                .border_color(cx.theme().border.opacity(0.5))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(130.)).child(Input::new(&name_in).small()))
                                .child(div().w(px(110.)).child(Input::new(&col_in).small()))
                                .child(div().w(px(110.)).child(Input::new(&ref_db).small()))
                                .child(div().w(px(120.)).child(Input::new(&ref_tbl).small()))
                                .child(div().w(px(110.)).child(Input::new(&ref_col).small()))
                                .child(designer_select_box(
                                    SharedString::from(format!("td-fk-delact-{i}")),
                                    px(108.),
                                    on_del,
                                    "RESTRICT",
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::FkOnDelete(i),
                                            event.position,
                                            px(140.),
                                            del_opts.clone(),
                                            on_del_dd.clone(),
                                            cx,
                                        );
                                    }),
                                ))
                                .child(designer_select_box(
                                    SharedString::from(format!("td-fk-updact-{i}")),
                                    px(108.),
                                    on_upd,
                                    "RESTRICT",
                                    cx,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_designer_dropdown(
                                            tab_id,
                                            DesignerDropdownTarget::FkOnUpdate(i),
                                            event.position,
                                            px(140.),
                                            upd_opts.clone(),
                                            on_upd_dd.clone(),
                                            cx,
                                        );
                                    }),
                                ))
                                .child(
                                    Button::new(SharedString::from(format!("td-fk-remove-{i}")))
                                        .xsmall()
                                        .ghost()
                                        .label("×")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(d) = this
                                                .tab_by_id_mut(tab_id)
                                                .and_then(|t| t.designer.as_mut())
                                                && i < d.foreign_keys.len()
                                            {
                                                d.foreign_keys.remove(i);
                                                cx.notify();
                                            }
                                        })),
                                )
                        },
                    )),
            )
            .into_any_element()
    }

    fn render_designer_options_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let kind = designer.kind;
        let o = &designer.options;
        let comment_in = o.comment_input.clone();
        let engine = o.engine.clone();
        let charset = o.charset.clone();
        let collation = o.collation.clone();
        let auto_inc_in = o.auto_inc_start_input.clone();
        let holo_orientation = o.holo_orientation.clone();
        let holo_dist_in = o.holo_distribution_input.clone();
        let holo_clus_in = o.holo_clustering_input.clone();
        let holo_evt_in = o.holo_event_time_input.clone();
        let holo_bm_in = o.holo_bitmap_input.clone();
        let holo_ttl_in = o.holo_ttl_input.clone();
        let doris_model = o.doris_key_model.clone();
        let doris_key_in = o.doris_key_cols_input.clone();
        let doris_dist_in = o.doris_dist_input.clone();
        let doris_bkt_in = o.doris_buckets_input.clone();
        let doris_rep_in = o.doris_repl_input.clone();
        let pg_unlogged = o.pg_unlogged;

        let default_lbl = if is_zh { "(默认)" } else { "(Default)" };
        let engine_opts = plain_options(MYSQL_ENGINES, None);
        let charset_opts = plain_options(MYSQL_CHARSETS, Some(default_lbl));
        let collation_opts =
            plain_options(mysql_collations_for_charset(&charset), Some(default_lbl));
        let holo_ori_opts = plain_options(HOLO_ORIENTATIONS, None);
        let doris_mdl_opts = plain_options(DORIS_KEY_MODELS, None);

        let engine_dd = engine.clone();
        let charset_dd = charset.clone();
        let collation_dd = collation.clone();
        let holo_ori_dd = holo_orientation.clone();
        let doris_mdl_dd = doris_model.clone();

        div()
            .id("td-options-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            // Universal Table Comment
            .child(option_row(
                if is_zh { "表注释 (COMMENT)" } else { "Table Comment" },
                div()
                    .w(px(420.))
                    .child(Input::new(&comment_in).small())
                    .into_any_element(),
                cx,
            ))
            // MySQL Options (Dropdown Selectors)
            .when(kind == DatabaseKind::MySql, |el| {
                el.child(option_row(
                    if is_zh { "存储引擎 (ENGINE)" } else { "Storage Engine" },
                    designer_select_box(
                        SharedString::from("td-opt-engine-sel"),
                        px(240.),
                        engine,
                        "InnoDB",
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionEngine,
                                event.position,
                                px(240.),
                                engine_opts.clone(),
                                engine_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh {
                        "默认字符集 (CHARSET)"
                    } else {
                        "Default Charset"
                    },
                    designer_select_box(
                        SharedString::from("td-opt-charset-sel"),
                        px(240.),
                        charset,
                        default_lbl,
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionCharset,
                                event.position,
                                px(240.),
                                charset_opts.clone(),
                                charset_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh { "排序规则 (COLLATE)" } else { "Collation" },
                    designer_select_box(
                        SharedString::from("td-opt-collation-sel"),
                        px(260.),
                        collation,
                        default_lbl,
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionCollation,
                                event.position,
                                px(260.),
                                collation_opts.clone(),
                                collation_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh { "自动递增起始值" } else { "AUTO_INCREMENT" },
                    div()
                        .w(px(160.))
                        .child(Input::new(&auto_inc_in).small())
                        .into_any_element(),
                    cx,
                ))
            })
            // Hologres Options
            .when(kind == DatabaseKind::Hologres, |el| {
                el.child(option_row(
                    "存储格式 (orientation)",
                    designer_select_box(
                        SharedString::from("td-holo-ori-sel"),
                        px(220.),
                        holo_orientation,
                        "column",
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionHoloOrientation,
                                event.position,
                                px(220.),
                                holo_ori_opts.clone(),
                                holo_ori_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "distribution_key",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_dist_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "clustering_key",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_clus_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "event_time_column",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_evt_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "bitmap_columns",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_bm_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "time_to_live_in_seconds",
                    div()
                        .w(px(220.))
                        .child(Input::new(&holo_ttl_in).small())
                        .into_any_element(),
                    cx,
                ))
            })
            // Doris Options
            .when(kind == DatabaseKind::Doris, |el| {
                el.child(option_row(
                    if is_zh { "数据模型 (KEY MODEL)" } else { "Key Model" },
                    designer_select_box(
                        SharedString::from("td-doris-mdl-sel"),
                        px(220.),
                        doris_model,
                        "DUPLICATE KEY",
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionDorisKeyModel,
                                event.position,
                                px(220.),
                                doris_mdl_opts.clone(),
                                doris_mdl_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh { "Key 列 (逗号分隔)" } else { "Key Columns" },
                    div()
                        .w(px(360.))
                        .child(Input::new(&doris_key_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "DISTRIBUTED BY HASH",
                    div()
                        .w(px(360.))
                        .child(Input::new(&doris_dist_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "BUCKETS",
                    div()
                        .w(px(140.))
                        .child(Input::new(&doris_bkt_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "replication_num",
                    div()
                        .w(px(140.))
                        .child(Input::new(&doris_rep_in).small())
                        .into_any_element(),
                    cx,
                ))
            })
            // PostgreSQL Options
            .when(kind == DatabaseKind::PostgreSql, |el| {
                el.child(option_row(
                    "UNLOGGED TABLE",
                    flag_toggle_pill(
                        "td-pg-unlogged",
                        if is_zh {
                            "启用 UNLOGGED（不写 WAL）"
                        } else {
                            "Enable UNLOGGED"
                        },
                        pg_unlogged,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(d) = this
                                .tab_by_id_mut(tab_id)
                                .and_then(|t| t.designer.as_mut())
                            {
                                d.options.pg_unlogged = !d.options.pg_unlogged;
                                cx.notify();
                            }
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
            })
            .into_any_element()
    }

    fn render_designer_sql_preview_pane(
        &mut self,
        ddl_preview: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let ddl_for_copy = ddl_preview.clone();
        div()
            .flex_1()
            .min_h_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(if is_zh {
                                "实时生成的 DDL 语句（点击「保存」将直接执行以下语句）"
                            } else {
                                "Live generated DDL (clicking Save executes the following statements)"
                            }),
                    )
                    .child(
                        Button::new("td-copy-ddl-btn")
                            .xsmall()
                            .outline()
                            .label(if is_zh { "复制 SQL" } else { "Copy SQL" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    ddl_for_copy.clone(),
                                ));
                                this.workspace.status_message =
                                    Some(this.workspace.locale.status_copied().into());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("td-sql-preview-full-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .text_sm()
                    .text_color(cx.theme().foreground)
                    .child(ddl_preview),
            )
            .into_any_element()
    }

    // --- Table Designer Mutations ---

    pub(crate) fn designer_add_field(
        &mut self,
        tab_id: u64,
        insert_above: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next_idx = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.designer.as_ref())
            .map(|d| d.columns.len() + 1)
            .unwrap_or(1);
        let row = DesignerColumnRow::new(
            &format!("col_{next_idx}"),
            "VARCHAR",
            "255",
            "",
            true,
            false,
            false,
            "",
            "",
            window,
            cx,
        );
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            if insert_above && d.selected_field_idx <= d.columns.len() {
                let pos = d.selected_field_idx;
                d.columns.insert(pos, row);
            } else {
                d.columns.push(row);
                d.selected_field_idx = d.columns.len().saturating_sub(1);
            }
            cx.notify();
        }
    }

    pub(crate) fn designer_delete_selected_field(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
            && d.columns.len() > 1
            && d.selected_field_idx < d.columns.len()
        {
            d.columns.remove(d.selected_field_idx);
            d.selected_field_idx = d.selected_field_idx.min(d.columns.len().saturating_sub(1));
            cx.notify();
        }
    }

    pub(crate) fn designer_move_field(
        &mut self,
        tab_id: u64,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            let cur = d.selected_field_idx;
            let target = cur as isize + delta;
            if target >= 0 && (target as usize) < d.columns.len() {
                d.columns.swap(cur, target as usize);
                d.selected_field_idx = target as usize;
                cx.notify();
            }
        }
    }

    pub(crate) fn designer_add_index(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next_num = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.designer.as_ref())
            .map(|d| d.indexes.len() + 1)
            .unwrap_or(1);
        let row = DesignerIndexRow::new(next_num, window, cx);
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            d.indexes.push(row);
            d.selected_index_idx = d.indexes.len().saturating_sub(1);
            cx.notify();
        }
    }

    pub(crate) fn designer_add_fk(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (next_num, db) = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.designer.as_ref())
            .map(|d| (d.foreign_keys.len() + 1, d.database.clone()))
            .unwrap_or((1, String::new()));
        let row = DesignerFkRow::new(next_num, &db, window, cx);
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            d.foreign_keys.push(row);
            d.selected_fk_idx = d.foreign_keys.len().saturating_sub(1);
            cx.notify();
        }
    }
}

fn designer_checkbox(
    id: SharedString,
    checked: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(20.))
        .h(px(20.))
        .rounded(px(4.))
        .border_1()
        .border_color(if checked {
            cx.theme().blue
        } else {
            cx.theme().border
        })
        .bg(if checked {
            cx.theme().blue.opacity(0.15)
        } else {
            gpui_kit::transparent_black()
        })
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(cx.theme().blue)
        .on_click(on_click)
        .child(if checked { "✓" } else { "" })
}

fn designer_select_box(
    id: SharedString,
    width: Pixels,
    value: String,
    placeholder: &str,
    cx: &App,
    on_mouse_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let is_empty = value.trim().is_empty();
    let display = if is_empty {
        placeholder.to_string()
    } else {
        value
    };
    div()
        .id(id)
        .w(width)
        .h(px(28.))
        .px_2()
        .rounded(px(6.))
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .hover(|s| s.border_color(cx.theme().blue.opacity(0.7)))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_1()
        .on_mouse_down(MouseButton::Left, on_mouse_down)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .text_color(if is_empty {
                    cx.theme().muted_foreground
                } else {
                    cx.theme().foreground
                })
                .child(display),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("▾"),
        )
}

fn designer_subtab_pill(
    id: &'static str,
    label: String,
    active: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_t(px(5.))
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(if active {
            cx.theme().border
        } else {
            gpui_kit::transparent_black()
        })
        .bg(if active {
            cx.theme().background
        } else {
            gpui_kit::transparent_black()
        })
        .hover(|s| if active { s } else { s.bg(cx.theme().accent) })
        .cursor_pointer()
        .text_xs()
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        })
        .on_click(on_click)
        .child(label)
}

fn flag_toggle_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded(px(4.))
        .border_1()
        .border_color(if active {
            cx.theme().blue
        } else {
            cx.theme().border
        })
        .bg(if active {
            cx.theme().blue.opacity(0.14)
        } else {
            cx.theme().background
        })
        .cursor_pointer()
        .text_xs()
        .text_color(if active {
            cx.theme().blue
        } else {
            cx.theme().muted_foreground
        })
        .on_click(on_click)
        .child(format!("{} {label}", if active { "✓" } else { "○" }))
}

fn option_row(label: &'static str, control: AnyElement, cx: &App) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(190.))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(control)
}
