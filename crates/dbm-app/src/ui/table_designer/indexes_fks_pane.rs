use super::*;

impl DbmApp {
    pub(super) fn render_designer_indexes_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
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

    pub(super) fn render_designer_fks_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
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
}
