use dbm_core::{
    DatabaseKind, ExplainWarningKind, analyze_explain_result, compute_column_stats,
    parse_sql_error_line,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::resizable::{resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::table::DataTable;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::services::{COMPLETION_VISIBLE_ROWS, CompletionKind};
use crate::state::QueryExecutionState;
use crate::ui::app_view::{DbmApp, TabKind};

fn format_stat_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl DbmApp {
    pub(crate) fn render_sql_workspace(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let locale = self.workspace.locale;
        let active_tab_id = self.active_tab_id;
        let is_designer_tab = self.active_tab().is_some_and(|t| t.designer.is_some());
        let tabs_meta: Vec<(u64, String, u8)> = self
            .tabs
            .iter()
            .map(|t| {
                let badge_kind = match t.kind {
                    TabKind::Query => 0,
                    TabKind::Table { .. } => 1,
                    TabKind::Designer { .. } => 2,
                };
                (t.id, t.title.clone(), badge_kind)
            })
            .collect();

        let (
            is_running,
            running_elapsed_s,
            has_tabular_result,
            is_writable_table_tab,
            staged_count,
            active_editor,
            pagination,
            tab_status,
        ) = if let Some(tab) = self.active_tab() {
            let running = matches!(tab.query_state, QueryExecutionState::Running);
            let elapsed_s = if running {
                tab.query_started_at
                    .map(|t| t.elapsed().as_secs_f32())
            } else {
                None
            };
            let tabular = matches!(
                &tab.query_state,
                QueryExecutionState::Success(res) if res.is_tabular()
            );
            let writable_table = match &tab.kind {
                TabKind::Table { conn_id, .. } => self
                    .workspace
                    .connection_by_id(conn_id)
                    .map(|c| !matches!(c.kind, DatabaseKind::Redis | DatabaseKind::Access))
                    .unwrap_or(false),
                TabKind::Query | TabKind::Designer { .. } => false,
            };
            (
                running,
                elapsed_s,
                tabular,
                writable_table,
                tab.staged_sql.len(),
                Some(self.sql_editor.clone()),
                tab.pagination.as_ref().filter(|p| p.enabled).cloned(),
                tab.status_message.clone(),
            )
        } else {
            (false, None, false, false, 0, None, None, None)
        };

        let active_conn_id = self.active_tab_connection_id();
        let active_conn = active_conn_id
            .as_deref()
            .and_then(|id| self.workspace.connection_by_id(id));
        let active_conn_icon = active_conn.map(|c| self.engine_icons.for_kind(c.kind));
        let active_conn_ro = active_conn.map(|c| c.read_only).unwrap_or(false);
        let active_conn_env = active_conn.and_then(|c| c.env_tag.clone());
        let active_supports_explain = active_conn
            .map(|c| c.kind.supports_ddl())
            .unwrap_or(false);
        let active_conn_label = active_conn
            .map(|c| format!("{} ({})", c.name, c.endpoint_label()))
            .unwrap_or_else(|| locale.no_connection_selected().to_string());
        let active_db_label = self
            .active_tab_database()
            .unwrap_or_else(|| locale.no_database_selected().to_string());

        let completion_popup = self.render_completion_popup(cx);

        let gutter_run_btn = if !is_running && active_conn_id.is_some() {
            active_editor.as_ref().and_then(|ed| {
                let state = ed.read(cx);
                let sql_val = state.value();
                let sql: &str = &sql_val;
                if sql.trim().is_empty() {
                    return None;
                }
                let sel = state.selected_range();
                let (lo, hi) = if sel.start <= sel.end {
                    (sel.start, sel.end)
                } else {
                    (sel.end, sel.start)
                };
                let lo = lo.min(sql.len());
                let hi = hi.min(sql.len());
                if !sql.is_char_boundary(lo) || !sql.is_char_boundary(hi) {
                    return None;
                }

                let has_selection = lo != hi
                    && sql
                        .get(lo..hi)
                        .is_some_and(|s| !s.trim().is_empty());

                let has_line_content = if has_selection {
                    true
                } else {
                    let line_start = sql[..lo].rfind('\n').map(|i| i + 1).unwrap_or(0);
                    let line_end = sql[lo..].find('\n').map(|i| lo + i).unwrap_or(sql.len());
                    sql.get(line_start..line_end)
                        .is_some_and(|s| !s.trim().is_empty())
                };
                if !has_line_content {
                    return None;
                }

                let line_idx = sql[..lo].bytes().filter(|&b| b == b'\n').count();
                let font_px: f32 = cx.theme().mono_font_size.into();
                let line_height = (font_px * 1.43).round();
                let top_px = 17.5 + (line_idx as f32) * line_height;

                Some(
                    div()
                        .id("editor-gutter-run-btn")
                        .absolute()
                        .left(px(11.))
                        .top(px(top_px))
                        .w(px(18.))
                        .h(px(line_height))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(cx.theme().green.opacity(0.14)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                if has_selection {
                                    this.run_editor_sql(window, cx);
                                } else {
                                    this.run_current_statement(window, cx);
                                }
                            }),
                        )
                        .child(
                            img(self.play_icon.clone())
                                .w(px(11.))
                                .h(px(11.)),
                        ),
                )
            })
        } else {
            None
        };

        let editor_add_to_ai_btn = if self.settings.ai.enabled {
            active_editor.as_ref().and_then(|ed| {
                let state = ed.read(cx);
                let sql_val = state.value();
                let sql: &str = &sql_val;
                let sel = state.selected_range();
                let (lo, hi) = if sel.start <= sel.end {
                    (sel.start.min(sql.len()), sel.end.min(sql.len()))
                } else {
                    (sel.end.min(sql.len()), sel.start.min(sql.len()))
                };
                if lo >= hi
                    || !sql.is_char_boundary(lo)
                    || !sql.is_char_boundary(hi)
                    || sql[lo..hi].trim().is_empty()
                {
                    return None;
                }
                let start_line = sql[..lo].bytes().filter(|&b| b == b'\n').count() + 1;
                let end_line = sql[..hi].bytes().filter(|&b| b == b'\n').count() + 1;
                let range_label = if start_line == end_line {
                    format!("L{start_line}")
                } else {
                    format!("L{start_line}-{end_line}")
                };
                Some(
                    div()
                        .id("editor-add-to-ai-btn")
                        .absolute()
                        .top(px(14.))
                        .right(px(18.))
                        .px_2p5()
                        .py_1()
                        .rounded(px(99.))
                        .border_1()
                        .border_color(cx.theme().blue.opacity(0.45))
                        .bg(cx.theme().background)
                        .shadow_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(cx.theme().blue.opacity(0.1)))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.attach_editor_selection_to_ai(window, cx);
                            }),
                        )
                        .child(
                            div()
                                .w(px(6.))
                                .h(px(6.))
                                .rounded(px(99.))
                                .bg(cx.theme().blue),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground)
                                .whitespace_nowrap()
                                .child(format!("添加到对话 · {range_label}")),
                        ),
                )
            })
        } else {
            None
        };

        let editor_pane = div()
            .relative()
            .size_full()
            .min_h_0()
            .min_w_0()
            .p_2()
            .overflow_hidden()
            .children(
                active_editor
                    .as_ref()
                    .map(|ed| Editor::new(ed).size_full().bordered(true)),
            )
            .children(gutter_run_btn)
            .children(editor_add_to_ai_btn);

        let result_pane = div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.render_result_panel(window, cx));

        let status_text = tab_status
            .or_else(|| self.workspace.status_message.clone())
            .unwrap_or_else(|| locale.status_ready_short().to_string());

        let has_bg = self.bg_image.is_some();
        let ws_bg = if has_bg {
            gpui_kit::transparent_black()
        } else {
            cx.theme().background
        };

        div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(ws_bg)
            // Navicat-style Multi-Tab Bar
            .child(
                div()
                    .px_2()
                    .pt_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .when(!self.sidebar_visible, |el| {
                        el.child(
                            div()
                                .pb_1()
                                .flex_shrink_0()
                                .child(
                                    Button::new("expand-sidebar-btn")
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::ChevronRight)
                                        .tooltip("展开侧边栏")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_sidebar(cx);
                                        })),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("workspace-tab-strip")
                            .flex_1()
                            .min_w_0()
                            .overflow_x_scroll()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .children(tabs_meta.into_iter().map(|(tid, title, badge_kind)| {
                                let is_active = tid == active_tab_id;
                                div()
                                    .id(SharedString::from(format!("ws-tab-{tid}")))
                                    .px_2p5()
                                    .py_1()
                                    .rounded_t(px(6.))
                                    .border_t_1()
                                    .border_l_1()
                                    .border_r_1()
                                    .border_color(if is_active {
                                        cx.theme().border
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .bg(if is_active {
                                        cx.theme().background
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .hover(|s| {
                                        if is_active {
                                            s
                                        } else {
                                            s.bg(cx.theme().accent)
                                        }
                                    })
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_tab(tid, window, cx);
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.open_tab_context_menu(tid, event.position, cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .rounded(px(2.))
                                            .bg(match badge_kind {
                                                1 => cx.theme().green,
                                                2 => cx.theme().yellow,
                                                _ => cx.theme().blue,
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if is_active {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if is_active {
                                                cx.theme().foreground
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .whitespace_nowrap()
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("ws-tab-close-{tid}")))
                                            .ml_1()
                                            .px_1()
                                            .rounded(px(3.))
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .hover(|s| {
                                                s.bg(cx.theme().accent)
                                                    .text_color(cx.theme().foreground)
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.close_tab(tid, window, cx);
                                            }))
                                            .child("×"),
                                    )
                            }))
                            .child(
                                Button::new("new-query-tab-btn")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Plus)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.new_query_tab(window, cx);
                                    })),
                            ),
                    )
                    .when(self.settings.ai.enabled, |el| {
                        let ai_open = self.ai.visible;
                        el.child(
                            div()
                                .pb_1()
                                .child(
                                    Button::new("toggle-ai-sidebar-btn")
                                        .xsmall()
                                        .when(ai_open, |b| b.outline())
                                        .when(!ai_open, |b| b.ghost())
                                        .label(locale.t("ai_sidebar_toggle"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_ai_assistant(window, cx);
                                        })),
                                ),
                        )
                    })
            )
            // Colored environment indicator bar for active prod / staging / dev connection
            .when_some(active_conn_env.clone(), |el, env| {
                let bar_color = match env.as_str() {
                    "prod" => cx.theme().red,
                    "staging" => cx.theme().yellow,
                    _ => cx.theme().green,
                };
                el.child(div().w_full().h(px(2.5)).bg(bar_color))
            })
            .when(is_designer_tab, |el| {
                el.child(self.render_table_designer_workspace(cx))
            })
            // Minimal Contextual Action Bar (secondary actions live in the Top Menu Bar)
            .when(!is_designer_tab, |el| {
                el.child(
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new("run-sql-btn")
                                    .small()
                                    .primary()
                                    .when(is_running, |b| b.w(px(124.)))
                                    .label(if is_running {
                                        if let Some(secs) = running_elapsed_s {
                                            format!("{} {:.1}s", locale.running_btn().trim_end_matches("..."), secs)
                                        } else {
                                            locale.running_btn().to_string()
                                        }
                                    } else {
                                        locale.run_sql_btn().to_string()
                                    })
                                    .loading(is_running)
                                    .disabled(is_running || active_conn_id.is_none())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_editor_sql(window, cx);
                                    })),
                            )
                            .when(is_running, |el| {
                                el.child(
                                    div()
                                        .id("stop-sql-btn")
                                        .h(px(28.))
                                        .px_2p5()
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(cx.theme().background)
                                        .hover(|s| s.bg(cx.theme().accent))
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_active_query(cx);
                                        }))
                                        .child(
                                            div()
                                                .w(px(12.))
                                                .h(px(12.))
                                                .rounded(px(2.))
                                                .bg(cx.theme().red),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(cx.theme().foreground)
                                                .child(locale.stop_sql_btn()),
                                        ),
                                )
                            })
                            .when(!is_running && active_conn_id.is_some(), |el| {
                                el.child(
                                    Button::new("run-current-sql-btn")
                                        .small()
                                        .outline()
                                        .label(locale.run_current_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.run_current_statement(window, cx);
                                        })),
                                )
                                .when(active_supports_explain, |el| {
                                    el.child(
                                        Button::new("explain-sql-btn")
                                            .small()
                                            .outline()
                                            .label(locale.explain_btn())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.run_explain_sql(false, window, cx);
                                            })),
                                    )
                                })
                            })
                            .when(is_writable_table_tab, |el| {
                                el.child(
                                    Button::new("insert-row-btn")
                                        .small()
                                        .outline()
                                        .label(locale.insert_row_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_inline_add_row(window, cx);
                                        })),
                                )
                            })
                            .when(staged_count > 0, |el| {
                                el.child(
                                    Button::new("apply-staged-btn")
                                        .small()
                                        .primary()
                                        .label(locale.apply_staged_btn(staged_count))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.apply_staged_changes(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("discard-staged-btn")
                                        .small()
                                        .ghost()
                                        .label(locale.discard_staged_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.discard_staged_changes(cx);
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .when_some(active_conn_env, |el, env| {
                                let (label, color) = match env.as_str() {
                                    "prod" => ("PROD", cx.theme().red),
                                    "staging" => ("STAGING", cx.theme().yellow),
                                    _ => ("DEV", cx.theme().green),
                                };
                                el.child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .bg(color.opacity(0.16))
                                        .border_1()
                                        .border_color(color.opacity(0.5))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color)
                                        .child(label),
                                )
                            })
                            .when(active_conn_ro, |el| {
                                el.child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .bg(cx.theme().red.opacity(0.12))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().red)
                                        .child("🔒 RO"),
                                )
                            })
                            .child(
                                div()
                                    .id("ws-switch-conn-pill")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(cx.theme().secondary)
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                            this.open_toolbar_connection_dropdown(
                                                event.position,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .rounded_full()
                                            .bg(if active_conn_id.is_some() {
                                                cx.theme().green
                                            } else {
                                                cx.theme().muted_foreground
                                            }),
                                    )
                                    .children(active_conn_icon.map(|icon| {
                                        img(icon).w(px(14.)).h(px(14.)).rounded(px(2.))
                                    }))
                                    .child(active_conn_label)
                                    .child(
                                        Icon::new(IconName::ChevronDown)
                                            .size(px(12.))
                                            .text_color(cx.theme().muted_foreground),
                                    ),
                            )
                            .child(
                                div()
                                    .id("ws-switch-db-pill")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(cx.theme().secondary)
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                            this.open_toolbar_database_dropdown(
                                                event.position,
                                                window,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(active_db_label)
                                    .child(
                                        Icon::new(IconName::ChevronDown)
                                            .size(px(12.))
                                            .text_color(cx.theme().muted_foreground),
                                    ),
                            ),
                    ),
            )
            // Toggleable Find & Replace bar (⌘F)
            .when(self.find_replace_visible, |el| {
                el.child(
                    div()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(div().w(px(200.)).child(Input::new(&self.find_input).small()))
                        .child(div().w(px(200.)).child(Input::new(&self.replace_input).small()))
                        .child(
                            Button::new("replace-all-btn")
                                .xsmall()
                                .outline()
                                .label(locale.replace_all_btn())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.replace_all_in_editor(window, cx);
                                })),
                        )
                        .child(
                            Button::new("close-find-replace-btn")
                                .xsmall()
                                .ghost()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.find_replace_visible = false;
                                    cx.notify();
                                })),
                        ),
                )
            })
            // Server-side WHERE / ORDER BY bar for SQL Table tabs
            .when(is_writable_table_tab, |el| {
                let order_dir = if self.table_order_desc { "DESC" } else { "ASC" };
                el.child(
                    div()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child("WHERE"),
                        )
                        .child(div().flex_1().min_w(px(160.)).child(Input::new(&self.table_where_input).small()))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child("ORDER BY"),
                        )
                        .child(div().w(px(140.)).child(Input::new(&self.table_order_input).small()))
                        .child(
                            Button::new("toggle-order-dir-btn")
                                .xsmall()
                                .outline()
                                .label(order_dir)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.table_order_desc = !this.table_order_desc;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("apply-table-filter-btn")
                                .xsmall()
                                .primary()
                                .label(locale.apply_filter_btn())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.apply_table_server_filter(window, cx);
                                })),
                        )
                        .child(
                            Button::new("reset-table-filter-btn")
                                .xsmall()
                                .ghost()
                                .label(locale.reset_filter_btn())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.reset_table_server_filter(window, cx);
                                })),
                        ),
                )
            })
            // Resizable vertical split (or full-height editor when result panel is hidden) + autocomplete popup
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .child(if self.result_panel_visible {
                        v_resizable("dbm-sql-result-split")
                            .child(
                                resizable_panel()
                                    .size(px(220.))
                                    .size_range(px(80.)..px(900.))
                                    .child(editor_pane),
                            )
                            .child(
                                resizable_panel()
                                    .size_range(px(100.)..Pixels::MAX)
                                    .child(result_pane),
                            )
                            .into_any_element()
                    } else {
                        editor_pane.into_any_element()
                    })
                    .children(completion_popup),
            )
            // Unified compact bottom Status + Export CSV + Pagination Bar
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
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .whitespace_nowrap()
                            .child(status_text),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .when(has_tabular_result, |el| {
                                el.child(
                                    Button::new("export-csv-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.export_csv_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.export_active_csv(cx);
                                        })),
                                )
                                .child(
                                    Button::new("export-json-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.export_json_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.export_active_json(cx);
                                        })),
                                )
                                .child(
                                    Button::new("export-sql-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.export_sql_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.export_active_sql_inserts(cx);
                                        })),
                                )
                                .child(
                                    Button::new("export-xlsx-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.export_xlsx_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.export_active_xlsx(cx);
                                        })),
                                )
                            })
                            .children(pagination.map(|p| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        Button::new("prev-page-btn")
                                            .xsmall()
                                            .outline()
                                            .label(locale.prev_page_btn())
                                            .disabled(is_running || p.page <= 1)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.go_prev_page(window, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .px_1()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(locale.page_indicator_short(p.page)),
                                    )
                                    .child(
                                        Button::new("next-page-btn")
                                            .xsmall()
                                            .outline()
                                            .label(locale.next_page_btn())
                                            .disabled(is_running || !p.has_next_page)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.go_next_page(window, cx);
                                            })),
                                    )
                            })),
                    ),
            )
            })
    }

    /// Navicat-style floating vertical autocomplete popup anchored directly under the caret.
    fn render_completion_popup(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let matched = self.workspace.completions.as_ref()?.clone();
        if matched.items.is_empty() {
            return None;
        }

        let font_px: f32 = cx.theme().mono_font_size.into();
        let line_height = font_px * 1.5;
        let char_width = font_px * 0.62;

        // Editor outer padding (8px) + line-number gutter (~52px) + caret column offset
        let left_px = (60.0 + (matched.caret_col as f32) * char_width).min(560.0);
        // Editor outer padding (8px) + inner top padding (8px) + (line + 1) * line_height
        let top_px = (18.0 + ((matched.caret_line + 1) as f32) * line_height).min(380.0);

        let selected_index = matched.selected_index;
        let scroll_offset = matched.scroll_offset;
        let total_items = matched.items.len();
        let footer = (total_items > COMPLETION_VISIBLE_ROWS).then(|| {
            div()
                .px_2p5()
                .py_0p5()
                .border_t_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .flex()
                .flex_row()
                .justify_end()
                .child(format!("{} / {}", selected_index + 1, total_items))
        });

        let popup = div()
            .id("sql-completion-popup")
            .absolute()
            .left(px(left_px))
            .top(px(top_px))
            .w(px(320.))
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if this.workspace.completions.take().is_some() {
                    cx.notify();
                }
            }))
            .children(
                matched
                    .items
                    .into_iter()
                    .enumerate()
                    .skip(scroll_offset)
                    .take(COMPLETION_VISIBLE_ROWS)
                    .map(|(idx, item)| {
                        let is_selected = idx == selected_index;
                        let badge_color = match item.kind {
                            CompletionKind::Keyword => cx.theme().blue,
                            CompletionKind::Database => cx.theme().magenta,
                            CompletionKind::Table => cx.theme().green,
                            CompletionKind::Column => cx.theme().yellow,
                            CompletionKind::Key => cx.theme().red,
                        };

                        div()
                            .id(SharedString::from(format!("sql-comp-{idx}")))
                            .mx_1()
                            .px_2()
                            .py_1()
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
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_completion(idx, window, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(badge_color),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().foreground)
                                            .whitespace_nowrap()
                                            .child(item.label),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .whitespace_nowrap()
                                    .child(item.detail),
                            )
                    }),
            )
            .children(footer)
            .into_any_element();

        Some(popup)
    }

    fn render_result_panel(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return div().flex_1().into_any_element();
        };

        let active_tab_id = tab.id;
        let result_sets_len = tab.result_sets.len();
        let active_result_index = tab.active_result_index;
        let ai_enabled = self.settings.ai.enabled;

        match &tab.query_state {
            QueryExecutionState::Idle => div()
                .flex_1()
                .w_full()
                .min_h_0()
                .min_w_0()
                .px_6()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(560.))
                        .min_w_0()
                        .text_sm()
                        .text_center()
                        .text_color(cx.theme().muted_foreground)
                        .child(locale.idle_hint()),
                )
                .into_any_element(),

            QueryExecutionState::Running => div()
                .flex_1()
                .w_full()
                .min_h_0()
                .min_w_0()
                .px_6()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(560.))
                        .min_w_0()
                        .text_sm()
                        .text_center()
                        .text_color(cx.theme().muted_foreground)
                        .child(locale.executing_hint()),
                )
                .into_any_element(),

            QueryExecutionState::Error(err) => {
                use std::hash::{Hash as _, Hasher as _};
                let err_owned = err.clone();
                let error_line = parse_sql_error_line(&err_owned);
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                err_owned.hash(&mut hasher);
                let err_key = format!("sql-err-{active_tab_id}-{:x}", hasher.finish());
                let mut err_sel_order: usize = 0;
                let err_text_el = self.selectable_text_el(
                    err_key,
                    err_owned,
                    &mut err_sel_order,
                    window,
                    cx,
                );
                div()
                    .id("sql-error-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .px_3()
                    .py_2p5()
                    .overflow_y_scroll()
                    .bg(cx.theme().background)
                    .text_xs()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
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
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(cx.theme().red),
                                    )
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().foreground)
                                            .child(locale.t("sql_exec_error_badge")),
                                    )
                                    .when_some(error_line, |el, line_no| {
                                        let line_s = line_no.to_string();
                                        el.child(
                                            div()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("·"),
                                        )
                                        .child(
                                            div()
                                                .id("sql-error-line-jump")
                                                .px_1()
                                                .rounded(px(3.))
                                                .cursor_pointer()
                                                .text_color(cx.theme().muted_foreground)
                                                .hover(|s| {
                                                    s.bg(cx.theme().accent)
                                                        .text_color(cx.theme().foreground)
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.jump_to_editor_line(
                                                            line_no, window, cx,
                                                        );
                                                    },
                                                ))
                                                .child(locale.tf(
                                                    "sql_error_line_badge",
                                                    &[("line", &line_s)],
                                                )),
                                        )
                                    }),
                            )
                            .when(ai_enabled, |hdr| {
                                hdr.child(
                                    div()
                                        .id("sql-error-add-to-ai-btn")
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(99.))
                                        .border_1()
                                        .border_color(cx.theme().red.opacity(0.38))
                                        .bg(cx.theme().red.opacity(0.07))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(cx.theme().red.opacity(0.14)))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.attach_active_error_to_ai(window, cx);
                                            }),
                                        )
                                        .child(
                                            div()
                                                .w(px(5.))
                                                .h(px(5.))
                                                .rounded(px(99.))
                                                .bg(cx.theme().red),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(cx.theme().foreground)
                                                .whitespace_nowrap()
                                                .child("添加到对话"),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .pl_3p5()
                            .w_full()
                            .min_w_0()
                            .text_color(cx.theme().muted_foreground)
                            .child(err_text_el),
                    )
                    .into_any_element()
            }

            QueryExecutionState::Success(result) => {
                let is_tabular = result.is_tabular();
                let affected_rows = result.affected_rows;
                let elapsed_ms = result.elapsed_ms;
                let table_state = tab.result_table.clone();
                let selected = tab.selected_cell;

                let col_stats_items: Option<(String, Vec<(String, String)>)> =
                    selected.and_then(|(_, col_ix)| {
                        let s = compute_column_stats(result, col_ix)?;
                        let mut metrics: Vec<(String, String)> = Vec::new();
                        metrics.push((locale.t("stat_rows"), s.total_rows.to_string()));
                        if s.null_count > 0 {
                            metrics.push((locale.t("stat_non_null"), s.non_null_count.to_string()));
                            metrics.push((locale.t("stat_null"), s.null_count.to_string()));
                        }
                        metrics.push((locale.t("stat_distinct"), s.distinct_count.to_string()));
                        if s.non_null_count > 0
                            && s.numeric_count == s.non_null_count
                            && let (Some(mn), Some(mx)) = (s.min_num, s.max_num)
                        {
                            metrics.push((locale.t("stat_sum"), format_stat_num(s.sum)));
                            metrics.push((locale.t("stat_avg"), format_stat_num(s.avg)));
                            metrics.push((locale.t("stat_min"), format_stat_num(mn)));
                            metrics.push((locale.t("stat_max"), format_stat_num(mx)));
                        }
                        Some((s.column_name, metrics))
                    });

                let inline_add_bar = self.inline_add_row.as_ref().map(|add_row| {
                    let fields = add_row.fields.clone();
                    div()
                        .px_2p5()
                        .py_1p5()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .child(locale.t("inline_add_row_hint")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_1p5()
                                        .child(
                                            Button::new("inline-add-submit-btn")
                                                .xsmall()
                                                .primary()
                                                .label(locale.t("inline_insert_btn"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.submit_inline_add_row(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("inline-add-sql-btn")
                                                .xsmall()
                                                .outline()
                                                .label(locale.t("inline_sql_template_btn"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.inline_add_row = None;
                                                    this.insert_row_template(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("inline-add-cancel-btn")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.cancel_btn())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.inline_add_row = None;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("inline-add-fields-scroll")
                                .w_full()
                                .overflow_x_scroll()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .children(fields.into_iter().map(|(cname, inp)| {
                                    div()
                                        .w(px(140.))
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .whitespace_nowrap()
                                                .child(cname),
                                        )
                                        .child(Input::new(&inp).small())
                                })),
                        )
                });

                let explain_insights = analyze_explain_result(result);
                let explain_banner = (!explain_insights.is_empty()).then(|| {
                    div()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .children(explain_insights.into_iter().enumerate().map(|(idx, ins)| {
                            let (badge_label, color) = match ins.kind {
                                ExplainWarningKind::FullTableScan => {
                                    (locale.t("explain_full_scan"), cx.theme().red)
                                }
                                ExplainWarningKind::Filesort => {
                                    (locale.t("explain_filesort"), cx.theme().yellow)
                                }
                                ExplainWarningKind::TempTable => {
                                    (locale.t("explain_temp_table"), cx.theme().yellow)
                                }
                            };
                            let row_index = ins.row_index;
                            div()
                                .id(SharedString::from(format!("explain-insight-{idx}")))
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().accent))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.select_explain_table_row(row_index, window, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(color),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .whitespace_nowrap()
                                        .child(badge_label),
                                )
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .whitespace_nowrap()
                                        .child(ins.detail),
                                )
                        }))
                });

                let show_utility_bar = result_sets_len > 1 || is_tabular;
                let utility_bar = show_utility_bar.then(|| {
                    div()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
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
                                .gap_2()
                                .min_w_0()
                                .when(result_sets_len > 1, |el| {
                                    el.children((0..result_sets_len).map(|idx| {
                                        let is_active = idx == active_result_index;
                                        div()
                                            .id(SharedString::from(format!("res-subtab-{idx}")))
                                            .px_2()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .bg(if is_active {
                                                cx.theme().accent
                                            } else {
                                                gpui_kit::transparent_black()
                                            })
                                            .hover(|s| s.bg(cx.theme().accent))
                                            .text_xs()
                                            .font_weight(if is_active {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if is_active {
                                                cx.theme().foreground
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.select_result_set(idx, window, cx);
                                            }))
                                            .child(locale.result_tab_label(idx + 1))
                                    }))
                                })
                                .when_some(col_stats_items, |el, (col_name, metrics)| {
                                    el.child(
                                        div()
                                            .pl_1()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2p5()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().foreground)
                                                    .whitespace_nowrap()
                                                    .child(col_name),
                                            )
                                            .child(
                                                div()
                                                    .w(px(1.))
                                                    .h(px(11.))
                                                    .bg(cx.theme().border),
                                            )
                                            .children(metrics.into_iter().map(|(label, value)| {
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .whitespace_nowrap()
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(label),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().foreground)
                                                            .child(value),
                                                    )
                                            })),
                                    )
                                }),
                        )
                        .when(is_tabular, |el| {
                            el.child(
                                div().w(px(230.)).child(
                                    Input::new(&self.result_filter_input)
                                        .small()
                                        .cleanable(true)
                                        .prefix(Icon::new(IconName::Search).xsmall()),
                                ),
                            )
                        })
                });

                let body: AnyElement = if is_tabular {
                    if let Some(table_state) = table_state {
                        let inspector =
                            selected.and_then(|(r, c)| self.render_cell_inspector(r, c, cx));
                        let table_pane = div()
                            .size_full()
                            .min_h_0()
                            .min_w_0()
                            .p_2()
                            .overflow_hidden()
                            .track_focus(&self.result_table_focus)
                            .child(
                                DataTable::new(&table_state)
                                    .small()
                                    .stripe(true)
                                    .bordered(true)
                                    .scrollbar_visible(true, true)
                                    .scrollbar_mode(ScrollbarMode::Always),
                            );

                        if let Some(inspector_el) = inspector {
                            div()
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .size_full()
                                .overflow_hidden()
                                .child(
                                    v_resizable("dbm-result-inspector-split")
                                        .child(
                                            resizable_panel()
                                                .size_range(px(100.)..Pixels::MAX)
                                                .child(table_pane),
                                        )
                                        .child(
                                            resizable_panel()
                                                .size(px(200.))
                                                .size_range(px(96.)..px(560.))
                                                .child(inspector_el),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .size_full()
                                .overflow_hidden()
                                .child(table_pane)
                                .into_any_element()
                        }
                    } else {
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .p_4()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(locale.empty_result_hint())
                            .into_any_element()
                    }
                } else {
                    let elapsed_sec = format!("{:.3}s", elapsed_ms as f64 / 1000.0);
                    div()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .px_3()
                        .py_2p5()
                        .bg(cx.theme().background)
                        .text_xs()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .rounded_full()
                                        .bg(cx.theme().green),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .child("> OK"),
                                ),
                        )
                        .child(
                            div()
                                .pl_3p5()
                                .text_color(cx.theme().muted_foreground)
                                .child(locale.tf("exec_affected_rows", &[("rows", &affected_rows.to_string())])),
                        )
                        .child(
                            div()
                                .pl_3p5()
                                .text_color(cx.theme().muted_foreground)
                                .child(locale.tf("exec_elapsed_time", &[("sec", &elapsed_sec), ("ms", &elapsed_ms.to_string())])),
                        )
                        .into_any_element()
                };

                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .children(utility_bar)
                    .children(explain_banner)
                    .children(inline_add_bar)
                    .child(body)
                    .into_any_element()
            }
        }
    }

    fn render_cell_inspector(
        &self,
        row_ix: usize,
        col_ix: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let locale = self.workspace.locale;
        let tab = self.active_tab()?;
        let QueryExecutionState::Success(result) = &tab.query_state else {
            return None;
        };
        let col_name = result.columns.get(col_ix)?.name.clone();
        let raw_text = result.rows.get(row_ix)?.get(col_ix)?.display_text();

        // Pretty-print JSON objects/arrays automatically for readability.
        let trimmed = raw_text.trim();
        let formatted_preview = if (trimmed.starts_with('{') && trimmed.ends_with('}'))
            || (trimmed.starts_with('[') && trimmed.ends_with(']'))
        {
            serde_json::from_str::<serde_json::Value>(trimmed)
                .ok()
                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                .unwrap_or_else(|| raw_text.clone())
        } else {
            raw_text
        };

        let is_writable_table = match &tab.kind {
            TabKind::Table { conn_id, .. } => self
                .workspace
                .connection_by_id(conn_id)
                .map(|c| !matches!(c.kind, DatabaseKind::Redis | DatabaseKind::Access))
                .unwrap_or(false),
            TabKind::Query | TabKind::Designer { .. } => false,
        };

        Some(
            div()
                .size_full()
                .min_h_0()
                .overflow_hidden()
                .px_3()
                .py_2()
                .bg(cx.theme().sidebar)
                .flex()
                .flex_col()
                .gap_1p5()
                // Header + Copy Actions
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(locale.cell_inspector_title(row_ix + 1, &col_name)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("expand-cell-viewer-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.expand_viewer_btn())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_cell_viewer_modal(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("copy-cell-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.copy_cell_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_selected_cell(cx);
                                        })),
                                )
                                .child(
                                    Button::new("copy-row-json-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.copy_row_json_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_selected_row_json(cx);
                                        })),
                                )
                                .child(
                                    Button::new("copy-row-insert-btn")
                                        .xsmall()
                                        .outline()
                                        .label(locale.copy_row_insert_btn())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_selected_row_insert(cx);
                                        })),
                                )
                                .child(
                                    Button::new("close-cell-inspector-btn")
                                        .xsmall()
                                        .ghost()
                                        .label("×")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.clear_selected_cell(cx);
                                        })),
                                ),
                        ),
                )
                // Full value / Pretty JSON viewer
                .child(
                    div()
                        .id("cell-inspector-preview")
                        .flex_1()
                        .min_h(px(36.))
                        .overflow_y_scroll()
                        .px_2()
                        .py_1p5()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(formatted_preview),
                )
                // Inline cell edit & safe row delete bar (writable SQL Table tabs only)
                .when(is_writable_table, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.cell_edit_input).small()),
                            )
                            .child(
                                Button::new("set-cell-null-btn")
                                    .xsmall()
                                    .ghost()
                                    .label(locale.t("set_null_btn"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_selected_cell_null(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("preview-update-btn")
                                    .xsmall()
                                    .ghost()
                                    .label(locale.preview_update_btn())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.preview_update_selected_cell(window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .mx_0p5()
                                    .w(px(1.))
                                    .h(px(14.))
                                    .bg(cx.theme().border),
                            )
                            .child(
                                Button::new("stage-edit-btn")
                                    .xsmall()
                                    .outline()
                                    .label(locale.stage_edit_btn())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.stage_update_selected_cell(cx);
                                    })),
                            )
                            .child(
                                Button::new("apply-update-btn")
                                    .xsmall()
                                    .primary()
                                    .label(locale.apply_update_btn())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.apply_update_selected_cell(window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .mx_0p5()
                                    .w(px(1.))
                                    .h(px(14.))
                                    .bg(cx.theme().border),
                            )
                            .child(
                                Button::new("stage-delete-btn")
                                    .xsmall()
                                    .ghost()
                                    .label(locale.stage_delete_btn())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.stage_delete_selected_row(cx);
                                    })),
                            )
                            .child(
                                Button::new("delete-row-btn")
                                    .xsmall()
                                    .danger()
                                    .label(locale.delete_row_btn())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.delete_selected_row(window, cx);
                                    })),
                            ),
                    )
                })
                .into_any_element(),
        )
    }
}
