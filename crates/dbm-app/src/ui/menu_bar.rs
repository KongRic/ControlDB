use dbm_core::BookmarkKind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
#[cfg(not(target_os = "macos"))]
use crate::state::QueryExecutionState;
use crate::ui::app_view::DbmApp;
use crate::ui::theme_presets::{ACCENT_PRESETS, find_accent_preset, solid_background};

actions!(
    controldb,
    [
        Quit,
        NewConnection,
        NewQueryTab,
        ImportSql,
        RunSqlFile,
        ImportTableData,
        ExportSql,
        ExportCsv,
        ExportJson,
        ExportSqlInserts,
        ExportXlsx,
        CloseTab,
        FormatSql,
        ToggleFindReplace,
        ToggleComment,
        DuplicateLine,
        DeleteLine,
        SelectLine,
        MoveLineUp,
        MoveLineDown,
        UppercaseSql,
        LowercaseSql,
        CopySql,
        ClearEditor,
        ToggleSidebar,
        ToggleResultPanel,
        ToggleTheme,
        ToggleLocale,
        RunSql,
        RunCurrentSql,
        ExplainSql,
        ExplainAnalyzeSql,
        StopQuery,
        OpenSnippets,
        OpenHistory,
        OpenAiAssistant,
        RefreshConnection,
        BookmarkCurrentTab,
        ManageBookmarks,
        OpenSettings,
        OpenQuickSearch,
        OpenProcesslist,
        OpenSchemaDiff,
        OpenDataTransfer,
        OpenErDiagram,
        OpenRedisExplorer,
        DumpDatabaseSql,
        OpenBookmark0,
        OpenBookmark1,
        OpenBookmark2,
        OpenBookmark3,
        OpenBookmark4,
        OpenBookmark5,
        OpenBookmark6,
        OpenBookmark7,
        OpenBookmark8,
        OpenBookmark9,
        ImportLanguagePack,
        ExportLanguageTemplate,
        SelectLocale0,
        SelectLocale1,
        SelectLocale2,
        SelectLocale3,
        SelectLocale4,
        SelectLocale5,
        SelectLocale6,
        SelectLocale7,
        SelectLocale8,
        SelectLocale9,
        SelectLocale10,
        SelectLocale11,
        SelectLocale12,
        SelectLocale13,
        SelectLocale14,
        SelectLocale15,
    ]
);

/// Register global keybindings so macOS natively displays `⌘` shortcuts in the system menu bar
/// and dispatches menu-only shortcuts (`⌘O`, `⌘S`, `⌘R`, `⇧⌘N`, `⇧⌘E`, `⌘Q`, `⌘K`).
pub(crate) fn register_native_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("shift-cmd-n", NewConnection, None),
        KeyBinding::new("cmd-t", NewQueryTab, None),
        KeyBinding::new("cmd-k", OpenQuickSearch, None),
        KeyBinding::new("cmd-o", ImportSql, None),
        KeyBinding::new("cmd-s", ExportSql, None),
        KeyBinding::new("shift-cmd-e", ExportCsv, None),
        KeyBinding::new("cmd-w", CloseTab, None),
        KeyBinding::new("shift-cmd-f", FormatSql, None),
        KeyBinding::new("cmd-f", ToggleFindReplace, None),
        KeyBinding::new("cmd-/", ToggleComment, None),
        KeyBinding::new("cmd-d", DuplicateLine, None),
        KeyBinding::new("shift-cmd-k", DeleteLine, None),
        KeyBinding::new("cmd-l", SelectLine, None),
        KeyBinding::new("alt-up", MoveLineUp, None),
        KeyBinding::new("alt-down", MoveLineDown, None),
        KeyBinding::new("shift-cmd-u", UppercaseSql, None),
        KeyBinding::new("alt-cmd-u", LowercaseSql, None),
        KeyBinding::new("shift-cmd-enter", RunCurrentSql, None),
        KeyBinding::new("alt-cmd-e", ExplainSql, None),
        KeyBinding::new("alt-cmd-a", OpenAiAssistant, None),
        KeyBinding::new("cmd-b", ToggleSidebar, None),
        KeyBinding::new("cmd-r", RefreshConnection, None),
        KeyBinding::new("shift-cmd-d", BookmarkCurrentTab, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
    ]);
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TopMenu {
    File,
    Edit,
    View,
    Query,
    Bookmarks,
    Settings,
}

#[cfg(not(target_os = "macos"))]
impl TopMenu {
    fn offset_x(self) -> Pixels {
        match self {
            TopMenu::File => px(8.),
            TopMenu::Edit => px(58.),
            TopMenu::View => px(108.),
            TopMenu::Query => px(158.),
            TopMenu::Bookmarks => px(208.),
            TopMenu::Settings => px(258.),
        }
    }
}

impl DbmApp {
    /// Sync the native macOS global menu bar at the top of the display with current locale,
    /// theme, panel visibility, and saved bookmarks.
    #[cfg(target_os = "macos")]
    pub(crate) fn sync_native_menus(&self, cx: &mut App) {
        let locale = self.workspace.locale;
        let sidebar_visible = self.sidebar_visible;
        let result_panel_visible = self.result_panel_visible;
        let dark_mode = self.settings.dark_mode;

        let mut bookmark_items: Vec<MenuItem> = vec![
            MenuItem::action(locale.menu_bookmark_current(), BookmarkCurrentTab),
            MenuItem::action(locale.menu_manage_bookmarks(), ManageBookmarks),
            MenuItem::separator(),
        ];

        if self.bookmarks.is_empty() {
            bookmark_items.push(
                MenuItem::action(locale.menu_bookmarks_empty_item(), NoAction).disabled(true),
            );
        } else {
            for (idx, bm) in self.bookmarks.iter().take(10).enumerate() {
                let item = match idx {
                    0 => MenuItem::action(bm.title.clone(), OpenBookmark0),
                    1 => MenuItem::action(bm.title.clone(), OpenBookmark1),
                    2 => MenuItem::action(bm.title.clone(), OpenBookmark2),
                    3 => MenuItem::action(bm.title.clone(), OpenBookmark3),
                    4 => MenuItem::action(bm.title.clone(), OpenBookmark4),
                    5 => MenuItem::action(bm.title.clone(), OpenBookmark5),
                    6 => MenuItem::action(bm.title.clone(), OpenBookmark6),
                    7 => MenuItem::action(bm.title.clone(), OpenBookmark7),
                    8 => MenuItem::action(bm.title.clone(), OpenBookmark8),
                    _ => MenuItem::action(bm.title.clone(), OpenBookmark9),
                };
                bookmark_items.push(item);
            }
        }

        let available_langs = Locale::available_locales();
        let build_language_submenu = || {
            let mut lang_items: Vec<MenuItem> = available_langs
                .iter()
                .take(16)
                .enumerate()
                .map(|(idx, pack)| {
                    let label = if pack.is_external || pack.is_override {
                        format!("{} ({})", pack.name, pack.code)
                    } else {
                        pack.name.clone()
                    };
                    let item = match idx {
                        0 => MenuItem::action(label, SelectLocale0),
                        1 => MenuItem::action(label, SelectLocale1),
                        2 => MenuItem::action(label, SelectLocale2),
                        3 => MenuItem::action(label, SelectLocale3),
                        4 => MenuItem::action(label, SelectLocale4),
                        5 => MenuItem::action(label, SelectLocale5),
                        6 => MenuItem::action(label, SelectLocale6),
                        7 => MenuItem::action(label, SelectLocale7),
                        8 => MenuItem::action(label, SelectLocale8),
                        9 => MenuItem::action(label, SelectLocale9),
                        10 => MenuItem::action(label, SelectLocale10),
                        11 => MenuItem::action(label, SelectLocale11),
                        12 => MenuItem::action(label, SelectLocale12),
                        13 => MenuItem::action(label, SelectLocale13),
                        14 => MenuItem::action(label, SelectLocale14),
                        _ => MenuItem::action(label, SelectLocale15),
                    };
                    item.checked(locale == pack.locale)
                })
                .collect();
            lang_items.push(MenuItem::separator());
            lang_items.push(MenuItem::action(
                locale.setting_import_lang(),
                ImportLanguagePack,
            ));
            lang_items.push(MenuItem::action(
                locale.setting_export_lang_template(),
                ExportLanguageTemplate,
            ));
            MenuItem::submenu(Menu::new(locale.setting_language()).items(lang_items))
        };

        cx.set_menus(vec![
            Menu::new("ControlDB").items([
                MenuItem::action(locale.menu_preferences(), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(locale.menu_toggle_theme(dark_mode), ToggleTheme),
                build_language_submenu(),
                MenuItem::separator(),
                MenuItem::os_submenu(locale.menu_services(), SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action(locale.menu_quit(), Quit),
            ]),
            Menu::new(locale.top_menu_file()).items([
                MenuItem::action(locale.menu_new_connection(), NewConnection),
                MenuItem::action(locale.menu_new_query(), NewQueryTab),
                MenuItem::separator(),
                MenuItem::action(locale.menu_import_sql(), ImportSql),
                MenuItem::action(locale.menu_run_sql_file(), RunSqlFile),
                MenuItem::action(locale.menu_import_data(), ImportTableData),
                MenuItem::separator(),
                MenuItem::action(locale.menu_export_sql(), ExportSql),
                MenuItem::action(locale.export_csv_btn(), ExportCsv),
                MenuItem::action(format!("{} (JSON)", locale.export_json_btn()), ExportJson),
                MenuItem::action(format!("{} (INSERT)", locale.export_sql_btn()), ExportSqlInserts),
                MenuItem::action(format!("{} (.xlsx)", locale.export_xlsx_btn()), ExportXlsx),
                MenuItem::separator(),
                MenuItem::action(locale.menu_close_tab(), CloseTab),
            ]),
            Menu::new(locale.top_menu_edit()).items([
                MenuItem::action(locale.find_replace_menu(), ToggleFindReplace),
                MenuItem::separator(),
                MenuItem::action(locale.format_sql_btn(), FormatSql),
                MenuItem::action(locale.menu_toggle_comment(), ToggleComment),
                MenuItem::action(locale.menu_uppercase_sql(), UppercaseSql),
                MenuItem::separator(),
                MenuItem::action(locale.menu_copy_sql(), CopySql),
                MenuItem::action(locale.menu_clear_editor(), ClearEditor),
            ]),
            Menu::new(locale.top_menu_view()).items([
                MenuItem::action(locale.menu_toggle_sidebar(sidebar_visible), ToggleSidebar)
                    .checked(sidebar_visible),
                MenuItem::action(
                    locale.menu_toggle_result_panel(result_panel_visible),
                    ToggleResultPanel,
                )
                .checked(result_panel_visible),
                MenuItem::separator(),
                MenuItem::action(locale.menu_toggle_theme(dark_mode), ToggleTheme)
                    .checked(dark_mode),
            ]),
            Menu::new(locale.top_menu_query()).items([
                MenuItem::action(locale.run_sql_btn(), RunSql),
                MenuItem::action(locale.run_current_btn(), RunCurrentSql),
                MenuItem::action(locale.explain_btn(), ExplainSql),
                MenuItem::action(locale.explain_analyze_menu(), ExplainAnalyzeSql),
                MenuItem::action(locale.stop_sql_btn(), StopQuery),
                MenuItem::separator(),
                MenuItem::action(locale.snippets_title(), OpenSnippets),
                MenuItem::action(locale.history_title(), OpenHistory),
                MenuItem::action(locale.t("ai_menu_label"), OpenAiAssistant),
                MenuItem::separator(),
                MenuItem::action(locale.menu_refresh_active_conn(), RefreshConnection),
            ]),
            Menu::new(locale.top_menu_tools()).items([
                MenuItem::action(locale.menu_quick_search(), OpenQuickSearch),
                MenuItem::separator(),
                MenuItem::action(locale.menu_processlist(), OpenProcesslist),
                MenuItem::action(locale.menu_schema_diff(), OpenSchemaDiff),
                MenuItem::action(locale.menu_data_transfer(), OpenDataTransfer),
                MenuItem::action(locale.menu_er_diagram(), OpenErDiagram),
                MenuItem::action(locale.menu_redis_explorer(), OpenRedisExplorer),
                MenuItem::separator(),
                MenuItem::action(locale.menu_dump_db_sql(), DumpDatabaseSql),
            ]),
            Menu::new(locale.top_menu_bookmarks()).items(bookmark_items),
            Menu::new(locale.top_menu_settings()).items([
                MenuItem::action(locale.menu_preferences(), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(locale.menu_toggle_theme(dark_mode), ToggleTheme),
                build_language_submenu(),
            ]),
        ]);
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn sync_native_menus(&self, _cx: &mut App) {}

    /// Slim in-window top menu bar for Windows / Linux (hidden on macOS where menus live in the
    /// native system menu bar at the top of the display).
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn render_top_menu_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let open_menu = self.open_top_menu;
        let dark_mode = self.settings.dark_mode;

        let menus = [
            (TopMenu::File, "top-menu-file", locale.top_menu_file()),
            (TopMenu::Edit, "top-menu-edit", locale.top_menu_edit()),
            (TopMenu::View, "top-menu-view", locale.top_menu_view()),
            (TopMenu::Query, "top-menu-query", locale.top_menu_query()),
            (
                TopMenu::Bookmarks,
                "top-menu-bookmarks",
                locale.top_menu_bookmarks(),
            ),
            (
                TopMenu::Settings,
                "top-menu-settings",
                locale.top_menu_settings(),
            ),
        ];

        div()
            .h(px(32.))
            .px_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_0p5()
                    .children(menus.into_iter().map(|(menu, id, label)| {
                        let is_open = open_menu == Some(menu);
                        div()
                            .id(id)
                            .px_2p5()
                            .py_1()
                            .rounded(px(5.))
                            .cursor_pointer()
                            .bg(if is_open {
                                cx.theme().accent
                            } else {
                                gpui_kit::transparent_black()
                            })
                            .hover(|s| s.bg(cx.theme().accent))
                            .text_xs()
                            .font_weight(if is_open {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(cx.theme().foreground)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.sidebar_context_menu = None;
                                if this.open_top_menu == Some(menu) {
                                    this.open_top_menu = None;
                                } else {
                                    this.open_top_menu = Some(menu);
                                }
                                cx.notify();
                            }))
                            .child(label)
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("top-quick-bookmark")
                            .xsmall()
                            .ghost()
                            .label("★")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_top_menu = None;
                                this.bookmark_current_tab(cx);
                            })),
                    )
                    .child(
                        Button::new("top-quick-theme")
                            .xsmall()
                            .ghost()
                            .label(if dark_mode { "☀" } else { "☾" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_top_menu = None;
                                this.toggle_theme_mode(cx);
                            })),
                    )
                    .child(
                        Button::new("top-quick-locale")
                            .xsmall()
                            .ghost()
                            .label(locale.switch_button_label())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_top_menu = None;
                                this.toggle_locale(cx);
                            })),
                    ),
            )
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn render_top_menu_dropdown(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.open_top_menu?;
        let locale = self.workspace.locale;
        let is_running = self
            .active_tab()
            .is_some_and(|t| matches!(t.query_state, QueryExecutionState::Running));
        let sidebar_visible = self.sidebar_visible;
        let result_panel_visible = self.result_panel_visible;
        let dark_mode = self.settings.dark_mode;

        let mut card = div()
            .id("top-menu-dropdown-card")
            .absolute()
            .left(menu.offset_x())
            .top(px(32.))
            .w(px(236.))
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
            TopMenu::File => {
                card = card
                    .child(menu_row(
                        "m-file-new-conn",
                        locale.menu_new_connection(),
                        None,
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            let locale = this.workspace.locale;
                            this.connection_form.open_for(locale, None, window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(menu_row(
                        "m-file-new-query",
                        locale.menu_new_query(),
                        Some("Ctrl+T"),
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            this.new_query_tab(window, cx);
                        }),
                    ))
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-file-import-sql",
                        locale.menu_import_sql(),
                        None,
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            this.import_sql_file(window, cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-file-export-sql",
                        locale.menu_export_sql(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.export_active_sql(cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-file-export-csv",
                        locale.export_csv_btn(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.export_active_csv(cx);
                        }),
                    ))
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-file-close-tab",
                        locale.menu_close_tab(),
                        Some("Ctrl+W"),
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            let tid = this.active_tab_id;
                            this.close_tab(tid, window, cx);
                        }),
                    ));
            }
            TopMenu::Edit => {
                card = card
                    .child(menu_row(
                        "m-edit-format",
                        locale.format_sql_btn(),
                        Some("Shift+Ctrl+F"),
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            this.format_active_sql(window, cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-edit-comment",
                        locale.menu_toggle_comment(),
                        Some("Ctrl+/"),
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            this.toggle_line_comment(window, cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-edit-upper",
                        locale.menu_uppercase_sql(),
                        None,
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            this.uppercase_active_sql(window, cx);
                        }),
                    ))
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-edit-copy",
                        locale.menu_copy_sql(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.copy_active_sql(cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-edit-clear",
                        locale.menu_clear_editor(),
                        None,
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == this.active_tab_id) {
                                tab.sql_text.clear();
                                tab.sql_cursor = 0;
                            }
                            this.sql_editor.update(cx, |s, cx| s.set_value("", window, cx));
                            this.workspace.completions = None;
                            cx.notify();
                        }),
                    ));
            }
            TopMenu::View => {
                card = card
                    .child(menu_row(
                        "m-view-sidebar",
                        locale.menu_toggle_sidebar(sidebar_visible),
                        Some("Ctrl+B"),
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.toggle_sidebar(cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-view-result",
                        locale.menu_toggle_result_panel(result_panel_visible),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.toggle_result_panel(cx);
                        }),
                    ))
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-view-theme",
                        locale.menu_toggle_theme(dark_mode),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.toggle_theme_mode(cx);
                        }),
                    ));
            }
            TopMenu::Query => {
                card = card
                    .child(menu_row(
                        "m-query-run",
                        locale.run_sql_btn(),
                        Some("Ctrl+Enter"),
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            this.run_editor_sql(window, cx);
                        }),
                    ))
                    .when(is_running, |el| {
                        el.child(menu_row(
                            "m-query-stop",
                            locale.stop_sql_btn(),
                            None,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.open_top_menu = None;
                                this.cancel_active_query(cx);
                            }),
                        ))
                    })
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-query-snippets",
                        locale.snippets_title(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.snippets_visible = true;
                            cx.notify();
                        }),
                    ))
                    .child(menu_row(
                        "m-query-history",
                        locale.history_title(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.history_visible = true;
                            cx.notify();
                        }),
                    ))
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-query-refresh-conn",
                        locale.menu_refresh_active_conn(),
                        None,
                        cx,
                        cx.listener(|this, _, window, cx| {
                            this.open_top_menu = None;
                            if let Some(cid) = this.workspace.active_connection_id.clone() {
                                this.refresh_connection(cid, window, cx);
                            }
                        }),
                    ));
            }
            TopMenu::Bookmarks => {
                let saved = self.bookmarks.clone();
                card = card
                    .child(menu_row(
                        "m-bm-add",
                        locale.menu_bookmark_current(),
                        Some("Ctrl+D"),
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.bookmark_current_tab(cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-bm-manage",
                        locale.menu_manage_bookmarks(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.bookmarks_visible = true;
                            cx.notify();
                        }),
                    ))
                    .child(menu_divider(cx));

                if saved.is_empty() {
                    card = card.child(
                        div()
                            .px_3()
                            .py_1p5()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(locale.bookmarks_empty()),
                    );
                } else {
                    for (idx, bm) in saved.into_iter().take(10).enumerate() {
                        let is_table = matches!(bm.target, BookmarkKind::Table { .. });
                        card = card.child(
                            div()
                                .id(SharedString::from(format!("m-bm-jump-{idx}")))
                                .mx_1()
                                .px_2()
                                .py_1p5()
                                .rounded(px(4.))
                                .cursor_pointer()
                                .hover(|s| s.bg(cx.theme().accent))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_top_menu = None;
                                    this.open_bookmark(idx, window, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .rounded(px(2.))
                                        .bg(if is_table {
                                            cx.theme().green
                                        } else {
                                            cx.theme().blue
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .whitespace_nowrap()
                                        .child(bm.title),
                                ),
                        );
                    }
                }
            }
            TopMenu::Settings => {
                card = card
                    .child(menu_row(
                        "m-set-prefs",
                        locale.menu_preferences(),
                        Some("Ctrl+,"),
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.settings_visible = true;
                            cx.notify();
                        }),
                    ))
                    .child(menu_divider(cx))
                    .child(menu_row(
                        "m-set-theme",
                        locale.menu_toggle_theme(dark_mode),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.toggle_theme_mode(cx);
                        }),
                    ))
                    .child(menu_row(
                        "m-set-locale",
                        locale.switch_button_label(),
                        None,
                        cx,
                        cx.listener(|this, _, _, cx| {
                            this.open_top_menu = None;
                            this.toggle_locale(cx);
                        }),
                    ));
            }
        }

        Some(
            div()
                .id("top-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.open_top_menu = None;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }

    pub(crate) fn render_bookmarks_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let bookmarks = self.bookmarks.clone();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(620.))
                    .max_h(px(540.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(solid_background(cx))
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
                                    .child(locale.bookmarks_title()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("bm-modal-add-current")
                                            .xsmall()
                                            .primary()
                                            .label(locale.menu_bookmark_current())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.bookmark_current_tab(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("bm-modal-close")
                                            .xsmall()
                                            .outline()
                                            .label(locale.close_btn())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.bookmarks_visible = false;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("bookmarks-list-scroll")
                            .flex_1()
                            .min_h(px(160.))
                            .max_h(px(400.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .when(bookmarks.is_empty(), |el| {
                                el.child(
                                    div()
                                        .p_6()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(locale.bookmarks_empty()),
                                )
                            })
                            .children(bookmarks.into_iter().enumerate().map(|(idx, bm)| {
                                let (badge, badge_color, subtitle) = match &bm.target {
                                    BookmarkKind::Table {
                                        database, table, ..
                                    } => (
                                        locale.bookmark_kind_table(),
                                        cx.theme().green,
                                        format!("{database}.{table}"),
                                    ),
                                    BookmarkKind::Query { sql, .. } => {
                                        let preview: String = sql
                                            .split_whitespace()
                                            .collect::<Vec<_>>()
                                            .join(" ");
                                        (locale.bookmark_kind_query(), cx.theme().blue, preview)
                                    }
                                };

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
                                            .id(SharedString::from(format!("bm-row-{idx}")))
                                            .flex_1()
                                            .min_w_0()
                                            .cursor_pointer()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.bookmarks_visible = false;
                                                this.open_bookmark(idx, window, cx);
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
                                                            .bg(badge_color.opacity(0.14))
                                                            .text_xs()
                                                            .text_color(badge_color)
                                                            .child(badge),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(cx.theme().foreground)
                                                            .child(bm.title),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(subtitle),
                                            ),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("bm-del-{idx}")))
                                            .xsmall()
                                            .ghost()
                                            .label(locale.delete_btn())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.delete_bookmark(idx, cx);
                                            })),
                                    )
                            })),
                    ),
            )
    }

    pub(crate) fn render_settings_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let is_rtl = locale.is_rtl();
        let settings = self.settings.clone();
        let picking_bg = self.picking_bg_image;
        let active_accent = find_accent_preset(&settings.accent_theme);
        let bg_file_name = settings.background_image.as_deref().map(|p| {
            std::path::Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(p)
                .to_string()
        });
        let has_bg_image = self.bg_image.is_some();
        let bg_opacity = settings.background_opacity.min(100);
        let bg_brightness = settings.background_brightness.clamp(20, 180);
        let page_sizes: [usize; 4] = [100, 500, 1000, 5000];
        let opacity_stops: [u8; 5] = [15, 30, 50, 75, 100];
        let brightness_stops: [u8; 5] = [50, 75, 100, 125, 150];
        let available_langs = Locale::available_locales();

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(580.))
                    .max_h(px(660.))
                    .rounded(px(10.))
                    .bg(solid_background(cx))
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    // Header
                    .child(
                        div()
                            .px_5()
                            .py_3p5()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(locale.settings_title()),
                            )
                            .child(
                                Button::new("settings-close-btn")
                                    .xsmall()
                                    .outline()
                                    .label(locale.close_btn())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings_visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Scrollable Body
                    .child(
                        div()
                            .id("settings-modal-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px_5()
                            .py_4()
                            .flex()
                            .flex_col()
                            .gap_4()
                            // Language (9 built-in + externally imported packs)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().foreground)
                                                    .child(locale.setting_language()),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .gap_1p5()
                                                    .child(
                                                        Button::new("set-lang-import-btn")
                                                            .xsmall()
                                                            .outline()
                                                            .label(locale.setting_import_lang())
                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                this.import_language_pack_file(window, cx);
                                                            })),
                                                    )
                                                    .child(
                                                        Button::new("set-lang-export-btn")
                                                            .xsmall()
                                                            .ghost()
                                                            .label(locale.setting_export_lang_template())
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.export_language_template(cx);
                                                            })),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .gap_1p5()
                                            .children(available_langs.into_iter().map(|pack| {
                                                let active = locale == pack.locale;
                                                let target_locale = pack.locale;
                                                let code = pack.code.clone();
                                                let can_remove = pack.is_external || pack.is_override;
                                                let display_label = if pack.is_external || pack.is_override {
                                                    if pack.covered < pack.total {
                                                        format!(
                                                            "{} ({} · {}/{})",
                                                            pack.name, pack.code, pack.covered, pack.total
                                                        )
                                                    } else {
                                                        format!("{} ({})", pack.name, pack.code)
                                                    }
                                                } else {
                                                    pack.name.clone()
                                                };
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_0p5()
                                                    .child(option_pill(
                                                        SharedString::from(format!("set-lang-{}", pack.code)),
                                                        display_label,
                                                        active,
                                                        cx,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.set_locale(target_locale, cx);
                                                        }),
                                                    ))
                                                    .when(can_remove, |el| {
                                                        let rm_code = code.clone();
                                                        el.child(
                                                            div()
                                                                .id(SharedString::from(format!(
                                                                    "set-lang-rm-{code}"
                                                                )))
                                                                .px_1()
                                                                .py_0p5()
                                                                .rounded(px(4.))
                                                                .cursor_pointer()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .hover(|s| {
                                                                    s.bg(cx.theme().red.opacity(0.14))
                                                                        .text_color(cx.theme().red)
                                                                })
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.remove_external_language_pack(
                                                                            rm_code.clone(),
                                                                            cx,
                                                                        );
                                                                    },
                                                                ))
                                                                .child("×"),
                                                        )
                                                    })
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .when(is_rtl, |el| el.text_right())
                                            .text_color(cx.theme().muted_foreground)
                                            .child(locale.setting_lang_hint()),
                                    ),
                            )
                            // Theme Mode (Light / Dark)
                            .child(setting_row(
                                locale.setting_theme(),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1p5()
                                    .child(option_pill(
                                        "set-theme-light",
                                        locale.setting_theme_light(),
                                        !settings.dark_mode,
                                        cx,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_dark_mode(false, cx);
                                        }),
                                    ))
                                    .child(option_pill(
                                        "set-theme-dark",
                                        locale.setting_theme_dark(),
                                        settings.dark_mode,
                                        cx,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_dark_mode(true, cx);
                                        }),
                                    )),
                            ))
                            // Accent Color Swatches
                            .child(setting_row(
                                locale.t("setting_accent_color"),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .children(ACCENT_PRESETS.iter().map(|preset| {
                                                let is_active = active_accent.id == preset.id;
                                                let preset_id = preset.id;
                                                let swatch: Hsla = if preset.id == "default" && settings.dark_mode {
                                                    rgb(0xE4E4E7).into()
                                                } else {
                                                    rgb(preset.swatch_hex).into()
                                                };
                                                let check_fg: Hsla = if preset.id == "default" && settings.dark_mode {
                                                    rgb(0x18181B).into()
                                                } else {
                                                    rgb(0xFFFFFF).into()
                                                };
                                                div()
                                                    .id(SharedString::from(format!("set-accent-{preset_id}")))
                                                    .w(px(22.))
                                                    .h(px(22.))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .border_2()
                                                    .border_color(if is_active {
                                                        swatch
                                                    } else {
                                                        gpui_kit::transparent_black()
                                                    })
                                                    .p(px(2.))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.set_accent_theme(preset_id, cx);
                                                    }))
                                                    .child(
                                                        div()
                                                            .size_full()
                                                            .rounded_full()
                                                            .bg(swatch)
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .when(is_active, |el| {
                                                                el.child(
                                                                    div()
                                                                        .text_color(check_fg)
                                                                        .text_xs()
                                                                        .line_height(px(10.))
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .child("✓"),
                                                                )
                                                            }),
                                                    )
                                            })),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .whitespace_nowrap()
                                            .child(locale.t(active_accent.label_key)),
                                    ),
                            ))
                            // Custom Background Image
                            .child(setting_row(
                                locale.t("setting_bg_image"),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .when_some(bg_file_name, |el, name| {
                                        el.child(
                                            div()
                                                .max_w(px(170.))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(name),
                                        )
                                    })
                                    .child(
                                        Button::new("set-bg-pick-btn")
                                            .xsmall()
                                            .outline()
                                            .disabled(picking_bg)
                                            .label(locale.t("setting_bg_pick"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.pick_background_image(window, cx);
                                            })),
                                    )
                                    .when(has_bg_image, |el| {
                                        el.child(
                                            Button::new("set-bg-clear-btn")
                                                .xsmall()
                                                .ghost()
                                                .label(locale.t("setting_bg_clear"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.clear_background_image(cx);
                                                })),
                                        )
                                    }),
                            ))
                            // Background Opacity (shown when a background image is active)
                            .when(has_bg_image, |el| {
                                el.child(setting_row(
                                    locale.t("setting_bg_opacity"),
                                    is_rtl,
                                    cx,
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new("set-bg-op-dec")
                                                .xsmall()
                                                .outline()
                                                .label("-")
                                                .disabled(bg_opacity == 0)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_background_opacity(
                                                        bg_opacity.saturating_sub(5),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            div()
                                                .w(px(38.))
                                                .text_center()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(cx.theme().foreground)
                                                .child(format!("{bg_opacity}%")),
                                        )
                                        .child(
                                            Button::new("set-bg-op-inc")
                                                .xsmall()
                                                .outline()
                                                .label("+")
                                                .disabled(bg_opacity >= 100)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_background_opacity(
                                                        bg_opacity.saturating_add(5).min(100),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(div().w(px(4.)))
                                        .children(opacity_stops.into_iter().map(|val| {
                                            option_pill(
                                                SharedString::from(format!("set-bg-op-{val}")),
                                                format!("{val}%"),
                                                bg_opacity == val,
                                                cx,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.set_background_opacity(val, cx);
                                                }),
                                            )
                                        })),
                                ))
                                // Background Brightness
                                .child(setting_row(
                                    locale.t("setting_bg_brightness"),
                                    is_rtl,
                                    cx,
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new("set-bg-br-dec")
                                                .xsmall()
                                                .outline()
                                                .label("-")
                                                .disabled(bg_brightness <= 20)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_background_brightness(
                                                        bg_brightness.saturating_sub(10).max(20),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            div()
                                                .w(px(38.))
                                                .text_center()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(cx.theme().foreground)
                                                .child(format!("{bg_brightness}%")),
                                        )
                                        .child(
                                            Button::new("set-bg-br-inc")
                                                .xsmall()
                                                .outline()
                                                .label("+")
                                                .disabled(bg_brightness >= 180)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_background_brightness(
                                                        bg_brightness.saturating_add(10).min(180),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(div().w(px(4.)))
                                        .children(brightness_stops.into_iter().map(|val| {
                                            option_pill(
                                                SharedString::from(format!("set-bg-br-{val}")),
                                                format!("{val}%"),
                                                bg_brightness == val,
                                                cx,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.set_background_brightness(val, cx);
                                                }),
                                            )
                                        })),
                                ))
                            })
                            // Default Page Size
                            .child(setting_row(
                                locale.setting_page_size(),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .children(page_sizes.into_iter().map(|sz| {
                                        let label = sz.to_string();
                                        option_pill(
                                            SharedString::from(format!("set-ps-{sz}")),
                                            label,
                                            settings.default_page_size == sz,
                                            cx,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_default_page_size(sz, cx);
                                            }),
                                        )
                                    })),
                            ))
                            // Autocomplete
                            .child(setting_row(
                                locale.setting_autocomplete(),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1p5()
                                    .child(option_pill(
                                        "set-ac-on",
                                        locale.setting_on(),
                                        settings.autocomplete_enabled,
                                        cx,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_autocomplete_enabled(true, cx);
                                        }),
                                    ))
                                    .child(option_pill(
                                        "set-ac-off",
                                        locale.setting_off(),
                                        !settings.autocomplete_enabled,
                                        cx,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_autocomplete_enabled(false, cx);
                                        }),
                                    )),
                            ))
                            // Line Numbers
                            .child(setting_row(
                                locale.setting_line_numbers(),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1p5()
                                    .child(option_pill(
                                        "set-ln-on",
                                        locale.setting_on(),
                                        settings.show_line_numbers,
                                        cx,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_show_line_numbers(true, cx);
                                        }),
                                    ))
                                    .child(option_pill(
                                        "set-ln-off",
                                        locale.setting_off(),
                                        !settings.show_line_numbers,
                                        cx,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_show_line_numbers(false, cx);
                                        }),
                                    )),
                            ))
                            // Connection Profiles Sanitized Export / Import
                            .child(setting_row(
                                locale.t("setting_connections_io"),
                                is_rtl,
                                cx,
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1p5()
                                    .child(
                                        Button::new("set-conns-export-btn")
                                            .xsmall()
                                            .outline()
                                            .label(locale.t("setting_export_conns"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.export_connections_json(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("set-conns-import-btn")
                                            .xsmall()
                                            .outline()
                                            .label(locale.t("setting_import_conns"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.import_connections_json(window, cx);
                                            })),
                                    ),
                            )),
                    ),
            )
    }
}

#[cfg(not(target_os = "macos"))]
fn menu_row(
    id: &'static str,
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .mx_1()
        .px_2p5()
        .py_1p5()
        .rounded(px(4.))
        .cursor_pointer()
        .hover(|s| s.bg(cx.theme().accent))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().foreground)
                .child(label.into()),
        )
        .children(shortcut.map(|sc| {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(sc)
        }))
}

#[cfg(not(target_os = "macos"))]
fn menu_divider(cx: &App) -> impl IntoElement {
    div().my_1().mx_2().h(px(1.)).bg(cx.theme().border)
}

fn setting_row(
    label: impl Into<SharedString>,
    is_rtl: bool,
    cx: &App,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .when(is_rtl, |el| el.flex_row_reverse())
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .when(is_rtl, |el| el.text_right())
                .text_color(cx.theme().foreground)
                .child(label.into()),
        )
        .child(control)
}

fn option_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded(px(5.))
        .cursor_pointer()
        .bg(if active {
            cx.theme().primary
        } else {
            cx.theme().secondary
        })
        .hover(|s| {
            if active {
                s.bg(cx.theme().primary_hover)
            } else {
                s.bg(cx.theme().accent)
            }
        })
        .text_xs()
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            cx.theme().primary_foreground
        } else {
            cx.theme().muted_foreground
        })
        .on_click(on_click)
        .child(label.into())
}
