use dbm_core::{ConnectionConfig, DatabaseKind};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::ui::app_view::DbmApp;

/// Form state for creating or editing a database connection profile across all supported engines.
pub struct ConnectionFormState {
    pub visible: bool,
    pub editing_id: Option<String>,
    pub kind: DatabaseKind,
    pub name_input: Entity<InputState>,
    pub group_input: Entity<InputState>,
    pub host_input: Entity<InputState>,
    pub port_input: Entity<InputState>,
    pub user_input: Entity<InputState>,
    pub password_input: Entity<InputState>,
    pub database_input: Entity<InputState>,
    pub file_path_input: Entity<InputState>,
    pub use_tls: bool,
    pub ssh_enabled: bool,
    pub ssh_host_input: Entity<InputState>,
    pub ssh_port_input: Entity<InputState>,
    pub ssh_user_input: Entity<InputState>,
    pub ssh_key_input: Entity<InputState>,
    pub read_only: bool,
    pub env_tag: Option<String>,
    pub testing: bool,
    pub feedback: Option<Result<String, String>>,
}

impl ConnectionFormState {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<DbmApp>) -> Self {
        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.default_conn_name())
                .default_value(locale.default_conn_name())
        });
        let group_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(locale.t("placeholder_conn_group"))
        });
        let host_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("127.0.0.1")
                .default_value("127.0.0.1")
        });
        let port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("3306")
                .default_value("3306")
        });
        let user_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("root")
                .default_value("root")
        });
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.placeholder_password())
                .masked(true)
        });
        let database_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(locale.placeholder_database())
        });
        let file_path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(locale.placeholder_file_path())
        });
        let ssh_host_input = cx.new(|cx| InputState::new(window, cx).placeholder("bastion.example.com"));
        let ssh_port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("22")
                .default_value("22")
        });
        let ssh_user_input = cx.new(|cx| InputState::new(window, cx).placeholder("root"));
        let ssh_key_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("~/.ssh/id_ed25519"));

        Self {
            visible: false,
            editing_id: None,
            kind: DatabaseKind::MySql,
            name_input,
            group_input,
            host_input,
            port_input,
            user_input,
            password_input,
            database_input,
            file_path_input,
            use_tls: false,
            ssh_enabled: false,
            ssh_host_input,
            ssh_port_input,
            ssh_user_input,
            ssh_key_input,
            read_only: false,
            env_tag: None,
            testing: false,
            feedback: None,
        }
    }

    pub fn select_kind(
        &mut self,
        kind: DatabaseKind,
        window: &mut Window,
        cx: &mut Context<DbmApp>,
    ) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        self.feedback = None;

        if self.editing_id.is_none() {
            if !kind.is_file_based() {
                self.port_input.update(cx, |s, cx| {
                    s.set_value(kind.default_port().to_string(), window, cx)
                });
                self.user_input.update(cx, |s, cx| {
                    s.set_value(kind.default_username().to_string(), window, cx)
                });
            }
            self.name_input.update(cx, |s, cx| {
                s.set_value(format!("Local {}", kind.label()), window, cx)
            });
        }
    }

    pub fn open_for(
        &mut self,
        locale: Locale,
        existing: Option<&ConnectionConfig>,
        window: &mut Window,
        cx: &mut Context<DbmApp>,
    ) {
        self.visible = true;
        self.testing = false;
        self.feedback = None;

        if let Some(cfg) = existing {
            self.editing_id = Some(cfg.id.clone());
            self.kind = cfg.kind;
            self.use_tls = cfg.use_tls;
            self.ssh_enabled = cfg.ssh_enabled;
            self.read_only = cfg.read_only;
            self.env_tag = cfg.env_tag.clone();
            self.name_input
                .update(cx, |s, cx| s.set_value(cfg.name.clone(), window, cx));
            self.group_input
                .update(cx, |s, cx| s.set_value(cfg.group.clone(), window, cx));
            self.host_input
                .update(cx, |s, cx| s.set_value(cfg.host.clone(), window, cx));
            self.port_input
                .update(cx, |s, cx| s.set_value(cfg.port.to_string(), window, cx));
            self.user_input
                .update(cx, |s, cx| s.set_value(cfg.username.clone(), window, cx));
            self.password_input
                .update(cx, |s, cx| s.set_value(cfg.password.clone(), window, cx));
            self.database_input.update(cx, |s, cx| {
                s.set_value(cfg.database.clone().unwrap_or_default(), window, cx)
            });
            self.file_path_input.update(cx, |s, cx| {
                s.set_value(cfg.file_path.clone().unwrap_or_default(), window, cx)
            });
            self.ssh_host_input
                .update(cx, |s, cx| s.set_value(cfg.ssh_host.clone(), window, cx));
            self.ssh_port_input.update(cx, |s, cx| {
                s.set_value(cfg.ssh_port.to_string(), window, cx)
            });
            self.ssh_user_input
                .update(cx, |s, cx| s.set_value(cfg.ssh_user.clone(), window, cx));
            self.ssh_key_input.update(cx, |s, cx| {
                s.set_value(cfg.ssh_key_path.clone().unwrap_or_default(), window, cx)
            });
        } else {
            self.editing_id = None;
            self.kind = DatabaseKind::MySql;
            self.use_tls = false;
            self.ssh_enabled = false;
            self.read_only = false;
            self.env_tag = None;
            self.name_input
                .update(cx, |s, cx| s.set_value(locale.default_conn_name(), window, cx));
            self.group_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.host_input
                .update(cx, |s, cx| s.set_value("127.0.0.1", window, cx));
            self.port_input
                .update(cx, |s, cx| s.set_value("3306", window, cx));
            self.user_input
                .update(cx, |s, cx| s.set_value("root", window, cx));
            self.password_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.database_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.file_path_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.ssh_host_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.ssh_port_input
                .update(cx, |s, cx| s.set_value("22", window, cx));
            self.ssh_user_input
                .update(cx, |s, cx| s.set_value("", window, cx));
            self.ssh_key_input
                .update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    pub fn build_config(&self, locale: Locale, cx: &App) -> Result<ConnectionConfig, String> {
        let name = self.name_input.read(cx).value().trim().to_string();

        let mut cfg = if self.kind.is_file_based() {
            let file_path = self.file_path_input.read(cx).value().trim().to_string();
            if file_path.is_empty() {
                return Err(locale.err_file_path_empty().into());
            }
            let display_name = if name.is_empty() {
                std::path::Path::new(&file_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(self.kind.label())
                    .to_string()
            } else {
                name
            };
            ConnectionConfig::new_file(self.kind, display_name, file_path)
        } else {
            let host = self.host_input.read(cx).value().trim().to_string();
            let port_raw = self.port_input.read(cx).value().trim().to_string();
            let username = self.user_input.read(cx).value().trim().to_string();
            let password = self.password_input.read(cx).value().to_string();
            let database = self.database_input.read(cx).value().trim().to_string();

            if host.is_empty() {
                return Err(locale.err_host_empty().into());
            }
            if self.kind.requires_username() && username.is_empty() {
                return Err(locale.err_user_empty().into());
            }
            let port: u16 = port_raw
                .parse()
                .map_err(|_| locale.err_invalid_port(&port_raw))?;

            let display_name = if name.is_empty() {
                format!("{host}:{port}")
            } else {
                name
            };

            let mut c = ConnectionConfig::new_server(
                self.kind,
                display_name,
                host,
                port,
                username,
                password,
                (!database.is_empty()).then_some(database),
            );
            c.use_tls = self.use_tls;
            c.ssh_enabled = self.ssh_enabled;
            if self.ssh_enabled {
                let ssh_host = self.ssh_host_input.read(cx).value().trim().to_string();
                let ssh_port_raw = self.ssh_port_input.read(cx).value().trim().to_string();
                let ssh_user = self.ssh_user_input.read(cx).value().trim().to_string();
                let ssh_key = self.ssh_key_input.read(cx).value().trim().to_string();
                if ssh_host.is_empty() {
                    return Err(locale.t("err_ssh_host_empty"));
                }
                let ssh_port: u16 = ssh_port_raw
                    .parse()
                    .map_err(|_| locale.err_invalid_port(&ssh_port_raw))?;
                c.ssh_host = ssh_host;
                c.ssh_port = ssh_port;
                c.ssh_user = ssh_user;
                c.ssh_key_path = (!ssh_key.is_empty()).then_some(ssh_key);
            }
            c
        };

        cfg.read_only = self.read_only;
        cfg.env_tag = self.env_tag.clone();
        cfg.group = self.group_input.read(cx).value().trim().to_string();
        if let Some(id) = &self.editing_id {
            cfg.id = id.clone();
        }
        Ok(cfg)
    }
}

impl DbmApp {
    pub(crate) fn render_connection_modal(
        &mut self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let locale = self.workspace.locale;
        let is_rtl = locale.is_rtl();
        let selected_kind = self.connection_form.kind;
        let is_file = selected_kind.is_file_based();
        let is_redis = selected_kind == DatabaseKind::Redis;
        let is_access = selected_kind == DatabaseKind::Access;
        let use_tls = self.connection_form.use_tls;
        let ssh_enabled = self.connection_form.ssh_enabled;
        let read_only = self.connection_form.read_only;
        let env_tag = self.connection_form.env_tag.clone();

        let title = if self.connection_form.editing_id.is_some() {
            locale.edit_conn_title()
        } else {
            locale.new_conn_title()
        };

        let feedback_view = self.connection_form.feedback.as_ref().map(|res| {
            let (color, text) = match res {
                Ok(msg) => (cx.theme().green, msg.clone()),
                Err(err) => (cx.theme().red, err.clone()),
            };
            div()
                .px_3()
                .py_2()
                .rounded(px(6.))
                .bg(color.opacity(0.12))
                .text_sm()
                .text_color(color)
                .child(text)
        });

        let categories: &[(&str, &[DatabaseKind])] = &[
            (
                "conn_cat_traditional",
                &[
                    DatabaseKind::MySql,
                    DatabaseKind::PostgreSql,
                    DatabaseKind::Sqlite,
                    DatabaseKind::Access,
                ],
            ),
            (
                "conn_cat_warehouse",
                &[DatabaseKind::Hologres, DatabaseKind::Doris],
            ),
            ("conn_cat_nosql", &[DatabaseKind::Redis]),
        ];

        let engine_selector = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(categories.iter().map(|(label_key, kinds)| {
                div()
                    .flex()
                    .when(is_rtl, |el| el.flex_row_reverse())
                    .when(!is_rtl, |el| el.flex_row())
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(64.))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .when(is_rtl, |el| el.text_right())
                            .child(locale.t(label_key)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .when(is_rtl, |el| el.flex_row_reverse())
                            .when(!is_rtl, |el| el.flex_row())
                            .flex_wrap()
                            .gap_1p5()
                            .children(kinds.iter().copied().map(|kind| {
                                let active = kind == selected_kind;
                                let icon = self.engine_icons.for_kind(kind);
                                div()
                                    .id(SharedString::from(format!("engine-pill-{}", kind.label())))
                                    .px_2p5()
                                    .py_1()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(if active {
                                        cx.theme().blue
                                    } else {
                                        cx.theme().border
                                    })
                                    .bg(if active {
                                        cx.theme().blue.opacity(0.14)
                                    } else {
                                        cx.theme().secondary
                                    })
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if active {
                                        cx.theme().blue
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.connection_form.select_kind(kind, window, cx);
                                        cx.notify();
                                    }))
                                    .child(img(icon).w(px(16.)).h(px(16.)).rounded(px(3.)))
                                    .child(kind.label())
                            })),
                    )
            }));

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.45))
            .child(
                div()
                    .id("conn-modal-card")
                    .w(px(540.))
                    .max_h(px(720.))
                    .overflow_y_scroll()
                    .p_5()
                    .rounded(px(10.))
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .when(is_rtl, |el| el.text_right())
                            .child(title),
                    )
                    .child(field_row(locale.field_engine(), engine_selector, is_rtl, cx))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(div().flex_1().child(field_row(
                                locale.field_name(),
                                Input::new(&self.connection_form.name_input).small(),
                                is_rtl,
                                cx,
                            )))
                            .child(div().w(px(180.)).child(field_row(
                                locale.t("field_conn_group"),
                                Input::new(&self.connection_form.group_input).small(),
                                is_rtl,
                                cx,
                            ))),
                    )
                    .when(is_file, |el| {
                        el.child(field_row(
                            locale.field_file_path(),
                            Input::new(&self.connection_form.file_path_input).small(),
                            is_rtl,
                            cx,
                        ))
                        .when(is_access, |inner| {
                            inner.child(
                                div()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(px(6.))
                                    .bg(cx.theme().yellow.opacity(0.12))
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(locale.access_readonly_hint()),
                            )
                        })
                    })
                    .when(!is_file, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(
                                    div().flex_1().child(field_row(
                                        locale.field_host(),
                                        Input::new(&self.connection_form.host_input).small(),
                                        is_rtl,
                                        cx,
                                    )),
                                )
                                .child(
                                    div().w(px(110.)).child(field_row(
                                        locale.field_port(),
                                        Input::new(&self.connection_form.port_input).small(),
                                        is_rtl,
                                        cx,
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(
                                    div().flex_1().child(field_row(
                                        if is_redis {
                                            locale.field_username_optional()
                                        } else {
                                            locale.field_username()
                                        },
                                        Input::new(&self.connection_form.user_input).small(),
                                        is_rtl,
                                        cx,
                                    )),
                                )
                                .child(
                                    div().flex_1().child(field_row(
                                        locale.field_password(),
                                        Input::new(&self.connection_form.password_input)
                                            .small()
                                            .mask_toggle(),
                                        is_rtl,
                                        cx,
                                    )),
                                ),
                        )
                        .child(field_row(
                            if is_redis {
                                locale.field_redis_db()
                            } else {
                                locale.field_database()
                            },
                            Input::new(&self.connection_form.database_input).small(),
                            is_rtl,
                            cx,
                        ))
                        // TLS & SSH Tunnel toggles
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("toggle-tls-pill")
                                        .px_2p5()
                                        .py_1()
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(if use_tls {
                                            cx.theme().green
                                        } else {
                                            cx.theme().border
                                        })
                                        .bg(if use_tls {
                                            cx.theme().green.opacity(0.14)
                                        } else {
                                            cx.theme().secondary
                                        })
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(if use_tls {
                                            cx.theme().green
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.connection_form.use_tls =
                                                !this.connection_form.use_tls;
                                            cx.notify();
                                        }))
                                        .child(format!(
                                            "{} {}",
                                            if use_tls { "✓" } else { "○" },
                                            locale.tls_toggle_label()
                                        )),
                                )
                                .child(
                                    div()
                                        .id("toggle-ssh-pill")
                                        .px_2p5()
                                        .py_1()
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(if ssh_enabled {
                                            cx.theme().blue
                                        } else {
                                            cx.theme().border
                                        })
                                        .bg(if ssh_enabled {
                                            cx.theme().blue.opacity(0.14)
                                        } else {
                                            cx.theme().secondary
                                        })
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(if ssh_enabled {
                                            cx.theme().blue
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.connection_form.ssh_enabled =
                                                !this.connection_form.ssh_enabled;
                                            cx.notify();
                                        }))
                                        .child(format!(
                                            "{} {}",
                                            if ssh_enabled { "✓" } else { "○" },
                                            locale.ssh_toggle_label()
                                        )),
                                ),
                        )
                        .when(ssh_enabled, |ssh_el| {
                            ssh_el.child(
                                div()
                                    .p_2p5()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().sidebar)
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap_2()
                                            .child(div().flex_1().child(field_row(
                                                locale.field_ssh_host(),
                                                Input::new(&self.connection_form.ssh_host_input)
                                                    .small(),
                                                is_rtl,
                                                cx,
                                            )))
                                            .child(div().w(px(90.)).child(field_row(
                                                locale.field_ssh_port(),
                                                Input::new(&self.connection_form.ssh_port_input)
                                                    .small(),
                                                is_rtl,
                                                cx,
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap_2()
                                            .child(div().w(px(140.)).child(field_row(
                                                locale.field_ssh_user(),
                                                Input::new(&self.connection_form.ssh_user_input)
                                                    .small(),
                                                is_rtl,
                                                cx,
                                            )))
                                            .child(div().flex_1().child(field_row(
                                                locale.field_ssh_key(),
                                                Input::new(&self.connection_form.ssh_key_input)
                                                    .small(),
                                                is_rtl,
                                                cx,
                                            ))),
                                    ),
                            )
                        })
                    })
                    // Read-Only Safe Mode & Environment Tag selector
                    .child(
                        div()
                            .pt_1()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .id("toggle-readonly-pill")
                                    .px_2p5()
                                    .py_1()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(if read_only {
                                        cx.theme().red
                                    } else {
                                        cx.theme().border
                                    })
                                    .bg(if read_only {
                                        cx.theme().red.opacity(0.14)
                                    } else {
                                        cx.theme().secondary
                                    })
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(if read_only {
                                        cx.theme().red
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.connection_form.read_only =
                                            !this.connection_form.read_only;
                                        cx.notify();
                                    }))
                                    .child(format!(
                                        "{} {}",
                                        if read_only { "🔒" } else { "○" },
                                        locale.readonly_toggle_label()
                                    )),
                            )
                            .child(field_row(
                                locale.field_env_tag(),
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1p5()
                                    .children([
                                        (None, locale.env_none(), cx.theme().muted_foreground),
                                        (Some("dev"), "DEV".to_string(), cx.theme().green),
                                        (Some("staging"), "STAGING".to_string(), cx.theme().yellow),
                                        (Some("prod"), "PROD".to_string(), cx.theme().red),
                                    ]
                                    .into_iter()
                                    .map(|(tag_val, label, color)| {
                                        let active = env_tag.as_deref() == tag_val;
                                        let tag_owned = tag_val.map(str::to_string);
                                        div()
                                            .id(SharedString::from(format!("env-pill-{label}")))
                                            .px_2p5()
                                            .py_0p5()
                                            .rounded(px(5.))
                                            .border_1()
                                            .border_color(if active {
                                                color
                                            } else {
                                                cx.theme().border
                                            })
                                            .bg(if active {
                                                color.opacity(0.16)
                                            } else {
                                                cx.theme().secondary
                                            })
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if active {
                                                color
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.connection_form.env_tag = tag_owned.clone();
                                                cx.notify();
                                            }))
                                            .child(label)
                                    })),
                                is_rtl,
                                cx,
                            )),
                    )
                    .children(feedback_view)
                    .child(
                        div()
                            .pt_2()
                            .flex()
                            .when(is_rtl, |el| el.flex_row_reverse())
                            .when(!is_rtl, |el| el.flex_row())
                            .items_center()
                            .justify_between()
                            .child(
                                Button::new("test-db-conn")
                                    .small()
                                    .label(if self.connection_form.testing {
                                        locale.testing_btn()
                                    } else {
                                        locale.test_conn_btn()
                                    })
                                    .loading(self.connection_form.testing)
                                    .disabled(self.connection_form.testing)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.test_form_connection(window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("cancel-db-conn")
                                            .small()
                                            .ghost()
                                            .label(locale.cancel_btn())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.connection_form.visible = false;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("save-db-conn")
                                            .small()
                                            .primary()
                                            .label(locale.save_btn())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.save_form_connection(cx);
                                            })),
                                    ),
                            ),
                    ),
            )
    }
}

fn field_row(
    label: impl Into<SharedString>,
    input: impl IntoElement,
    is_rtl: bool,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .when(is_rtl, |el| el.text_right())
                .child(label.into()),
        )
        .child(input)
}
