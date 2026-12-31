use dbm_core::SqlRisk;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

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
    RenameTab {
        tab_id: u64,
    },
}

pub struct SimplePromptState {
    pub kind: SimplePromptKind,
    pub title: String,
    pub field_label: String,
    pub input: Entity<InputState>,
}


/// Pre-execution parameter input modal for parameterized SQL (`:param` / `${var}`).
pub struct SqlParamPromptState {
    pub sql: String,
    pub tab_id: u64,
    pub allow_multi: bool,
    pub params: Vec<(String, Entity<InputState>)>,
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
        let is_rtl = locale.is_rtl();
        let reason = match &prompt.risk {
            SqlRisk::DropStatement { target } => {
                locale.tf("risk_drop_statement", &[("target", target)])
            }
            SqlRisk::TruncateStatement => locale.t("risk_truncate_statement"),
            SqlRisk::UpdateWithoutWhere => locale.t("risk_update_no_where"),
            SqlRisk::DeleteWithoutWhere => locale.t("risk_delete_no_where"),
            SqlRisk::RedisFlush => locale.t("risk_redis_flush"),
            SqlRisk::WriteOnReadOnly { verb } => {
                format!("该语句涉及写入、删除或结构变更（{verb}），请确认后再授权执行。")
            }
            SqlRisk::Safe => String::new(),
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
                                .when(is_rtl, |el| el.flex_row_reverse())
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
                                .when(is_rtl, |el| el.text_right())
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

    pub(crate) fn render_sql_param_modal(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.sql_param_prompt.as_ref()?;
        let locale = self.workspace.locale;
        let is_rtl = locale.is_rtl();
        let fields = prompt.params.clone();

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
                        .w(px(480.))
                        .max_h(px(560.))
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
                                .when(is_rtl, |el| el.text_right())
                                .text_color(cx.theme().foreground)
                                .child(locale.t("param_modal_title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .when(is_rtl, |el| el.text_right())
                                .text_color(cx.theme().muted_foreground)
                                .child(locale.t("param_modal_hint")),
                        )
                        .child(
                            div()
                                .id("sql-param-fields-scroll")
                                .flex_1()
                                .min_h(px(60.))
                                .max_h(px(340.))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(fields.into_iter().map(|(name, input)| {
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .when(is_rtl, |el| el.text_right())
                                                .text_color(cx.theme().foreground)
                                                .child(format!(":{name}")),
                                        )
                                        .child(Input::new(&input).small())
                                })),
                        )
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .when(is_rtl, |el| el.flex_row_reverse())
                                .when(!is_rtl, |el| el.flex_row())
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("cancel-sql-param")
                                        .small()
                                        .ghost()
                                        .label(locale.cancel_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.sql_param_prompt = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("confirm-sql-param")
                                        .small()
                                        .primary()
                                        .label(locale.t("param_modal_run"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.submit_sql_param_prompt(window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
