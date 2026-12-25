use std::collections::HashSet;

use dbm_core::DatabaseKind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ui::app_view::DbmApp;

/// What SQL content to include in the dump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpContentMode {
    StructureAndData,
    StructureOnly,
    DataOnly,
}

impl DumpContentMode {
    pub fn include_structure(self) -> bool {
        matches!(self, Self::StructureAndData | Self::StructureOnly)
    }

    pub fn include_data(self) -> bool {
        matches!(self, Self::StructureAndData | Self::DataOnly)
    }
}

/// Whether to write all selected tables into a single `.sql` file or one `.sql` file per table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpOutputMode {
    SingleFile,
    OneFilePerTable,
}

/// Interactive modal state for configuring and running SQL dumps.
pub struct DumpSqlModalState {
    pub conn_id: String,
    pub conn_name: String,
    pub database: String,
    pub kind: DatabaseKind,
    pub content_mode: DumpContentMode,
    pub output_mode: DumpOutputMode,
    pub include_drop_table: bool,
    pub tables: Vec<String>,
    pub selected_tables: HashSet<String>,
    pub loading_tables: bool,
    pub table_filter_input: Entity<InputState>,
    pub output_path_input: Entity<InputState>,
    pub row_limit_input: Entity<InputState>,
    pub picking_path: bool,
    pub running: bool,
    pub progress_text: Option<String>,
    pub error: Option<String>,
}

fn render_checkbox(checked: bool, disabled: bool, cx: &App) -> impl IntoElement {
    div()
        .w(px(14.))
        .h(px(14.))
        .flex_shrink_0()
        .rounded(px(3.5))
        .border_1()
        .border_color(if checked && !disabled {
            cx.theme().primary
        } else {
            cx.theme().border
        })
        .bg(if checked && !disabled {
            cx.theme().primary
        } else {
            cx.theme().background
        })
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| {
            el.child(
                div()
                    .text_color(if disabled {
                        cx.theme().muted_foreground
                    } else {
                        cx.theme().primary_foreground
                    })
                    .text_xs()
                    .line_height(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .child("✓"),
            )
        })
}

impl DbmApp {
    pub(crate) fn render_dump_sql_modal(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.dump_sql_modal.as_ref()?;
        let locale = self.workspace.locale;
        let is_rtl = locale.is_rtl();

        let conn_name = state.conn_name.clone();
        let database = state.database.clone();
        let content_mode = state.content_mode;
        let output_mode = state.output_mode;
        let include_drop = state.include_drop_table;
        let loading_tables = state.loading_tables;
        let picking_path = state.picking_path;
        let running = state.running;
        let progress_text = state.progress_text.clone();
        let error = state.error.clone();
        let total_tables = state.tables.len();
        let selected_count = state.selected_tables.len();
        let filter_input = state.table_filter_input.clone();
        let path_input = state.output_path_input.clone();
        let row_limit_input = state.row_limit_input.clone();

        let filter = filter_input.read(cx).value().trim().to_ascii_lowercase();
        let visible_tables: Vec<(String, bool)> = state
            .tables
            .iter()
            .filter(|t| filter.is_empty() || t.to_ascii_lowercase().contains(&filter))
            .map(|t| (t.clone(), state.selected_tables.contains(t)))
            .collect();

        let selected_count_s = selected_count.to_string();
        let total_tables_s = total_tables.to_string();
        let tables_header = locale.tf(
            "dump_modal_tables_header",
            &[
                ("selected", selected_count_s.as_str()),
                ("total", total_tables_s.as_str()),
            ],
        );

        let path_label = match output_mode {
            DumpOutputMode::SingleFile => locale.t("dump_modal_save_file"),
            DumpOutputMode::OneFilePerTable => locale.t("dump_modal_save_folder"),
        };

        let seg_content = |id: &'static str,
                           label: String,
                           active: bool,
                           target: DumpContentMode,
                           cx: &mut Context<Self>| {
            div()
                .id(id)
                .px_2p5()
                .py_1()
                .rounded(px(5.))
                .cursor_pointer()
                .text_xs()
                .whitespace_nowrap()
                .when(active, |el| {
                    el.bg(cx.theme().primary)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().primary_foreground)
                })
                .when(!active, |el| {
                    el.text_color(cx.theme().muted_foreground).hover(|s| {
                        s.bg(cx.theme().foreground.opacity(0.06))
                            .text_color(cx.theme().foreground)
                    })
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !running
                        && let Some(m) = this.dump_sql_modal.as_mut()
                    {
                        m.content_mode = target;
                        cx.notify();
                    }
                }))
                .child(label)
        };

        let seg_output = |id: &'static str,
                          label: String,
                          active: bool,
                          target: DumpOutputMode,
                          cx: &mut Context<Self>| {
            div()
                .id(id)
                .px_2p5()
                .py_1()
                .rounded(px(5.))
                .cursor_pointer()
                .text_xs()
                .whitespace_nowrap()
                .when(active, |el| {
                    el.bg(cx.theme().primary)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().primary_foreground)
                })
                .when(!active, |el| {
                    el.text_color(cx.theme().muted_foreground).hover(|s| {
                        s.bg(cx.theme().foreground.opacity(0.06))
                            .text_color(cx.theme().foreground)
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !running {
                        this.switch_dump_output_mode(target, window, cx);
                    }
                }))
                .child(label)
        };

        let text_action = |id: &'static str,
                           label: String,
                           on_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
                           cx: &App| {
            div()
                .id(id)
                .px_1p5()
                .py_0p5()
                .rounded(px(4.))
                .cursor_pointer()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .hover(|s| s.bg(cx.theme().accent).text_color(cx.theme().foreground))
                .on_click(move |ev, window, cx| on_click(ev, window, cx))
                .child(label)
        };

        let on_select_all = Box::new(cx.listener(move |this, _, _, cx| {
            if !running
                && !loading_tables
                && let Some(m) = this.dump_sql_modal.as_mut()
            {
                m.selected_tables = m.tables.iter().cloned().collect();
                cx.notify();
            }
        }));
        let on_invert = Box::new(cx.listener(move |this, _, _, cx| {
            if !running
                && !loading_tables
                && let Some(m) = this.dump_sql_modal.as_mut()
            {
                let mut next = HashSet::new();
                for t in &m.tables {
                    if !m.selected_tables.contains(t) {
                        next.insert(t.clone());
                    }
                }
                m.selected_tables = next;
                cx.notify();
            }
        }));
        let on_clear = Box::new(cx.listener(move |this, _, _, cx| {
            if !running
                && !loading_tables
                && let Some(m) = this.dump_sql_modal.as_mut()
            {
                m.selected_tables.clear();
                cx.notify();
            }
        }));

        Some(
            div()
                .id("dump-sql-modal-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(0., 0., 0., 0.36))
                .child(
                    div()
                        .id("dump-sql-modal-card")
                        .w(px(580.))
                        .max_h(px(640.))
                        .rounded(px(10.))
                        .bg(crate::ui::theme_presets::solid_background(cx))
                        .border_1()
                        .border_color(cx.theme().border)
                        .shadow_lg()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        // Header bar
                        .child(
                            div()
                                .px_5()
                                .py_3p5()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .when(is_rtl, |el| el.flex_row_reverse())
                                .when(!is_rtl, |el| el.flex_row())
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .when(is_rtl, |el| el.flex_row_reverse())
                                        .when(!is_rtl, |el| el.flex_row())
                                        .items_baseline()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(cx.theme().foreground)
                                                .child(locale.t("dump_modal_title")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!("{conn_name} / {database}")),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("dump-modal-close")
                                        .w(px(24.))
                                        .h(px(24.))
                                        .rounded(px(5.))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .hover(|s| {
                                            s.bg(cx.theme().accent)
                                                .text_color(cx.theme().foreground)
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !running {
                                                this.dump_sql_modal = None;
                                                cx.notify();
                                            }
                                        }))
                                        .child("×"),
                                ),
                        )
                        // Main content
                        .child(
                            div()
                                .px_5()
                                .py_4()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap_3p5()
                                // Form rows (clean left-label layout, no nested box)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2p5()
                                        // Row 1: Content mode segmented control
                                        .child(
                                            div()
                                                .flex()
                                                .when(is_rtl, |el| el.flex_row_reverse())
                                                .when(!is_rtl, |el| el.flex_row())
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .w(px(76.))
                                                        .flex_shrink_0()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(locale.t("dump_modal_content_label")),
                                                )
                                                .child(
                                                    div()
                                                        .p_0p5()
                                                        .rounded(px(7.))
                                                        .bg(cx.theme().foreground.opacity(0.06))
                                                        .border_1()
                                                        .border_color(cx.theme().border.opacity(0.8))
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_0p5()
                                                        .child(seg_content(
                                                            "dump-mode-all",
                                                            locale.t("dump_modal_mode_all"),
                                                            content_mode == DumpContentMode::StructureAndData,
                                                            DumpContentMode::StructureAndData,
                                                            cx,
                                                        ))
                                                        .child(seg_content(
                                                            "dump-mode-struct",
                                                            locale.t("dump_modal_mode_struct"),
                                                            content_mode == DumpContentMode::StructureOnly,
                                                            DumpContentMode::StructureOnly,
                                                            cx,
                                                        ))
                                                        .child(seg_content(
                                                            "dump-mode-data",
                                                            locale.t("dump_modal_mode_data"),
                                                            content_mode == DumpContentMode::DataOnly,
                                                            DumpContentMode::DataOnly,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        // Row 2: Output layout segmented control
                                        .child(
                                            div()
                                                .flex()
                                                .when(is_rtl, |el| el.flex_row_reverse())
                                                .when(!is_rtl, |el| el.flex_row())
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .w(px(76.))
                                                        .flex_shrink_0()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(locale.t("dump_modal_output_label")),
                                                )
                                                .child(
                                                    div()
                                                        .p_0p5()
                                                        .rounded(px(7.))
                                                        .bg(cx.theme().foreground.opacity(0.06))
                                                        .border_1()
                                                        .border_color(cx.theme().border.opacity(0.8))
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_0p5()
                                                        .child(seg_output(
                                                            "dump-out-single",
                                                            locale.t("dump_modal_output_single"),
                                                            output_mode == DumpOutputMode::SingleFile,
                                                            DumpOutputMode::SingleFile,
                                                            cx,
                                                        ))
                                                        .child(seg_output(
                                                            "dump-out-per-table",
                                                            locale.t("dump_modal_output_per_table"),
                                                            output_mode == DumpOutputMode::OneFilePerTable,
                                                            DumpOutputMode::OneFilePerTable,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        // Row 3: Save path
                                        .child(
                                            div()
                                                .flex()
                                                .when(is_rtl, |el| el.flex_row_reverse())
                                                .when(!is_rtl, |el| el.flex_row())
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .w(px(76.))
                                                        .flex_shrink_0()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(path_label),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .when(is_rtl, |el| el.flex_row_reverse())
                                                        .when(!is_rtl, |el| el.flex_row())
                                                        .items_center()
                                                        .gap_2()
                                                        .child(div().flex_1().min_w_0().child(Input::new(&path_input).small()))
                                                        .child(
                                                            Button::new("dump-browse-path-btn")
                                                                .small()
                                                                .outline()
                                                                .disabled(running || picking_path)
                                                                .label(locale.t("dump_modal_browse"))
                                                                .on_click(cx.listener(|this, _, window, cx| {
                                                                    this.browse_dump_output_path(window, cx);
                                                                })),
                                                        ),
                                                ),
                                        )
                                        // Row 4: Inline options (DROP TABLE + optional row limit)
                                        .child(
                                            div()
                                                .flex()
                                                .when(is_rtl, |el| el.flex_row_reverse())
                                                .when(!is_rtl, |el| el.flex_row())
                                                .items_center()
                                                .gap_3()
                                                .child(div().w(px(76.)).flex_shrink_0())
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .flex()
                                                        .when(is_rtl, |el| el.flex_row_reverse())
                                                        .when(!is_rtl, |el| el.flex_row())
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .id("dump-drop-toggle")
                                                                .py_0p5()
                                                                .cursor_pointer()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_2()
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    if !running
                                                                        && let Some(m) = this.dump_sql_modal.as_mut()
                                                                        && m.content_mode.include_structure()
                                                                    {
                                                                        m.include_drop_table = !m.include_drop_table;
                                                                        cx.notify();
                                                                    }
                                                                }))
                                                                .child(render_checkbox(
                                                                    include_drop,
                                                                    !content_mode.include_structure(),
                                                                    cx,
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(if content_mode.include_structure() {
                                                                            cx.theme().foreground
                                                                        } else {
                                                                            cx.theme().muted_foreground
                                                                        })
                                                                        .child(locale.t("dump_modal_include_drop")),
                                                                ),
                                                        )
                                                        .when(content_mode.include_data(), |el| {
                                                            el.child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap_1p5()
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(cx.theme().muted_foreground)
                                                                            .whitespace_nowrap()
                                                                            .child(locale.t("dump_modal_row_limit")),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .w(px(96.))
                                                                            .child(Input::new(&row_limit_input).small()),
                                                                    ),
                                                            )
                                                        }),
                                                ),
                                        ),
                                )
                                // Unified Table Selector container
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h(px(210.))
                                        .rounded(px(7.))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(cx.theme().background)
                                        .overflow_hidden()
                                        .flex()
                                        .flex_col()
                                        // Container header bar
                                        .child(
                                            div()
                                                .px_3()
                                                .py_2()
                                                .bg(cx.theme().sidebar)
                                                .border_b_1()
                                                .border_color(cx.theme().border)
                                                .flex()
                                                .when(is_rtl, |el| el.flex_row_reverse())
                                                .when(!is_rtl, |el| el.flex_row())
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(cx.theme().foreground)
                                                        .child(tables_header),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(text_action(
                                                            "dump-select-all",
                                                            locale.t("dump_modal_select_all"),
                                                            on_select_all,
                                                            cx,
                                                        ))
                                                        .child(text_action(
                                                            "dump-invert-sel",
                                                            locale.t("dump_modal_invert"),
                                                            on_invert,
                                                            cx,
                                                        ))
                                                        .child(text_action(
                                                            "dump-clear-sel",
                                                            locale.t("dump_modal_clear_all"),
                                                            on_clear,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        // Filter input strip
                                        .child(
                                            div()
                                                .px_2p5()
                                                .py_1p5()
                                                .border_b_1()
                                                .border_color(cx.theme().border.opacity(0.6))
                                                .child(Input::new(&filter_input).small()),
                                        )
                                        // Clean dense table list
                                        .child(
                                            div()
                                                .id("dump-tables-scroll")
                                                .flex_1()
                                                .min_h(px(130.))
                                                .max_h(px(210.))
                                                .overflow_y_scroll()
                                                .flex()
                                                .flex_col()
                                                .when(loading_tables, |el| {
                                                    el.child(
                                                        div()
                                                            .px_3()
                                                            .py_4()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(locale.t("dump_modal_loading_tables")),
                                                    )
                                                })
                                                .when(!loading_tables && visible_tables.is_empty(), |el| {
                                                    el.child(
                                                        div()
                                                            .px_3()
                                                            .py_4()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(locale.t("dump_modal_no_tables")),
                                                    )
                                                })
                                                .when(!loading_tables, |el| {
                                                    el.children(visible_tables.into_iter().enumerate().map(
                                                        |(idx, (tbl, checked))| {
                                                            let tbl_click = tbl.clone();
                                                            div()
                                                                .id(SharedString::from(format!("dump-tbl-row-{idx}")))
                                                                .px_3()
                                                                .py_1p5()
                                                                .border_b_1()
                                                                .border_color(cx.theme().border.opacity(0.4))
                                                                .cursor_pointer()
                                                                .hover(|s| s.bg(cx.theme().accent.opacity(0.6)))
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_2p5()
                                                                .text_xs()
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    if !running
                                                                        && let Some(m) = this.dump_sql_modal.as_mut()
                                                                    {
                                                                        if !m.selected_tables.remove(&tbl_click) {
                                                                            m.selected_tables.insert(tbl_click.clone());
                                                                        }
                                                                        cx.notify();
                                                                    }
                                                                }))
                                                                .child(render_checkbox(checked, false, cx))
                                                                .child(
                                                                    div()
                                                                        .text_color(if checked {
                                                                            cx.theme().foreground
                                                                        } else {
                                                                            cx.theme().muted_foreground
                                                                        })
                                                                        .whitespace_nowrap()
                                                                        .child(tbl),
                                                                )
                                                        },
                                                    ))
                                                }),
                                        ),
                                ),
                        )
                        // Footer bar
                        .child(
                            div()
                                .px_5()
                                .py_3()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().sidebar.opacity(0.5))
                                .flex()
                                .when(is_rtl, |el| el.flex_row_reverse())
                                .when(!is_rtl, |el| el.flex_row())
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .when_some(error.clone(), |el, err| {
                                            el.text_color(cx.theme().red).child(err)
                                        })
                                        .when(error.is_none(), |el| {
                                            el.when_some(progress_text, |el, msg| {
                                                el.text_color(cx.theme().muted_foreground).child(msg)
                                            })
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Button::new("dump-cancel-btn")
                                                .small()
                                                .ghost()
                                                .disabled(running)
                                                .label(locale.cancel_btn())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.dump_sql_modal = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("dump-start-btn")
                                                .small()
                                                .primary()
                                                .disabled(running || loading_tables || selected_count == 0)
                                                .label(if running {
                                                    locale.t("dump_modal_running")
                                                } else {
                                                    locale.t("dump_modal_start")
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.execute_dump_sql_modal(cx);
                                                })),
                                        ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
