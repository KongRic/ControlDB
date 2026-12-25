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
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                img(self.app_logo.clone())
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(5.)),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child("ControlDB"),
                            ),
                    )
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
            .child(
                div()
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
                    })
                    .children(connections.into_iter().map(|conn| {
                        self.render_sidebar_connection_node(
                            conn,
                            &filter_lower,
                            &active_table_target,
                            cx,
                        )
                    })),
            )
    }
}
