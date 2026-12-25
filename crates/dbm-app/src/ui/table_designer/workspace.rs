use super::*;

impl DbmApp {
    /// Render the full Navicat-style Table Designer inside the active workspace tab.
    pub(crate) fn render_table_designer_workspace(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locale = self.workspace.locale;
        let tab_id = self.active_tab_id;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let kind = designer.kind;
        let database = designer.database.clone();
        let mode = designer.mode;
        let is_create = matches!(
            mode,
            TableDesignerMode::CreateTable | TableDesignerMode::AlterTable
        );
        let active_subtab = designer.active_subtab;
        let selected_field_idx = designer
            .selected_field_idx
            .min(designer.columns.len().saturating_sub(1));
        let col_count = designer.columns.len();
        let idx_count = designer.indexes.len();
        let fk_count = designer.foreign_keys.len();
        let table_name_input = designer.table_name_input.clone();
        let ddl_preview = designer.preview_ddl(cx);
        let tab_status = self
            .active_tab()
            .and_then(|t| t.status_message.clone())
            .or_else(|| self.workspace.status_message.clone())
            .unwrap_or_else(|| locale.status_ready_short().to_string());

        let supports_fk = matches!(
            kind,
            DatabaseKind::MySql | DatabaseKind::PostgreSql | DatabaseKind::Sqlite
        );

        let subtab_body: AnyElement = match active_subtab {
            DesignerSubTab::Fields => self.render_designer_fields_pane(tab_id, cx),
            DesignerSubTab::Indexes => self.render_designer_indexes_pane(tab_id, cx),
            DesignerSubTab::ForeignKeys => self.render_designer_fks_pane(tab_id, cx),
            DesignerSubTab::Options => self.render_designer_options_pane(tab_id, cx),
            DesignerSubTab::SqlPreview => {
                self.render_designer_sql_preview_pane(ddl_preview.clone(), cx)
            }
        };

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(cx.theme().background)
            // 1. Navicat Top Designer Toolbar
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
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
                                Button::new("td-save-btn")
                                    .small()
                                    .primary()
                                    .label(locale.t("td_btn_save"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.execute_active_designer_ddl(window, cx);
                                    })),
                            )
                            .when(active_subtab == DesignerSubTab::Fields, |el| {
                                el.child(
                                    Button::new("td-add-field-btn")
                                        .small()
                                        .outline()
                                        .label(locale.t("td_btn_add_field"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_field(tab_id, false, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-insert-field-btn")
                                        .small()
                                        .ghost()
                                        .label(locale.t("td_btn_insert_field"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_field(tab_id, true, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-del-field-btn")
                                        .small()
                                        .ghost()
                                        .label(locale.t("td_btn_del_field"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.designer_delete_selected_field(tab_id, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-move-up-btn")
                                        .small()
                                        .ghost()
                                        .label("↑")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.designer_move_field(tab_id, -1, cx);
                                        })),
                                )
                                .child(
                                    Button::new("td-move-down-btn")
                                        .small()
                                        .ghost()
                                        .label("↓")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.designer_move_field(tab_id, 1, cx);
                                        })),
                                )
                                .when(is_create, |el| {
                                    el.child(
                                        Button::new("td-toggle-pk-btn")
                                            .small()
                                            .outline()
                                            .label(locale.t("td_flag_pk"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(tab) = this.tab_by_id_mut(tab_id)
                                                    && let Some(d) = tab.designer.as_mut()
                                                    && let Some(row) =
                                                        d.columns.get_mut(selected_field_idx)
                                                {
                                                    row.primary_key = !row.primary_key;
                                                    if row.primary_key {
                                                        row.nullable = false;
                                                    }
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                })
                            })
                            .when(active_subtab == DesignerSubTab::Indexes, |el| {
                                el.child(
                                    Button::new("td-add-idx-btn")
                                        .small()
                                        .outline()
                                        .label(locale.t("td_btn_add_idx"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_index(tab_id, window, cx);
                                        })),
                                )
                            })
                            .when(active_subtab == DesignerSubTab::ForeignKeys, |el| {
                                el.child(
                                    Button::new("td-add-fk-btn")
                                        .small()
                                        .outline()
                                        .label(locale.t("td_btn_add_fk"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.designer_add_fk(tab_id, window, cx);
                                        })),
                                )
                            }),
                    )
                    // Right side: Table Name input + Engine & DB badge
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(locale.t("td_table_label")),
                            )
                            .child(div().w(px(200.)).child(Input::new(&table_name_input).small()))
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(cx.theme().blue.opacity(0.12))
                                    .text_xs()
                                    .text_color(cx.theme().blue)
                                    .child(format!("{} · {database}", kind.label())),
                            ),
                    ),
            )
            // 2. Navicat Sub-Tab Bar (字段 | 索引 | 外键 | 选项 | SQL 预览)
            .child(
                div()
                    .px_3()
                    .pt_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(designer_subtab_pill(
                        "td-sub-fields",
                        format!("{} ({col_count})", locale.t("td_subtab_fields")),
                        active_subtab == DesignerSubTab::Fields,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.designer_dropdown = None;
                            if let Some(d) =
                                this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                            {
                                d.active_subtab = DesignerSubTab::Fields;
                                cx.notify();
                            }
                        }),
                    ))
                    .when(is_create, |el| {
                        el.child(designer_subtab_pill(
                            "td-sub-indexes",
                            format!("{} ({idx_count})", locale.t("td_subtab_indexes")),
                            active_subtab == DesignerSubTab::Indexes,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.designer_dropdown = None;
                                if let Some(d) =
                                    this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                                {
                                    d.active_subtab = DesignerSubTab::Indexes;
                                    cx.notify();
                                }
                            }),
                        ))
                        .when(supports_fk, |el| {
                            el.child(designer_subtab_pill(
                                "td-sub-fks",
                                format!("{} ({fk_count})", locale.t("td_subtab_fks")),
                                active_subtab == DesignerSubTab::ForeignKeys,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    this.designer_dropdown = None;
                                    if let Some(d) = this
                                        .tab_by_id_mut(tab_id)
                                        .and_then(|t| t.designer.as_mut())
                                    {
                                        d.active_subtab = DesignerSubTab::ForeignKeys;
                                        cx.notify();
                                    }
                                }),
                            ))
                        })
                        .child(designer_subtab_pill(
                            "td-sub-options",
                            locale.t("td_subtab_options"),
                            active_subtab == DesignerSubTab::Options,
                            cx,
                            cx.listener(move |this, _, _, cx| {
                                this.designer_dropdown = None;
                                if let Some(d) =
                                    this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                                {
                                    d.active_subtab = DesignerSubTab::Options;
                                    cx.notify();
                                }
                            }),
                        ))
                    })
                    .child(designer_subtab_pill(
                        "td-sub-sql",
                        locale.t("td_subtab_sql"),
                        active_subtab == DesignerSubTab::SqlPreview,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            this.designer_dropdown = None;
                            if let Some(d) =
                                this.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
                            {
                                d.active_subtab = DesignerSubTab::SqlPreview;
                                cx.notify();
                            }
                        }),
                    )),
            )
            // 3. Active Sub-Tab Body
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(subtab_body),
            )
            // 4. Compact Bottom Status Bar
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
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(tab_status),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("td-open-in-sql-btn")
                                    .xsmall()
                                    .ghost()
                                    .label(locale.t("td_open_in_sql"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let ddl = ddl_preview.clone();
                                        this.load_sql_into_new_query_tab(ddl, window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_designer_sql_preview_pane(
        &mut self,
        ddl_preview: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locale = self.workspace.locale;
        let ddl_for_copy = ddl_preview.clone();
        div()
            .flex_1()
            .min_h_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(locale.t("td_sql_preview_hint")),
                    )
                    .child(
                        Button::new("td-copy-ddl-btn")
                            .xsmall()
                            .outline()
                            .label(locale.t("td_copy_sql"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    ddl_for_copy.clone(),
                                ));
                                this.workspace.status_message =
                                    Some(this.workspace.locale.status_copied().into());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("td-sql-preview-full-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().sidebar)
                    .text_sm()
                    .text_color(cx.theme().foreground)
                    .child(ddl_preview),
            )
            .into_any_element()
    }

    // --- Table Designer Mutations ---

    pub(crate) fn designer_add_field(
        &mut self,
        tab_id: u64,
        insert_above: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next_idx = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.designer.as_ref())
            .map(|d| d.columns.len() + 1)
            .unwrap_or(1);
        let row = DesignerColumnRow::new(
            &format!("col_{next_idx}"),
            "VARCHAR",
            "255",
            "",
            true,
            false,
            false,
            "",
            "",
            window,
            cx,
        );
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            if insert_above && d.selected_field_idx <= d.columns.len() {
                let pos = d.selected_field_idx;
                d.columns.insert(pos, row);
            } else {
                d.columns.push(row);
                d.selected_field_idx = d.columns.len().saturating_sub(1);
            }
            cx.notify();
        }
    }

    pub(crate) fn designer_delete_selected_field(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
            && d.columns.len() > 1
            && d.selected_field_idx < d.columns.len()
        {
            d.columns.remove(d.selected_field_idx);
            d.selected_field_idx = d.selected_field_idx.min(d.columns.len().saturating_sub(1));
            cx.notify();
        }
    }

    pub(crate) fn designer_move_field(
        &mut self,
        tab_id: u64,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            let cur = d.selected_field_idx;
            let target = cur as isize + delta;
            if target >= 0 && (target as usize) < d.columns.len() {
                d.columns.swap(cur, target as usize);
                d.selected_field_idx = target as usize;
                cx.notify();
            }
        }
    }

    pub(crate) fn designer_add_index(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next_num = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.designer.as_ref())
            .map(|d| d.indexes.len() + 1)
            .unwrap_or(1);
        let row = DesignerIndexRow::new(next_num, window, cx);
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            d.indexes.push(row);
            d.selected_index_idx = d.indexes.len().saturating_sub(1);
            cx.notify();
        }
    }

    pub(crate) fn designer_add_fk(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (next_num, db) = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.designer.as_ref())
            .map(|d| (d.foreign_keys.len() + 1, d.database.clone()))
            .unwrap_or((1, String::new()));
        let row = DesignerFkRow::new(next_num, &db, window, cx);
        if let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut()) {
            d.foreign_keys.push(row);
            d.selected_fk_idx = d.foreign_keys.len().saturating_sub(1);
            cx.notify();
        }
    }
}
