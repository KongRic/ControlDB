use std::cmp::Ordering;

use dbm_core::{CellValue, QueryResult};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::*;

use crate::ui::app_view::DbmApp;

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
/// supports instant client-side filtering & column sorting while preserving the
/// original row index for Cell Inspector, Copy, Inline Update, and Row Delete.
pub struct QueryResultDelegate {
    columns: Vec<Column>,
    col_names: Vec<SharedString>,
    rows: Vec<RenderedRow>,
    sort: Option<(usize, bool)>,
    app: WeakEntity<DbmApp>,
    tab_id: u64,
}

impl QueryResultDelegate {
    pub fn from_result(
        result: &QueryResult,
        filter: &str,
        sort: Option<(usize, bool)>,
        app: WeakEntity<DbmApp>,
        tab_id: u64,
    ) -> Self {
        let col_names: Vec<SharedString> = result
            .columns
            .iter()
            .map(|c| SharedString::from(c.name.clone()))
            .collect();

        let columns = result
            .columns
            .iter()
            .enumerate()
            .map(|(idx, col)| {
                let width = ((col.name.len() as f32) * 9.5 + 64.0).clamp(120.0, 280.0);
                Column::new(format!("col-{idx}"), col.name.clone()).width(width)
            })
            .collect();

        let rows = build_rendered_rows(result, filter, sort);

        Self {
            columns,
            col_names,
            rows,
            sort,
            app,
            tab_id,
        }
    }

    /// Re-filters and re-sorts rows in-place when the column schema is unchanged,
    /// preserving the existing `TableState` horizontal/vertical scroll offsets and column widths.
    pub fn update_rows_in_place(
        &mut self,
        result: &QueryResult,
        filter: &str,
        sort: Option<(usize, bool)>,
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

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let cell = self.rows.get(row_ix)?.cells.get(col_ix)?;
        Some(cell.text.clone())
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let app = self.app.clone();
        let tab_id = self.tab_id;
        let name = self
            .col_names
            .get(col_ix)
            .cloned()
            .unwrap_or_else(|| SharedString::from(""));
        let sort_indicator = match self.sort {
            Some((c, true)) if c == col_ix => Some("↑"),
            Some((c, false)) if c == col_ix => Some("↓"),
            _ => None,
        };

        div()
            .size_full()
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_1()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.toggle_result_sort(tab_id, col_ix, window, cx);
                });
            })
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .whitespace_nowrap()
                    .child(name),
            )
            .children(sort_indicator.map(|arrow| {
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().blue)
                    .child(arrow)
            }))
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let app = self.app.clone();
        let tab_id = self.tab_id;
        let original_row_ix = self
            .rows
            .get(row_ix)
            .map(|r| r.original_row_ix)
            .unwrap_or(row_ix);

        let base = div()
            .size_full()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let is_double = event.click_count >= 2;
                let _ = app.update(cx, |this, cx| {
                    this.select_result_cell(tab_id, original_row_ix, col_ix, window, cx);
                    if is_double {
                        this.focus_cell_inline_edit(tab_id, window, cx);
                    }
                });
            });

        if let Some(cell) = self
            .rows
            .get(row_ix)
            .and_then(|row| row.cells.get(col_ix))
        {
            if cell.is_null {
                base.text_sm()
                    .italic()
                    .text_color(cx.theme().muted_foreground)
                    .child("NULL")
            } else {
                base.text_sm()
                    .text_color(cx.theme().foreground)
                    .whitespace_nowrap()
                    .child(cell.text.clone())
            }
        } else {
            base.text_sm()
                .italic()
                .text_color(cx.theme().muted_foreground)
                .child("NULL")
        }
    }
}
