use dbm_core::SqlRisk;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::ui::app_view::DbmApp;

/// Pending destructive SQL waiting for explicit user confirmation.
#[derive(Clone)]
pub struct DangerousSqlPrompt {
    pub sql: String,
    pub risk: SqlRisk,
    pub page: usize,
    pub page_size: usize,
    pub tab_id: u64,
    pub override_db: Option<String>,
    pub multi_statements: Option<Vec<String>>,
    pub refresh_sidebar_after: Option<(String, Option<String>)>,
}

/// Reusable single-input prompt modal (Create Database, Rename Table, Duplicate Table).
#[derive(Clone)]
pub enum SimplePromptKind {
    CreateDatabase {
        conn_id: String,
    },
    RenameTable {
        conn_id: String,
        database: String,
        old_table: String,
    },
    DuplicateTable {
        conn_id: String,
        database: String,
        source_table: String,
        with_data: bool,
    },
}

pub struct SimplePromptState {
    pub kind: SimplePromptKind,
    pub title: String,
    pub field_label: String,
    pub input: Entity<InputState>,
}


/// Full-screen-style modal for inspecting & editing long text or JSON cells.
pub struct CellViewerModalState {
    pub column_name: String,
    pub row_idx: usize,
    pub col_idx: usize,
    pub editor: Entity<EditorState>,
    pub validation_msg: Option<Result<String, String>>,
}

impl DbmApp {
    pub(crate) fn render_dangerous_sql_modal(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.dangerous_sql_prompt.clone()?;
        let locale = self.workspace.locale;
        let reason = match (&prompt.risk, locale) {
            (SqlRisk::DropStatement { target }, Locale::ZhCn) => {
                format!("检测到高危 DROP {target} 操作，执行后数据与结构不可恢复。")
            }
            (SqlRisk::DropStatement { target }, Locale::EnUs) => {
                format!("Detected destructive DROP {target} statement. This cannot be undone.")
            }
            (SqlRisk::TruncateStatement, Locale::ZhCn) => {
                "检测到 TRUNCATE 清空表操作，将立即清空整张表数据。".to_string()
            }
            (SqlRisk::TruncateStatement, Locale::EnUs) => {
                "Detected TRUNCATE TABLE statement, which immediately wipes all rows.".to_string()
            }
            (SqlRisk::UpdateWithoutWhere, Locale::ZhCn) => {
                "检测到无 WHERE 条件的 UPDATE 语句，将会更新整张表的所有行！".to_string()
            }
            (SqlRisk::UpdateWithoutWhere, Locale::EnUs) => {
                "Detected UPDATE without a WHERE clause — this will overwrite every row!".to_string()
            }
            (SqlRisk::DeleteWithoutWhere, Locale::ZhCn) => {
                "检测到无 WHERE 条件的 DELETE 语句，将会删除整张表的所有行！".to_string()
            }
            (SqlRisk::DeleteWithoutWhere, Locale::EnUs) => {
                "Detected DELETE without a WHERE clause — this will delete every row!".to_string()
            }
            (SqlRisk::RedisFlush, Locale::ZhCn) => {
                "检测到 Redis FLUSHDB / FLUSHALL 命令，将清空整个缓存库！".to_string()
            }
            (SqlRisk::RedisFlush, Locale::EnUs) => {
                "Detected Redis FLUSHDB / FLUSHALL — this will wipe the entire database!".to_string()
            }
            _ => "检测到高危 SQL 操作，请确认后执行。".to_string(),
        };

        let preview: String = prompt.sql.chars().take(600).collect();

        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(0., 0., 0., 0.5))
                .child(
                    div()
                        .w(px(520.))
                        .p_5()
                        .rounded(px(10.))
                        .bg(cx.theme().background)
                        .border_1()
                        .border_color(cx.theme().red.opacity(0.65))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().red)
                                .child(format!("⚠ {}", locale.danger_modal_title())),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().foreground)
                                .child(reason),
                        )
                        .child(
                            div()
                                .id("danger-sql-preview-scroll")
                                .max_h(px(180.))
                                .overflow_y_scroll()
                                .p_2p5()
                                .rounded(px(6.))
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child(preview),
                        )
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("cancel-danger-sql")
                                        .small()
                                        .ghost()
                                        .label(locale.cancel_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.dangerous_sql_prompt = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("confirm-danger-sql")
                                        .small()
                                        .danger()
                                        .label(locale.danger_confirm_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.confirm_dangerous_sql(window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn render_simple_prompt_modal(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.simple_prompt.as_ref()?;
        let locale = self.workspace.locale;
        let title = prompt.title.clone();
        let field_label = prompt.field_label.clone();
        let input = prompt.input.clone();

        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(0., 0., 0., 0.45))
                .child(
                    div()
                        .w(px(440.))
                        .p_5()
                        .rounded(px(10.))
                        .bg(cx.theme().background)
                        .border_1()
                        .border_color(cx.theme().border)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(title),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(field_label),
                                )
                                .child(Input::new(&input).small()),
                        )
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("cancel-simple-prompt")
                                        .small()
                                        .ghost()
                                        .label(locale.cancel_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.simple_prompt = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("confirm-simple-prompt")
                                        .small()
                                        .primary()
                                        .label(locale.save_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.submit_simple_prompt(window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }


    pub(crate) fn render_cell_viewer_modal(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.cell_viewer_modal.as_ref()?;
        let locale = self.workspace.locale;
        let title = locale.cell_viewer_title(&modal.column_name);
        let editor = modal.editor.clone();
        let validation = modal.validation_msg.clone();

        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(0., 0., 0., 0.45))
                .child(
                    div()
                        .w(px(680.))
                        .h(px(520.))
                        .p_5()
                        .rounded(px(10.))
                        .bg(cx.theme().background)
                        .border_1()
                        .border_color(cx.theme().border)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_1()
                                        .child(
                                            Button::new("cell-viewer-pretty-json")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.format_json_btn())
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.format_cell_viewer_json(true, window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("cell-viewer-minify-json")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.minify_json_btn())
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.format_cell_viewer_json(false, window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("cell-viewer-copy")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.copy_cell_btn())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(m) = this.cell_viewer_modal.as_ref() {
                                                        let text = m.editor.read(cx).value().to_string();
                                                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                                                        this.workspace.status_message = Some(
                                                            this.workspace.locale.status_copied().into(),
                                                        );
                                                        cx.notify();
                                                    }
                                                })),
                                        )
                                        .child(
                                            Button::new("cell-viewer-close")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.close_btn())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.cell_viewer_modal = None;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .when_some(validation, |el, res| {
                            let (color, msg) = match res {
                                Ok(ok) => (cx.theme().green, ok),
                                Err(err) => (cx.theme().red, err),
                            };
                            el.child(
                                div()
                                    .px_2p5()
                                    .py_1()
                                    .rounded(px(5.))
                                    .bg(color.opacity(0.12))
                                    .text_xs()
                                    .text_color(color)
                                    .child(msg),
                            )
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(Editor::new(&editor).h_full().w_full().bordered(false)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("cell-viewer-stage")
                                        .small()
                                        .label(locale.stage_edit_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save_cell_viewer_modal(false, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("cell-viewer-apply")
                                        .small()
                                        .primary()
                                        .label(locale.apply_update_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save_cell_viewer_modal(true, window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
