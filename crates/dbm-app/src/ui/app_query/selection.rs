use super::*;

impl DbmApp {
    pub(crate) fn sync_result_table_selection(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        let payload = self.tabs.iter().find(|t| t.id == tab_id).and_then(|t| {
            t.result_table.clone().map(|tbl| {
                (
                    tbl,
                    t.selected_cell,
                    t.selected_cell_range,
                    t.selected_rows.clone(),
                    t.selected_cols.clone(),
                )
            })
        });
        if let Some((tbl, selected_cell, selected_cell_range, selected_rows, selected_cols)) = payload
        {
            tbl.update(cx, |table, cx| {
                table.delegate_mut().sync_selection(
                    selected_cell,
                    selected_cell_range,
                    selected_rows,
                    selected_cols,
                );
                cx.notify();
            });
        }
        cx.notify();
    }

    pub(crate) fn has_active_result_selection(&self) -> bool {
        self.active_tab().is_some_and(|t| {
            t.selected_cell.is_some()
                || t.selected_cell_range.is_some()
                || !t.selected_rows.is_empty()
                || !t.selected_cols.is_empty()
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn select_result_cell_with_modifiers(
        &mut self,
        tab_id: u64,
        visual_row_ix: usize,
        visual_col_ix: usize,
        orig_row_ix: usize,
        orig_col: usize,
        is_cmd: bool,
        is_shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.result_context_menu = None;
        self.sidebar_context_menu = None;
        self.toolbar_dropdown = None;
        window.focus(&self.result_table_focus, cx);

        let cell_text = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| match &t.query_state {
                QueryExecutionState::Success(res) => res
                    .rows
                    .get(orig_row_ix)
                    .and_then(|r| r.get(orig_col))
                    .map(|c| c.display_text()),
                _ => None,
            });

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cols.clear();
            tab.col_selection_anchor = None;
            let prev_cell_row = tab.selected_cell.map(|(r, _)| r);
            tab.selected_cell = Some((orig_row_ix, orig_col));

            if is_shift && !is_cmd {
                // Shift+Click extends a rectangular cell range from the anchor cell.
                let anchor = tab
                    .selected_cell_range
                    .map(|(a, _)| a)
                    .unwrap_or((visual_row_ix, visual_col_ix));
                tab.selected_rows.clear();
                tab.selected_cell_range = Some((anchor, (visual_row_ix, visual_col_ix)));
                tab.row_selection_anchor = Some(anchor.0);
                tab.result_selection_mode = ResultSelectionMode::Cell;
                self.result_drag_mode = ResultDragMode::Cells { tab_id };
            } else if is_cmd {
                tab.selected_cell_range = None;
                if tab.selected_rows.is_empty()
                    && let Some(prev_r) = prev_cell_row
                    && prev_r != orig_row_ix
                {
                    tab.selected_rows.insert(prev_r);
                }
                if !tab.selected_rows.remove(&orig_row_ix) {
                    tab.selected_rows.insert(orig_row_ix);
                }
                tab.row_selection_anchor = Some(visual_row_ix);
                tab.result_selection_mode = if tab.selected_rows.is_empty() {
                    tab.selected_cell = None;
                    ResultSelectionMode::None
                } else {
                    ResultSelectionMode::Rows
                };
                self.result_drag_mode = ResultDragMode::None;
            } else {
                // Plain click selects ONLY this cell and begins drag-selection for multi-cell range.
                tab.selected_rows.clear();
                tab.selected_cell_range = Some(((visual_row_ix, visual_col_ix), (visual_row_ix, visual_col_ix)));
                tab.row_selection_anchor = Some(visual_row_ix);
                tab.result_selection_mode = ResultSelectionMode::Cell;
                self.result_drag_mode = ResultDragMode::Cells { tab_id };
            }
        }

        if let Some(text) = cell_text {
            self.cell_edit_input
                .update(cx, |inp, cx| inp.set_value(text, window, cx));
        }
        self.sync_result_table_selection(tab_id, cx);
    }

    pub(crate) fn extend_result_cell_drag(
        &mut self,
        tab_id: u64,
        visual_row_ix: usize,
        visual_col_ix: usize,
        cx: &mut Context<Self>,
    ) {
        if self.result_drag_mode != (ResultDragMode::Cells { tab_id }) {
            return;
        }
        let changed = if let Some(tab) = self.tab_by_id_mut(tab_id) {
            let anchor = tab
                .selected_cell_range
                .map(|(a, _)| a)
                .unwrap_or((visual_row_ix, visual_col_ix));
            let next = Some((anchor, (visual_row_ix, visual_col_ix)));
            if tab.selected_cell_range == next {
                false
            } else {
                tab.selected_cell_range = next;
                tab.selected_rows.clear();
                tab.selected_cols.clear();
                tab.result_selection_mode = ResultSelectionMode::Cell;
                true
            }
        } else {
            false
        };
        if changed {
            self.sync_result_table_selection(tab_id, cx);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn select_result_row_with_modifiers(
        &mut self,
        tab_id: u64,
        visual_row_ix: usize,
        orig_row_ix: usize,
        is_cmd: bool,
        is_shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.result_context_menu = None;
        self.sidebar_context_menu = None;
        self.toolbar_dropdown = None;
        window.focus(&self.result_table_focus, cx);

        let visual_rows = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| self.tab_visual_order(t, cx).0)
            .unwrap_or_default();

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cols.clear();
            tab.col_selection_anchor = None;
            tab.selected_cell = None;
            tab.selected_cell_range = None;

            if is_shift {
                let anchor = tab.row_selection_anchor.unwrap_or(visual_row_ix);
                let (lo, hi) = if anchor <= visual_row_ix {
                    (anchor, visual_row_ix)
                } else {
                    (visual_row_ix, anchor)
                };
                if !is_cmd {
                    tab.selected_rows.clear();
                }
                for vr in lo..=hi {
                    if let Some(&orig) = visual_rows.get(vr) {
                        tab.selected_rows.insert(orig);
                    }
                }
                tab.row_selection_anchor = Some(anchor);
                tab.result_selection_mode = ResultSelectionMode::Rows;
                self.result_drag_mode = ResultDragMode::Rows { tab_id };
            } else if is_cmd {
                if !tab.selected_rows.remove(&orig_row_ix) {
                    tab.selected_rows.insert(orig_row_ix);
                }
                tab.row_selection_anchor = Some(visual_row_ix);
                tab.result_selection_mode = if tab.selected_rows.is_empty() {
                    ResultSelectionMode::None
                } else {
                    ResultSelectionMode::Rows
                };
                self.result_drag_mode = ResultDragMode::None;
            } else {
                tab.selected_rows.clear();
                tab.selected_rows.insert(orig_row_ix);
                tab.row_selection_anchor = Some(visual_row_ix);
                tab.result_selection_mode = ResultSelectionMode::Rows;
                self.result_drag_mode = ResultDragMode::Rows { tab_id };
            }
        }
        self.sync_result_table_selection(tab_id, cx);
    }

    pub(crate) fn extend_result_row_drag(
        &mut self,
        tab_id: u64,
        visual_row_ix: usize,
        cx: &mut Context<Self>,
    ) {
        if self.result_drag_mode != (ResultDragMode::Rows { tab_id }) {
            return;
        }
        let visual_rows = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| self.tab_visual_order(t, cx).0)
            .unwrap_or_default();
        let changed = if let Some(tab) = self.tab_by_id_mut(tab_id) {
            let anchor = tab.row_selection_anchor.unwrap_or(visual_row_ix);
            let (lo, hi) = if anchor <= visual_row_ix {
                (anchor, visual_row_ix)
            } else {
                (visual_row_ix, anchor)
            };
            let mut next_rows = HashSet::with_capacity(hi - lo + 1);
            for vr in lo..=hi {
                if let Some(&orig) = visual_rows.get(vr) {
                    next_rows.insert(orig);
                }
            }
            if tab.selected_rows == next_rows {
                false
            } else {
                tab.selected_rows = next_rows;
                tab.selected_cell = None;
                tab.selected_cell_range = None;
                tab.selected_cols.clear();
                tab.result_selection_mode = ResultSelectionMode::Rows;
                true
            }
        } else {
            false
        };
        if changed {
            self.sync_result_table_selection(tab_id, cx);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn select_result_column(
        &mut self,
        tab_id: u64,
        visual_col_ix: usize,
        orig_col: usize,
        is_cmd: bool,
        is_shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.result_context_menu = None;
        self.sidebar_context_menu = None;
        self.toolbar_dropdown = None;
        window.focus(&self.result_table_focus, cx);

        let visual_cols = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| self.tab_visual_order(t, cx).1)
            .unwrap_or_default();

        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cell = None;
            tab.selected_cell_range = None;
            tab.selected_rows.clear();
            tab.row_selection_anchor = None;

            if is_shift {
                let anchor = tab.col_selection_anchor.unwrap_or(visual_col_ix);
                let (lo, hi) = if anchor <= visual_col_ix {
                    (anchor, visual_col_ix)
                } else {
                    (visual_col_ix, anchor)
                };
                if !is_cmd {
                    tab.selected_cols.clear();
                }
                for vc in lo..=hi {
                    if let Some(&orig) = visual_cols.get(vc) {
                        tab.selected_cols.insert(orig);
                    }
                }
                tab.col_selection_anchor = Some(anchor);
                tab.result_selection_mode = ResultSelectionMode::Columns;
            } else if is_cmd {
                if !tab.selected_cols.remove(&orig_col) {
                    tab.selected_cols.insert(orig_col);
                }
                tab.col_selection_anchor = Some(visual_col_ix);
                tab.result_selection_mode = if tab.selected_cols.is_empty() {
                    ResultSelectionMode::None
                } else {
                    ResultSelectionMode::Columns
                };
            } else {
                tab.selected_cols.clear();
                tab.selected_cols.insert(orig_col);
                tab.col_selection_anchor = Some(visual_col_ix);
                tab.result_selection_mode = ResultSelectionMode::Columns;
            }
        }
        self.sync_result_table_selection(tab_id, cx);
    }

    pub(crate) fn select_all_result_rows(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let tab_id = tab.id;
        let (visual_rows, _) = self.tab_visual_order(tab, cx);
        if visual_rows.is_empty() {
            return false;
        }
        let count = visual_rows.len();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cell = None;
            tab.selected_cell_range = None;
            tab.selected_cols.clear();
            tab.col_selection_anchor = None;
            tab.selected_rows = visual_rows.into_iter().collect();
            tab.row_selection_anchor = Some(0);
            tab.result_selection_mode = ResultSelectionMode::Rows;
        }
        self.sync_result_table_selection(tab_id, cx);
        let msg = if self.workspace.locale == Locale::ZhCn {
            format!("已全选 {count} 行（按 ⌘C 复制，⌘⇧C 含表头复制）")
        } else {
            format!("Selected all {count} rows (⌘C to copy, ⌘⇧C with headers)")
        };
        self.set_copy_status(tab_id, msg, cx);
        true
    }

    pub(crate) fn select_all_result_columns(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        let tab_id = tab.id;
        let (_, visual_cols) = self.tab_visual_order(tab, cx);
        if visual_cols.is_empty() {
            return false;
        }
        let count = visual_cols.len();
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cell = None;
            tab.selected_cell_range = None;
            tab.selected_rows.clear();
            tab.row_selection_anchor = None;
            tab.selected_cols = visual_cols.into_iter().collect();
            tab.col_selection_anchor = Some(0);
            tab.result_selection_mode = ResultSelectionMode::Columns;
        }
        self.sync_result_table_selection(tab_id, cx);
        let msg = if self.workspace.locale == Locale::ZhCn {
            format!("已全选 {count} 列（按 ⌘C 复制数据，右键可复制列名）")
        } else {
            format!("Selected all {count} columns")
        };
        self.set_copy_status(tab_id, msg, cx);
        true
    }

    pub(crate) fn open_result_header_context_menu(
        &mut self,
        tab_id: u64,
        orig_col: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_context_menu = None;
        self.toolbar_dropdown = None;
        window.focus(&self.result_table_focus, cx);

        let already_selected = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .is_some_and(|t| t.selected_cols.contains(&orig_col));
        if !already_selected {
            if let Some(tab) = self.tab_by_id_mut(tab_id) {
                tab.selected_cell = None;
                tab.selected_cell_range = None;
                tab.selected_rows.clear();
                tab.row_selection_anchor = None;
                tab.selected_cols.clear();
                tab.selected_cols.insert(orig_col);
                tab.result_selection_mode = ResultSelectionMode::Columns;
            }
            self.sync_result_table_selection(tab_id, cx);
        }

        self.result_context_menu = Some(ResultContextMenu::Header {
            tab_id,
            orig_col,
            position,
        });
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_result_row_context_menu(
        &mut self,
        tab_id: u64,
        visual_row_ix: usize,
        orig_row_ix: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_context_menu = None;
        self.toolbar_dropdown = None;
        window.focus(&self.result_table_focus, cx);

        let already_in_rows = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .is_some_and(|t| t.selected_rows.contains(&orig_row_ix));
        if !already_in_rows {
            self.select_result_row_with_modifiers(
                tab_id,
                visual_row_ix,
                orig_row_ix,
                false,
                false,
                window,
                cx,
            );
            self.result_drag_mode = ResultDragMode::None;
        }

        self.result_context_menu = Some(ResultContextMenu::Cell {
            tab_id,
            row_ix: orig_row_ix,
            col_ix: 0,
            position,
        });
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_result_cell_context_menu(
        &mut self,
        tab_id: u64,
        visual_row_ix: usize,
        visual_col_ix: usize,
        orig_row_ix: usize,
        orig_col: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_context_menu = None;
        self.toolbar_dropdown = None;
        window.focus(&self.result_table_focus, cx);

        let (already_in_rows, already_in_range) = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| {
                let in_rows = t.selected_rows.contains(&orig_row_ix);
                let in_range = t.selected_cell_range.is_some_and(|((r1, c1), (r2, c2))| {
                    visual_row_ix >= r1.min(r2)
                        && visual_row_ix <= r1.max(r2)
                        && visual_col_ix >= c1.min(c2)
                        && visual_col_ix <= c1.max(c2)
                });
                (in_rows, in_range)
            })
            .unwrap_or((false, false));

        if !already_in_rows && !already_in_range {
            self.select_result_cell_with_modifiers(
                tab_id,
                visual_row_ix,
                visual_col_ix,
                orig_row_ix,
                orig_col,
                false,
                false,
                window,
                cx,
            );
            self.result_drag_mode = ResultDragMode::None;
        } else {
            if let Some(tab) = self.tab_by_id_mut(tab_id) {
                tab.selected_cell = Some((orig_row_ix, orig_col));
            }
            self.sync_result_table_selection(tab_id, cx);
        }

        self.result_context_menu = Some(ResultContextMenu::Cell {
            tab_id,
            row_ix: orig_row_ix,
            col_ix: orig_col,
            position,
        });
        cx.notify();
    }

    pub(crate) fn render_result_context_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.result_context_menu.clone()?;
        let is_zh = self.workspace.locale == Locale::ZhCn;

        let position = match &menu {
            ResultContextMenu::Header { position, .. }
            | ResultContextMenu::Cell { position, .. } => *position,
        };

        let mut card = div()
            .id("result-context-menu-card")
            .absolute()
            .left(position.x)
            .top(position.y)
            .w(px(232.))
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            });

        match menu {
            ResultContextMenu::Header {
                tab_id, orig_col, ..
            } => {
                let col_count = self
                    .tabs
                    .iter()
                    .find(|t| t.id == tab_id)
                    .map(|t| t.selected_cols.len())
                    .unwrap_or(1)
                    .max(1);

                let copy_names_label = if col_count > 1 {
                    if is_zh {
                        format!("复制选中列名 ({col_count} 列)")
                    } else {
                        format!("Copy Column Names ({col_count})")
                    }
                } else if is_zh {
                    "复制列名".to_string()
                } else {
                    "Copy Column Name".to_string()
                };
                let copy_col_data_label = if col_count > 1 {
                    if is_zh {
                        format!("复制选中列数据 ({col_count} 列)  ⌘C")
                    } else {
                        format!("Copy Selected Columns ({col_count})  ⌘C")
                    }
                } else if is_zh {
                    "复制该列数据  ⌘C".to_string()
                } else {
                    "Copy Column Data  ⌘C".to_string()
                };
                let copy_col_with_hdr_label = if col_count > 1 {
                    if is_zh {
                        "复制选中列（含列名）  ⌘⇧C".to_string()
                    } else {
                        "Copy Columns with Headers  ⌘⇧C".to_string()
                    }
                } else if is_zh {
                    "复制该列（含列名）  ⌘⇧C".to_string()
                } else {
                    "Copy Column with Header  ⌘⇧C".to_string()
                };

                card = card
                    .child(ctx_menu_item(
                        "ctx-res-copy-col-names",
                        copy_names_label,
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.result_context_menu = None;
                            if col_count > 1 {
                                this.copy_selected_column_names(cx);
                            } else {
                                this.copy_single_column_name(orig_col, cx);
                            }
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-res-copy-col-data",
                        copy_col_data_label,
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_selected_columns_data(false, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-res-copy-col-data-hdr",
                        copy_col_with_hdr_label,
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_selected_columns_data(true, cx);
                        }),
                    ))
                    .child(div().my_1().h(px(1.)).bg(cx.theme().border))
                    .child(ctx_menu_item(
                        "ctx-res-select-all-cols",
                        if is_zh {
                            "全选所有列"
                        } else {
                            "Select All Columns"
                        },
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            this.select_all_result_columns(cx);
                        }),
                    ));
            }
            ResultContextMenu::Cell {
                tab_id, col_ix, ..
            } => {
                let (selected_row_count, is_cell_mode, range_dims) = self
                    .tabs
                    .iter()
                    .find(|t| t.id == tab_id)
                    .map(|t| {
                        let dims = t.selected_cell_range.and_then(|((r1, c1), (r2, c2))| {
                            let rows = r1.abs_diff(r2) + 1;
                            let cols = c1.abs_diff(c2) + 1;
                            (rows > 1 || cols > 1).then_some((rows, cols))
                        });
                        (
                            t.selected_rows.len(),
                            t.result_selection_mode == ResultSelectionMode::Cell,
                            dims,
                        )
                    })
                    .unwrap_or((0, true, None));
                let row_count = selected_row_count.max(1);

                let copy_cell_label = if let Some((r_cnt, c_cnt)) = range_dims {
                    if is_zh {
                        format!("复制选中区域 ({r_cnt}×{c_cnt})  ⌘C")
                    } else {
                        format!("Copy Selection ({r_cnt}×{c_cnt})  ⌘C")
                    }
                } else if is_cell_mode {
                    if is_zh {
                        "复制单元格  ⌘C".to_string()
                    } else {
                        "Copy Cell  ⌘C".to_string()
                    }
                } else if is_zh {
                    "复制单元格".to_string()
                } else {
                    "Copy Cell".to_string()
                };
                let copy_rows_label = if row_count > 1 {
                    if is_zh {
                        format!("复制选中行 ({row_count} 行)  ⌘C")
                    } else {
                        format!("Copy Selected Rows ({row_count})  ⌘C")
                    }
                } else if !is_cell_mode {
                    if is_zh {
                        "复制当前行 (TSV)  ⌘C".to_string()
                    } else {
                        "Copy Row (TSV)  ⌘C".to_string()
                    }
                } else if is_zh {
                    "复制当前行 (TSV)".to_string()
                } else {
                    "Copy Row (TSV)".to_string()
                };
                let copy_rows_hdr_label = if row_count > 1 {
                    if is_zh {
                        "复制选中行（含表头）  ⌘⇧C".to_string()
                    } else {
                        "Copy Rows with Headers  ⌘⇧C".to_string()
                    }
                } else if is_zh {
                    "复制当前行（含表头）  ⌘⇧C".to_string()
                } else {
                    "Copy Row with Headers  ⌘⇧C".to_string()
                };

                card = card
                    .child(ctx_menu_item(
                        "ctx-res-copy-cell",
                        copy_cell_label,
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            if !this.copy_selected_cell_range_tsv(false, cx) {
                                this.copy_selected_cell(cx);
                            }
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-res-copy-rows",
                        copy_rows_label,
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_selected_rows_tsv(false, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-res-copy-rows-hdr",
                        copy_rows_hdr_label,
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_selected_rows_tsv(true, cx);
                        }),
                    ))
                    .child(div().my_1().h(px(1.)).bg(cx.theme().border))
                    .child(ctx_menu_item(
                        "ctx-res-copy-this-col-name",
                        if is_zh {
                            "复制当前列名"
                        } else {
                            "Copy Column Name"
                        },
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_single_column_name(col_ix, cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-res-copy-this-col-data",
                        if is_zh {
                            "复制当前列数据"
                        } else {
                            "Copy Column Data"
                        },
                        false,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_single_column_data(col_ix, false, cx);
                        }),
                    ))
                    .child(div().my_1().h(px(1.)).bg(cx.theme().border))
                    .child(ctx_menu_item(
                        "ctx-res-copy-json",
                        if row_count > 1 {
                            if is_zh {
                                format!("复制选中行为 JSON ({row_count} 行)")
                            } else {
                                format!("Copy Rows as JSON ({row_count})")
                            }
                        } else if is_zh {
                            "复制为 JSON".to_string()
                        } else {
                            "Copy as JSON".to_string()
                        },
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_selected_row_json(cx);
                        }),
                    ))
                    .child(ctx_menu_item(
                        "ctx-res-copy-insert",
                        if row_count > 1 {
                            if is_zh {
                                format!("复制选中行为 INSERT SQL ({row_count} 行)")
                            } else {
                                format!("Copy Rows as INSERT SQL ({row_count})")
                            }
                        } else if is_zh {
                            "复制为 INSERT SQL".to_string()
                        } else {
                            "Copy as INSERT SQL".to_string()
                        },
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            this.copy_selected_row_insert(cx);
                        }),
                    ))
                    .child(div().my_1().h(px(1.)).bg(cx.theme().border))
                    .child(ctx_menu_item(
                        "ctx-res-select-all-rows",
                        if is_zh {
                            "全选所有行  ⌘A"
                        } else {
                            "Select All Rows  ⌘A"
                        },
                        false,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.result_context_menu = None;
                            this.select_all_result_rows(cx);
                        }),
                    ));
            }
        }

        Some(
            div()
                .id("result-context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.result_context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.result_context_menu = None;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    pub(crate) fn clear_selected_cell(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.selected_cell = None;
            tab.selected_cell_range = None;
            tab.selected_rows.clear();
            tab.selected_cols.clear();
            tab.row_selection_anchor = None;
            tab.col_selection_anchor = None;
            tab.result_selection_mode = ResultSelectionMode::None;
        }
        self.sync_result_table_selection(tab_id, cx);
    }
}
