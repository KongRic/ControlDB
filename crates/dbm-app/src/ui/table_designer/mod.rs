use dbm_core::{
    DatabaseKind, TableColumnDef, TableDesignSpec, TableForeignKeyDef, TableIndexDef,
    TableOptionsDef, diff_table_specs_ddl,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::resizable::{resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ui::app_view::DbmApp;

mod dropdown;
mod fields_pane;
mod indexes_fks_pane;
mod options_pane;
mod workspace;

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
            Icon::new(IconName::ChevronDown)
                .size(px(12.))
                .text_color(cx.theme().muted_foreground),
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
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label_str: SharedString = label.into();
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
        .child(format!("{} {}", if active { "✓" } else { "○" }, label_str))
}

fn option_row(
    label: impl Into<SharedString>,
    control: AnyElement,
    cx: &App,
) -> impl IntoElement {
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
                .child(label.into()),
        )
        .child(control)
}
