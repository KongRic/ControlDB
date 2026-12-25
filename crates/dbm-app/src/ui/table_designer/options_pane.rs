use super::*;

impl DbmApp {
    pub(super) fn render_designer_options_pane(&mut self, tab_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let is_zh = self.workspace.locale == Locale::ZhCn;
        let Some(designer) = self.active_tab().and_then(|t| t.designer.as_ref()) else {
            return div().flex_1().into_any_element();
        };

        let kind = designer.kind;
        let o = &designer.options;
        let comment_in = o.comment_input.clone();
        let engine = o.engine.clone();
        let charset = o.charset.clone();
        let collation = o.collation.clone();
        let auto_inc_in = o.auto_inc_start_input.clone();
        let holo_orientation = o.holo_orientation.clone();
        let holo_dist_in = o.holo_distribution_input.clone();
        let holo_clus_in = o.holo_clustering_input.clone();
        let holo_evt_in = o.holo_event_time_input.clone();
        let holo_bm_in = o.holo_bitmap_input.clone();
        let holo_ttl_in = o.holo_ttl_input.clone();
        let doris_model = o.doris_key_model.clone();
        let doris_key_in = o.doris_key_cols_input.clone();
        let doris_dist_in = o.doris_dist_input.clone();
        let doris_bkt_in = o.doris_buckets_input.clone();
        let doris_rep_in = o.doris_repl_input.clone();
        let pg_unlogged = o.pg_unlogged;

        let default_lbl = if is_zh { "(默认)" } else { "(Default)" };
        let engine_opts = plain_options(MYSQL_ENGINES, None);
        let charset_opts = plain_options(MYSQL_CHARSETS, Some(default_lbl));
        let collation_opts =
            plain_options(mysql_collations_for_charset(&charset), Some(default_lbl));
        let holo_ori_opts = plain_options(HOLO_ORIENTATIONS, None);
        let doris_mdl_opts = plain_options(DORIS_KEY_MODELS, None);

        let engine_dd = engine.clone();
        let charset_dd = charset.clone();
        let collation_dd = collation.clone();
        let holo_ori_dd = holo_orientation.clone();
        let doris_mdl_dd = doris_model.clone();

        div()
            .id("td-options-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            // Universal Table Comment
            .child(option_row(
                if is_zh { "表注释 (COMMENT)" } else { "Table Comment" },
                div()
                    .w(px(420.))
                    .child(Input::new(&comment_in).small())
                    .into_any_element(),
                cx,
            ))
            // MySQL Options (Dropdown Selectors)
            .when(kind == DatabaseKind::MySql, |el| {
                el.child(option_row(
                    if is_zh { "存储引擎 (ENGINE)" } else { "Storage Engine" },
                    designer_select_box(
                        SharedString::from("td-opt-engine-sel"),
                        px(240.),
                        engine,
                        "InnoDB",
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionEngine,
                                event.position,
                                px(240.),
                                engine_opts.clone(),
                                engine_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh {
                        "默认字符集 (CHARSET)"
                    } else {
                        "Default Charset"
                    },
                    designer_select_box(
                        SharedString::from("td-opt-charset-sel"),
                        px(240.),
                        charset,
                        default_lbl,
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionCharset,
                                event.position,
                                px(240.),
                                charset_opts.clone(),
                                charset_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh { "排序规则 (COLLATE)" } else { "Collation" },
                    designer_select_box(
                        SharedString::from("td-opt-collation-sel"),
                        px(260.),
                        collation,
                        default_lbl,
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionCollation,
                                event.position,
                                px(260.),
                                collation_opts.clone(),
                                collation_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh { "自动递增起始值" } else { "AUTO_INCREMENT" },
                    div()
                        .w(px(160.))
                        .child(Input::new(&auto_inc_in).small())
                        .into_any_element(),
                    cx,
                ))
            })
            // Hologres Options
            .when(kind == DatabaseKind::Hologres, |el| {
                el.child(option_row(
                    "存储格式 (orientation)",
                    designer_select_box(
                        SharedString::from("td-holo-ori-sel"),
                        px(220.),
                        holo_orientation,
                        "column",
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionHoloOrientation,
                                event.position,
                                px(220.),
                                holo_ori_opts.clone(),
                                holo_ori_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "distribution_key",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_dist_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "clustering_key",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_clus_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "event_time_column",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_evt_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "bitmap_columns",
                    div()
                        .w(px(360.))
                        .child(Input::new(&holo_bm_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "time_to_live_in_seconds",
                    div()
                        .w(px(220.))
                        .child(Input::new(&holo_ttl_in).small())
                        .into_any_element(),
                    cx,
                ))
            })
            // Doris Options
            .when(kind == DatabaseKind::Doris, |el| {
                el.child(option_row(
                    if is_zh { "数据模型 (KEY MODEL)" } else { "Key Model" },
                    designer_select_box(
                        SharedString::from("td-doris-mdl-sel"),
                        px(220.),
                        doris_model,
                        "DUPLICATE KEY",
                        cx,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_designer_dropdown(
                                tab_id,
                                DesignerDropdownTarget::OptionDorisKeyModel,
                                event.position,
                                px(220.),
                                doris_mdl_opts.clone(),
                                doris_mdl_dd.clone(),
                                cx,
                            );
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    if is_zh { "Key 列 (逗号分隔)" } else { "Key Columns" },
                    div()
                        .w(px(360.))
                        .child(Input::new(&doris_key_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "DISTRIBUTED BY HASH",
                    div()
                        .w(px(360.))
                        .child(Input::new(&doris_dist_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "BUCKETS",
                    div()
                        .w(px(140.))
                        .child(Input::new(&doris_bkt_in).small())
                        .into_any_element(),
                    cx,
                ))
                .child(option_row(
                    "replication_num",
                    div()
                        .w(px(140.))
                        .child(Input::new(&doris_rep_in).small())
                        .into_any_element(),
                    cx,
                ))
            })
            // PostgreSQL Options
            .when(kind == DatabaseKind::PostgreSql, |el| {
                el.child(option_row(
                    "UNLOGGED TABLE",
                    flag_toggle_pill(
                        "td-pg-unlogged",
                        if is_zh {
                            "启用 UNLOGGED（不写 WAL）"
                        } else {
                            "Enable UNLOGGED"
                        },
                        pg_unlogged,
                        cx,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(d) = this
                                .tab_by_id_mut(tab_id)
                                .and_then(|t| t.designer.as_mut())
                            {
                                d.options.pg_unlogged = !d.options.pg_unlogged;
                                cx.notify();
                            }
                        }),
                    )
                    .into_any_element(),
                    cx,
                ))
            })
            .into_any_element()
    }
}
