use super::*;

impl DbmApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_redis_tree_nodes(
        &self,
        conn_id: &str,
        db_name: &str,
        prefix_path: &str,
        node: &RedisKeyTree,
        depth: usize,
        force_expand: bool,
        active_target: &Option<(String, String, String)>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements: Vec<AnyElement> = Vec::new();
        let indent = px(12.0 + (depth as f32) * 12.0);

        for (seg, child) in &node.folders {
            let full_prefix = if prefix_path.is_empty() {
                seg.clone()
            } else {
                format!("{prefix_path}:{seg}")
            };
            let folder_key = (
                conn_id.to_string(),
                db_name.to_string(),
                full_prefix.clone(),
            );
            let is_expanded =
                force_expand || self.workspace.expanded_redis_folders.contains(&folder_key);
            let count = child.total_keys;
            let fkey_click = folder_key.clone();

            let mut folder_col = div().flex().flex_col().gap_0p5().child(
                div()
                    .id(SharedString::from(format!(
                        "redis-dir-{conn_id}-{db_name}-{full_prefix}"
                    )))
                    .pl(indent)
                    .pr_2()
                    .py_0p5()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|s| s.bg(cx.theme().accent))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .overflow_hidden()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.workspace.expanded_redis_folders.remove(&fkey_click) {
                            this.workspace
                                .expanded_redis_folders
                                .insert(fkey_click.clone());
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(14.))
                            .min_w(px(14.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(if is_expanded {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .size(px(11.))
                                .text_color(cx.theme().muted_foreground),
                            ),
                    )
                    .child(
                        div()
                            .w(px(8.))
                            .min_w(px(8.))
                            .h(px(7.))
                            .rounded(px(1.5))
                            .bg(cx.theme().yellow.opacity(0.85)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground)
                            .whitespace_nowrap()
                            .child(seg.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .whitespace_nowrap()
                            .child(format!("({count})")),
                    ),
            );

            if is_expanded {
                let sub = self.render_redis_tree_nodes(
                    conn_id,
                    db_name,
                    &full_prefix,
                    child,
                    depth + 1,
                    force_expand,
                    active_target,
                    cx,
                );
                folder_col = folder_col.children(sub);
            }

            elements.push(folder_col.into_any_element());
        }

        for (full_key, display_name) in &node.keys {
            let is_active = active_target
                .as_ref()
                .is_some_and(|(c, d, k)| c == conn_id && d == db_name && k == full_key);
            let cid_k = conn_id.to_string();
            let db_k = db_name.to_string();
            let full_click = full_key.clone();
            let cid_ctx = conn_id.to_string();
            let db_ctx = db_name.to_string();
            let full_ctx = full_key.clone();

            let leaf_row = div()
                .id(SharedString::from(format!(
                    "redis-key-{conn_id}-{db_name}-{full_key}"
                )))
                .pl(indent + px(12.0))
                .pr_2()
                .py_0p5()
                .rounded(px(4.))
                .cursor_pointer()
                .bg(if is_active {
                    cx.theme().accent
                } else {
                    gpui_kit::transparent_black()
                })
                .hover(|s| s.bg(cx.theme().accent))
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .min_w_0()
                .overflow_hidden()
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() >= 2 {
                        this.preview_table(
                            cid_k.clone(),
                            db_k.clone(),
                            full_click.clone(),
                            window,
                            cx,
                        );
                    } else {
                        this.select_sidebar_table(
                            cid_k.clone(),
                            db_k.clone(),
                            full_click.clone(),
                            cx,
                        );
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_table_context_menu(
                            cid_ctx.clone(),
                            db_ctx.clone(),
                            full_ctx.clone(),
                            false,
                            event.position,
                            cx,
                        );
                    }),
                )
                .child(
                    div()
                        .w(px(6.))
                        .min_w(px(6.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(if is_active {
                            cx.theme().green
                        } else {
                            cx.theme().green.opacity(0.55)
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_xs()
                        .font_weight(if is_active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_active {
                            cx.theme().foreground
                        } else {
                            cx.theme().muted_foreground
                        })
                        .whitespace_nowrap()
                        .child(display_name.clone()),
                );

            elements.push(leaf_row.into_any_element());
        }

        elements
    }
}

#[derive(Default)]
pub(super) struct RedisKeyTree {
    folders: BTreeMap<String, RedisKeyTree>,
    keys: Vec<(String, String)>,
    total_keys: usize,
}

impl RedisKeyTree {
    pub(super) fn from_keys(keys: &[String]) -> Self {
        let mut root = Self::default();
        for key in keys {
            root.insert(key);
        }
        root.sort_leaves();
        root
    }

    fn insert(&mut self, full_key: &str) {
        self.total_keys += 1;
        let parts: Vec<&str> = full_key.split(':').collect();
        if parts.len() <= 1 {
            self.keys.push((full_key.to_string(), full_key.to_string()));
            return;
        }
        let mut cur = self;
        for seg in &parts[..parts.len() - 1] {
            let folder_name = if seg.is_empty() {
                "(empty)".to_string()
            } else {
                (*seg).to_string()
            };
            cur = cur.folders.entry(folder_name).or_default();
            cur.total_keys += 1;
        }
        let leaf_display = parts.last().copied().unwrap_or(full_key);
        let display = if leaf_display.is_empty() {
            full_key.to_string()
        } else {
            leaf_display.to_string()
        };
        cur.keys.push((full_key.to_string(), display));
    }

    fn sort_leaves(&mut self) {
        self.keys
            .sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        for child in self.folders.values_mut() {
            child.sort_leaves();
        }
    }
}
