use super::*;

impl DbmApp {
    pub(super) fn render_designer_fields_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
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
}
