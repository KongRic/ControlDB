mod catalog;

pub use catalog::{
    LanguagePackInfo, export_template_to_downloads, import_external_pack_from_path,
    remove_external_pack,
};

/// Lightweight Copy handle identifying an active built-in or externally imported language pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Locale(pub(crate) usize);

#[allow(non_upper_case_globals, dead_code)]
impl Locale {
    pub const ZhCn: Self = Self(0);
    pub const EnUs: Self = Self(1);
    pub const JaJp: Self = Self(2);
    pub const KoKr: Self = Self(3);
    pub const RuRu: Self = Self(4);
    pub const DeDe: Self = Self(5);
    pub const FrFr: Self = Self(6);
    pub const EsEs: Self = Self(7);
    pub const UgCn: Self = Self(8);

    pub fn from_code(code: &str) -> Self {
        catalog::locale_from_code(code)
    }

    pub fn code(self) -> String {
        catalog::code_of(self)
    }

    pub fn native_name(self) -> String {
        catalog::native_name_of(self)
    }

    pub fn is_rtl(self) -> bool {
        catalog::is_rtl(self)
    }

    pub fn available_locales() -> Vec<LanguagePackInfo> {
        catalog::available_locales()
    }

    pub fn toggle(self) -> Self {
        catalog::next_locale(self)
    }

    pub fn t(self, key: &str) -> String {
        catalog::lookup(self, key)
    }

    pub fn tf(self, key: &str, args: &[(&str, &str)]) -> String {
        catalog::format(self, key, args)
    }
}

macro_rules! i18n_simple_methods {
    ($($name:ident),* $(,)?) => {
        #[allow(dead_code)]
        impl Locale {
            $(pub fn $name(self) -> String {
                catalog::lookup(self, stringify!($name))
            })*
        }
    };
}

i18n_simple_methods!(
    switch_button_label,
    connections_title,
    new_btn,
    edit_btn,
    delete_btn,
    refresh_btn,
    search_placeholder,
    load_all_dbs_btn,
    empty_connections_hint,
    new_conn_title,
    edit_conn_title,
    field_engine,
    field_name,
    field_file_path,
    placeholder_file_path,
    access_readonly_hint,
    field_host,
    field_port,
    field_username,
    field_username_optional,
    field_password,
    field_database,
    field_redis_db,
    default_conn_name,
    err_file_path_empty,
    placeholder_password,
    placeholder_database,
    test_conn_btn,
    testing_btn,
    cancel_btn,
    save_btn,
    err_host_empty,
    err_user_empty,
    test_success,
    run_sql_btn,
    running_btn,
    clear_btn,
    export_csv_btn,
    no_connection_selected,
    no_database_selected,
    idle_hint,
    prev_page_btn,
    next_page_btn,
    executing_hint,
    empty_result_hint,
    status_ready,
    status_ready_short,
    status_deleted,
    status_sql_empty,
    status_select_conn_first,
    status_running_sql,
    status_query_failed,
    status_locale_switched,
    tls_toggle_label,
    ssh_toggle_label,
    field_ssh_host,
    field_ssh_port,
    field_ssh_user,
    field_ssh_key,
    format_sql_btn,
    history_btn,
    structure_btn,
    insert_row_btn,
    copy_cell_btn,
    copy_row_json_btn,
    copy_row_insert_btn,
    preview_update_btn,
    apply_update_btn,
    history_title,
    history_empty,
    clear_history_btn,
    close_btn,
    status_copied,
    status_formatted,
    cell_edit_placeholder,
    menu_open_table,
    menu_show_structure,
    menu_copy_table_name,
    stop_sql_btn,
    snippets_btn,
    snippets_title,
    snippet_title_placeholder,
    save_snippet_btn,
    result_filter_placeholder,
    delete_row_btn,
    preview_delete_btn,
    status_cancelled,
    menu_new_query,
    menu_refresh,
    menu_edit_conn,
    menu_duplicate_conn,
    menu_delete_conn,
    menu_copy_db_name,
    top_menu_file,
    top_menu_edit,
    top_menu_view,
    top_menu_query,
    top_menu_bookmarks,
    top_menu_settings,
    menu_new_connection,
    menu_import_sql,
    menu_export_sql,
    menu_close_tab,
    menu_toggle_comment,
    menu_uppercase_sql,
    menu_copy_sql,
    menu_clear_editor,
    menu_refresh_active_conn,
    menu_bookmark_current,
    menu_manage_bookmarks,
    bookmarks_title,
    bookmarks_empty,
    bookmark_kind_table,
    bookmark_kind_query,
    menu_preferences,
    settings_title,
    setting_language,
    setting_theme,
    setting_theme_light,
    setting_theme_dark,
    setting_page_size,
    setting_autocomplete,
    setting_line_numbers,
    setting_on,
    setting_off,
    menu_quit,
    menu_services,
    menu_bookmarks_empty_item,
    readonly_toggle_label,
    field_env_tag,
    env_none,
    danger_modal_title,
    danger_confirm_btn,
    explain_btn,
    explain_analyze_menu,
    run_current_btn,
    find_replace_menu,
    find_placeholder,
    replace_placeholder,
    replace_all_btn,
    where_placeholder,
    order_by_placeholder,
    apply_filter_btn,
    reset_filter_btn,
    stage_edit_btn,
    stage_delete_btn,
    discard_staged_btn,
    expand_viewer_btn,
    menu_run_sql_file,
    menu_import_data,
    export_json_btn,
    export_sql_btn,
    export_xlsx_btn,
    menu_create_db,
    menu_new_table,
    menu_add_column,
    menu_rename_table,
    menu_duplicate_structure,
    menu_duplicate_with_data,
    menu_truncate_table,
    menu_drop_table,
    menu_gen_select,
    menu_gen_insert,
    menu_gen_update,
    menu_gen_delete,
    designer_add_row_btn,
    designer_execute_btn,
    format_json_btn,
    minify_json_btn,
    top_menu_tools,
    menu_quick_search,
    menu_processlist,
    menu_schema_diff,
    menu_data_transfer,
    menu_er_diagram,
    menu_redis_explorer,
    menu_dump_db_sql,
    setting_import_lang,
    setting_export_lang_template,
    setting_lang_builtin,
    setting_lang_external,
    setting_lang_remove,
    setting_lang_hint,
);

#[allow(dead_code)]
impl Locale {
    pub fn err_invalid_port(self, raw: &str) -> String {
        catalog::format(self, "err_invalid_port", &[("raw", raw)])
    }

    pub fn query_tab_title(self, index: usize) -> String {
        let s = index.to_string();
        catalog::format(self, "query_tab_title", &[("index", &s)])
    }

    pub fn page_indicator_short(self, page: usize) -> String {
        let s = page.to_string();
        catalog::format(self, "page_indicator_short", &[("page", &s)])
    }

    pub fn query_ok(self, affected: u64, elapsed_ms: u128) -> String {
        let a = affected.to_string();
        let ms = elapsed_ms.to_string();
        catalog::format(self, "query_ok", &[("affected", &a), ("elapsed_ms", &ms)])
    }

    pub fn status_saved(self, name: &str) -> String {
        catalog::format(self, "status_saved", &[("name", name)])
    }

    pub fn status_save_failed(self, err: &str) -> String {
        catalog::format(self, "status_save_failed", &[("err", err)])
    }

    pub fn status_connecting(self, name: &str) -> String {
        catalog::format(self, "status_connecting", &[("name", name)])
    }

    pub fn status_loaded_dbs(self, count: usize, name: &str) -> String {
        let c = count.to_string();
        catalog::format(self, "status_loaded_dbs", &[("count", &c), ("name", name)])
    }

    pub fn status_using_designated_dbs(self, count: usize, name: &str) -> String {
        let c = count.to_string();
        catalog::format(
            self,
            "status_using_designated_dbs",
            &[("count", &c), ("name", name)],
        )
    }

    pub fn status_conn_error(self, err: &str) -> String {
        catalog::format(self, "status_conn_error", &[("err", err)])
    }

    pub fn status_loading_tables(self, db: &str) -> String {
        catalog::format(self, "status_loading_tables", &[("db", db)])
    }

    pub fn status_loaded_tables(self, count: usize, db: &str) -> String {
        let c = count.to_string();
        catalog::format(self, "status_loaded_tables", &[("count", &c), ("db", db)])
    }

    pub fn status_tables_error(self, err: &str) -> String {
        catalog::format(self, "status_tables_error", &[("err", err)])
    }

    pub fn status_tabular_summary(self, rows: usize, cols: usize, elapsed_ms: u128) -> String {
        let r = rows.to_string();
        let c = cols.to_string();
        let ms = elapsed_ms.to_string();
        catalog::format(
            self,
            "status_tabular_summary",
            &[("rows", &r), ("cols", &c), ("elapsed_ms", &ms)],
        )
    }

    pub fn status_paginated_summary(
        self,
        page: usize,
        rows: usize,
        cols: usize,
        elapsed_ms: u128,
        has_next: bool,
    ) -> String {
        let p = page.to_string();
        let r = rows.to_string();
        let c = cols.to_string();
        let ms = elapsed_ms.to_string();
        let key = if has_next {
            "status_paginated_summary_more"
        } else {
            "status_paginated_summary_end"
        };
        catalog::format(
            self,
            key,
            &[("page", &p), ("rows", &r), ("cols", &c), ("elapsed_ms", &ms)],
        )
    }

    pub fn status_exported_csv(self, file_name: &str) -> String {
        catalog::format(self, "status_exported_csv", &[("file_name", file_name)])
    }

    pub fn status_export_failed(self, err: &str) -> String {
        catalog::format(self, "status_export_failed", &[("err", err)])
    }

    pub fn cell_inspector_title(self, row_one_based: usize, col_name: &str) -> String {
        let r = row_one_based.to_string();
        catalog::format(
            self,
            "cell_inspector_title",
            &[("row_one_based", &r), ("col_name", col_name)],
        )
    }

    pub fn result_tab_label(self, idx_one_based: usize) -> String {
        let i = idx_one_based.to_string();
        catalog::format(self, "result_tab_label", &[("idx_one_based", &i)])
    }

    pub fn status_snippet_saved(self, title: &str) -> String {
        catalog::format(self, "status_snippet_saved", &[("title", title)])
    }

    pub fn menu_pin_db(self, pinned: bool) -> String {
        catalog::lookup(
            self,
            if pinned {
                "menu_pin_db_on"
            } else {
                "menu_pin_db_off"
            },
        )
    }

    pub fn menu_toggle_sidebar(self, visible: bool) -> String {
        catalog::lookup(
            self,
            if visible {
                "menu_toggle_sidebar_on"
            } else {
                "menu_toggle_sidebar_off"
            },
        )
    }

    pub fn menu_toggle_result_panel(self, visible: bool) -> String {
        catalog::lookup(
            self,
            if visible {
                "menu_toggle_result_panel_on"
            } else {
                "menu_toggle_result_panel_off"
            },
        )
    }

    pub fn menu_toggle_theme(self, dark: bool) -> String {
        catalog::lookup(
            self,
            if dark {
                "menu_toggle_theme_on"
            } else {
                "menu_toggle_theme_off"
            },
        )
    }

    pub fn status_bookmarked(self, title: &str) -> String {
        catalog::format(self, "status_bookmarked", &[("title", title)])
    }

    pub fn status_exported_sql(self, file_name: &str) -> String {
        catalog::format(self, "status_exported_sql", &[("file_name", file_name)])
    }

    pub fn status_imported_sql(self, file_name: &str) -> String {
        catalog::format(self, "status_imported_sql", &[("file_name", file_name)])
    }

    pub fn readonly_blocked_msg(self, verb: &str) -> String {
        catalog::format(self, "readonly_blocked_msg", &[("verb", verb)])
    }

    pub fn apply_staged_btn(self, count: usize) -> String {
        let c = count.to_string();
        catalog::format(self, "apply_staged_btn", &[("count", &c)])
    }

    pub fn designer_create_title(self, db: &str) -> String {
        catalog::format(self, "designer_create_title", &[("db", db)])
    }

    pub fn designer_add_col_title(self, table: &str) -> String {
        catalog::format(self, "designer_add_col_title", &[("table", table)])
    }

    pub fn cell_viewer_title(self, col: &str) -> String {
        catalog::format(self, "cell_viewer_title", &[("col", col)])
    }

    pub fn status_lang_imported(self, name: &str, covered: usize, total: usize) -> String {
        let cov = covered.to_string();
        let tot = total.to_string();
        catalog::format(
            self,
            "status_lang_imported",
            &[("name", name), ("covered", &cov), ("total", &tot)],
        )
    }

    pub fn status_lang_import_failed(self, err: &str) -> String {
        catalog::format(self, "status_lang_import_failed", &[("err", err)])
    }

    pub fn status_lang_exported(self, file_name: &str) -> String {
        catalog::format(self, "status_lang_exported", &[("file_name", file_name)])
    }

    pub fn status_lang_removed(self, name: &str) -> String {
        catalog::format(self, "status_lang_removed", &[("name", name)])
    }
}
