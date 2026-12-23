use dbm_core::BookmarkKind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
#[cfg(not(target_os = "macos"))]
use crate::state::QueryExecutionState;
use crate::ui::app_view::DbmApp;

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
        UppercaseSql,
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
        KeyBinding::new("alt-cmd-e", ExplainSql, None),
        KeyBinding::new("cmd-b", ToggleSidebar, None),
        KeyBinding::new("cmd-r", RefreshConnection, None),
        KeyBinding::new("cmd-d", BookmarkCurrentTab, None),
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

        cx.set_menus(vec![
            Menu::new("ControlDB").items([
                MenuItem::action(locale.menu_preferences(), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(locale.menu_toggle_theme(dark_mode), ToggleTheme),
                MenuItem::action(locale.switch_button_label(), ToggleLocale),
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
                MenuItem::separator(),
                MenuItem::action(locale.menu_refresh_active_conn(), RefreshConnection),
            ]),
            Menu::new(if locale == Locale::ZhCn { "工具" } else { "Tools" }).items([
                MenuItem::action(
                    if locale == Locale::ZhCn { "全局快速搜索 (⌘K)" } else { "Quick Search (⌘K)" },
                    OpenQuickSearch,
                ),
                MenuItem::separator(),
                MenuItem::action(
                    if locale == Locale::ZhCn { "会话监控 / Processlist" } else { "Session Monitor / Processlist" },
                    OpenProcesslist,
                ),
                MenuItem::action(
                    if locale == Locale::ZhCn { "结构对比 (Schema Diff)" } else { "Schema Diff" },
                    OpenSchemaDiff,
                ),
                MenuItem::action(
                    if locale == Locale::ZhCn { "数据传输 (Data Transfer)" } else { "Data Transfer" },
                    OpenDataTransfer,
                ),
                MenuItem::action(
                    if locale == Locale::ZhCn { "ER 关系图" } else { "ER Diagram" },
                    OpenErDiagram,
                ),
                MenuItem::action(
                    if locale == Locale::ZhCn { "Redis 键值浏览器" } else { "Redis Key Explorer" },
                    OpenRedisExplorer,
                ),
                MenuItem::separator(),
                MenuItem::action(
                    if locale == Locale::ZhCn { "转储当前库 SQL" } else { "Dump Current Database SQL" },
                    DumpDatabaseSql,
                ),
            ]),
            Menu::new(locale.top_menu_bookmarks()).items(bookmark_items),
            Menu::new(locale.top_menu_settings()).items([
                MenuItem::action(locale.menu_preferences(), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(locale.menu_toggle_theme(dark_mode), ToggleTheme),
                MenuItem::action(locale.switch_button_label(), ToggleLocale),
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
                            if let Some(ed) = this.active_tab().map(|t| t.sql_editor.clone()) {
                                ed.update(cx, |s, cx| s.set_value("", window, cx));
                            }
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
        let settings = self.settings.clone();
        let page_sizes: [usize; 4] = [100, 500, 1000, 5000];

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .w(px(500.))
                    .p_4()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_4()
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
                    // Language
                    .child(setting_row(
                        locale.setting_language(),
                        cx,
                        div()
                            .flex()
                            .flex_row()
                            .gap_1p5()
                            .child(option_pill(
                                "set-lang-zh",
                                "简体中文",
                                locale == Locale::ZhCn,
                                cx,
                                cx.listener(|this, _, _, cx| {
                                    this.set_locale(Locale::ZhCn, cx);
                                }),
                            ))
                            .child(option_pill(
                                "set-lang-en",
                                "English",
                                locale == Locale::EnUs,
                                cx,
                                cx.listener(|this, _, _, cx| {
                                    this.set_locale(Locale::EnUs, cx);
                                }),
                            )),
                    ))
                    // Theme
                    .child(setting_row(
                        locale.setting_theme(),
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
                    // Default Page Size
                    .child(setting_row(
                        locale.setting_page_size(),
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
                    )),
            )
    }
}

#[cfg(not(target_os = "macos"))]
fn menu_row(
    id: &'static str,
    label: &'static str,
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
                .child(label),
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

fn setting_row(label: &'static str, cx: &App, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(label),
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
            cx.theme().accent
        } else {
            cx.theme().secondary
        })
        .hover(|s| s.bg(cx.theme().accent))
        .text_xs()
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(if active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        })
        .on_click(on_click)
        .child(label.into())
}
