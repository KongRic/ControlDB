use std::collections::BTreeMap;

use dbm_core::{ConnectionConfig, DatabaseKind};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ui::app_view::{DbmApp, TabKind};
use crate::ui::result_table::TextTooltip;

mod connection_node;
mod database_node;
mod redis_tree;

use redis_tree::RedisKeyTree;

impl DbmApp {
    pub(crate) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let connections = self.workspace.connections.clone();
        let filter_lower = self.workspace.sidebar_filter.to_ascii_lowercase();
        let active_table_target = self.selected_sidebar_table.clone().or_else(|| {
            self.active_tab().and_then(|t| match &t.kind {
                TabKind::Table {
                    conn_id,
                    database,
                    table,
                } => Some((conn_id.clone(), database.clone(), table.clone())),
                TabKind::Query | TabKind::Designer { .. } => None,
            })
        });

        div()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            // Header
            .child(
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                img(self.app_logo.clone())
                                    .w(px(24.))
                                    .h(px(24.))
                                    .flex_shrink_0()
                                    .rounded(px(5.)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .whitespace_nowrap()
                                    .child("ControlDB"),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("new-connection-btn")
                                    .xsmall()
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label(locale.new_btn())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let locale = this.workspace.locale;
                                        this.connection_form.open_for(locale, None, window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("collapse-sidebar-btn")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::ChevronLeft)
                                    .tooltip("收起侧边栏")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_sidebar(cx);
                                    })),
                            ),
                    ),
            )
            // Real-time search box for databases and tables
            .child(
                div()
                    .px_2()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Input::new(&self.sidebar_search)
                            .small()
                            .cleanable(true)
                            .prefix(Icon::new(IconName::Search).xsmall()),
                    ),
            )
            // Tree list
            .child({
                let has_groups = connections.iter().any(|c| !c.group.trim().is_empty());
                let mut tree = div()
                    .id("sidebar-tree-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(connections.is_empty(), |el| {
                        el.child(
                            div()
                                .p_4()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(locale.empty_connections_hint()),
                        )
                    });

                if !has_groups {
                    tree = tree.children(connections.into_iter().map(|conn| {
                        self.render_sidebar_connection_node(
                            conn,
                            &filter_lower,
                            &active_table_target,
                            cx,
                        )
                    }));
                } else {
                    let mut grouped: BTreeMap<String, Vec<ConnectionConfig>> = BTreeMap::new();
                    let mut ungrouped: Vec<ConnectionConfig> = Vec::new();
                    for conn in connections {
                        let g = conn.group.trim();
                        if g.is_empty() {
                            ungrouped.push(conn);
                        } else {
                            grouped.entry(g.to_string()).or_default().push(conn);
                        }
                    }

                    let mut ordered_groups: Vec<(String, String, Vec<ConnectionConfig>)> = grouped
                        .into_iter()
                        .map(|(g, list)| (g.clone(), g, list))
                        .collect();
                    if !ungrouped.is_empty() {
                        ordered_groups.push((
                            "__ungrouped__".to_string(),
                            locale.t("sidebar_ungrouped"),
                            ungrouped,
                        ));
                    }

                    for (group_key, group_label, items) in ordered_groups {
                        let is_collapsed = self.collapsed_conn_groups.contains(&group_key)
                            && filter_lower.is_empty();
                        let count = items.len();
                        let toggle_key = group_key.clone();

                        tree = tree.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("conn-grp-{group_key}")))
                                        .px_2()
                                        .py_1()
                                        .rounded(px(5.))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(cx.theme().accent))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_1p5()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.collapsed_conn_groups.remove(&toggle_key) {
                                                this.collapsed_conn_groups.insert(toggle_key.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .min_w_0()
                                                .child(
                                                    Icon::new(if is_collapsed {
                                                        IconName::ChevronRight
                                                    } else {
                                                        IconName::ChevronDown
                                                    })
                                                    .size(px(13.))
                                                    .flex_shrink_0()
                                                    .text_color(cx.theme().muted_foreground),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(cx.theme().muted_foreground)
                                                        .whitespace_nowrap()
                                                        .child(group_label),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded(px(4.))
                                                .bg(cx.theme().secondary)
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(count.to_string()),
                                        ),
                                )
                                .when(!is_collapsed, |el| {
                                    el.children(items.into_iter().map(|conn| {
                                        self.render_sidebar_connection_node(
                                            conn,
                                            &filter_lower,
                                            &active_table_target,
                                            cx,
                                        )
                                    }))
                                }),
                        );
                    }
                }
                tree
            })
    }
}
