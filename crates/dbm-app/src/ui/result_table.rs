use std::cmp::Ordering;
use std::collections::HashSet;

use dbm_core::{CellValue, QueryResult};
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ui::app_view::DbmApp;

/// Lightweight themed tooltip view used for column comments in result headers and sidebar.
pub struct TextTooltip {
    text: SharedString,
}

impl TextTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl Render for TextTooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .max_w(px(360.))
            .rounded(px(5.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_md()
            .text_xs()
            .text_color(cx.theme().foreground)
            .child(self.text.clone())
    }
}

#[derive(Clone)]
struct RenderedCell {
    text: SharedString,
    is_null: bool,
}

#[derive(Clone)]
struct RenderedRow {
    original_row_ix: usize,
    cells: Vec<RenderedCell>,
}

/// Virtualized table delegate that pre-formats cell text into `SharedString`,
/// supports instant client-side filtering, column sorting, column drag-reordering,
/// and multi-row / multi-column / cell selection while preserving original row indices.
pub struct QueryResultDelegate {
    columns: Vec<Column>,
    col_order: Vec<usize>,
    col_names: Vec<SharedString>,
    col_tooltips: Vec<Option<SharedString>>,
    rows: Vec<RenderedRow>,
    sort: Option<(usize, bool)>,
    selected_cell: Option<(usize, usize)>,
    selected_cell_range: Option<((usize, usize), (usize, usize))>,
    selected_rows: HashSet<usize>,
    selected_cols: HashSet<usize>,
    app: WeakEntity<DbmApp>,
    tab_id: u64,
}

impl QueryResultDelegate {
    pub fn from_result(
        result: &QueryResult,
        filter: &str,
        sort: Option<(usize, bool)>,
        col_tooltips: Vec<Option<String>>,
        app: WeakEntity<DbmApp>,
        tab_id: u64,
    ) -> Self {
        let col_names: Vec<SharedString> = result
            .columns
            .iter()
            .map(|c| SharedString::from(c.name.clone()))
            .collect();
        let col_tooltips: Vec<Option<SharedString>> = col_tooltips
            .into_iter()
            .map(|opt| opt.map(SharedString::from))
            .collect();
        let col_order: Vec<usize> = (0..result.columns.len()).collect();

        let mut columns = Vec::with_capacity(result.columns.len() + 1);
        let mut row_num_col = Column::new("row-num", "#").width(46.0).movable(false);
        row_num_col.paddings = Some(Edges::all(px(0.)));
        columns.push(row_num_col);

        for (idx, col) in result.columns.iter().enumerate() {
            let width = ((col.name.len() as f32) * 9.5 + 64.0).clamp(120.0, 280.0);
            let mut column = Column::new(format!("col-{idx}"), col.name.clone())
                .width(width)
                .movable(true);
            column.paddings = Some(Edges::all(px(0.)));
            columns.push(column);
        }

        let rows = build_rendered_rows(result, filter, sort);

        Self {
            columns,
            col_order,
            col_names,
            col_tooltips,
            rows,
            sort,
            selected_cell: None,
            selected_cell_range: None,
            selected_rows: HashSet::new(),
            selected_cols: HashSet::new(),
            app,
            tab_id,
        }
    }

    pub fn sync_selection(
        &mut self,
        selected_cell: Option<(usize, usize)>,
        selected_cell_range: Option<((usize, usize), (usize, usize))>,
        selected_rows: HashSet<usize>,
        selected_cols: HashSet<usize>,
    ) {
        self.selected_cell = selected_cell;
        self.selected_cell_range = selected_cell_range;
        self.selected_rows = selected_rows;
        self.selected_cols = selected_cols;
    }

    pub fn visual_row_indices(&self) -> Vec<usize> {
        self.rows.iter().map(|r| r.original_row_ix).collect()
    }

    pub fn visual_col_order(&self) -> Vec<usize> {
        self.col_order.clone()
    }

    /// Re-filters and re-sorts rows in-place when the column schema is unchanged,
    /// preserving the existing `TableState` horizontal/vertical scroll offsets and column widths.
    pub fn update_rows_in_place(
        &mut self,
        result: &QueryResult,
        filter: &str,
        sort: Option<(usize, bool)>,
        col_tooltips: Vec<Option<String>>,
    ) -> bool {
        if self.col_names.len() != result.columns.len()
            || self
                .col_names
                .iter()
                .zip(result.columns.iter())
                .any(|(existing, col)| AsRef::<str>::as_ref(existing) != col.name.as_str())
        {
            return false;
        }
        self.rows = build_rendered_rows(result, filter, sort);
        self.sort = sort;
        self.col_tooltips = col_tooltips
            .into_iter()
            .map(|opt| opt.map(SharedString::from))
            .collect();
        true
    }
}

fn build_rendered_rows(
    result: &QueryResult,
    filter: &str,
    sort: Option<(usize, bool)>,
) -> Vec<RenderedRow> {
    let filter_lower = filter.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = (0..result.rows.len())
        .filter(|&row_ix| {
            if filter_lower.is_empty() {
                return true;
            }
            result.rows[row_ix].iter().any(|cell| {
                cell.display_text()
                    .to_ascii_lowercase()
                    .contains(&filter_lower)
            })
        })
        .collect();

    if let Some((sort_col, asc)) = sort
        && sort_col < result.columns.len()
    {
        indices.sort_by(|&a, &b| {
            let ca = result.rows[a].get(sort_col);
            let cb = result.rows[b].get(sort_col);
            compare_cells(ca, cb, asc)
        });
    }

    indices
        .into_iter()
        .map(|original_row_ix| {
            let cells = result.rows[original_row_ix]
                .iter()
                .map(|cell| RenderedCell {
                    text: SharedString::from(cell.display_text()),
                    is_null: cell.is_null(),
                })
                .collect();
            RenderedRow {
                original_row_ix,
                cells,
            }
        })
        .collect()
}

fn compare_cells(a: Option<&CellValue>, b: Option<&CellValue>, asc: bool) -> Ordering {
    let a_null = a.is_none_or(CellValue::is_null);
    let b_null = b.is_none_or(CellValue::is_null);
    match (a_null, b_null) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater, // Keep NULLs last
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }

    let ca = a.unwrap();
    let cb = b.unwrap();
    let ord = match (as_f64(ca), as_f64(cb)) {
        (Some(na), Some(nb)) => na.partial_cmp(&nb).unwrap_or(Ordering::Equal),
        _ => ca
            .display_text()
            .to_ascii_lowercase()
            .cmp(&cb.display_text().to_ascii_lowercase()),
    };

    if asc { ord } else { ord.reverse() }
}

fn as_f64(cell: &CellValue) -> Option<f64> {
    match cell {
        CellValue::Int(v) => Some(*v as f64),
        CellValue::UInt(v) => Some(*v as f64),
        CellValue::Float(v) => Some(*v),
        CellValue::Text(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

impl TableDelegate for QueryResultDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn move_column(
        &mut self,
        col_ix: usize,
        to_ix: usize,
        _window: &mut Window,
        _cx: &mut Context<TableState<Self>>,
    ) {
        if col_ix == 0
            || to_ix == 0
            || col_ix == to_ix
            || col_ix >= self.columns.len()
            || to_ix >= self.columns.len()
        {
            return;
        }
        let col = self.columns.remove(col_ix);
        self.columns.insert(to_ix, col);
        let orig = self.col_order.remove(col_ix - 1);
        self.col_order.insert(to_ix - 1, orig);
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        if col_ix == 0 {
            return Some(SharedString::from(format!("{}", row_ix + 1)));
        }
        let orig_col = *self.col_order.get(col_ix - 1)?;
        let cell = self.rows.get(row_ix)?.cells.get(orig_col)?;
        Some(cell.text.clone())
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let tab_id = self.tab_id;
        if col_ix == 0 {
            let app_all = self.app.clone();
            let all_selected = !self.rows.is_empty() && self.selected_rows.len() == self.rows.len();
            return div()
                .id(SharedString::from(format!("res-th-rownum-{tab_id}")))
                .size_full()
                .px_1()
                .cursor_pointer()
                .border_r_1()
                .border_color(cx.theme().border)
                .when(all_selected, |el| el.bg(cx.theme().blue.opacity(0.14)))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if all_selected {
                    cx.theme().blue
                } else {
                    cx.theme().muted_foreground
                })
                .on_click(move |_, window, cx| {
                    let _ = app_all.update(cx, |this, cx| {
                        window.focus(&this.result_table_focus, cx);
                        this.select_all_result_rows(cx);
                    });
                })
                .child("#")
                .into_any_element();
        }

        let data_col_ix = col_ix - 1;
        let app_sort = self.app.clone();
        let app_click = self.app.clone();
        let app_ctx = self.app.clone();
        let orig_col = self
            .col_order
            .get(data_col_ix)
            .copied()
            .unwrap_or(data_col_ix);
        let name = self
            .col_names
            .get(orig_col)
            .cloned()
            .unwrap_or_else(|| SharedString::from(""));
        let tooltip_text = self.col_tooltips.get(orig_col).and_then(|t| t.clone());
        let is_col_selected = self.selected_cols.contains(&orig_col);

        let (up_color, down_color) = match self.sort {
            Some((c, true)) if c == orig_col => (
                cx.theme().blue,
                cx.theme().muted_foreground.opacity(0.28),
            ),
            Some((c, false)) if c == orig_col => (
                cx.theme().muted_foreground.opacity(0.28),
                cx.theme().blue,
            ),
            _ => (
                cx.theme().muted_foreground.opacity(0.55),
                cx.theme().muted_foreground.opacity(0.55),
            ),
        };

        div()
            .id(SharedString::from(format!("res-th-{tab_id}-{orig_col}")))
            .size_full()
            .min_w_0()
            .px(px(10.))
            .cursor_pointer()
            .when(is_col_selected, |el| {
                el.bg(cx.theme().blue.opacity(0.14))
                    .border_b_2()
                    .border_color(cx.theme().blue)
            })
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_1()
            .when_some(tooltip_text, |el, tip| {
                el.tooltip(move |_, cx| {
                    let text = tip.clone();
                    cx.new(|_| TextTooltip::new(text)).into()
                })
            })
            .on_click(move |event, window, cx| {
                let mods = event.modifiers();
                let _ = app_click.update(cx, |this, cx| {
                    this.select_result_column(
                        tab_id,
                        data_col_ix,
                        orig_col,
                        mods.platform || mods.control,
                        mods.shift,
                        window,
                        cx,
                    );
                });
            })
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                let pos = event.position;
                let _ = app_ctx.update(cx, |this, cx| {
                    this.open_result_header_context_menu(tab_id, orig_col, pos, window, cx);
                });
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if is_col_selected {
                        cx.theme().blue
                    } else {
                        cx.theme().foreground
                    })
                    .whitespace_nowrap()
                    .child(name),
            )
            .child(
                div()
                    .id(SharedString::from(format!("res-th-sort-{tab_id}-{orig_col}")))
                    .w(px(20.))
                    .h(px(20.))
                    .flex_shrink_0()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(cx.theme().accent))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = app_sort.update(cx, |this, cx| {
                            this.toggle_result_sort(tab_id, orig_col, window, cx);
                        });
                    })
                    .child(
                        div()
                            .h(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::ChevronUp)
                                    .size(px(10.))
                                    .text_color(up_color),
                            ),
                    )
                    .child(
                        div()
                            .h(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::ChevronDown)
                                    .size(px(10.))
                                    .text_color(down_color),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let app_left = self.app.clone();
        let app_right = self.app.clone();
        let tab_id = self.tab_id;
        let original_row_ix = self
            .rows
            .get(row_ix)
            .map(|r| r.original_row_ix)
            .unwrap_or(row_ix);
        let is_in_selected_row = self.selected_rows.contains(&original_row_ix);

        let range_bounds = self.selected_cell_range.map(|((r1, c1), (r2, c2))| {
            (r1.min(r2), r1.max(r2), c1.min(c2), c1.max(c2))
        });

        // Column 0: Navicat-style row number gutter for selecting whole rows
        if col_ix == 0 {
            let app_move = self.app.clone();
            let is_active_cell_row = self
                .selected_cell
                .is_some_and(|(r, _)| r == original_row_ix)
                || range_bounds.is_some_and(|(r_min, r_max, _, _)| row_ix >= r_min && row_ix <= r_max);
            return div()
                .size_full()
                .px_1()
                .cursor_pointer()
                .border_r_1()
                .border_color(if is_in_selected_row {
                    hsla(0., 0., 1., 0.22)
                } else {
                    cx.theme().border
                })
                .bg(if is_in_selected_row {
                    cx.theme().blue
                } else if is_active_cell_row {
                    cx.theme().accent
                } else {
                    cx.theme().sidebar
                })
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(if is_in_selected_row {
                    hsla(0., 0., 1., 1.0)
                } else if is_active_cell_row {
                    cx.theme().foreground
                } else {
                    cx.theme().muted_foreground
                })
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    let is_cmd = event.modifiers.platform || event.modifiers.control;
                    let is_shift = event.modifiers.shift;
                    let _ = app_left.update(cx, |this, cx| {
                        this.select_result_row_with_modifiers(
                            tab_id,
                            row_ix,
                            original_row_ix,
                            is_cmd,
                            is_shift,
                            window,
                            cx,
                        );
                    });
                })
                .on_mouse_move(move |event, _, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        let _ = app_move.update(cx, |this, cx| {
                            this.extend_result_row_drag(tab_id, row_ix, cx);
                        });
                    }
                })
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    let pos = event.position;
                    let _ = app_right.update(cx, |this, cx| {
                        this.open_result_row_context_menu(
                            tab_id,
                            row_ix,
                            original_row_ix,
                            pos,
                            window,
                            cx,
                        );
                    });
                })
                .child(format!("{}", row_ix + 1))
                .into_any_element();
        }

        let data_col_ix = col_ix - 1;
        let orig_col = self
            .col_order
            .get(data_col_ix)
            .copied()
            .unwrap_or(data_col_ix);
        let app_move = self.app.clone();

        let is_exact_cell = self.selected_cell == Some((original_row_ix, orig_col));
        let is_in_selected_col = self.selected_cols.contains(&orig_col);
        let in_cell_range = range_bounds.is_some_and(|(r_min, r_max, c_min, c_max)| {
            row_ix >= r_min && row_ix <= r_max && data_col_ix >= c_min && data_col_ix <= c_max
        });
        let show_cell_selection = !is_in_selected_row && (in_cell_range || is_exact_cell);

        let right_border_color = if is_in_selected_row {
            hsla(0., 0., 1., 0.18)
        } else if show_cell_selection || is_in_selected_col {
            cx.theme().blue.opacity(0.24)
        } else {
            cx.theme().border.opacity(0.45)
        };

        let range_border_overlay = if !is_in_selected_row {
            if let Some((r_min, r_max, c_min, c_max)) = range_bounds.filter(|_| in_cell_range) {
                Some(
                    div()
                        .absolute()
                        .inset_0()
                        .border_color(cx.theme().blue)
                        .when(row_ix == r_min, |el| el.border_t_1())
                        .when(row_ix == r_max, |el| el.border_b_1())
                        .when(data_col_ix == c_min, |el| el.border_l_1())
                        .when(data_col_ix == c_max, |el| el.border_r_1()),
                )
            } else if is_exact_cell {
                Some(
                    div()
                        .absolute()
                        .inset_0()
                        .border_1()
                        .border_color(cx.theme().blue),
                )
            } else {
                None
            }
        } else {
            None
        };

        let base = div()
            .relative()
            .size_full()
            .min_w_0()
            .px(px(10.))
            .overflow_hidden()
            .flex()
            .items_center()
            .cursor_pointer()
            .border_r_1()
            .border_color(right_border_color)
            .when(is_in_selected_row, |el| el.bg(cx.theme().blue))
            .when(is_in_selected_row && is_exact_cell, |el| {
                el.border_1().border_color(hsla(0., 0., 1., 0.65))
            })
            .when(show_cell_selection, |el| {
                el.bg(cx.theme().blue.opacity(0.14))
            })
            .when(!is_in_selected_row && !show_cell_selection && is_in_selected_col, |el| {
                el.bg(cx.theme().blue.opacity(0.12))
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let is_double = event.click_count >= 2;
                let is_cmd = event.modifiers.platform || event.modifiers.control;
                let is_shift = event.modifiers.shift;
                let _ = app_left.update(cx, |this, cx| {
                    this.select_result_cell_with_modifiers(
                        tab_id,
                        row_ix,
                        data_col_ix,
                        original_row_ix,
                        orig_col,
                        is_cmd,
                        is_shift,
                        window,
                        cx,
                    );
                    if is_double && !is_cmd && !is_shift {
                        this.focus_cell_inline_edit(tab_id, window, cx);
                    }
                });
            })
            .on_mouse_move(move |event, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    let _ = app_move.update(cx, |this, cx| {
                        this.extend_result_cell_drag(tab_id, row_ix, data_col_ix, cx);
                    });
                }
            })
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                let pos = event.position;
                let _ = app_right.update(cx, |this, cx| {
                    this.open_result_cell_context_menu(
                        tab_id,
                        row_ix,
                        data_col_ix,
                        original_row_ix,
                        orig_col,
                        pos,
                        window,
                        cx,
                    );
                });
            });

        let (text, is_null) = match self
            .rows
            .get(row_ix)
            .and_then(|row| row.cells.get(orig_col))
        {
            Some(cell) if !cell.is_null => (cell.text.clone(), false),
            _ => (SharedString::from("NULL"), true),
        };

        let text_color = if is_in_selected_row {
            if is_null {
                hsla(0., 0., 1., 0.75)
            } else {
                hsla(0., 0., 1., 1.0)
            }
        } else if is_null {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        };

        base.child(
            div()
                .w_full()
                .overflow_hidden()
                .text_sm()
                .whitespace_nowrap()
                .text_color(text_color)
                .when(is_null, |el| el.italic())
                .child(text),
        )
        .children(range_border_overlay)
        .into_any_element()
    }
}
