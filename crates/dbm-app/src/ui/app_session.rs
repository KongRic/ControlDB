use std::time::{SystemTime, UNIX_EPOCH};

use dbm_core::{
    Bookmark, BookmarkKind, PersistedTab, QueryHistoryEntry, SqlSnippet, WorkspaceSession,
    export_connections_sanitized_json, export_sql_file, parse_imported_connections_json,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::{
    Locale, export_template_to_downloads, import_external_pack_from_path, remove_external_pack,
};
use crate::runtime::spawn_tokio;
use crate::ui::app_view::{DbmApp, TabKind};

impl DbmApp {
    pub(crate) fn restore_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let session = self
            .session_store
            .as_ref()
            .map(|s| s.load())
            .unwrap_or_default();

        self.sidebar_visible = session.sidebar_visible;
        self.result_panel_visible = session.result_panel_visible;
        self.query_tab_counter = session.query_tab_counter;

        let mut restored_ids: Vec<u64> = Vec::new();
        for saved in session.tabs.into_iter().take(24) {
            let valid_conn = saved
                .connection_id
                .filter(|id| self.workspace.connection_by_id(id).is_some());
            let valid_db = if valid_conn.is_some() {
                saved.database
            } else {
                None
            };
            let tab_id = self.create_tab(saved.title, TabKind::Query, saved.sql, window, cx);
            if let Some(tab) = self.tab_by_id_mut(tab_id) {
                tab.connection_id = valid_conn;
                tab.database = valid_db;
            }
            restored_ids.push(tab_id);
        }

        if !restored_ids.is_empty() {
            let active_idx = session.active_tab_index.min(restored_ids.len() - 1);
            let active_id = restored_ids[active_idx];
            self.active_tab_id = active_id;
            self.query_tab_counter = self.query_tab_counter.max(restored_ids.len());
            self.load_sql_editor_from_tab(active_id, true, window, cx);
            self.sync_workspace_context_from_active_tab();
            return;
        }

        let first_title = locale.query_tab_title(1);
        self.query_tab_counter = 1;
        let first_id = self.create_tab(
            first_title,
            TabKind::Query,
            "SELECT VERSION() AS mysql_version, NOW() AS server_time;".to_string(),
            window,
            cx,
        );
        self.active_tab_id = first_id;
        self.load_sql_editor_from_tab(first_id, true, window, cx);
    }

    pub(crate) fn build_workspace_session(&self, cx: &App) -> WorkspaceSession {
        let mut persisted_tabs = Vec::new();
        let mut active_tab_index = 0usize;

        for tab in &self.tabs {
            if !matches!(tab.kind, TabKind::Query) {
                continue;
            }
            let sql = if tab.id == self.active_tab_id {
                active_tab_index = persisted_tabs.len();
                self.sql_editor.read(cx).value().to_string()
            } else {
                tab.sql_text.clone()
            };
            persisted_tabs.push(PersistedTab {
                title: tab.title.clone(),
                sql,
                connection_id: tab.connection_id.clone(),
                database: tab.database.clone(),
            });
        }

        WorkspaceSession {
            tabs: persisted_tabs,
            active_tab_index,
            sidebar_visible: self.sidebar_visible,
            result_panel_visible: self.result_panel_visible,
            query_tab_counter: self.query_tab_counter,
        }
    }

    pub(crate) fn persist_session(&mut self, cx: &App) {
        let Some(store) = self.session_store.as_ref() else {
            return;
        };
        let session = self.build_workspace_session(cx);
        let _ = store.save(&session);
        self.last_session_save_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
    }

    pub(crate) fn persist_session_throttled(&mut self, cx: &App) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if now.saturating_sub(self.last_session_save_secs) >= 2 {
            self.persist_session(cx);
        }
    }

    pub(crate) fn record_history(
        &mut self,
        connection_name: String,
        database: Option<String>,
        sql: String,
        elapsed_ms: u128,
        success: bool,
    ) {
        let trimmed = sql.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let timestamp_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        self.history_entries.insert(
            0,
            QueryHistoryEntry {
                connection_name,
                database,
                sql: trimmed,
                elapsed_ms,
                success,
                timestamp_secs,
            },
        );
        if self.history_entries.len() > 200 {
            self.history_entries.truncate(200);
        }
        if let Some(store) = &self.history_store {
            let _ = store.save(&self.history_entries);
        }
    }

    pub(crate) fn load_history_entry(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.history_entries.get(index).cloned() else {
            return;
        };
        self.history_visible = false;
        self.load_sql_into_editor(entry.sql, window, cx);
    }

    pub(crate) fn load_sql_into_editor(&mut self, sql: String, window: &mut Window, cx: &mut Context<Self>) {
        let is_query_tab = matches!(self.active_tab().map(|t| &t.kind), Some(TabKind::Query));
        if is_query_tab {
            let active_id = self.active_tab_id;
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == active_id) {
                tab.sql_text = sql.clone();
                tab.sql_cursor = sql.len();
            }
            self.sql_editor.update(cx, |s, cx| {
                s.set_value(sql, window, cx);
                s.focus(window, cx);
            });
        } else {
            self.query_tab_counter += 1;
            let title = self.workspace.locale.query_tab_title(self.query_tab_counter);
            let tab_id = self.create_tab(title, TabKind::Query, sql, window, cx);
            self.activate_tab(tab_id, true, window, cx);
        }
        cx.notify();
    }

    pub(crate) fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history_entries.clear();
        if let Some(store) = &self.history_store {
            let _ = store.save(&self.history_entries);
        }
        cx.notify();
    }

    pub(crate) fn save_current_as_snippet(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.workspace.locale;
        let sql = if self.active_tab().is_some() {
            self.sql_editor.read(cx).value().trim().to_string()
        } else {
            String::new()
        };
        if sql.is_empty() {
            self.workspace.status_message = Some(locale.status_sql_empty().into());
            cx.notify();
            return;
        }
        let title_raw = self.snippet_title_input.read(cx).value().trim().to_string();
        let title = if title_raw.is_empty() {
            sql.lines().next().unwrap_or("SQL Snippet").chars().take(32).collect()
        } else {
            title_raw
        };
        let category = self
            .workspace
            .active_connection()
            .map(|c| c.kind.label().to_string())
            .unwrap_or_else(|| "SQL".to_string());
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);

        self.snippets.insert(
            0,
            SqlSnippet {
                id: format!("snip-{ts}"),
                title: title.clone(),
                category,
                sql,
            },
        );
        if let Some(store) = &self.snippet_store {
            let _ = store.save(&self.snippets);
        }
        self.snippet_title_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.workspace.status_message = Some(locale.status_snippet_saved(&title));
        cx.notify();
    }

    pub(crate) fn apply_snippet(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(snippet) = self.snippets.get(index).cloned() else {
            return;
        };
        self.snippets_visible = false;
        self.load_sql_into_editor(snippet.sql, window, cx);
    }

    pub(crate) fn delete_snippet(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.snippets.len() {
            self.snippets.remove(index);
            if let Some(store) = &self.snippet_store {
                let _ = store.save(&self.snippets);
            }
            cx.notify();
        }
    }

    pub(crate) fn render_snippets_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let snippets = self.snippets.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(660.))
                    .max_h(px(580.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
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
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(locale.snippets_title()),
                            )
                            .child(
                                Button::new("close-snippets-btn")
                                    .xsmall()
                                    .outline()
                                    .label(locale.close_btn())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.snippets_visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Save current editor SQL as a new snippet
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.snippet_title_input).small()),
                            )
                            .child(
                                Button::new("save-snippet-btn")
                                    .small()
                                    .primary()
                                    .label(locale.save_snippet_btn())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_current_as_snippet(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("snippets-list-scroll")
                            .flex_1()
                            .min_h(px(180.))
                            .max_h(px(400.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .children(snippets.into_iter().enumerate().map(|(idx, snip)| {
                                let preview: String = snip
                                    .sql
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                div()
                                    .px_3()
                                    .py_2()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("snip-item-{idx}")))
                                            .flex_1()
                                            .min_w_0()
                                            .cursor_pointer()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.apply_snippet(idx, window, cx);
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded(px(4.))
                                                            .bg(cx.theme().blue.opacity(0.12))
                                                            .text_xs()
                                                            .text_color(cx.theme().blue)
                                                            .child(snip.category),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(cx.theme().foreground)
                                                            .child(snip.title),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(preview),
                                            ),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("snip-del-{idx}")))
                                            .xsmall()
                                            .ghost()
                                            .label(locale.delete_btn())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.delete_snippet(idx, cx);
                                            })),
                                    )
                            })),
                    ),
            )
    }

    pub(crate) fn render_history_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let entries = self.history_entries.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(660.))
                    .max_h(px(560.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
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
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(locale.history_title()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .when(!entries.is_empty(), |el| {
                                        el.child(
                                            Button::new("clear-history-btn")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.clear_history_btn())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.clear_history(cx);
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new("close-history-btn")
                                            .xsmall()
                                            .outline()
                                            .label(locale.close_btn())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.history_visible = false;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("history-list-scroll")
                            .flex_1()
                            .min_h(px(180.))
                            .max_h(px(440.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .when(entries.is_empty(), |el| {
                                el.child(
                                    div()
                                        .p_6()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(locale.history_empty()),
                                )
                            })
                            .children(entries.into_iter().enumerate().map(|(idx, entry)| {
                                let preview: String = entry
                                    .sql
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                let meta = match &entry.database {
                                    Some(db) => format!(
                                        "{} / {} • {} ms",
                                        entry.connection_name, db, entry.elapsed_ms
                                    ),
                                    None => {
                                        format!("{} • {} ms", entry.connection_name, entry.elapsed_ms)
                                    }
                                };
                                div()
                                    .id(SharedString::from(format!("hist-item-{idx}")))
                                    .px_3()
                                    .py_2()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.load_history_entry(idx, window, cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .w(px(7.))
                                                    .h(px(7.))
                                                    .rounded_full()
                                                    .bg(if entry.success {
                                                        cx.theme().green
                                                    } else {
                                                        cx.theme().red
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(meta),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(preview),
                                    )
                            })),
                    ),
            )
    }

    pub(crate) fn persist_metadata_cache(&self) {
        if let Some(cache_store) = &self.cache_store {
            let snapshot = self.workspace.to_metadata_cache();
            let _ = cache_store.save(&snapshot);
        }
    }

    pub(crate) fn persist_settings(&self) {
        if let Some(store) = &self.settings_store {
            let _ = store.save(&self.settings);
        }
    }

    pub(crate) fn set_locale(&mut self, next: Locale, cx: &mut Context<Self>) {
        self.workspace.locale = next;
        self.settings.locale = next.code();
        self.settings.locale_en = next == Locale::EnUs;
        self.persist_settings();
        self.workspace.status_message = Some(next.status_locale_switched());
        self.sync_native_menus(cx);
        cx.notify();
    }

    pub(crate) fn toggle_locale(&mut self, cx: &mut Context<Self>) {
        let next = self.workspace.locale.toggle();
        self.set_locale(next, cx);
    }

    pub(crate) fn select_locale_by_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(pack) = Locale::available_locales().get(index) {
            self.set_locale(pack.locale, cx);
        }
    }

    pub(crate) fn import_language_pack_file(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = spawn_tokio(async move {
                let path = crate::services::file_dialog::pick_file(
                    "Select ControlDB language pack (.json)",
                    &["json"],
                )
                .await?;
                Some(import_external_pack_from_path(&path))
            })
            .await;

            if let Some(result) = picked {
                let _ = this.update_in(cx, |this, _, cx| {
                    match result {
                        Ok(report) => {
                            this.workspace.locale = report.locale;
                            this.settings.locale = report.code;
                            this.settings.locale_en = report.locale == Locale::EnUs;
                            this.persist_settings();
                            this.workspace.status_message = Some(
                                report.locale.status_lang_imported(
                                    &report.name,
                                    report.covered,
                                    report.total,
                                ),
                            );
                            this.sync_native_menus(cx);
                        }
                        Err(err) => {
                            let locale = this.workspace.locale;
                            this.workspace.status_message =
                                Some(locale.status_lang_import_failed(&err));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn export_language_template(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let msg = match export_template_to_downloads(locale) {
            Ok(path) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("locale_template.json");
                locale.status_lang_exported(name)
            }
            Err(err) => locale.status_lang_import_failed(&err),
        };
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn remove_external_language_pack(&mut self, code: String, cx: &mut Context<Self>) {
        let was_active = self.workspace.locale.code().eq_ignore_ascii_case(&code);
        match remove_external_pack(&code) {
            Ok(removed_name) => {
                if was_active {
                    let fallback = Locale::from_code(&code);
                    self.workspace.locale = fallback;
                    self.settings.locale = fallback.code();
                    self.settings.locale_en = fallback == Locale::EnUs;
                    self.persist_settings();
                }
                let locale = self.workspace.locale;
                self.workspace.status_message = Some(locale.status_lang_removed(&removed_name));
                self.sync_native_menus(cx);
            }
            Err(err) => {
                let locale = self.workspace.locale;
                self.workspace.status_message = Some(locale.status_lang_import_failed(&err));
            }
        }
        cx.notify();
    }

    pub(crate) fn set_dark_mode(&mut self, dark: bool, cx: &mut Context<Self>) {
        self.settings.dark_mode = dark;
        self.persist_settings();
        crate::ui::theme_presets::apply_app_theme(&self.settings, cx);
        self.sync_native_menus(cx);
        cx.refresh_windows();
        cx.notify();
    }

    pub(crate) fn toggle_theme_mode(&mut self, cx: &mut Context<Self>) {
        self.set_dark_mode(!self.settings.dark_mode, cx);
    }

    pub(crate) fn set_accent_theme(&mut self, accent_id: &str, cx: &mut Context<Self>) {
        self.settings.accent_theme = accent_id.to_string();
        self.persist_settings();
        crate::ui::theme_presets::apply_app_theme(&self.settings, cx);
        cx.refresh_windows();
        cx.notify();
    }

    pub(crate) fn pick_background_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picking_bg_image {
            return;
        }
        self.picking_bg_image = true;
        cx.notify();

        let prompt = self.workspace.locale.t("setting_bg_pick_prompt");
        cx.spawn_in(window, async move |this, cx| {
            let picked = spawn_tokio(async move {
                let path = crate::services::file_dialog::pick_file(
                    &prompt,
                    &["png", "jpg", "jpeg", "webp", "gif", "bmp"],
                )
                .await?;
                let path_str = path.to_string_lossy().to_string();
                let loaded = crate::ui::theme_presets::load_background_image(&path_str);
                Some((path_str, loaded))
            })
            .await;

            let _ = this.update_in(cx, |this, _, cx| {
                this.picking_bg_image = false;
                if let Some((path_str, result)) = picked {
                    match result {
                        Ok(img) => {
                            this.bg_image = Some(img);
                            this.settings.background_image = Some(path_str.clone());
                            if this.settings.background_opacity == 0 {
                                this.settings.background_opacity = 30;
                            }
                            this.persist_settings();
                            crate::ui::theme_presets::apply_app_theme(&this.settings, cx);
                            cx.refresh_windows();
                            let name = std::path::Path::new(&path_str)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(&path_str);
                            this.workspace.status_message = Some(
                                this.workspace
                                    .locale
                                    .tf("status_bg_image_set", &[("name", name)]),
                            );
                        }
                        Err(err) => {
                            this.workspace.status_message = Some(err);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn clear_background_image(&mut self, cx: &mut Context<Self>) {
        self.bg_image = None;
        self.settings.background_image = None;
        self.persist_settings();
        crate::ui::theme_presets::apply_app_theme(&self.settings, cx);
        cx.refresh_windows();
        self.workspace.status_message = Some(self.workspace.locale.t("status_bg_image_cleared"));
        cx.notify();
    }

    pub(crate) fn set_background_opacity(&mut self, opacity: u8, cx: &mut Context<Self>) {
        self.settings.background_opacity = opacity.min(100);
        self.persist_settings();
        crate::ui::theme_presets::apply_app_theme(&self.settings, cx);
        cx.refresh_windows();
        cx.notify();
    }

    pub(crate) fn set_background_brightness(&mut self, brightness: u8, cx: &mut Context<Self>) {
        self.settings.background_brightness = brightness.clamp(20, 180);
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn set_default_page_size(&mut self, size: usize, cx: &mut Context<Self>) {
        self.settings.default_page_size = size;
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn set_autocomplete_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.settings.autocomplete_enabled = enabled;
        if !enabled {
            self.workspace.completions = None;
        }
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn set_show_line_numbers(&mut self, show: bool, cx: &mut Context<Self>) {
        self.settings.show_line_numbers = show;
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn set_ai_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.settings.ai.enabled = enabled;
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn set_ai_readonly_only(&mut self, readonly: bool, cx: &mut Context<Self>) {
        self.settings.ai.readonly_only = readonly;
        self.persist_settings();
        cx.notify();
    }

    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_visible = !self.sidebar_visible;
        self.sync_native_menus(cx);
        cx.notify();
    }

    pub(crate) fn toggle_result_panel(&mut self, cx: &mut Context<Self>) {
        self.result_panel_visible = !self.result_panel_visible;
        self.sync_native_menus(cx);
        cx.notify();
    }

    pub(crate) fn push_sql_undo_snapshot(&mut self, cx: &App) {
        let active_id = self.active_tab_id;
        let (text, range) = {
            let ed = self.sql_editor.read(cx);
            let s = ed.value().to_string();
            let sel = ed.selected_range();
            let len = s.len();
            let lo = sel.start.min(sel.end).min(len);
            let hi = sel.start.max(sel.end).min(len);
            (s, lo..hi)
        };
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == active_id) {
            if tab.sql_undo_stack.last().is_some_and(|(prev, _)| prev == &text) {
                return;
            }
            tab.sql_undo_stack.push((text, range));
            if tab.sql_undo_stack.len() > 100 {
                tab.sql_undo_stack.remove(0);
            }
            tab.sql_redo_stack.clear();
        }
    }

    pub(crate) fn undo_sql_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let active_id = self.active_tab_id;
        let (current_text, current_range) = {
            let ed = self.sql_editor.read(cx);
            let s = ed.value().to_string();
            let sel = ed.selected_range();
            let len = s.len();
            let lo = sel.start.min(sel.end).min(len);
            let hi = sel.start.max(sel.end).min(len);
            (s, lo..hi)
        };
        let Some((prev_text, prev_range)) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == active_id)
            .and_then(|tab| {
                let entry = tab.sql_undo_stack.pop()?;
                tab.sql_redo_stack.push((current_text, current_range));
                Some(entry)
            })
        else {
            return false;
        };
        let len = prev_text.len();
        let lo = prev_range.start.min(len);
        let hi = prev_range.end.min(len);
        let safe_range = if prev_text.is_char_boundary(lo) && prev_text.is_char_boundary(hi) {
            lo..hi
        } else {
            len..len
        };
        self.syncing_sql_editor = true;
        self.sql_editor.update(cx, |ed, cx| {
            ed.set_value(prev_text, window, cx);
            ed.set_selected_range_with_direction(safe_range, false, cx);
            ed.focus(window, cx);
        });
        self.syncing_sql_editor = false;
        self.workspace.completions = None;
        cx.notify();
        true
    }

    pub(crate) fn redo_sql_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let active_id = self.active_tab_id;
        let (current_text, current_range) = {
            let ed = self.sql_editor.read(cx);
            let s = ed.value().to_string();
            let sel = ed.selected_range();
            let len = s.len();
            let lo = sel.start.min(sel.end).min(len);
            let hi = sel.start.max(sel.end).min(len);
            (s, lo..hi)
        };
        let Some((next_text, next_range)) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == active_id)
            .and_then(|tab| {
                let entry = tab.sql_redo_stack.pop()?;
                tab.sql_undo_stack.push((current_text, current_range));
                Some(entry)
            })
        else {
            return false;
        };
        let len = next_text.len();
        let lo = next_range.start.min(len);
        let hi = next_range.end.min(len);
        let safe_range = if next_text.is_char_boundary(lo) && next_text.is_char_boundary(hi) {
            lo..hi
        } else {
            len..len
        };
        self.syncing_sql_editor = true;
        self.sql_editor.update(cx, |ed, cx| {
            ed.set_value(next_text, window, cx);
            ed.set_selected_range_with_direction(safe_range, false, cx);
            ed.focus(window, cx);
        });
        self.syncing_sql_editor = false;
        self.workspace.completions = None;
        cx.notify();
        true
    }

    pub(crate) fn toggle_line_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
        let (raw, lo, hi) = {
            let ed = editor.read(cx);
            let text = ed.value().to_string();
            let sel = ed.selected_range();
            let (s, e) = if sel.start <= sel.end {
                (sel.start, sel.end)
            } else {
                (sel.end, sel.start)
            };
            (text, s.min(ed.value().len()), e.min(ed.value().len()))
        };
        if raw.is_empty() {
            return;
        }
        let (block_start, block_end) = selected_line_bounds(&raw, lo, hi);
        let slice = &raw[block_start..block_end];
        if slice.trim().is_empty() {
            return;
        }
        let all_commented = slice
            .split('\n')
            .filter(|l| !l.trim().is_empty())
            .all(|l| l.trim_start().starts_with("--"));
        let transformed_slice: String = slice
            .split('\n')
            .map(|line| {
                if line.trim().is_empty() {
                    line.to_string()
                } else if all_commented {
                    if let Some(pos) = line.find("-- ") {
                        format!("{}{}", &line[..pos], &line[pos + 3..])
                    } else if let Some(pos) = line.find("--") {
                        format!("{}{}", &line[..pos], &line[pos + 2..])
                    } else {
                        line.to_string()
                    }
                } else {
                    format!("-- {line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let new_end = block_start + transformed_slice.len();
        let mut next = String::with_capacity(raw.len() + 16);
        next.push_str(&raw[..block_start]);
        next.push_str(&transformed_slice);
        next.push_str(&raw[block_end..]);
        self.push_sql_undo_snapshot(cx);
        editor.update(cx, |ed, cx| {
            ed.set_value(next, window, cx);
            ed.set_selected_range_with_direction(block_start..new_end, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn duplicate_line_or_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
        let (raw, lo, hi) = {
            let ed = editor.read(cx);
            let text = ed.value().to_string();
            let sel = ed.selected_range();
            let (s, e) = if sel.start <= sel.end {
                (sel.start, sel.end)
            } else {
                (sel.end, sel.start)
            };
            (text, s.min(ed.value().len()), e.min(ed.value().len()))
        };
        if !raw.is_char_boundary(lo) || !raw.is_char_boundary(hi) {
            return;
        }
        let (next, new_range) = if lo != hi {
            let dup = &raw[lo..hi];
            let mut s = String::with_capacity(raw.len() + dup.len());
            s.push_str(&raw[..hi]);
            s.push_str(dup);
            s.push_str(&raw[hi..]);
            (s, hi..(hi + dup.len()))
        } else {
            let (line_start, line_end) = selected_line_bounds(&raw, lo, lo);
            let line = &raw[line_start..line_end];
            let col_offset = lo.saturating_sub(line_start);
            let mut s = String::with_capacity(raw.len() + line.len() + 1);
            s.push_str(&raw[..line_end]);
            s.push('\n');
            s.push_str(line);
            s.push_str(&raw[line_end..]);
            let new_caret = line_end + 1 + col_offset;
            (s, new_caret..new_caret)
        };
        self.push_sql_undo_snapshot(cx);
        editor.update(cx, |ed, cx| {
            ed.set_value(next, window, cx);
            ed.set_selected_range_with_direction(new_range, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn delete_selected_lines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
        let (raw, lo, hi) = {
            let ed = editor.read(cx);
            let text = ed.value().to_string();
            let sel = ed.selected_range();
            let (s, e) = if sel.start <= sel.end {
                (sel.start, sel.end)
            } else {
                (sel.end, sel.start)
            };
            (text, s.min(ed.value().len()), e.min(ed.value().len()))
        };
        if raw.is_empty() {
            return;
        }
        let (block_start, block_end) = selected_line_bounds(&raw, lo, hi);
        let (cut_start, cut_end) = if block_end < raw.len() && raw.as_bytes()[block_end] == b'\n' {
            (block_start, block_end + 1)
        } else if block_start > 0 && raw.as_bytes()[block_start - 1] == b'\n' {
            (block_start - 1, block_end)
        } else {
            (block_start, block_end)
        };
        let mut next = String::with_capacity(raw.len().saturating_sub(cut_end - cut_start));
        next.push_str(&raw[..cut_start]);
        next.push_str(&raw[cut_end..]);
        let caret = cut_start.min(next.len());
        self.push_sql_undo_snapshot(cx);
        editor.update(cx, |ed, cx| {
            ed.set_value(next, window, cx);
            ed.set_selected_range_with_direction(caret..caret, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn select_current_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
        let (raw, lo, hi) = {
            let ed = editor.read(cx);
            let text = ed.value().to_string();
            let sel = ed.selected_range();
            let (s, e) = if sel.start <= sel.end {
                (sel.start, sel.end)
            } else {
                (sel.end, sel.start)
            };
            (text, s.min(ed.value().len()), e.min(ed.value().len()))
        };
        if raw.is_empty() {
            return;
        }
        let (block_start, block_end) = selected_line_bounds(&raw, lo, hi);
        let end = if block_end < raw.len() && raw.as_bytes()[block_end] == b'\n' {
            block_end + 1
        } else {
            block_end
        };
        editor.update(cx, |ed, cx| {
            ed.set_selected_range_with_direction(block_start..end, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn move_selected_lines(
        &mut self,
        move_up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
        let (raw, lo, hi) = {
            let ed = editor.read(cx);
            let text = ed.value().to_string();
            let sel = ed.selected_range();
            let (s, e) = if sel.start <= sel.end {
                (sel.start, sel.end)
            } else {
                (sel.end, sel.start)
            };
            (text, s.min(ed.value().len()), e.min(ed.value().len()))
        };
        if raw.is_empty() {
            return;
        }
        let (block_start, block_end) = selected_line_bounds(&raw, lo, hi);
        let block = &raw[block_start..block_end];
        let (next, new_range) = if move_up {
            if block_start == 0 {
                return;
            }
            let prev_end = block_start - 1;
            let prev_start = raw[..prev_end].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let prev_line = &raw[prev_start..prev_end];
            let mut s = String::with_capacity(raw.len());
            s.push_str(&raw[..prev_start]);
            s.push_str(block);
            s.push('\n');
            s.push_str(prev_line);
            s.push_str(&raw[block_end..]);
            let delta = prev_line.len() + 1;
            (s, (lo - delta)..(hi - delta))
        } else {
            if block_end >= raw.len() {
                return;
            }
            let next_start = block_end + 1;
            let next_end = raw[next_start..]
                .find('\n')
                .map(|i| next_start + i)
                .unwrap_or(raw.len());
            let next_line = &raw[next_start..next_end];
            let mut s = String::with_capacity(raw.len());
            s.push_str(&raw[..block_start]);
            s.push_str(next_line);
            s.push('\n');
            s.push_str(block);
            s.push_str(&raw[next_end..]);
            let delta = next_line.len() + 1;
            (s, (lo + delta)..(hi + delta))
        };
        self.push_sql_undo_snapshot(cx);
        editor.update(cx, |ed, cx| {
            ed.set_value(next, window, cx);
            ed.set_selected_range_with_direction(new_range, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn transform_sql_case(
        &mut self,
        uppercase: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab().is_none() {
            return;
        }
        let editor = self.sql_editor.clone();
        let (raw, lo, hi) = {
            let ed = editor.read(cx);
            let text = ed.value().to_string();
            let sel = ed.selected_range();
            let (s, e) = if sel.start <= sel.end {
                (sel.start, sel.end)
            } else {
                (sel.end, sel.start)
            };
            (text, s.min(ed.value().len()), e.min(ed.value().len()))
        };
        if raw.trim().is_empty() {
            return;
        }
        let (next, new_range) = if lo != hi && raw.is_char_boundary(lo) && raw.is_char_boundary(hi)
        {
            let slice = &raw[lo..hi];
            let transformed = if uppercase {
                slice.to_uppercase()
            } else {
                slice.to_lowercase()
            };
            let new_end = lo + transformed.len();
            let mut s = String::with_capacity(raw.len());
            s.push_str(&raw[..lo]);
            s.push_str(&transformed);
            s.push_str(&raw[hi..]);
            (s, lo..new_end)
        } else {
            let transformed = if uppercase {
                raw.to_uppercase()
            } else {
                raw.to_lowercase()
            };
            let caret = hi.min(transformed.len());
            (transformed, caret..caret)
        };
        self.push_sql_undo_snapshot(cx);
        editor.update(cx, |ed, cx| {
            ed.set_value(next, window, cx);
            ed.set_selected_range_with_direction(new_range, false, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn uppercase_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transform_sql_case(true, window, cx);
    }

    pub(crate) fn lowercase_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transform_sql_case(false, window, cx);
    }

    pub(crate) fn copy_active_sql(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        if self.active_tab().is_none() {
            return;
        }
        let sql = self.sql_editor.read(cx).value().to_string();
        if sql.trim().is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(sql));
        self.workspace.status_message = Some(locale.status_copied().to_string());
        cx.notify();
    }

    pub(crate) fn export_active_sql(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let prefix = tab.title.clone();
        let tab_id = tab.id;
        let sql = self.sql_editor.read(cx).value().to_string();
        if sql.trim().is_empty() {
            self.workspace.status_message = Some(locale.status_sql_empty().into());
            cx.notify();
            return;
        }
        let msg = match export_sql_file(&prefix, &sql) {
            Ok(path) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("query.sql");
                locale.status_exported_sql(name)
            }
            Err(err) => err.to_string(),
        };
        if let Some(tab) = self.tab_by_id_mut(tab_id) {
            tab.status_message = Some(msg.clone());
        }
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn export_connections_json(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let count = self.workspace.connections.len();
        let msg = match export_connections_sanitized_json(&self.workspace.connections) {
            Ok(path) => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("dbm_connections.json");
                let count_s = count.to_string();
                locale.tf("status_conns_exported", &[("count", &count_s), ("name", name)])
            }
            Err(err) => {
                let err_s = err.to_string();
                locale.tf("status_conns_import_failed", &[("err", &err_s)])
            }
        };
        self.workspace.status_message = Some(msg);
        cx.notify();
    }

    pub(crate) fn import_connections_json(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = spawn_tokio(async move {
                let path = crate::services::file_dialog::pick_file(
                    "Select ControlDB connections JSON",
                    &["json"],
                )
                .await?;
                let content = std::fs::read_to_string(&path).ok()?;
                Some(parse_imported_connections_json(&content))
            })
            .await;

            if let Some(result) = picked {
                let _ = this.update_in(cx, |this, _, cx| {
                    let locale = this.workspace.locale;
                    match result {
                        Ok(imported) => {
                            let count = imported.len();
                            let ts = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(0);
                            let mut existing_ids: std::collections::HashSet<String> = this
                                .workspace
                                .connections
                                .iter()
                                .map(|c| c.id.clone())
                                .collect();
                            for (idx, mut conn) in imported.into_iter().enumerate() {
                                if existing_ids.contains(&conn.id) {
                                    conn.id = format!("imp-{ts}-{idx}");
                                }
                                existing_ids.insert(conn.id.clone());
                                this.workspace.connections.push(conn);
                            }
                            if let Some(store) = &this.store {
                                let _ = store.save_all(&this.workspace.connections);
                            }
                            let count_s = count.to_string();
                            this.workspace.status_message =
                                Some(locale.tf("status_conns_imported", &[("count", &count_s)]));
                        }
                        Err(err) => {
                            let err_s = err.to_string();
                            this.workspace.status_message = Some(
                                locale.tf("status_conns_import_failed", &[("err", &err_s)]),
                            );
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn import_sql_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = spawn_tokio(async move {
                let path = crate::services::file_dialog::pick_file(
                    "Select SQL file",
                    &["sql", "txt"],
                )
                .await?;
                let content = std::fs::read_to_string(&path).ok()?;
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("imported.sql")
                    .to_string();
                Some((name, content))
            })
            .await;

            if let Some((file_name, content)) = picked {
                let _ = this.update_in(cx, |this, window, cx| {
                    let locale = this.workspace.locale;
                    let tab_id = this.create_tab(
                        file_name.clone(),
                        TabKind::Query,
                        content,
                        window,
                        cx,
                    );
                    this.activate_tab(tab_id, true, window, cx);
                    this.workspace.status_message = Some(locale.status_imported_sql(&file_name));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn bookmark_current_tab(&mut self, cx: &mut Context<Self>) {
        let locale = self.workspace.locale;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);

        let (title, target) = match &tab.kind {
            TabKind::Designer { .. } => return,
            TabKind::Table {
                conn_id,
                database,
                table,
            } => (
                format!("{database}.{table}"),
                BookmarkKind::Table {
                    conn_id: conn_id.clone(),
                    database: database.clone(),
                    table: table.clone(),
                },
            ),
            TabKind::Query => {
                let sql = self.sql_editor.read(cx).value().trim().to_string();
                if sql.is_empty() {
                    self.workspace.status_message = Some(locale.status_sql_empty().into());
                    cx.notify();
                    return;
                }
                let label: String =
                    if tab.title.starts_with("查询") || tab.title.starts_with("Query") {
                        sql.lines()
                            .next()
                            .unwrap_or(&tab.title)
                            .chars()
                            .take(30)
                            .collect()
                    } else {
                        tab.title.clone()
                    };
                (
                    label,
                    BookmarkKind::Query {
                        conn_id: self.workspace.active_connection_id.clone(),
                        database: self.workspace.active_database.clone(),
                        sql,
                    },
                )
            }
        };

        if !self.bookmarks.iter().any(|b| b.target == target) {
            self.bookmarks.insert(
                0,
                Bookmark {
                    id: format!("bm-{ts}"),
                    title: title.clone(),
                    target,
                },
            );
            if let Some(store) = &self.bookmark_store {
                let _ = store.save(&self.bookmarks);
            }
            self.sync_native_menus(cx);
        }
        self.workspace.status_message = Some(locale.status_bookmarked(&title));
        cx.notify();
    }

    pub(crate) fn open_bookmark(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bm) = self.bookmarks.get(index).cloned() else {
            return;
        };
        match bm.target {
            BookmarkKind::Table {
                conn_id,
                database,
                table,
            } => {
                self.preview_table(conn_id, database, table, window, cx);
            }
            BookmarkKind::Query {
                conn_id,
                database,
                sql,
            } => {
                if let Some(cid) = conn_id {
                    self.workspace.active_connection_id = Some(cid);
                }
                if let Some(db) = database {
                    self.workspace.active_database = Some(db);
                }
                let tab_id = self.create_tab(bm.title, TabKind::Query, sql, window, cx);
                self.activate_tab(tab_id, true, window, cx);
                cx.notify();
            }
        }
    }

    pub(crate) fn delete_bookmark(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.bookmarks.len() {
            self.bookmarks.remove(index);
            if let Some(store) = &self.bookmark_store {
                let _ = store.save(&self.bookmarks);
            }
            self.sync_native_menus(cx);
            cx.notify();
        }
    }
}

/// Expand a byte selection `(lo, hi)` to the full enclosing line range `(start, end)`,
/// excluding any trailing `\n` on the final line.
fn selected_line_bounds(text: &str, lo: usize, hi: usize) -> (usize, usize) {
    let lo = lo.min(text.len());
    let hi = hi.min(text.len());
    let line_start = text[..lo].rfind('\n').map(|i| i + 1).unwrap_or(0);
    // If selection ends exactly at the start of a new line after spanning >=1 char,
    // don't include that trailing empty line in line-oriented commands.
    let effective_hi = if hi > lo && text.as_bytes().get(hi.wrapping_sub(1)) == Some(&b'\n') {
        hi - 1
    } else {
        hi
    };
    let line_end = text[effective_hi..]
        .find('\n')
        .map(|i| effective_hi + i)
        .unwrap_or(text.len());
    (line_start, line_end)
}
