use super::*;

impl DbmApp {
    pub(crate) fn open_designer_dropdown(
        &mut self,
        tab_id: u64,
        target: DesignerDropdownTarget,
        position: Point<Pixels>,
        width: Pixels,
        options: Vec<(String, String)>,
        current: String,
        cx: &mut Context<Self>,
    ) {
        if let DesignerDropdownTarget::FieldType(idx) = target
            && let Some(d) = self.tab_by_id_mut(tab_id).and_then(|t| t.designer.as_mut())
        {
            d.selected_field_idx = idx;
        }
        self.designer_dropdown = Some(DesignerDropdownState {
            tab_id,
            target,
            position,
            width,
            options,
            current,
        });
        cx.notify();
    }

    pub(crate) fn apply_designer_dropdown_selection(
        &mut self,
        tab_id: u64,
        target: DesignerDropdownTarget,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.designer_dropdown = None;
        let len_dec_sync = if let Some(d) = self
            .tab_by_id_mut(tab_id)
            .and_then(|t| t.designer.as_mut())
        {
            match target {
                DesignerDropdownTarget::FieldType(idx) => {
                    if let Some(row) = d.columns.get_mut(idx) {
                        row.data_type = value.clone();
                        let (def_len, def_dec) = match value.as_str() {
                            "VARCHAR" => ("255", ""),
                            "CHAR" => ("32", ""),
                            "VARBINARY" | "BINARY" => ("64", ""),
                            "DECIMAL" | "NUMERIC" => ("10", "2"),
                            _ => ("", ""),
                        };
                        Some((
                            row.length_input.clone(),
                            row.decimals_input.clone(),
                            def_len,
                            def_dec,
                        ))
                    } else {
                        None
                    }
                }
                DesignerDropdownTarget::FieldCharset(idx) => {
                    if let Some(row) = d.columns.get_mut(idx) {
                        row.charset = value.clone();
                        row.collation = default_collation_for_charset(&value).to_string();
                    }
                    None
                }
                DesignerDropdownTarget::FieldCollation(idx) => {
                    if let Some(row) = d.columns.get_mut(idx) {
                        row.collation = value;
                    }
                    None
                }
                DesignerDropdownTarget::IndexType(idx) => {
                    if let Some(row) = d.indexes.get_mut(idx) {
                        row.index_type = value;
                    }
                    None
                }
                DesignerDropdownTarget::IndexMethod(idx) => {
                    if let Some(row) = d.indexes.get_mut(idx) {
                        row.index_method = value;
                    }
                    None
                }
                DesignerDropdownTarget::FkOnDelete(idx) => {
                    if let Some(row) = d.foreign_keys.get_mut(idx) {
                        row.on_delete = value;
                    }
                    None
                }
                DesignerDropdownTarget::FkOnUpdate(idx) => {
                    if let Some(row) = d.foreign_keys.get_mut(idx) {
                        row.on_update = value;
                    }
                    None
                }
                DesignerDropdownTarget::OptionEngine => {
                    d.options.engine = value;
                    None
                }
                DesignerDropdownTarget::OptionCharset => {
                    d.options.charset = value.clone();
                    d.options.collation = default_collation_for_charset(&value).to_string();
                    None
                }
                DesignerDropdownTarget::OptionCollation => {
                    d.options.collation = value;
                    None
                }
                DesignerDropdownTarget::OptionHoloOrientation => {
                    d.options.holo_orientation = value;
                    None
                }
                DesignerDropdownTarget::OptionDorisKeyModel => {
                    d.options.doris_key_model = value;
                    None
                }
            }
        } else {
            None
        };

        if let Some((l_in, d_in, def_len, def_dec)) = len_dec_sync {
            l_in.update(cx, |inp, cx| inp.set_value(def_len, window, cx));
            d_in.update(cx, |inp, cx| inp.set_value(def_dec, window, cx));
        }
        cx.notify();
    }

    pub(crate) fn render_designer_dropdown_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dd = self.designer_dropdown.clone()?;
        let tab_id = dd.tab_id;
        let target = dd.target.clone();
        let current = dd.current;
        let menu_w = dd.width.max(px(150.));

        let open_upward = matches!(
            dd.target,
            DesignerDropdownTarget::FieldCharset(_) | DesignerDropdownTarget::FieldCollation(_)
        );
        let card_h = px((dd.options.len().min(10) as f32) * 26.0 + 10.0);
        let top_y = if open_upward {
            (dd.position.y - card_h - px(16.)).max(px(40.))
        } else {
            dd.position.y + px(14.)
        };
        let left_x = (dd.position.x - px(24.)).max(px(12.));

        let card = div()
            .id("td-dropdown-card")
            .absolute()
            .left(left_x)
            .top(top_y)
            .w(menu_w)
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("td-dropdown-scroll")
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(dd.options.into_iter().enumerate().map(|(oi, (val, label))| {
                        let is_selected = val == current;
                        let target_c = target.clone();
                        div()
                            .id(SharedString::from(format!("td-dd-opt-{oi}")))
                            .mx_1()
                            .h(px(26.))
                            .px_2p5()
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
                            .text_xs()
                            .text_color(if is_selected {
                                cx.theme().blue
                            } else {
                                cx.theme().foreground
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_designer_dropdown_selection(
                                    tab_id,
                                    target_c.clone(),
                                    val.clone(),
                                    window,
                                    cx,
                                );
                            }))
                            .child(label)
                            .when(is_selected, |el| el.child("✓"))
                    })),
            );

        Some(
            div()
                .id("td-dropdown-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.designer_dropdown = None;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }
}
