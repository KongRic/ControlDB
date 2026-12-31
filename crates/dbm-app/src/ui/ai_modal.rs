use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use dbm_core::{
    AgentSqlViolation, AiContextAttachment, AiContextKind, AiConversation, AiConversationStore,
    AiStoredMessage, AppSettings, SqlRisk, analyze_sql_risk, delete_ai_api_key, load_ai_api_key,
    parse_sql_error_line, save_ai_api_key, validate_agent_readonly_sql,
};
use gpui_kit::base::{SelectableText, TextSelectionHandle};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::runtime::{spawn_tokio, spawn_tokio_detached};
use crate::services::{
    AgentAction, AiChatMessage, AiRequestConfig, EditorWriteMode, build_schema_system_prompt,
    chat_completion_stream, extract_sql_from_reply, format_query_result_for_llm,
    parse_agent_action, test_ai_connection,
};
use crate::ui::app_view::DbmApp;

#[derive(Clone)]
pub(crate) struct PendingAgentApproval {
    pub conv_id: String,
    pub sql: String,
    pub assistant_action_reply: String,
    pub messages: Vec<AiChatMessage>,
    pub traces: Vec<String>,
    pub remaining_steps: usize,
    pub connection_id: Option<String>,
    pub active_db: Option<String>,
}

enum AgentStepOutcome {
    Finished(String),
    NeedsApproval(PendingAgentApproval),
}

enum AgentStreamEvent {
    ResetReply,
    Delta(String),
    Status(String),
    Trace(String),
    ReadEditor {
        ack: tokio::sync::oneshot::Sender<String>,
    },
    WriteEditor {
        mode: EditorWriteMode,
        sql: String,
        ack: tokio::sync::oneshot::Sender<String>,
    },
    Done(Result<AgentStepOutcome, String>),
}

pub(crate) struct AiAssistantState {
    pub visible: bool,
    pub config_visible: bool,
    pub show_list: bool,
    pub conn_picker_open: bool,
    pub conn_picker_hovered: Option<String>,
    pub base_url_input: Entity<InputState>,
    pub model_input: Entity<InputState>,
    pub api_key_input: Entity<InputState>,
    pub prompt_input: Entity<TextareaState>,
    pub has_saved_key: bool,
    pub testing: bool,
    pub test_status: Option<(bool, String)>,
    pub sending: bool,
    pub error: Option<String>,
    pub pending_approval: Option<PendingAgentApproval>,
    pub streaming_conv_id: Option<String>,
    pub streaming_reply: String,
    pub streaming_traces: Vec<String>,
    pub streaming_status: String,
    pub messages_scroll: ScrollHandle,
    pub pending_scroll_to_bottom: bool,
    pub last_scroll_width: Option<f32>,
    pub last_scroll_ratio: f32,
    pub last_scroll_pinned_bottom: bool,
    pub nav_open: bool,
    pub nav_hover_rail: bool,
    pub nav_hover_list: bool,
    pub selection_handles: HashMap<String, (TextSelectionHandle, Subscription)>,
    pub expanded_traces: HashSet<String>,
    pub expanded_attachments: HashSet<String>,
    pub pending_attachments: Vec<AiContextAttachment>,
    pub cancel_tx: Option<tokio::sync::watch::Sender<bool>>,
    pub store: Option<AiConversationStore>,
    pub conversations: Vec<AiConversation>,
    pub active_id: Option<String>,
    _prompt_sub: Subscription,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_conv_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("chat-{ms}")
}

fn derive_title(prompt: &str) -> String {
    let line = prompt.lines().next().unwrap_or(prompt).trim();
    let mut chars = line.chars();
    let short: String = chars.by_ref().take(24).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else if short.is_empty() {
        "New Chat".to_string()
    } else {
        short
    }
}

fn compact_single_line_preview(text: &str, max_chars: usize) -> String {
    let compact = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = compact.chars();
    let short: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}

fn format_user_message_for_llm(content: &str, attachments: &[AiContextAttachment]) -> String {
    if attachments.is_empty() {
        return content.to_string();
    }
    let mut parts = Vec::new();
    for att in attachments {
        match att.kind {
            AiContextKind::Sql => {
                parts.push(format!(
                    "[Attached SQL Context: {}]\n```sql\n{}\n```",
                    att.title, att.content
                ));
            }
            AiContextKind::Error => {
                parts.push(format!(
                    "[Attached Execution Error: {}]\n```text\n{}\n```",
                    att.title, att.content
                ));
            }
        }
    }
    let trimmed = content.trim();
    if trimmed.is_empty() {
        parts.push("请分析上述附带的上下文内容，并给出原因定位或修复建议。".to_string());
    } else {
        parts.push(trimmed.to_string());
    }
    parts.join("\n\n")
}

impl AiAssistantState {
    pub(crate) fn new(
        settings: &AppSettings,
        locale: crate::i18n::Locale,
        window: &mut Window,
        cx: &mut Context<DbmApp>,
    ) -> Self {
        let base_url_val = settings.ai.base_url.clone();
        let model_val = settings.ai.model.clone();
        let has_saved_key = load_ai_api_key()
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false);

        let store = AiConversationStore::default_store().ok();
        let conversations = store.as_ref().map(|s| s.load()).unwrap_or_default();
        let active_id = conversations.first().map(|c| c.id.clone());

        let base_url_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("https://api.openai.com/v1");
            s.set_value(base_url_val, window, cx);
            s
        });
        let model_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("gpt-4o-mini");
            s.set_value(model_val, window, cx);
            s
        });
        let api_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.t("setting_ai_key_ph"))
                .masked(true)
        });
        let prompt_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .submit_on_enter(true)
                .placeholder(locale.t("ai_prompt_ph"))
        });

        let _prompt_sub = cx.subscribe_in(
            &prompt_input,
            window,
            |this: &mut DbmApp, _, event: &InputEvent, window, cx| {
                if matches!(
                    event,
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    }
                ) {
                    this.send_ai_prompt(window, cx);
                }
            },
        );

        Self {
            visible: false,
            config_visible: false,
            show_list: false,
            conn_picker_open: false,
            conn_picker_hovered: None,
            base_url_input,
            model_input,
            api_key_input,
            prompt_input,
            has_saved_key,
            testing: false,
            test_status: None,
            sending: false,
            error: None,
            pending_approval: None,
            streaming_conv_id: None,
            streaming_reply: String::new(),
            streaming_traces: Vec::new(),
            streaming_status: String::new(),
            messages_scroll: ScrollHandle::new(),
            pending_scroll_to_bottom: false,
            last_scroll_width: None,
            last_scroll_ratio: 1.0,
            last_scroll_pinned_bottom: true,
            nav_open: false,
            nav_hover_rail: false,
            nav_hover_list: false,
            selection_handles: HashMap::new(),
            expanded_traces: HashSet::new(),
            expanded_attachments: HashSet::new(),
            pending_attachments: Vec::new(),
            cancel_tx: None,
            store,
            conversations,
            active_id,
            _prompt_sub,
        }
    }

    pub(crate) fn persist(&self) {
        if let Some(store) = &self.store {
            let _ = store.save(&self.conversations);
        }
    }

    pub(crate) fn active_conversation(&self) -> Option<&AiConversation> {
        let id = self.active_id.as_deref()?;
        self.conversations.iter().find(|c| c.id == id)
    }

    pub(crate) fn ensure_active_conversation(&mut self, default_title: &str) -> String {
        if let Some(id) = self.active_id.clone()
            && self.conversations.iter().any(|c| c.id == id)
        {
            return id;
        }
        let id = new_conv_id();
        self.conversations.insert(
            0,
            AiConversation {
                id: id.clone(),
                title: default_title.to_string(),
                updated_at_secs: now_secs(),
                messages: Vec::new(),
            },
        );
        self.active_id = Some(id.clone());
        id
    }
}

fn check_sql_safety(sql: &str, readonly_only: bool) -> Option<String> {
    if readonly_only {
        match validate_agent_readonly_sql(sql) {
            Ok(()) => None,
            Err(AgentSqlViolation::Empty) => Some("Empty SQL".to_string()),
            Err(err) => Some(err.to_string()),
        }
    } else {
        match analyze_sql_risk(sql, false) {
            SqlRisk::Safe => None,
            other => Some(format!("{other:?}")),
        }
    }
}

enum MdBlock {
    Heading { level: u8, text: String },
    Paragraph(String),
    ListItem { marker: String, text: String },
    Quote(String),
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Code { lang: String, content: String },
    Rule,
}

enum MdInline {
    Plain(String),
    Bold(String),
    Code(String),
}

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('-') || !trimmed.contains('|') {
        return false;
    }
    trimmed
        .chars()
        .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

fn parse_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

fn parse_markdown_blocks(input: &str) -> Vec<MdBlock> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = input.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block
        if let Some(after_fence) = trimmed.strip_prefix("```") {
            let lang = after_fence.trim().to_ascii_lowercase();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(MdBlock::Code {
                lang,
                content: code_lines.join("\n"),
            });
            continue;
        }

        // Markdown table (header row + |---|---| separator row + data rows)
        if i + 1 < lines.len() && trimmed.contains('|') && is_table_separator(lines[i + 1]) {
            let headers = parse_table_row(trimmed);
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() {
                let r = lines[i].trim();
                if r.is_empty() || !r.contains('|') {
                    break;
                }
                let mut cells = parse_table_row(r);
                while cells.len() < headers.len() {
                    cells.push(String::new());
                }
                cells.truncate(headers.len());
                rows.push(cells);
                i += 1;
            }
            blocks.push(MdBlock::Table { headers, rows });
            continue;
        }

        // Horizontal rule
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            blocks.push(MdBlock::Rule);
            i += 1;
            continue;
        }

        // Headings
        if let Some(rest) = trimmed.strip_prefix("### ") {
            blocks.push(MdBlock::Heading {
                level: 3,
                text: rest.trim().to_string(),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            blocks.push(MdBlock::Heading {
                level: 2,
                text: rest.trim().to_string(),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            blocks.push(MdBlock::Heading {
                level: 1,
                text: rest.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Blockquote
        if let Some(rest) = trimmed.strip_prefix("> ") {
            let mut quote_lines = vec![rest.to_string()];
            i += 1;
            while i < lines.len() {
                if let Some(q) = lines[i].trim().strip_prefix("> ") {
                    quote_lines.push(q.to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(MdBlock::Quote(quote_lines.join("\n")));
            continue;
        }

        // Unordered list item
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            blocks.push(MdBlock::ListItem {
                marker: "•".to_string(),
                text: rest.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Ordered list item (e.g. "1. foo")
        if let Some((num, rest)) = trimmed.split_once(". ")
            && !num.is_empty()
            && num.chars().all(|c| c.is_ascii_digit())
        {
            blocks.push(MdBlock::ListItem {
                marker: format!("{num}."),
                text: rest.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Paragraph: coalesce consecutive plain lines until blank or block starter
        let mut para = vec![trimmed.to_string()];
        i += 1;
        while i < lines.len() {
            let next = lines[i].trim();
            if next.is_empty()
                || next.starts_with("```")
                || next.starts_with('#')
                || next.starts_with("> ")
                || next.starts_with("- ")
                || next.starts_with("* ")
                || next.starts_with("• ")
                || next == "---"
                || next == "***"
                || next == "___"
                || (i + 1 < lines.len() && next.contains('|') && is_table_separator(lines[i + 1]))
                || next
                    .split_once(". ")
                    .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            {
                break;
            }
            para.push(next.to_string());
            i += 1;
        }
        blocks.push(MdBlock::Paragraph(para.join(" ")));
    }

    blocks
}

fn parse_inline_markdown(text: &str) -> Vec<MdInline> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // Inline code: `...`
        if chars[i] == '`' {
            if let Some(end_rel) = chars[i + 1..].iter().position(|&c| c == '`') {
                if !plain.is_empty() {
                    out.push(MdInline::Plain(std::mem::take(&mut plain)));
                }
                let code: String = chars[i + 1..i + 1 + end_rel].iter().collect();
                out.push(MdInline::Code(code));
                i = i + 1 + end_rel + 1;
                continue;
            }
        }

        // Bold: **...**
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            let start = i + 2;
            let mut found_end = None;
            let mut j = start;
            while j + 1 < chars.len() {
                if chars[j] == '*' && chars[j + 1] == '*' {
                    found_end = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found_end {
                if !plain.is_empty() {
                    out.push(MdInline::Plain(std::mem::take(&mut plain)));
                }
                let bold: String = chars[start..end].iter().collect();
                out.push(MdInline::Bold(bold));
                i = end + 2;
                continue;
            }
        }

        plain.push(chars[i]);
        i += 1;
    }

    if !plain.is_empty() {
        out.push(MdInline::Plain(plain));
    }
    out
}

fn is_executable_code_block(lang: &str, content: &str) -> bool {
    if matches!(
        lang,
        "sql" | "mysql" | "postgres" | "postgresql" | "sqlite" | "redis" | "clickhouse" | "doris" | "hive"
    ) {
        return !content.trim().is_empty();
    }
    if !lang.is_empty() {
        return false;
    }
    let first = content
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    matches!(
        first.as_str(),
        "SELECT"
            | "WITH"
            | "EXPLAIN"
            | "SHOW"
            | "DESCRIBE"
            | "DESC"
            | "INSERT"
            | "UPDATE"
            | "DELETE"
            | "CREATE"
            | "ALTER"
            | "DROP"
            | "TRUNCATE"
            | "SET"
            | "USE"
            | "GET"
            | "MGET"
            | "HGETALL"
            | "SCAN"
            | "INFO"
    )
}

impl DbmApp {
    pub(crate) fn selectable_text_el(
        &mut self,
        key: String,
        text: String,
        order: &mut usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let doc_order = *order;
        *order += 1;
        let handle = if let Some((h, _)) = self.ai.selection_handles.get(&key) {
            h.clone()
        } else {
            let h = TextSelectionHandle::new(text.clone(), cx);
            let sub = h.refresh_window_on_change(window, cx);
            self.ai.selection_handles.insert(key.clone(), (h.clone(), sub));
            h
        };
        SelectableText::with_handle(SharedString::from(key), handle, text)
            .document_order(doc_order as u64)
            .into_any_element()
    }

    fn render_trace_group(
        &self,
        group_id: String,
        lines: Vec<String>,
        is_live: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = lines.len();
        let total_ms: u64 = lines.iter().map(|l| parse_trace_ms(l)).sum();
        let has_err = lines
            .iter()
            .any(|l| l.contains("失败") || l.contains("拒绝") || l.contains("超时"));
        let is_expanded = is_live || self.ai.expanded_traces.contains(&group_id);
        let chevron = Icon::new(if is_expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .size(px(12.))
        .flex_shrink_0()
        .text_color(cx.theme().muted_foreground);
        let summary = if is_live {
            if total_ms > 0 {
                format!("正在执行查询 · 已完成 {count} 条（{total_ms} ms）")
            } else {
                format!("正在执行查询 · 已完成 {count} 条")
            }
        } else if total_ms > 0 {
            format!("已执行 {count} 条查询 · {total_ms} ms")
        } else {
            format!("已执行 {count} 条查询")
        };
        let toggle_id = group_id.clone();

        let mut container = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id(SharedString::from(format!("trace-hdr-{group_id}")))
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(cx.theme().secondary.opacity(0.65)))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.ai.expanded_traces.remove(&toggle_id) {
                            this.ai.expanded_traces.insert(toggle_id.clone());
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(5.))
                            .h(px(5.))
                            .rounded(px(99.))
                            .flex_shrink_0()
                            .bg(if has_err {
                                cx.theme().red
                            } else if is_live {
                                cx.theme().blue
                            } else {
                                cx.theme().green
                            }),
                    )
                    .child(chevron)
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(summary),
                    ),
            );

        if is_expanded {
            let mut timeline = div()
                .ml_2()
                .pl_2p5()
                .py_0p5()
                .border_l_2()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_0p5();
            for line in lines {
                timeline = timeline.child(render_trace_step(&line, cx));
            }
            container = container.child(timeline);
        }

        container.into_any_element()
    }

    fn render_inline_text(
        &mut self,
        key_prefix: &str,
        text: &str,
        is_streaming: bool,
        order: &mut usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_inline_text_styled(key_prefix, text, false, false, is_streaming, order, window, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_inline_text_styled(
        &mut self,
        key_prefix: &str,
        text: &str,
        bold: bool,
        muted: bool,
        is_streaming: bool,
        order: &mut usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let base_color = if muted {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        };
        let base_weight = if bold {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        let spans = parse_inline_markdown(text);
        if spans.len() == 1
            && let Some(MdInline::Plain(s)) = spans.first()
        {
            let child: AnyElement = if is_streaming {
                div().child(s.clone()).into_any_element()
            } else {
                self.selectable_text_el(
                    format!("{key_prefix}-p"),
                    s.clone(),
                    order,
                    window,
                    cx,
                )
            };
            return div()
                .w_full()
                .min_w_0()
                .text_xs()
                .font_weight(base_weight)
                .text_color(base_color)
                .child(child)
                .into_any_element();
        }

        let mut row = div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_y_0p5()
            .text_xs()
            .font_weight(base_weight)
            .text_color(base_color);

        for (s_idx, span) in spans.into_iter().enumerate() {
            let el: AnyElement = match span {
                MdInline::Plain(s) => {
                    let child: AnyElement = if is_streaming {
                        div().child(s).into_any_element()
                    } else {
                        self.selectable_text_el(
                            format!("{key_prefix}-s-{s_idx}"),
                            s,
                            order,
                            window,
                            cx,
                        )
                    };
                    div().min_w_0().max_w_full().child(child).into_any_element()
                }
                MdInline::Bold(s) => {
                    let child: AnyElement = if is_streaming {
                        div().child(s).into_any_element()
                    } else {
                        self.selectable_text_el(
                            format!("{key_prefix}-b-{s_idx}"),
                            s,
                            order,
                            window,
                            cx,
                        )
                    };
                    div()
                        .min_w_0()
                        .max_w_full()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(child)
                        .into_any_element()
                }
                MdInline::Code(s) => {
                    let child: AnyElement = if is_streaming {
                        div().child(s).into_any_element()
                    } else {
                        self.selectable_text_el(
                            format!("{key_prefix}-c-{s_idx}"),
                            s,
                            order,
                            window,
                            cx,
                        )
                    };
                    div()
                        .min_w_0()
                        .max_w_full()
                        .overflow_hidden()
                        .px_1()
                        .mx_0p5()
                        .rounded(px(3.))
                        .bg(cx.theme().secondary)
                        .border_1()
                        .border_color(cx.theme().border)
                        .text_color(cx.theme().foreground)
                        .child(child)
                        .into_any_element()
                }
            };
            row = row.child(el);
        }
        row.into_any_element()
    }
}

/// Clean live streaming text so users see smooth Markdown without flickering raw
/// `<think>` or ```` ```action ```` tool-call JSON blocks mid-stream.
fn sanitize_streaming_preview(raw: &str) -> (String, bool) {
    let mut s = raw
        .replace("<response>", "")
        .replace("</response>", "");
    while let (Some(start), Some(end_rel)) = (s.find("<think>"), s.find("</think>")) {
        if end_rel >= start {
            let end = end_rel + "</think>".len();
            s.replace_range(start..end, "");
        } else {
            break;
        }
    }
    if let Some(open_think) = s.find("<think>") {
        let prefix = s[..open_think].trim().to_string();
        return (prefix, true);
    }
    for fence in [
        "```action",
        "```tool",
        "<action>",
        "<tool>",
        "<\u{ff5c}DSML\u{ff5c}",
        "<|DSML|",
        "< | DSML",
        "< \u{ff5c} DSML",
    ] {
        if let Some(idx) = s.find(fence) {
            let prefix = s[..idx].trim().to_string();
            return (prefix, true);
        }
    }
    // Hide partial opening fence at very end while streaming
    let trimmed = s.trim_start();
    if matches!(trimmed, "`" | "``" | "```" | "```a" | "```ac" | "```act" | "```acti" | "```actio" | "```t" | "```to" | "```too") {
        return (String::new(), true);
    }
    // Hide partial closing </response> tag while streaming
    for suffix in ["</response", "</respons", "</respon", "</respo", "</resp", "</res", "</re", "</r", "<response", "<respons", "<respon", "<respo", "<resp", "<res", "<re"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_string();
            break;
        }
    }
    (s, false)
}

fn normalize_sql_sig(sql: &str) -> String {
    sql.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(';')
        .to_ascii_uppercase()
}

/// Keep system prompt, initial user prompt, and the most recent `keep_recent` messages intact;
/// compact older bulky SQL result payloads so long multi-step tasks stay fast and within budget.
fn compact_agent_messages(messages: &[AiChatMessage], keep_recent: usize) -> Vec<AiChatMessage> {
    let len = messages.len();
    let keep_from = len.saturating_sub(keep_recent);
    messages
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let is_pinned = i < 2 || i >= keep_from;
            if is_pinned {
                return m.clone();
            }
            if m.role == "user"
                && (m.content.starts_with("[SQL Execution Result]")
                    || m.content.starts_with("[SQL Execution Error]")
                    || m.content.starts_with("[SQL Execution Timeout]"))
                && m.content.chars().count() > 260
            {
                let short: String = m.content.chars().take(240).collect();
                AiChatMessage {
                    role: m.role.clone(),
                    content: format!("{short}\n... (earlier SQL output compacted)"),
                }
            } else {
                m.clone()
            }
        })
        .collect()
}

fn is_trace_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with("已执行 ")
        || t.starts_with("查询失败 ")
        || t.starts_with("查询超时")
        || t.starts_with("已授权执行 ")
        || t.starts_with("授权执行失败 ")
        || t.starts_with("已拒绝执行 ")
        || t.starts_with("已由用户手动停止")
        || t.starts_with("检测到重复 SQL")
}

fn parse_trace_ms(line: &str) -> u64 {
    let Some(idx) = line.rfind(" ms）") else {
        return 0;
    };
    let before = &line[..idx];
    let digits: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse().unwrap_or(0)
}

fn render_trace_step(text: &str, cx: &App) -> AnyElement {
    let clean = text.trim_start_matches("> ").trim().replace('`', "");
    let is_err = clean.contains("失败") || clean.contains("拒绝") || clean.contains("超时");
    let dot_color = if is_err {
        cx.theme().red
    } else if clean.contains("授权") {
        cx.theme().yellow
    } else {
        cx.theme().green
    };
    div()
        .w_full()
        .min_w_0()
        .py_0p5()
        .flex()
        .flex_row()
        .items_start()
        .gap_1p5()
        .child(
            div()
                .mt(px(5.))
                .w(px(5.))
                .h(px(5.))
                .rounded(px(99.))
                .flex_shrink_0()
                .bg(dot_color),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(clean),
        )
        .into_any_element()
}

impl DbmApp {
    pub(crate) fn open_ai_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_top_menu = None;
        self.ai.visible = !self.ai.visible;
        self.ai.error = None;
        if self.ai.visible {
            self.ai.pending_scroll_to_bottom = true;
            self.ai
                .prompt_input
                .update(cx, |inp, cx| inp.focus(window, cx));
        }
        cx.notify();
    }

    pub(crate) fn new_ai_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.workspace.locale.t("ai_new_chat");
        let id = new_conv_id();
        self.ai.conversations.insert(
            0,
            AiConversation {
                id: id.clone(),
                title,
                updated_at_secs: now_secs(),
                messages: Vec::new(),
            },
        );
        self.ai.active_id = Some(id);
        self.ai.show_list = false;
        self.ai.error = None;
        self.ai.pending_approval = None;
        self.ai.pending_scroll_to_bottom = true;
        self.ai.persist();
        self.ai
            .prompt_input
            .update(cx, |inp, cx| inp.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn select_ai_conversation(&mut self, id: String, cx: &mut Context<Self>) {
        if self.ai.conversations.iter().any(|c| c.id == id) {
            self.ai.active_id = Some(id);
            self.ai.show_list = false;
            self.ai.error = None;
            self.ai.pending_scroll_to_bottom = true;
            if self
                .ai
                .pending_approval
                .as_ref()
                .is_some_and(|p| p.conv_id != *self.ai.active_id.as_deref().unwrap_or(""))
            {
                self.ai.pending_approval = None;
            }
            cx.notify();
        }
    }

    pub(crate) fn delete_ai_conversation(&mut self, id: String, cx: &mut Context<Self>) {
        self.ai.conversations.retain(|c| c.id != id);
        if self.ai.active_id.as_deref() == Some(id.as_str()) {
            self.ai.active_id = self.ai.conversations.first().map(|c| c.id.clone());
        }
        if self
            .ai
            .pending_approval
            .as_ref()
            .is_some_and(|p| p.conv_id == id)
        {
            self.ai.pending_approval = None;
        }
        self.ai.persist();
        cx.notify();
    }

    pub(crate) fn save_ai_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base_url = self.ai.base_url_input.read(cx).value().trim().to_string();
        let model = self.ai.model_input.read(cx).value().trim().to_string();
        let new_key = self.ai.api_key_input.read(cx).value().trim().to_string();

        self.settings.ai.base_url = if base_url.is_empty() {
            "https://api.openai.com/v1".to_string()
        } else {
            base_url
        };
        self.settings.ai.model = if model.is_empty() {
            "gpt-4o-mini".to_string()
        } else {
            model
        };
        self.persist_settings();

        if !new_key.is_empty() {
            let saved = save_ai_api_key(&new_key);
            self.ai.has_saved_key = saved;
            self.ai
                .api_key_input
                .update(cx, |inp, cx| inp.set_value("", window, cx));
            if !saved {
                self.ai.test_status = Some((false, "Keychain write failed".to_string()));
                cx.notify();
                return;
            }
        }

        let locale = self.workspace.locale;
        self.ai.test_status = Some((true, locale.t("setting_ai_saved")));
        cx.notify();
    }

    pub(crate) fn clear_ai_api_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        delete_ai_api_key();
        self.ai.has_saved_key = false;
        self.ai
            .api_key_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.ai.test_status = None;
        cx.notify();
    }

    fn current_ai_request_config(&self, cx: &App) -> AiRequestConfig {
        let base_url = self.ai.base_url_input.read(cx).value().trim().to_string();
        let model = self.ai.model_input.read(cx).value().trim().to_string();
        let draft_key = self.ai.api_key_input.read(cx).value().trim().to_string();
        let api_key = if !draft_key.is_empty() {
            draft_key
        } else {
            load_ai_api_key().unwrap_or_default()
        };
        AiRequestConfig {
            base_url: if base_url.is_empty() {
                self.settings.ai.base_url.clone()
            } else {
                base_url
            },
            model: if model.is_empty() {
                self.settings.ai.model.clone()
            } else {
                model
            },
            api_key,
        }
    }

    pub(crate) fn test_ai_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ai.testing {
            return;
        }
        let cfg = self.current_ai_request_config(cx);
        self.ai.testing = true;
        self.ai.test_status = None;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let result = spawn_tokio(async move { test_ai_connection(&cfg).await }).await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.ai.testing = false;
                this.ai.test_status = match result {
                    Ok(reply) => Some((true, format!("OK · {reply}"))),
                    Err(err) => Some((false, err)),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn attach_ai_context(
        &mut self,
        attachment: AiContextAttachment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if attachment.content.trim().is_empty() {
            return;
        }
        let already_exists = self
            .ai
            .pending_attachments
            .iter()
            .any(|a| a.kind == attachment.kind && a.content == attachment.content);
        if !already_exists {
            self.ai.pending_attachments.push(attachment);
        }
        self.ai.visible = true;
        self.ai.show_list = false;
        self.ai.error = None;
        self.ai.pending_scroll_to_bottom = true;
        self.ai
            .prompt_input
            .update(cx, |inp, cx| inp.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn remove_ai_attachment(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.ai.pending_attachments.len() {
            self.ai.pending_attachments.remove(idx);
            cx.notify();
        }
    }

    pub(crate) fn attach_editor_selection_to_ai(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab_title = self
            .active_tab()
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "SQL".to_string());
        let (full, sel) = {
            let ed = self.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range())
        };
        if full.trim().is_empty() {
            return;
        }
        let (lo, hi) = if sel.start <= sel.end {
            (sel.start.min(full.len()), sel.end.min(full.len()))
        } else {
            (sel.end.min(full.len()), sel.start.min(full.len()))
        };
        let has_sel = lo < hi
            && full.is_char_boundary(lo)
            && full.is_char_boundary(hi)
            && !full[lo..hi].trim().is_empty();

        let (title, content) = if has_sel {
            let start_line = full[..lo].bytes().filter(|&b| b == b'\n').count() + 1;
            let end_line = full[..hi].bytes().filter(|&b| b == b'\n').count() + 1;
            let range_label = if start_line == end_line {
                format!("L{start_line}")
            } else {
                format!("L{start_line}-{end_line}")
            };
            (
                format!("{tab_title} · {range_label}"),
                full[lo..hi].trim().to_string(),
            )
        } else {
            let total_lines = full.lines().count().max(1);
            (
                format!("{tab_title} · L1-{total_lines}"),
                full.trim().to_string(),
            )
        };

        self.attach_ai_context(
            AiContextAttachment {
                kind: AiContextKind::Sql,
                title,
                content,
            },
            window,
            cx,
        );
    }

    pub(crate) fn attach_active_error_to_ai(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((tab_title, err_text)) = self.active_tab().and_then(|t| match &t.query_state {
            crate::state::QueryExecutionState::Error(msg) => Some((t.title.clone(), msg.clone())),
            _ => None,
        }) else {
            return;
        };
        let title = if let Some(line_no) = parse_sql_error_line(&err_text) {
            format!("{tab_title} · 第 {line_no} 行")
        } else {
            format!("{tab_title} · 执行失败")
        };
        self.attach_ai_context(
            AiContextAttachment {
                kind: AiContextKind::Error,
                title,
                content: err_text,
            },
            window,
            cx,
        );
    }

    pub(crate) fn send_ai_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.ai.prompt_input.read(cx).value().trim().to_string();
        if prompt.is_empty() && self.ai.pending_attachments.is_empty() {
            return;
        }
        self.send_ai_prompt_text(prompt, window, cx);
    }

    pub(crate) fn send_ai_prompt_text(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ai.sending {
            return;
        }
        let prompt = prompt.trim().to_string();
        if prompt.is_empty() && self.ai.pending_attachments.is_empty() {
            return;
        }

        let locale = self.workspace.locale;
        if !self.settings.ai.enabled {
            self.ai.error = Some(locale.t("ai_not_configured"));
            cx.notify();
            return;
        }

        let attachments = std::mem::take(&mut self.ai.pending_attachments);
        let title_source = if !prompt.is_empty() {
            prompt.as_str()
        } else {
            attachments
                .first()
                .map(|a| a.title.as_str())
                .unwrap_or("New Chat")
        };

        let conv_id = self
            .ai
            .ensure_active_conversation(&derive_title(title_source));
        self.ai.show_list = false;

        let readonly_only = self.settings.ai.readonly_only;

        let engine_label = self
            .workspace
            .active_connection()
            .map(|c| c.kind.label().to_string());
        let db_name = self.workspace.active_database.clone();
        let tables: Vec<String> = match (&self.workspace.active_connection_id, &db_name) {
            (Some(cid), Some(db)) => self
                .workspace
                .tables_by_db
                .get(&(cid.clone(), db.clone()))
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };

        let available_connections: Vec<String> = self
            .workspace
            .connections
            .iter()
            .map(|c| {
                if self.workspace.active_connection_id.as_deref() == Some(c.id.as_str()) {
                    format!("{} ({}, active)", c.name, c.kind.label())
                } else {
                    format!("{} ({})", c.name, c.kind.label())
                }
            })
            .collect();

        let (editor_sql, editor_sel) = {
            let ed = self.sql_editor.read(cx);
            let full = ed.value().to_string();
            let sel = ed.selected_range();
            let sel_text = if sel.start < sel.end
                && sel.end <= full.len()
                && full.is_char_boundary(sel.start)
                && full.is_char_boundary(sel.end)
            {
                Some(full[sel.start..sel.end].to_string())
            } else {
                None
            };
            (full, sel_text)
        };

        let editor_error: Option<String> = self
            .tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .and_then(|t| match &t.query_state {
                crate::state::QueryExecutionState::Error(msg) => Some(msg.clone()),
                _ => None,
            });

        let sys_prompt = build_schema_system_prompt(
            engine_label.as_deref(),
            db_name.as_deref(),
            &tables,
            &available_connections,
            if editor_sql.trim().is_empty() {
                None
            } else {
                Some(editor_sql.as_str())
            },
            editor_sel.as_deref(),
            editor_error.as_deref(),
            readonly_only,
        );

        let mut payload_messages = vec![AiChatMessage {
            role: "system".to_string(),
            content: sys_prompt,
        }];
        if let Some(conv) = self.ai.conversations.iter().find(|c| c.id == conv_id) {
            let keep_from = conv.messages.len().saturating_sub(10);
            for m in &conv.messages[keep_from..] {
                payload_messages.push(AiChatMessage {
                    role: if m.is_user {
                        "user".to_string()
                    } else {
                        "assistant".to_string()
                    },
                    content: if m.is_user {
                        format_user_message_for_llm(&m.content, &m.attachments)
                    } else {
                        m.content.clone()
                    },
                });
            }
        }
        payload_messages.push(AiChatMessage {
            role: "user".to_string(),
            content: format_user_message_for_llm(&prompt, &attachments),
        });

        if let Some(conv) = self.ai.conversations.iter_mut().find(|c| c.id == conv_id) {
            if conv.messages.is_empty() {
                conv.title = derive_title(title_source);
            }
            conv.updated_at_secs = now_secs();
            conv.messages.push(AiStoredMessage {
                is_user: true,
                content: prompt,
                attachments,
                extracted_sql: None,
                safety_error: None,
            });
        }
        self.ai.persist();

        self.ai
            .prompt_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.ai.pending_approval = None;
        self.ai.error = None;

        let active_conn = self.workspace.active_connection().cloned();
        let active_db = db_name
            .clone()
            .or_else(|| active_conn.as_ref().and_then(|c| c.default_database()));
        self.run_agent_loop(conv_id, payload_messages, Vec::new(), 50, active_db, window, cx);
    }

    pub(crate) fn stop_ai_agent(&mut self, cx: &mut Context<Self>) {
        if let Some(tx) = self.ai.cancel_tx.take() {
            let _ = tx.send(true);
        }
        self.ai.streaming_status = "正在停止…".to_string();
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    fn run_agent_loop(
        &mut self,
        conv_id: String,
        messages: Vec<AiChatMessage>,
        traces: Vec<String>,
        remaining_steps: usize,
        active_db: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cfg = self.current_ai_request_config(cx);
        let active_conn = self.workspace.active_connection().cloned();
        let active_conn_id = active_conn.as_ref().map(|c| c.id.clone());
        let active_conn_name = active_conn.as_ref().map(|c| c.name.clone());
        let active_driver = active_conn
            .as_ref()
            .map(|c| self.driver_pool.get_or_connect(c));
        let all_drivers: Vec<(String, String, _)> = self
            .workspace
            .connections
            .iter()
            .map(|c| (c.id.clone(), c.name.clone(), self.driver_pool.get_or_connect(c)))
            .collect();
        self.ai.sending = true;
        self.ai.error = None;
        self.ai.streaming_conv_id = Some(conv_id.clone());
        self.ai.streaming_reply.clear();
        self.ai.streaming_traces = traces.clone();
        self.ai.streaming_status = "正在向模型请求下一步…".to_string();
        self.ai.pending_scroll_to_bottom = true;
        cx.notify();

        let (cancel_tx, mut cancel_rx) = tokio::sync::watch::channel(false);
        self.ai.cancel_tx = Some(cancel_tx);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<AgentStreamEvent>();
        let conv_id_for_task = conv_id.clone();

        // Spawn the SSE streaming + SQL agent loop on the Tokio runtime
        spawn_tokio_detached(async move {
            let mut msgs = messages;
            let mut traces = traces;
            let mut steps_left = remaining_steps;
            let mut seen_sql: HashMap<String, usize> = HashMap::new();
            let mut cancelled = false;

            let outcome: Result<AgentStepOutcome, String> = async {
                while steps_left > 0 {
                    if *cancel_rx.borrow() {
                        cancelled = true;
                        break;
                    }
                    steps_left -= 1;
                    let _ = tx.send(AgentStreamEvent::ResetReply);
                    let _ = tx.send(AgentStreamEvent::Status("正在思考并规划下一步…".to_string()));
                    let compact_msgs = compact_agent_messages(&msgs, 8);
                    let delta_tx = tx.clone();
                    let reply = tokio::select! {
                        res = chat_completion_stream(&cfg, &compact_msgs, 0.2, None, move |chunk| {
                            let _ = delta_tx.send(AgentStreamEvent::Delta(chunk.to_string()));
                        }) => res?,
                        _ = cancel_rx.changed() => {
                            cancelled = true;
                            break;
                        }
                    };

                    let Some(action) = parse_agent_action(&reply) else {
                        let final_text = if traces.is_empty() {
                            reply
                        } else {
                            format!("{}\n\n{reply}", traces.join("\n"))
                        };
                        return Ok(AgentStepOutcome::Finished(final_text));
                    };

                    let (sql, req_conn, req_db) = match action {
                        AgentAction::ReadEditor => {
                            let (ack_tx, ack_rx) = tokio::sync::oneshot::channel();
                            let _ = tx.send(AgentStreamEvent::ReadEditor { ack: ack_tx });
                            let snap = ack_rx
                                .await
                                .unwrap_or_else(|_| "(Failed to read editor)".to_string());
                            let trace_line = "> 已读取当前编辑器 SQL".to_string();
                            traces.push(trace_line.clone());
                            let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                            msgs.push(AiChatMessage {
                                role: "assistant".to_string(),
                                content: reply,
                            });
                            msgs.push(AiChatMessage {
                                role: "user".to_string(),
                                content: format!(
                                    "[Active SQL Editor Snapshot]\n{snap}\nContinue fulfilling the user's request."
                                ),
                            });
                            continue;
                        }
                        AgentAction::WriteEditor { mode, sql } => {
                            let (ack_tx, ack_rx) = tokio::sync::oneshot::channel();
                            let _ = tx.send(AgentStreamEvent::WriteEditor {
                                mode,
                                sql: sql.clone(),
                                ack: ack_tx,
                            });
                            let status = ack_rx
                                .await
                                .unwrap_or_else(|_| "Editor update skipped".to_string());
                            let trace_line =
                                format!("> 已更新编辑器 SQL（{}）", mode.label_zh());
                            traces.push(trace_line.clone());
                            let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                            msgs.push(AiChatMessage {
                                role: "assistant".to_string(),
                                content: reply,
                            });
                            msgs.push(AiChatMessage {
                                role: "user".to_string(),
                                content: format!(
                                    "[Editor Updated]\nMode: {}\nStatus: {status}\nContinue fulfilling the user's request. If done, respond concisely in Markdown.",
                                    mode.label_zh()
                                ),
                            });
                            continue;
                        }
                        AgentAction::ExecuteSql {
                            sql,
                            connection,
                            database,
                        } => (sql, connection, database),
                    };

                    // Resolve target connection & driver (supports cross-connection queries).
                    let (target_conn_id, target_conn_name, target_driver) =
                        if let Some(ref requested) = req_conn {
                            let req_lower = requested.to_ascii_lowercase();
                            let exact = all_drivers.iter().find(|(cid, cname, _)| {
                                cname.eq_ignore_ascii_case(requested) || cid == requested
                            });
                            let resolved = if let Some(hit) = exact {
                                Some(hit)
                            } else {
                                let matches: Vec<_> = all_drivers
                                    .iter()
                                    .filter(|(_, cname, _)| {
                                        cname.to_ascii_lowercase().contains(&req_lower)
                                    })
                                    .collect();
                                if matches.len() == 1 {
                                    Some(matches[0])
                                } else {
                                    None
                                }
                            };
                            if let Some((cid, cname, drv)) = resolved {
                                (Some(cid.clone()), Some(cname.clone()), Some(drv.clone()))
                            } else {
                                let avail: Vec<&str> = all_drivers
                                    .iter()
                                    .map(|(_, cname, _)| cname.as_str())
                                    .collect();
                                let trace_line =
                                    format!("> 未找到连接 `{requested}`，已提示模型重试");
                                traces.push(trace_line.clone());
                                let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                                msgs.push(AiChatMessage {
                                    role: "assistant".to_string(),
                                    content: reply,
                                });
                                msgs.push(AiChatMessage {
                                    role: "user".to_string(),
                                    content: format!(
                                        "[Connection Error] Unknown or ambiguous connection `{requested}`. Available connections: {}. Retry with an exact connection name from this list.",
                                        avail.join(", ")
                                    ),
                                });
                                continue;
                            }
                        } else {
                            (
                                active_conn_id.clone(),
                                active_conn_name.clone(),
                                active_driver.clone(),
                            )
                        };

                    let is_cross_conn = target_conn_id != active_conn_id;
                    let target_db = req_db.clone().or_else(|| {
                        if is_cross_conn {
                            None
                        } else {
                            active_db.clone()
                        }
                    });
                    let target_prefix = if is_cross_conn || req_db.is_some() {
                        match (&target_conn_name, &target_db) {
                            (Some(cname), Some(db)) => format!("[{cname} · {db}] "),
                            (Some(cname), None) => format!("[{cname}] "),
                            (None, Some(db)) => format!("[{db}] "),
                            (None, None) => String::new(),
                        }
                    } else {
                        String::new()
                    };

                    if validate_agent_readonly_sql(&sql).is_err() {
                        return Ok(AgentStepOutcome::NeedsApproval(PendingAgentApproval {
                            conv_id: conv_id_for_task,
                            sql,
                            assistant_action_reply: reply,
                            messages: msgs,
                            traces,
                            remaining_steps: steps_left,
                            connection_id: target_conn_id,
                            active_db: target_db,
                        }));
                    }

                    let Some(driver) = target_driver.as_ref() else {
                        let mut out = traces.join("\n");
                        if !out.is_empty() {
                            out.push_str("\n\n");
                        }
                        out.push_str(&format!(
                            "当前未选择数据库连接，无法自动执行查询：\n\n```sql\n{sql}\n```"
                        ));
                        return Ok(AgentStepOutcome::Finished(out));
                    };

                    let sig = format!(
                        "{}|{}|{}",
                        target_conn_id.as_deref().unwrap_or(""),
                        target_db.as_deref().unwrap_or(""),
                        normalize_sql_sig(&sql)
                    );
                    let seen_count = seen_sql.entry(sig).or_insert(0);
                    *seen_count += 1;
                    if *seen_count >= 2 {
                        let trace_line = "> 检测到重复 SQL，自动进入结果汇总".to_string();
                        traces.push(trace_line.clone());
                        let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                        break;
                    }

                    let sql_oneline = sql.replace(['\r', '\n'], " ");
                    let short_sql = if sql_oneline.chars().count() > 80 {
                        let s: String = sql_oneline.chars().take(77).collect();
                        format!("{s}...")
                    } else {
                        sql_oneline
                    };

                    let _ = tx.send(AgentStreamEvent::Status(format!(
                        "正在执行 SQL（超时 25s）：{target_prefix}{short_sql}"
                    )));

                    let query_result = tokio::select! {
                        res = tokio::time::timeout(
                            std::time::Duration::from_secs(25),
                            driver.execute_query(target_db.as_deref(), &sql),
                        ) => Some(res),
                        _ = cancel_rx.changed() => {
                            cancelled = true;
                            None
                        }
                    };

                    let Some(query_result) = query_result else {
                        break;
                    };

                    match query_result {
                        Err(_elapsed) => {
                            let trace_line =
                                format!("> {target_prefix}查询超时（>25s） `{short_sql}`");
                            traces.push(trace_line.clone());
                            let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                            msgs.push(AiChatMessage {
                                role: "assistant".to_string(),
                                content: reply,
                            });
                            msgs.push(AiChatMessage {
                                role: "user".to_string(),
                                content: format!(
                                    "[SQL Execution Timeout]\nConnection: {}\nDatabase: {}\nSQL: {sql}\nExceeded 25s timeout (likely a large-table full scan). Do NOT re-run the same heavy query. Use `information_schema.tables` (`table_rows`) for approximate counts, `DESCRIBE`/`SHOW INDEX` to inspect indexes, or a smaller `LIMIT` / indexed `WHERE` sample, then answer concisely.",
                                    target_conn_name.as_deref().unwrap_or("(default)"),
                                    target_db.as_deref().unwrap_or("(none)"),
                                ),
                            });
                        }
                        Ok(Ok(res)) => {
                            let trace_line = if res.is_tabular() {
                                format!(
                                    "> {target_prefix}已执行 `{short_sql}`（{} 行，{} ms）",
                                    res.rows.len(),
                                    res.elapsed_ms
                                )
                            } else {
                                format!(
                                    "> {target_prefix}已执行 `{short_sql}`（{} ms）",
                                    res.elapsed_ms
                                )
                            };
                            traces.push(trace_line.clone());
                            let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                            let formatted = format_query_result_for_llm(&res, 60, 3600);
                            msgs.push(AiChatMessage {
                                role: "assistant".to_string(),
                                content: reply,
                            });
                            msgs.push(AiChatMessage {
                                role: "user".to_string(),
                                content: format!(
                                    "[SQL Execution Result]\nConnection: {}\nDatabase: {}\nSQL: {sql}\n{formatted}\nContinue fulfilling the user's request. If done, respond concisely in Markdown.",
                                    target_conn_name.as_deref().unwrap_or("(default)"),
                                    target_db.as_deref().unwrap_or("(none)"),
                                ),
                            });
                        }
                        Ok(Err(err)) => {
                            let trace_line = format!("> 查询失败 `{short_sql}`：{err}");
                            traces.push(trace_line.clone());
                            let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                            msgs.push(AiChatMessage {
                                role: "assistant".to_string(),
                                content: reply,
                            });
                            msgs.push(AiChatMessage {
                                role: "user".to_string(),
                                content: format!(
                                    "[SQL Execution Error]\nSQL: {sql}\nError: {err}\nExplain the error or try a corrected query."
                                ),
                            });
                        }
                    }
                }

                if cancelled {
                    let trace_line = "> 已由用户手动停止".to_string();
                    traces.push(trace_line.clone());
                    let _ = tx.send(AgentStreamEvent::Trace(trace_line));
                    let out = if traces.is_empty() {
                        "已停止当前任务。".to_string()
                    } else {
                        format!("{}\n\n已停止当前任务，以上为已执行的步骤。", traces.join("\n"))
                    };
                    return Ok(AgentStepOutcome::Finished(out));
                }

                // Step limit or loop guard reached: ask the model for one final summary using already gathered results
                let _ = tx.send(AgentStreamEvent::ResetReply);
                let _ = tx.send(AgentStreamEvent::Status("正在汇总已查询的结果…".to_string()));
                msgs.push(AiChatMessage {
                    role: "user".to_string(),
                    content: "[Step Limit Reached] Do NOT output any more ```action or <action> blocks.                         Based ONLY on the SQL results already collected above, write a clear, concise final summary in Markdown.                         Mention briefly if any planned check was left unfinished."
                        .to_string(),
                });
                let delta_tx = tx.clone();
                let compact_summary = compact_agent_messages(&msgs, 8);
                let summary_reply = chat_completion_stream(&cfg, &compact_summary, 0.2, None, move |chunk| {
                    let _ = delta_tx.send(AgentStreamEvent::Delta(chunk.to_string()));
                })
                .await
                .unwrap_or_else(|_| "已汇总前面执行的查询，如需继续深入分析请告诉我。".to_string());
                let out = if traces.is_empty() {
                    summary_reply
                } else {
                    format!("{}\n\n{summary_reply}", traces.join("\n"))
                };
                Ok(AgentStepOutcome::Finished(out))
            }
            .await;

            let _ = tx.send(AgentStreamEvent::Done(outcome));
        });

        // Consume stream events on the UI thread and repaint smoothly
        cx.spawn_in(window, async move |this, cx| {
            while let Some(ev) = rx.recv().await {
                let keep_going = this
                    .update_in(cx, |this, window, cx| {
                        match ev {
                            AgentStreamEvent::ResetReply => {
                                this.ai.streaming_reply.clear();
                                this.ai.pending_scroll_to_bottom = true;
                            }
                            AgentStreamEvent::Delta(chunk) => {
                                this.ai.streaming_reply.push_str(&chunk);
                                this.ai.pending_scroll_to_bottom = true;
                            }
                            AgentStreamEvent::Status(status) => {
                                this.ai.streaming_status = status;
                                this.ai.pending_scroll_to_bottom = true;
                            }
                            AgentStreamEvent::Trace(trace) => {
                                this.ai.streaming_reply.clear();
                                this.ai.streaming_traces.push(trace);
                                this.ai.pending_scroll_to_bottom = true;
                            }
                            AgentStreamEvent::ReadEditor { ack } => {
                                let ed = this.sql_editor.read(cx);
                                let full = ed.value().to_string();
                                let sel = ed.selected_range();
                                let mut report = if full.trim().is_empty() {
                                    "(editor is empty)".to_string()
                                } else {
                                    let clipped: String = full.chars().take(12000).collect();
                                    format!("```sql\n{clipped}\n```")
                                };
                                if sel.start < sel.end
                                    && sel.end <= full.len()
                                    && full.is_char_boundary(sel.start)
                                    && full.is_char_boundary(sel.end)
                                {
                                    let sel_text = &full[sel.start..sel.end];
                                    if !sel_text.trim().is_empty() {
                                        report.push_str(&format!(
                                            "\nSelected:\n```sql\n{sel_text}\n```"
                                        ));
                                    }
                                }
                                let _ = ack.send(report);
                            }
                            AgentStreamEvent::WriteEditor { mode, sql, ack } => {
                                let msg = this.apply_sql_to_editor(sql, mode, window, cx);
                                let _ = ack.send(msg);
                            }
                            AgentStreamEvent::Done(result) => {
                                this.ai.sending = false;
                                this.ai.cancel_tx = None;
                                this.ai.streaming_conv_id = None;
                                this.ai.streaming_reply.clear();
                                this.ai.streaming_traces.clear();
                                this.ai.streaming_status.clear();
                                this.ai.pending_scroll_to_bottom = true;
                                match result {
                                    Ok(AgentStepOutcome::Finished(reply)) => {
                                        let extracted = extract_sql_from_reply(&reply);
                                        let safety_error = extracted.as_deref().and_then(|s| {
                                            check_sql_safety(s, this.settings.ai.readonly_only)
                                        });
                                        if let Some(conv) = this
                                            .ai
                                            .conversations
                                            .iter_mut()
                                            .find(|c| c.id == conv_id)
                                        {
                                            conv.updated_at_secs = now_secs();
                                            conv.messages.push(AiStoredMessage {
                                                is_user: false,
                                                content: reply,
                                                attachments: Vec::new(),
                                                extracted_sql: extracted,
                                                safety_error,
                                            });
                                        }
                                        this.ai.persist();
                                    }
                                    Ok(AgentStepOutcome::NeedsApproval(pending)) => {
                                        this.ai.pending_approval = Some(pending);
                                    }
                                    Err(err) => {
                                        this.ai.error = Some(err);
                                    }
                                }
                                cx.notify();
                                return false;
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    return;
                }
            }
            let _ = this.update_in(cx, |this, _, cx| {
                if this.ai.sending {
                    this.ai.sending = false;
                    this.ai.cancel_tx = None;
                    this.ai.streaming_conv_id = None;
                    this.ai.streaming_reply.clear();
                    this.ai.streaming_traces.clear();
                    this.ai.streaming_status.clear();
                    this.ai.error = Some("后台任务意外中断，请重试".to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn approve_pending_agent_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pending) = self.ai.pending_approval.take() else {
            return;
        };
        let config = pending
            .connection_id
            .as_deref()
            .and_then(|cid| self.workspace.connections.iter().find(|c| c.id == cid).cloned())
            .or_else(|| self.workspace.active_connection().cloned());
        let Some(config) = config else {
            self.ai.error = Some(self.workspace.locale.status_select_conn_first().into());
            cx.notify();
            return;
        };
        if config.read_only {
            let verb = pending
                .sql
                .split_whitespace()
                .next()
                .unwrap_or("SQL")
                .to_ascii_uppercase();
            self.ai.error = Some(self.workspace.locale.readonly_blocked_msg(&verb));
            cx.notify();
            return;
        }

        let driver = self.driver_pool.get_or_connect(&config);
        let db = pending.active_db.clone();
        let sql = pending.sql.clone();
        let sql_oneline = sql.replace(['\r', '\n'], " ");
        let short_sql = if sql_oneline.chars().count() > 80 {
            let s: String = sql_oneline.chars().take(77).collect();
            format!("{s}...")
        } else {
            sql_oneline
        };

        self.ai.sending = true;
        self.ai.error = None;
        self.ai.pending_scroll_to_bottom = true;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let exec_res = spawn_tokio(async move {
                driver.execute_query(db.as_deref(), &sql).await
            })
            .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let mut msgs = pending.messages;
                let mut traces = pending.traces;
                msgs.push(AiChatMessage {
                    role: "assistant".to_string(),
                    content: pending.assistant_action_reply,
                });

                match exec_res {
                    Ok(res) => {
                        traces.push(format!(
                            "> 已授权执行 `{short_sql}`（{} ms，影响 {} 行）",
                            res.elapsed_ms, res.affected_rows
                        ));
                        let formatted = format_query_result_for_llm(&res, 60, 3600);
                        msgs.push(AiChatMessage {
                            role: "user".to_string(),
                            content: format!(
                                "[SQL Execution Result (User Approved)]\nSQL: {}\n{formatted}\nContinue fulfilling the user's request.",
                                pending.sql
                            ),
                        });
                    }
                    Err(err) => {
                        traces.push(format!("> 授权执行失败 `{short_sql}`：{err}"));
                        msgs.push(AiChatMessage {
                            role: "user".to_string(),
                            content: format!(
                                "[SQL Execution Error (User Approved)]\nSQL: {}\nError: {err}\nExplain the error or propose a fix.",
                                pending.sql
                            ),
                        });
                    }
                }

                this.run_agent_loop(
                    pending.conv_id,
                    msgs,
                    traces,
                    pending.remaining_steps.max(1),
                    pending.active_db,
                    window,
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn reject_pending_agent_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pending) = self.ai.pending_approval.take() else {
            return;
        };
        let sql_oneline = pending.sql.replace(['\r', '\n'], " ");
        let short_sql = if sql_oneline.chars().count() > 80 {
            let s: String = sql_oneline.chars().take(77).collect();
            format!("{s}...")
        } else {
            sql_oneline
        };
        let mut msgs = pending.messages;
        let mut traces = pending.traces;
        traces.push(format!("> 已拒绝执行 `{short_sql}`"));
        msgs.push(AiChatMessage {
            role: "assistant".to_string(),
            content: pending.assistant_action_reply,
        });
        msgs.push(AiChatMessage {
            role: "user".to_string(),
            content: format!(
                "[SQL Execution Rejected by User]\nSQL: {}\nThe user denied authorization to run this statement. Respect this decision, stop the write action, and respond concisely.",
                pending.sql
            ),
        });
        self.run_agent_loop(
            pending.conv_id,
            msgs,
            traces,
            pending.remaining_steps.max(1),
            pending.active_db,
            window,
            cx,
        );
    }

    pub(crate) fn copy_ai_text(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.workspace.status_message = Some("已复制到剪贴板".to_string());
        cx.notify();
    }

    /// Apply SQL into the active editor according to `mode` and sync back to the tab state.
    pub(crate) fn apply_sql_to_editor(
        &mut self,
        sql: String,
        mode: EditorWriteMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> String {
        let incoming = sql.trim_end_matches(['\r', '\n']).to_string();
        if incoming.trim().is_empty() {
            return "SQL 为空，未修改编辑器".to_string();
        }
        let (existing, sel) = {
            let ed = self.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range())
        };

        let (new_text, new_cursor, status) = match mode {
            EditorWriteMode::Replace => {
                let c = incoming.len();
                (incoming, c, "已替换编辑器内容".to_string())
            }
            EditorWriteMode::InsertAtCursor => {
                if existing.trim().is_empty() {
                    let c = incoming.len();
                    (incoming, c, "已填入编辑器".to_string())
                } else {
                    let mut start = sel.start.min(existing.len());
                    let mut end = sel.end.min(existing.len());
                    while !existing.is_char_boundary(start) {
                        start = start.saturating_sub(1);
                    }
                    while !existing.is_char_boundary(end) {
                        end = end.saturating_add(1).min(existing.len());
                    }
                    if start > end {
                        std::mem::swap(&mut start, &mut end);
                    }
                    let before = &existing[..start];
                    let after = &existing[end..];
                    let prefix = if start == 0 {
                        ""
                    } else if before.ends_with("\n\n") || before.ends_with('\n') {
                        ""
                    } else {
                        "\n"
                    };
                    let suffix = if after.is_empty() || after.starts_with('\n') {
                        ""
                    } else {
                        "\n"
                    };
                    let combined = format!("{before}{prefix}{incoming}{suffix}{after}");
                    let cursor = before.len() + prefix.len() + incoming.len();
                    let label = if start < end {
                        "已替换选中 SQL"
                    } else {
                        "已在光标处插入 SQL"
                    };
                    (combined, cursor, label.to_string())
                }
            }
            EditorWriteMode::Append => {
                if existing.trim().is_empty() {
                    let c = incoming.len();
                    (incoming, c, "已填入编辑器".to_string())
                } else {
                    let sep = if existing.ends_with("\n\n") {
                        ""
                    } else if existing.ends_with('\n') {
                        "\n"
                    } else {
                        "\n\n"
                    };
                    let combined = format!("{existing}{sep}{incoming}");
                    let cursor = combined.len();
                    (combined, cursor, "已追加到编辑器末尾".to_string())
                }
            }
        };

        self.push_sql_undo_snapshot(cx);
        self.syncing_sql_editor = true;
        self.sql_editor.update(cx, |ed, cx| {
            ed.set_value(new_text, window, cx);
            ed.set_selected_range_with_direction(new_cursor..new_cursor, false, cx);
            ed.focus(window, cx);
        });
        self.syncing_sql_editor = false;
        self.save_active_sql_editor_to_tab(cx);
        self.workspace.completions = None;
        self.workspace.status_message = Some(status.clone());
        cx.notify();
        status
    }

    pub(crate) fn insert_ai_sql(
        &mut self,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (existing, sel) = {
            let ed = self.sql_editor.read(cx);
            (ed.value().to_string(), ed.selected_range())
        };
        let mode = if existing.trim().is_empty() {
            EditorWriteMode::Replace
        } else if sel.start < sel.end || (sel.end > 0 && sel.end < existing.len()) {
            EditorWriteMode::InsertAtCursor
        } else {
            EditorWriteMode::Append
        };
        self.apply_sql_to_editor(sql, mode, window, cx);
    }

    pub(crate) fn execute_ai_sql(
        &mut self,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Execute directly into the active tab's result panel without modifying the editor.
        if validate_agent_readonly_sql(&sql).is_ok() {
            let tab_id = self.active_tab_id;
            let override_db = self.workspace.active_database.clone();
            self.execute_sql_page(
                tab_id,
                sql,
                override_db,
                1,
                self.settings.default_page_size,
                window,
                cx,
            );
            return;
        }

        // Write / DDL / destructive / multi-statement SQL always asks for explicit user authorization.
        let Some(config) = self.workspace.active_connection().cloned() else {
            self.workspace.status_message =
                Some(self.workspace.locale.status_select_conn_first().into());
            cx.notify();
            return;
        };

        let verb = sql
            .split_whitespace()
            .next()
            .unwrap_or("SQL")
            .to_ascii_uppercase();

        if config.read_only {
            let msg = self.workspace.locale.readonly_blocked_msg(&verb);
            self.ai.error = Some(msg.clone());
            self.workspace.status_message = Some(msg);
            cx.notify();
            return;
        }

        let risk = match analyze_sql_risk(&sql, false) {
            SqlRisk::Safe => SqlRisk::WriteOnReadOnly { verb },
            other => other,
        };
        let tab_id = self.active_tab_id;
        let override_db = self.workspace.active_database.clone();
        self.dangerous_sql_prompt = Some(crate::ui::modals::DangerousSqlPrompt {
            sql,
            risk,
            page: 1,
            page_size: self.settings.default_page_size,
            tab_id,
            override_db,
            multi_statements: None,
            refresh_sidebar_after: None,
        });
        cx.notify();
    }

    fn render_markdown_content(
        &mut self,
        msg_prefix: &str,
        content: &str,
        is_streaming: bool,
        order: &mut usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (Div, bool) {
        let locale = self.workspace.locale;
        let cleaned_content = content
            .replace("<response>", "")
            .replace("</response>", "");
        let blocks = parse_markdown_blocks(&cleaned_content);
        let has_code_block = blocks.iter().any(|b| {
            matches!(b, MdBlock::Code { lang, content } if is_executable_code_block(lang, content))
        });

        let mut body = div().w_full().min_w_0().flex().flex_col().gap_2();

        for (b_idx, block) in blocks.into_iter().enumerate() {
            let el: AnyElement = match block {
                MdBlock::Heading { level, text } => {
                    let key = format!("{msg_prefix}-h-{b_idx}");
                    let inner = self.render_inline_text_styled(
                        &key,
                        &text,
                        true,
                        false,
                        is_streaming,
                        order,
                        window,
                        cx,
                    );
                    div()
                        .w_full()
                        .min_w_0()
                        .when(level <= 2, |d| d.pt_1p5())
                        .when(level == 3, |d| d.pt_0p5())
                        .child(inner)
                        .into_any_element()
                }
                MdBlock::Paragraph(text) => {
                    let key = format!("{msg_prefix}-par-{b_idx}");
                    self.render_inline_text(&key, &text, is_streaming, order, window, cx)
                }
                MdBlock::ListItem { marker, text } => {
                    let key = format!("{msg_prefix}-li-{b_idx}");
                    let inner = self.render_inline_text(&key, &text, is_streaming, order, window, cx);
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap_1p5()
                        .pl_1()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().muted_foreground)
                                .child(marker),
                        )
                        .child(div().flex_1().min_w_0().child(inner))
                        .into_any_element()
                }
                MdBlock::Quote(text) => {
                    let mut q = div().w_full().min_w_0().flex().flex_col().gap_1();
                    let mut trace_batch: Vec<String> = Vec::new();
                    let mut batch_idx: usize = 0;
                    for (l_idx, line) in text.lines().enumerate() {
                        if is_trace_line(line) {
                            trace_batch.push(line.to_string());
                        } else {
                            if !trace_batch.is_empty() {
                                let gid = format!("{msg_prefix}-tr-{b_idx}-{batch_idx}");
                                batch_idx += 1;
                                q = q.child(self.render_trace_group(
                                    gid,
                                    std::mem::take(&mut trace_batch),
                                    false,
                                    cx,
                                ));
                            }
                            let key = format!("{msg_prefix}-q-{b_idx}-{l_idx}");
                            let inner = self.render_inline_text_styled(
                                &key,
                                line,
                                false,
                                true,
                                is_streaming,
                                order,
                                window,
                                cx,
                            );
                            q = q.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .pl_2p5()
                                    .py_0p5()
                                    .border_l_2()
                                    .border_color(cx.theme().blue.opacity(0.45))
                                    .child(inner),
                            );
                        }
                    }
                    if !trace_batch.is_empty() {
                        let gid = format!("{msg_prefix}-tr-{b_idx}-{batch_idx}");
                        q = q.child(self.render_trace_group(gid, trace_batch, false, cx));
                    }
                    q.into_any_element()
                }
                MdBlock::Table { headers, rows } => {
                    let col_count = headers.len().max(1);
                    let tbl_min_w = (col_count as f32) * 86.0;
                    let mut hdr_row = div()
                        .flex()
                        .flex_row()
                        .bg(cx.theme().secondary)
                        .border_b_1()
                        .border_color(cx.theme().border);
                    for (c_idx, h) in headers.into_iter().enumerate() {
                        let key = format!("{msg_prefix}-th-{b_idx}-{c_idx}");
                        let inner = self.render_inline_text_styled(
                            &key,
                            &h,
                            true,
                            false,
                            is_streaming,
                            order,
                            window,
                            cx,
                        );
                        hdr_row = hdr_row.child(
                            div()
                                .flex_1()
                                .min_w(px(86.))
                                .px_2p5()
                                .py_1()
                                .child(inner),
                        );
                    }

                    let mut tbl_col = div()
                        .min_w(px(tbl_min_w))
                        .flex()
                        .flex_col()
                        .child(hdr_row);

                    for (r_idx, row) in rows.into_iter().enumerate() {
                        let mut r_div = div()
                            .flex()
                            .flex_row()
                            .when(r_idx % 2 == 1, |d| {
                                d.bg(cx.theme().secondary.opacity(0.32))
                            })
                            .when(r_idx > 0, |d| {
                                d.border_t_1()
                                    .border_color(cx.theme().border.opacity(0.7))
                            });
                        for (c_idx, cell) in row.into_iter().enumerate() {
                            let key = format!("{msg_prefix}-td-{b_idx}-{r_idx}-{c_idx}");
                            let inner = self.render_inline_text(
                                &key,
                                &cell,
                                is_streaming,
                                order,
                                window,
                                cx,
                            );
                            r_div = r_div.child(
                                div()
                                    .flex_1()
                                    .min_w(px(86.))
                                    .px_2p5()
                                    .py_1()
                                    .child(inner),
                            );
                        }
                        tbl_col = tbl_col.child(r_div);
                    }

                    div()
                        .id(SharedString::from(format!("{msg_prefix}-tbl-{b_idx}")))
                        .w_full()
                        .min_w_0()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .overflow_x_scroll()
                        .child(tbl_col)
                        .into_any_element()
                }
                MdBlock::Rule => div()
                    .w_full()
                    .my_0p5()
                    .h(px(1.))
                    .bg(cx.theme().border)
                    .into_any_element(),
                MdBlock::Code { lang, content } => {
                    let executable = !is_streaming && is_executable_code_block(&lang, &content);
                    let block_safety = if executable {
                        check_sql_safety(&content, true)
                    } else {
                        None
                    };
                    let header_label = if lang.is_empty() {
                        "code".to_string()
                    } else {
                        lang
                    };
                    let warning_text = block_safety.as_ref().map(|_| "需确认".to_string());
                    let sql_copy = content.clone();
                    let sql_insert = content.clone();
                    let sql_run = content.clone();

                    div()
                        .w_full()
                        .min_w_0()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .px_2p5()
                                .py_1p5()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().secondary.opacity(0.75))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded(px(4.))
                                                .bg(cx.theme().background)
                                                .border_1()
                                                .border_color(cx.theme().border)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(cx.theme().muted_foreground)
                                                .child(header_label),
                                        )
                                        .when_some(warning_text, |hdr, txt| {
                                            hdr.child(
                                                div()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded(px(4.))
                                                    .bg(cx.theme().yellow.opacity(0.16))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().yellow)
                                                    .child(txt),
                                            )
                                        }),
                                )
                                .when(!is_streaming, |hdr| {
                                    hdr.child(
                                        Button::new(SharedString::from(format!(
                                            "{msg_prefix}-cpy-{b_idx}"
                                        )))
                                        .xsmall()
                                        .ghost()
                                        .label("复制")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_ai_text(sql_copy.clone(), cx);
                                        })),
                                    )
                                }),
                        )
                        .child({
                            let code_child: AnyElement = if is_streaming {
                                div().child(content).into_any_element()
                            } else {
                                self.selectable_text_el(
                                    format!("{msg_prefix}-code-{b_idx}"),
                                    content,
                                    order,
                                    window,
                                    cx,
                                )
                            };
                            div()
                                .px_3()
                                .py_2p5()
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .overflow_hidden()
                                .child(code_child)
                        })
                        .when(executable, |card| {
                            card.child(
                                div()
                                    .px_2p5()
                                    .py_1p5()
                                    .border_t_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().secondary.opacity(0.35))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_end()
                                    .gap_1p5()
                                    .child(
                                        Button::new(SharedString::from(format!(
                                            "{msg_prefix}-ins-{b_idx}"
                                        )))
                                        .xsmall()
                                        .outline()
                                        .label(locale.t("ai_insert_sql_btn"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.insert_ai_sql(sql_insert.clone(), window, cx);
                                        })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!(
                                            "{msg_prefix}-run-{b_idx}"
                                        )))
                                        .xsmall()
                                        .primary()
                                        .label(locale.t("ai_run_sql_btn"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.execute_ai_sql(sql_run.clone(), window, cx);
                                        })),
                                    ),
                            )
                        })
                        .into_any_element()
                }
            };
            body = body.child(el);
        }

        (body, has_code_block)
    }

    fn schedule_nav_close(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            spawn_tokio(async {
                tokio::time::sleep(std::time::Duration::from_millis(260)).await;
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if !this.ai.nav_hover_rail && !this.ai.nav_hover_list && this.ai.nav_open {
                    this.ai.nav_open = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_ai_sidebar(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut sel_order: usize = 0;
        let locale = self.workspace.locale;
        let show_list = self.ai.show_list;
        let sending = self.ai.sending;
        let error = self.ai.error.clone();
        let ai_enabled = self.settings.ai.enabled;
        if !show_list {
            let cur_w = f32::from(self.ai.messages_scroll.bounds().size.width);
            let max_y = f32::from(self.ai.messages_scroll.max_offset().y);
            if self.ai.pending_scroll_to_bottom {
                self.ai.pending_scroll_to_bottom = false;
                self.ai.last_scroll_ratio = 1.0;
                self.ai.last_scroll_pinned_bottom = true;
                self.ai.messages_scroll.scroll_to_bottom();
                if cur_w > 0.0 {
                    self.ai.last_scroll_width = Some(cur_w);
                }
            } else if cur_w > 0.0 {
                if let Some(prev_w) = self.ai.last_scroll_width
                    && (cur_w - prev_w).abs() > 1.0
                {
                    // Panel width changed: preserve reading position proportionally (or keep pinned to bottom).
                    if self.ai.last_scroll_pinned_bottom {
                        self.ai.messages_scroll.scroll_to_bottom();
                    } else if max_y > 0.0 {
                        let target_y = -(self.ai.last_scroll_ratio.clamp(0.0, 1.0) * max_y);
                        let cur_off = self.ai.messages_scroll.offset();
                        self.ai.messages_scroll.set_offset(point(cur_off.x, px(target_y)));
                    }
                    self.ai.last_scroll_width = Some(cur_w);
                } else {
                    self.ai.last_scroll_width = Some(cur_w);
                    if max_y > 1.0 {
                        let scrolled = (-f32::from(self.ai.messages_scroll.offset().y)).clamp(0.0, max_y);
                        self.ai.last_scroll_ratio = (scrolled / max_y).clamp(0.0, 1.0);
                        self.ai.last_scroll_pinned_bottom = (max_y - scrolled) <= 16.0;
                    } else {
                        self.ai.last_scroll_ratio = 1.0;
                        self.ai.last_scroll_pinned_bottom = true;
                    }
                }
            }
        }
        let active_id = self.ai.active_id.clone();
        let active_messages = self
            .ai
            .active_conversation()
            .map(|c| c.messages.clone())
            .unwrap_or_default();
        let nav_open = self.ai.nav_open;
        let leading_children = usize::from(!ai_enabled);
        let pending_attachments = self.ai.pending_attachments.clone();
        let expanded_attachments = self.ai.expanded_attachments.clone();
        let nav_anchors: Vec<(usize, usize, String, f32)> = {
            let weights: Vec<usize> = active_messages
                .iter()
                .map(|m| m.content.chars().count().max(40) + 120)
                .collect();
            let total_w: usize = weights.iter().sum();
            let mut prefix_w: usize = 0;
            let mut raw: Vec<(usize, String, usize)> = Vec::new();
            for (msg_idx, (m, w)) in active_messages.iter().zip(weights.iter()).enumerate() {
                if m.is_user {
                    let line = m.content.lines().next().unwrap_or("").trim();
                    let label = if line.is_empty() {
                        m.attachments
                            .first()
                            .map(|a| a.title.clone())
                            .unwrap_or_else(|| "未命名".to_string())
                    } else {
                        let mut chars = line.chars();
                        let short: String = chars.by_ref().take(16).collect();
                        if chars.next().is_some() {
                            format!("{short}…")
                        } else {
                            short
                        }
                    };
                    raw.push((leading_children + msg_idx, label, prefix_w));
                }
                prefix_w += *w;
            }
            let max_prefix = raw.last().map(|(_, _, pw)| *pw).unwrap_or(0);
            let denom = if total_w > 0 && max_prefix > 0 {
                max_prefix as f32
            } else {
                1.0
            };
            raw.into_iter()
                .enumerate()
                .map(|(i, (child_idx, label, pw))| {
                    let ratio = if max_prefix == 0 {
                        0.0
                    } else {
                        (pw as f32 / denom).clamp(0.0, 1.0)
                    };
                    (i, child_idx, label, ratio)
                })
                .collect()
        };
        let active_nav_idx = if nav_anchors.len() <= 1 {
            0
        } else {
            let viewport_top = f32::from(self.ai.messages_scroll.bounds().origin.y);
            let mut by_bounds: Option<usize> = None;
            let mut any_bounds = false;
            for (i, child_idx, _, _) in &nav_anchors {
                if let Some(b) = self.ai.messages_scroll.bounds_for_item(*child_idx) {
                    any_bounds = true;
                    if f32::from(b.origin.y) <= viewport_top + 48.0 {
                        by_bounds = Some(*i);
                    }
                }
            }
            if any_bounds {
                by_bounds.unwrap_or(0)
            } else {
                let cur_r = self.ai.last_scroll_ratio.clamp(0.0, 1.0);
                nav_anchors
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        (a.3 - cur_r)
                            .abs()
                            .partial_cmp(&(b.3 - cur_r).abs())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            }
        };
        let conv_summaries: Vec<(String, String, usize)> = self
            .ai
            .conversations
            .iter()
            .map(|c| (c.id.clone(), c.title.clone(), c.messages.len()))
            .collect();
        let has_conn = self.workspace.active_connection().is_some();
        let conn_picker_open = self.ai.conn_picker_open;
        let focused_conn_id: Option<String> = self
            .ai
            .conn_picker_hovered
            .clone()
            .filter(|id| self.workspace.connections.iter().any(|c| &c.id == id))
            .or_else(|| self.workspace.active_connection_id.clone());
        let conn_options: Vec<(String, String, String, bool, bool, bool)> = self
            .workspace
            .connections
            .iter()
            .map(|c| {
                let is_active =
                    self.workspace.active_connection_id.as_deref() == Some(c.id.as_str());
                let is_focused = focused_conn_id.as_deref() == Some(c.id.as_str());
                let has_dbs = self
                    .workspace
                    .databases_by_conn
                    .get(&c.id)
                    .map(|dbs| !dbs.is_empty())
                    .unwrap_or(false);
                (
                    c.id.clone(),
                    c.name.clone(),
                    c.kind.label().to_string(),
                    is_active,
                    is_focused,
                    has_dbs,
                )
            })
            .collect();
        let focused_db_options: Vec<(String, String, bool)> = focused_conn_id
            .as_ref()
            .and_then(|cid| {
                let is_active_conn =
                    self.workspace.active_connection_id.as_deref() == Some(cid.as_str());
                self.workspace.databases_by_conn.get(cid).map(|dbs| {
                    dbs.iter()
                        .map(|db| {
                            let is_active = is_active_conn
                                && self.workspace.active_database.as_deref() == Some(db.as_str());
                            (cid.clone(), db.clone(), is_active)
                        })
                        .collect()
                })
            })
            .unwrap_or_default();
        let context_label = match (
            self.workspace.active_connection().map(|c| c.name.as_str()),
            self.workspace.active_database.as_deref(),
        ) {
            (Some(conn), Some(db)) => format!("{conn} · {db}"),
            (Some(conn), None) => conn.to_string(),
            _ => locale.no_connection_selected().to_string(),
        };
        let is_streaming_here = sending
            && self
                .ai
                .streaming_conv_id
                .as_deref()
                .is_some_and(|sid| active_id.as_deref() == Some(sid));
        let streaming_traces = if is_streaming_here {
            self.ai.streaming_traces.clone()
        } else {
            Vec::new()
        };
        let streaming_status = if is_streaming_here {
            self.ai.streaming_status.clone()
        } else {
            String::new()
        };
        let streaming_reply_raw = if is_streaming_here {
            self.ai.streaming_reply.clone()
        } else {
            String::new()
        };

        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(cx.theme().sidebar)
            .border_l_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .overflow_hidden()
            // Top header bar
            .child(
                div()
                    .px_3()
                    .py_2()
                    .bg(cx.theme().background.opacity(0.65))
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(7.))
                                    .h(px(7.))
                                    .rounded(px(99.))
                                    .flex_shrink_0()
                                    .bg(if ai_enabled {
                                        cx.theme().blue
                                    } else {
                                        cx.theme().muted_foreground
                                    }),
                            )
                            .child(
                                Button::new("ai-sb-list-toggle")
                                    .xsmall()
                                    .ghost()
                                    .label(if show_list {
                                        locale.t("ai_modal_title")
                                    } else {
                                        locale.t("ai_chats_list")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai.show_list = !this.ai.show_list;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ai-sb-new-chat")
                                    .xsmall()
                                    .outline()
                                    .label("+")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.new_ai_conversation(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_0p5()
                            .child(
                                Button::new("ai-sb-config")
                                    .xsmall()
                                    .ghost()
                                    .label("设置")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai.config_visible = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ai-sb-close")
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai.visible = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            // Body: Conversation List OR Active Chat
            .child(if show_list {
                div()
                    .id("ai-conv-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2p5()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(conv_summaries.is_empty(), |el| {
                        el.child(
                            div()
                                .px_3()
                                .py_8()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(locale.t("ai_chats_empty")),
                        )
                    })
                    .children(conv_summaries.into_iter().enumerate().map(|(idx, (cid, title, count))| {
                        let is_active = active_id.as_deref() == Some(cid.as_str());
                        let sel_id = cid.clone();
                        let del_id = cid;
                        div()
                            .px_2p5()
                            .py_2()
                            .rounded(px(8.))
                            .bg(if is_active {
                                cx.theme().accent
                            } else {
                                cx.theme().background.opacity(0.45)
                            })
                            .border_1()
                            .border_color(if is_active {
                                cx.theme().border
                            } else {
                                gpui_kit::transparent_black()
                            })
                            .hover(|s| s.bg(cx.theme().accent))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_1p5()
                            .child(
                                div()
                                    .id(SharedString::from(format!("ai-conv-sel-{idx}")))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_ai_conversation(sel_id.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if is_active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(cx.theme().foreground)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(locale.tf(
                                                "ai_msg_count",
                                                &[("count", &count.to_string())],
                                            )),
                                    ),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ai-conv-del-{idx}")))
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.delete_ai_conversation(del_id.clone(), cx);
                                    })),
                            )
                    }))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()

                    // Scrollable Messages + Right-Edge Quick-Jump Tick Rail
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(
                                div()
                                    .id("ai-sb-messages-scroll")
                            .track_scroll(&self.ai.messages_scroll)
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px_3()
                            .py_3p5()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .when(!ai_enabled, |el| {
                                el.child(
                                    div()
                                        .p_3()
                                        .rounded(px(10.))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(cx.theme().background)
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(cx.theme().foreground)
                                                .child("尚未配置模型"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(locale.t("ai_not_configured")),
                                        ),
                                )
                            })
                            .when(ai_enabled && active_messages.is_empty() && !sending, |el| {
                                let suggestions = [
                                    "查看当前数据库有哪些表",
                                    "统计主要表的数据量分布",
                                    "帮我分析一下表结构和索引",
                                ];
                                el.child(
                                    div()
                                        .py_4()
                                        .px_1()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(cx.theme().foreground)
                                                        .child("ControlDB AI"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("自动执行只读查询并分析结果；写操作与表结构变更会暂停等待你授权。"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .children(suggestions.into_iter().enumerate().map(
                                                    |(s_idx, prompt_text)| {
                                                        let text_owned = prompt_text.to_string();
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "ai-suggest-{s_idx}"
                                                            )))
                                                            .px_3()
                                                            .py_2()
                                                            .rounded(px(8.))
                                                            .border_1()
                                                            .border_color(cx.theme().border)
                                                            .bg(cx.theme().background)
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(cx.theme().accent))
                                                            .text_xs()
                                                            .text_color(cx.theme().foreground)
                                                            .on_click(cx.listener(
                                                                move |this, _, window, cx| {
                                                                    this.send_ai_prompt_text(
                                                                        text_owned.clone(),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(prompt_text)
                                                    },
                                                )),
                                        ),
                                )
                            })
                            .children(active_messages.into_iter().enumerate().map(|(idx, msg)| {
                                let is_user = msg.is_user;
                                let extracted = msg.extracted_sql.clone();
                                let safety_err = msg.safety_error.clone();

                                let base = div().w_full().min_w_0().flex().flex_col().gap_1p5();
                                if is_user {
                                    let copy_user = format_user_message_for_llm(
                                        &msg.content,
                                        &msg.attachments,
                                    );
                                    let has_user_text = !msg.content.trim().is_empty();
                                    let user_text = has_user_text.then(|| {
                                        self.selectable_text_el(
                                            format!("ai-u-{idx}"),
                                            msg.content,
                                            &mut sel_order,
                                            window,
                                            cx,
                                        )
                                    });
                                    let grp = SharedString::from(format!("ai-msg-u-grp-{idx}"));
                                    let att_cards: Vec<AnyElement> = msg
                                        .attachments
                                        .into_iter()
                                        .enumerate()
                                        .map(|(a_idx, att)| {
                                            let att_key = format!("ai-u-att-{idx}-{a_idx}");
                                            let is_expanded =
                                                expanded_attachments.contains(&att_key);
                                            let is_err = matches!(att.kind, AiContextKind::Error);
                                            let accent_color = if is_err {
                                                cx.theme().red
                                            } else {
                                                cx.theme().blue
                                            };
                                            let badge_label = if is_err { "报错" } else { "SQL" };
                                            let preview = if is_expanded {
                                                att.content.clone()
                                            } else {
                                                compact_single_line_preview(&att.content, 56)
                                            };
                                            let toggle_key = att_key.clone();
                                            div()
                                                .id(SharedString::from(att_key))
                                                .max_w(px(300.))
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded(px(8.))
                                                .border_1()
                                                .border_color(accent_color.opacity(0.32))
                                                .bg(accent_color.opacity(0.07))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(accent_color.opacity(0.11)))
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if !this
                                                        .ai
                                                        .expanded_attachments
                                                        .remove(&toggle_key)
                                                    {
                                                        this.ai
                                                            .expanded_attachments
                                                            .insert(toggle_key.clone());
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .px_1p5()
                                                                        .py_0p5()
                                                                        .rounded(px(4.))
                                                                        .bg(accent_color
                                                                            .opacity(0.16))
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(accent_color)
                                                                        .flex_shrink_0()
                                                                        .child(badge_label),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(
                                                                            cx.theme().foreground,
                                                                        )
                                                                        .overflow_hidden()
                                                                        .whitespace_nowrap()
                                                                        .child(att.title),
                                                                ),
                                                        )
                                                        .child(
                                                            Icon::new(if is_expanded {
                                                                IconName::ChevronDown
                                                            } else {
                                                                IconName::ChevronRight
                                                            })
                                                            .size(px(11.))
                                                            .flex_shrink_0()
                                                            .text_color(
                                                                cx.theme().muted_foreground,
                                                            ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .min_w_0()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .overflow_hidden()
                                                        .when(!is_expanded, |d| {
                                                            d.whitespace_nowrap()
                                                        })
                                                        .child(preview),
                                                )
                                                .into_any_element()
                                        })
                                        .collect();
                                    base.group(grp.clone())
                                        .items_end()
                                        .when(!att_cards.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .items_end()
                                                    .gap_1()
                                                    .children(att_cards),
                                            )
                                        })
                                        .when_some(user_text, |el, txt| {
                                            el.child(
                                                div()
                                                    .max_w(px(270.))
                                                    .px_3()
                                                    .py_2()
                                                    .rounded(px(12.))
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .bg(cx.theme().secondary)
                                                    .text_xs()
                                                    .text_color(cx.theme().foreground)
                                                    .child(txt),
                                            )
                                        })
                                        .child(
                                            div()
                                                .opacity(0.)
                                                .group_hover(grp, |s| s.opacity(1.))
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "ai-copy-u-{idx}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(IconName::Copy)
                                                    .tooltip("复制")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.copy_ai_text(copy_user.clone(), cx);
                                                    })),
                                                ),
                                        )
                                } else {
                                    let copy_full = msg.content.clone();
                                    let (body, has_code_block) = self.render_markdown_content(
                                        &format!("ai-{idx}"),
                                        &msg.content,
                                        false,
                                        &mut sel_order,
                                        window,
                                        cx,
                                    );
                                    let fallback_sql = if has_code_block {
                                        None
                                    } else {
                                        extracted.filter(|s| is_executable_code_block("", s))
                                    };

                                    let asst_grp = SharedString::from(format!("ai-msg-a-grp-{idx}"));
                                    base.group(asst_grp.clone()).items_start()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .w(px(6.))
                                                        .h(px(6.))
                                                        .rounded(px(99.))
                                                        .bg(cx.theme().blue),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("ControlDB AI"),
                                                ),
                                        )
                                        .child(body)
                                        .when_some(fallback_sql, |el, sql| {
                                            let warning_text =
                                                safety_err.as_ref().map(|_| "需手动确认".to_string());
                                            let sql_insert = sql.clone();
                                            let sql_run = sql;

                                            el.child(
                                                div()
                                                    .w_full()
                                                    .pt_1()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .when_some(warning_text, |wrap, txt| {
                                                        wrap.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().yellow)
                                                                .child(txt),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .gap_1p5()
                                                            .child(
                                                                Button::new(SharedString::from(
                                                                    format!("ai-ins-{idx}"),
                                                                ))
                                                                .xsmall()
                                                                .outline()
                                                                .label(locale.t("ai_insert_sql_btn"))
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.insert_ai_sql(
                                                                            sql_insert.clone(),
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                            )
                                                            .child(
                                                                Button::new(SharedString::from(
                                                                    format!("ai-run-{idx}"),
                                                                ))
                                                                .xsmall()
                                                                .primary()
                                                                .label(locale.t("ai_run_sql_btn"))
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.execute_ai_sql(
                                                                            sql_run.clone(),
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                            ),
                                                    ),
                                            )
                                        })
                                        .child(
                                            div()
                                                .opacity(0.)
                                                .group_hover(asst_grp, |s| s.opacity(1.))
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "ai-copy-a-{idx}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(IconName::Copy)
                                                    .tooltip("复制全文")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.copy_ai_text(copy_full.clone(), cx);
                                                    })),
                                                ),
                                        )
                                }
                            }))
                            // Live streaming assistant response bubble
                            .when(is_streaming_here, |el| {
                                let (preview, is_planning) =
                                    sanitize_streaming_preview(&streaming_reply_raw);
                                let mut stream_col = div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .w(px(6.))
                                                    .h(px(6.))
                                                    .rounded(px(99.))
                                                    .bg(cx.theme().blue),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("ControlDB AI"),
                                            ),
                                    );

                                if !streaming_traces.is_empty() {
                                    stream_col = stream_col.child(self.render_trace_group(
                                        "ai-live-traces".to_string(),
                                        streaming_traces,
                                        true,
                                        cx,
                                    ));
                                }

                                if !preview.trim().is_empty() {
                                    let (live_body, _) = self.render_markdown_content(
                                        "ai-stream",
                                        &preview,
                                        true,
                                        &mut sel_order,
                                        window,
                                        cx,
                                    );
                                    stream_col = stream_col.child(live_body);
                                }

                                let is_exec_or_ctrl = streaming_status.starts_with("正在执行 SQL")
                                    || streaming_status.starts_with("正在停止")
                                    || streaming_status.starts_with("正在汇总");
                                let status_text = if is_exec_or_ctrl {
                                    streaming_status.clone()
                                } else if is_planning {
                                    "正在规划 SQL 操作…".to_string()
                                } else if preview.trim().is_empty() {
                                    if streaming_status.is_empty() {
                                        "正在思考并查询…".to_string()
                                    } else {
                                        streaming_status.clone()
                                    }
                                } else {
                                    "正在生成…".to_string()
                                };

                                el.child(
                                    stream_col.child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .w(px(5.))
                                                    .h(px(5.))
                                                    .rounded(px(99.))
                                                    .bg(cx.theme().blue.opacity(0.75)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(status_text),
                                            ),
                                    ),
                                )
                            })
                            // Human-in-the-loop pause & resume approval card
                            .when_some(
                                self.ai
                                    .pending_approval
                                    .as_ref()
                                    .filter(|p| active_id.as_deref() == Some(p.conv_id.as_str()))
                                    .cloned(),
                                |el, pending| {
                                    let sql_preview = pending.sql.clone();
                                    el.child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .p_3()
                                            .rounded(px(10.))
                                            .border_1()
                                            .border_color(cx.theme().yellow.opacity(0.7))
                                            .bg(cx.theme().background)
                                            .flex()
                                            .flex_col()
                                            .gap_2()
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
                                                            .rounded(px(99.))
                                                            .bg(cx.theme().yellow),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(cx.theme().yellow)
                                                            .child("需要你的授权执行"),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("该操作可能修改数据或表结构。授权后将自动执行并继续剩余步骤。"),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .min_w_0()
                                                    .p_2p5()
                                                    .rounded(px(6.))
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .bg(cx.theme().secondary)
                                                    .text_xs()
                                                    .text_color(cx.theme().foreground)
                                                    .overflow_hidden()
                                                    .child(sql_preview),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_end()
                                                    .gap_1p5()
                                                    .child(
                                                        Button::new("ai-agent-reject")
                                                            .xsmall()
                                                            .outline()
                                                            .disabled(sending)
                                                            .label("拒绝")
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.reject_pending_agent_action(
                                                                        window, cx,
                                                                    );
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("ai-agent-approve")
                                                            .xsmall()
                                                            .danger()
                                                            .disabled(sending)
                                                            .label("允许并继续")
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.approve_pending_agent_action(
                                                                        window, cx,
                                                                    );
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                                },
                            )
                            .when_some(error, |el, err| {
                                el.child(
                                    div()
                                        .w_full()
                                        .p_2p5()
                                        .rounded(px(8.))
                                        .border_1()
                                        .border_color(cx.theme().red.opacity(0.5))
                                        .bg(cx.theme().red.opacity(0.08))
                                        .text_xs()
                                        .text_color(cx.theme().red)
                                        .child(err),
                                )
                            }),
                            )
                            .when(nav_anchors.len() >= 2, |wrap| {
                                let list_anchors = nav_anchors.clone();
                                wrap.child(
                                    div()
                                        .absolute()
                                        .right_2()
                                        .top_0()
                                        .bottom_0()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .child(
                                            div()
                                                .id("ai-nav-container")
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .on_scroll_wheel(|_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                                    if this.ai.nav_open {
                                                        this.ai.nav_open = false;
                                                        this.ai.nav_hover_rail = false;
                                                        this.ai.nav_hover_list = false;
                                                        cx.notify();
                                                    }
                                                }))
                                                .when(nav_open, |row| {
                                                    row.child(
                                                        div()
                                                            .pr_2()
                                                            .self_stretch()
                                                            .flex()
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .id("ai-nav-list")
                                                                    .occlude()
                                                                    .on_hover(cx.listener(
                                                                        |this, hovered: &bool, _, cx| {
                                                                            this.ai.nav_hover_list = *hovered;
                                                                            if !*hovered {
                                                                                this.schedule_nav_close(cx);
                                                                            }
                                                                        },
                                                                    ))
                                                                    .w(px(228.))
                                                            .max_h(px(280.))
                                                            .overflow_y_scroll()
                                                            .rounded(px(12.))
                                                            .border_1()
                                                            .border_color(cx.theme().border)
                                                            .bg(cx.theme().background)
                                                            .shadow_lg()
                                                            .p_1p5()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .children(list_anchors.into_iter().map(
                                                                |(idx, child_idx, label, _)| {
                                                                    let is_cur = idx == active_nav_idx;
                                                                    div()
                                                                        .id(SharedString::from(format!(
                                                                            "ai-nav-item-{idx}"
                                                                        )))
                                                                        .w_full()
                                                                        .min_h(px(26.))
                                                                        .flex_shrink_0()
                                                                        .flex()
                                                                        .flex_row()
                                                                        .items_center()
                                                                        .cursor_pointer()
                                                                        .px_2p5()
                                                                        .py_1()
                                                                        .rounded(px(8.))
                                                                        .bg(if is_cur {
                                                                            cx.theme().secondary
                                                                        } else {
                                                                            gpui_kit::transparent_black()
                                                                        })
                                                                        .hover(|s| {
                                                                            s.bg(cx.theme().secondary)
                                                                        })
                                                                        .text_xs()
                                                                        .font_weight(if is_cur {
                                                                            FontWeight::SEMIBOLD
                                                                        } else {
                                                                            FontWeight::NORMAL
                                                                        })
                                                                        .text_color(if is_cur {
                                                                            cx.theme().foreground
                                                                        } else {
                                                                            cx.theme().muted_foreground
                                                                        })
                                                                        .overflow_hidden()
                                                                        .whitespace_nowrap()
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                let max_y = f32::from(
                                                                                    this.ai
                                                                                        .messages_scroll
                                                                                        .max_offset()
                                                                                        .y,
                                                                                );
                                                                                if let Some(item_bounds) = this
                                                                                    .ai
                                                                                    .messages_scroll
                                                                                    .bounds_for_item(child_idx)
                                                                                {
                                                                                    let viewport_top = f32::from(
                                                                                        this.ai
                                                                                            .messages_scroll
                                                                                            .bounds()
                                                                                            .origin
                                                                                            .y,
                                                                                    );
                                                                                    let cur_off = this
                                                                                        .ai
                                                                                        .messages_scroll
                                                                                        .offset();
                                                                                    let delta = viewport_top + 12.0
                                                                                        - f32::from(item_bounds.origin.y);
                                                                                    let new_y = (f32::from(cur_off.y) + delta)
                                                                                        .clamp(-max_y, 0.0);
                                                                                    this.ai
                                                                                        .messages_scroll
                                                                                        .set_offset(point(
                                                                                            cur_off.x,
                                                                                            px(new_y),
                                                                                        ));
                                                                                    this.ai.last_scroll_ratio = if max_y > 0.0 {
                                                                                        (-new_y / max_y).clamp(0.0, 1.0)
                                                                                    } else {
                                                                                        1.0
                                                                                    };
                                                                                    this.ai.last_scroll_pinned_bottom = max_y > 0.0
                                                                                        && (max_y + new_y) <= 16.0;
                                                                                } else {
                                                                                    this.ai
                                                                                        .messages_scroll
                                                                                        .scroll_to_item(child_idx);
                                                                                }
                                                                                this.ai.nav_open = false;
                                                                                this.ai.nav_hover_rail = false;
                                                                                this.ai.nav_hover_list = false;
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                        .child(label)
                                                                },
                                                            )),
                                                            ),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .id("ai-nav-rail")
                                                        .occlude()
                                                        .cursor_pointer()
                                                        .w(px(20.))
                                                        .min_h(px(34.))
                                                        .max_h(px(280.))
                                                        .overflow_y_scroll()
                                                        .px_1()
                                                        .py_2()
                                                        .rounded(px(8.))
                                                        .border_1()
                                                        .border_color(cx.theme().border.opacity(0.8))
                                                        .bg(cx.theme().background)
                                                        .hover(|s| {
                                                            s.border_color(
                                                                cx.theme().foreground.opacity(0.35),
                                                            )
                                                        })
                                                        .flex()
                                                        .flex_col()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(5.))
                                                        .on_hover(cx.listener(
                                                            |this, hovered: &bool, _, cx| {
                                                                this.ai.nav_hover_rail = *hovered;
                                                                if *hovered {
                                                                    if !this.ai.nav_open {
                                                                        this.ai.nav_open = true;
                                                                        cx.notify();
                                                                    }
                                                                } else {
                                                                    this.schedule_nav_close(cx);
                                                                }
                                                            },
                                                        ))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.ai.nav_open = !this.ai.nav_open;
                                                            cx.notify();
                                                        }))
                                                        .children(nav_anchors.into_iter().map(
                                                            |(idx, _, _, _)| {
                                                                let is_cur = idx == active_nav_idx;
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .w(if is_cur {
                                                                        px(12.)
                                                                    } else {
                                                                        px(7.)
                                                                    })
                                                                    .h(px(2.))
                                                                    .rounded(px(99.))
                                                                    .bg(if is_cur {
                                                                        cx.theme().foreground
                                                                    } else {
                                                                        cx.theme()
                                                                            .muted_foreground
                                                                            .opacity(0.38)
                                                                    })
                                                            },
                                                        )),
                                                ),
                                        ),
                                )
                            }),
                    )
                    // ChatGPT-style single-border multi-line composer card
                    .child(
                        div()
                            .px_3()
                            .pt_2()
                            .pb_2p5()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(0.))
                                    .when(conn_picker_open, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .bottom_1()
                                                .flex()
                                                .flex_row()
                                                .items_end()
                                                .gap_1()
                                                // Level 1: Connections
                                                .child(
                                                    div()
                                                        .id("ai-pick-conn-list")
                                                        .w(px(176.))
                                                        .max_h(px(200.))
                                                        .overflow_y_scroll()
                                                        .rounded(px(8.))
                                                        .border_1()
                                                        .border_color(cx.theme().border)
                                                        .bg(cx.theme().background)
                                                        .shadow_lg()
                                                        .p_1()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .children(conn_options.into_iter().map(
                                                            |(
                                                                cid,
                                                                cname,
                                                                kind,
                                                                is_active,
                                                                is_focused,
                                                                has_dbs,
                                                            )| {
                                                                let cid_click = cid.clone();
                                                                div()
                                                                    .id(SharedString::from(format!(
                                                                        "ai-pick-conn-{cid}"
                                                                    )))
                                                                    .cursor_pointer()
                                                                    .px_2()
                                                                    .py_1()
                                                                    .rounded(px(6.))
                                                                    .bg(if is_focused {
                                                                        cx.theme().secondary
                                                                    } else {
                                                                        gpui_kit::transparent_black()
                                                                    })
                                                                    .hover(|s| {
                                                                        s.bg(cx.theme().secondary)
                                                                    })
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .gap_1p5()
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            if has_dbs {
                                                                                this.ai.conn_picker_hovered =
                                                                                    Some(cid_click.clone());
                                                                            } else {
                                                                                this.workspace.active_connection_id =
                                                                                    Some(cid_click.clone());
                                                                                this.workspace.active_database = None;
                                                                                if let Some(tab) = this
                                                                                    .tabs
                                                                                    .iter_mut()
                                                                                    .find(|t| {
                                                                                        t.id == this.active_tab_id
                                                                                            && matches!(
                                                                                                t.kind,
                                                                                                crate::ui::app_view::TabKind::Query
                                                                                            )
                                                                                    })
                                                                                {
                                                                                    tab.connection_id =
                                                                                        Some(cid_click.clone());
                                                                                    tab.database = None;
                                                                                }
                                                                                this.workspace.completions = None;
                                                                                this.ai.conn_picker_open =
                                                                                    false;
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .flex_row()
                                                                            .items_center()
                                                                            .gap_1p5()
                                                                            .min_w_0()
                                                                            .child(
                                                                                div()
                                                                                    .w(px(6.))
                                                                                    .h(px(6.))
                                                                                    .rounded(px(99.))
                                                                                    .flex_shrink_0()
                                                                                    .bg(if is_active {
                                                                                        cx.theme().green
                                                                                    } else {
                                                                                        cx.theme()
                                                                                            .muted_foreground
                                                                                            .opacity(0.35)
                                                                                    }),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .font_weight(
                                                                                        if is_active {
                                                                                            FontWeight::SEMIBOLD
                                                                                        } else {
                                                                                            FontWeight::NORMAL
                                                                                        },
                                                                                    )
                                                                                    .text_color(
                                                                                        cx.theme().foreground,
                                                                                    )
                                                                                    .overflow_hidden()
                                                                                    .whitespace_nowrap()
                                                                                    .child(cname),
                                                                            ),
                                                                    )
                                                                    .child(if has_dbs {
                                                                        Icon::new(
                                                                            IconName::ChevronRight,
                                                                        )
                                                                        .size(px(12.))
                                                                        .text_color(
                                                                            cx.theme()
                                                                                .muted_foreground,
                                                                        )
                                                                        .into_any_element()
                                                                    } else {
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(
                                                                                cx.theme()
                                                                                    .muted_foreground,
                                                                            )
                                                                            .flex_shrink_0()
                                                                            .child(kind)
                                                                            .into_any_element()
                                                                    })
                                                            },
                                                        )),
                                                )
                                                // Level 2: Databases of focused connection
                                                .when(!focused_db_options.is_empty(), |row| {
                                                    row.child(
                                                        div()
                                                            .id("ai-pick-db-list")
                                                            .w(px(180.))
                                                            .max_h(px(200.))
                                                            .overflow_y_scroll()
                                                            .rounded(px(8.))
                                                            .border_1()
                                                            .border_color(cx.theme().border)
                                                            .bg(cx.theme().background)
                                                            .shadow_lg()
                                                            .p_1()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .children(
                                                                focused_db_options.into_iter().map(
                                                                    |(cid, db, is_active)| {
                                                                        let cid_click = cid.clone();
                                                                        let db_click = db.clone();
                                                                        div()
                                                                            .id(SharedString::from(
                                                                                format!(
                                                                                    "ai-pick-db-{cid}-{db}"
                                                                                ),
                                                                            ))
                                                                            .cursor_pointer()
                                                                            .px_2()
                                                                            .py_1()
                                                                            .rounded(px(6.))
                                                                            .bg(if is_active {
                                                                                cx.theme().secondary
                                                                            } else {
                                                                                gpui_kit::transparent_black()
                                                                            })
                                                                            .hover(|s| {
                                                                                s.bg(
                                                                                    cx.theme()
                                                                                        .secondary,
                                                                                )
                                                                            })
                                                                            .flex()
                                                                            .flex_row()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_1p5()
                                                                            .on_click(cx.listener(
                                                                                move |this,
                                                                                      _,
                                                                                      _,
                                                                                      cx| {
                                                                                    this.workspace
                                                                                        .active_connection_id =
                                                                                        Some(
                                                                                            cid_click
                                                                                                .clone(),
                                                                                        );
                                                                                    this.workspace
                                                                                        .active_database =
                                                                                        Some(
                                                                                            db_click
                                                                                                .clone(),
                                                                                        );
                                                                                    if let Some(tab) = this
                                                                                        .tabs
                                                                                        .iter_mut()
                                                                                        .find(|t| {
                                                                                            t.id == this.active_tab_id
                                                                                                && matches!(
                                                                                                    t.kind,
                                                                                                    crate::ui::app_view::TabKind::Query
                                                                                                )
                                                                                        })
                                                                                    {
                                                                                        tab.connection_id = Some(
                                                                                            cid_click.clone(),
                                                                                        );
                                                                                        tab.database = Some(
                                                                                            db_click.clone(),
                                                                                        );
                                                                                    }
                                                                                    this.workspace.completions = None;
                                                                                    this.ai
                                                                                        .conn_picker_open =
                                                                                        false;
                                                                                    cx.notify();
                                                                                },
                                                                            ))
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .font_weight(
                                                                                        if is_active {
                                                                                            FontWeight::SEMIBOLD
                                                                                        } else {
                                                                                            FontWeight::NORMAL
                                                                                        },
                                                                                    )
                                                                                    .text_color(
                                                                                        cx.theme()
                                                                                            .foreground,
                                                                                    )
                                                                                    .overflow_hidden()
                                                                                    .whitespace_nowrap()
                                                                                    .child(db),
                                                                            )
                                                                            .when(
                                                                                is_active,
                                                                                |el| {
                                                                                    el.child(
                                                                                        div()
                                                                                            .w(px(6.))
                                                                                            .h(px(6.))
                                                                                            .rounded(px(99.))
                                                                                            .flex_shrink_0()
                                                                                            .bg(
                                                                                                cx.theme().green,
                                                                                            ),
                                                                                    )
                                                                                },
                                                                            )
                                                                    },
                                                                ),
                                                            ),
                                                    )
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .rounded(px(14.))
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .bg(cx.theme().background)
                                    .flex()
                                    .flex_col()
                                    .overflow_hidden()
                                    .when(!pending_attachments.is_empty(), |card| {
                                        card.child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .px_2p5()
                                                .pt_2()
                                                .pb_1p5()
                                                .border_b_1()
                                                .border_color(cx.theme().border.opacity(0.6))
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .gap_1p5()
                                                .children(
                                                    pending_attachments.into_iter().enumerate().map(
                                                        |(a_idx, att)| {
                                                            let is_err = matches!(
                                                                att.kind,
                                                                AiContextKind::Error
                                                            );
                                                            let accent = if is_err {
                                                                cx.theme().red
                                                            } else {
                                                                cx.theme().blue
                                                            };
                                                            let badge = if is_err {
                                                                "报错"
                                                            } else {
                                                                "SQL"
                                                            };
                                                            let preview =
                                                                compact_single_line_preview(
                                                                    &att.content,
                                                                    24,
                                                                );
                                                            div()
                                                                .max_w(px(260.))
                                                                .pl_1p5()
                                                                .pr_1()
                                                                .py_0p5()
                                                                .rounded(px(6.))
                                                                .border_1()
                                                                .border_color(accent.opacity(0.35))
                                                                .bg(accent.opacity(0.08))
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    div()
                                                                        .px_1()
                                                                        .rounded(px(3.))
                                                                        .bg(accent.opacity(0.16))
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(accent)
                                                                        .flex_shrink_0()
                                                                        .child(badge),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(
                                                                            cx.theme().foreground,
                                                                        )
                                                                        .flex_shrink_0()
                                                                        .whitespace_nowrap()
                                                                        .child(att.title),
                                                                )
                                                                .when(!preview.is_empty(), |el| {
                                                                    el.child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(
                                                                                cx.theme()
                                                                                    .muted_foreground,
                                                                            )
                                                                            .overflow_hidden()
                                                                            .whitespace_nowrap()
                                                                            .child(preview),
                                                                    )
                                                                })
                                                                .child(
                                                                    div()
                                                                        .id(SharedString::from(
                                                                            format!(
                                                                                "ai-att-rm-{a_idx}"
                                                                            ),
                                                                        ))
                                                                        .px_1()
                                                                        .rounded(px(4.))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .text_color(
                                                                            cx.theme()
                                                                                .muted_foreground,
                                                                        )
                                                                        .hover(|s| {
                                                                            s.bg(accent
                                                                                .opacity(0.18))
                                                                                .text_color(
                                                                                    cx.theme()
                                                                                        .foreground,
                                                                                )
                                                                        })
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                this.remove_ai_attachment(
                                                                                    a_idx, cx,
                                                                                );
                                                                            },
                                                                        ))
                                                                        .child("×"),
                                                                )
                                                        },
                                                    ),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .px_3()
                                            .pt_2p5()
                                            .pb_1()
                                            .child(
                                                Textarea::new(&self.ai.prompt_input)
                                                    .appearance(false),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_2p5()
                                            .pb_2()
                                            .pt_1()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("ai-context-picker-btn")
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded(px(99.))
                                                    .bg(cx.theme().secondary)
                                                    .hover(|s| {
                                                        s.bg(cx.theme().secondary.opacity(0.8))
                                                    })
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let next = !this.ai.conn_picker_open;
                                                        this.ai.conn_picker_open = next;
                                                        if next {
                                                            this.ai.conn_picker_hovered =
                                                                this.workspace
                                                                    .active_connection_id
                                                                    .clone();
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .w(px(6.))
                                                            .h(px(6.))
                                                            .rounded(px(99.))
                                                            .flex_shrink_0()
                                                            .bg(if has_conn {
                                                                cx.theme().green
                                                            } else {
                                                                cx.theme().muted_foreground
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().foreground)
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(context_label),
                                                    )
                                                    .child(
                                                        Icon::new(if conn_picker_open {
                                                            IconName::ChevronDown
                                                        } else {
                                                            IconName::ChevronUp
                                                        })
                                                        .size(px(12.))
                                                        .text_color(cx.theme().muted_foreground),
                                                    ),
                                            )
                                            .child(if sending {
                                                Button::new("ai-stop-btn")
                                                    .xsmall()
                                                    .danger()
                                                    .label("■ 停止")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.stop_ai_agent(cx);
                                                    }))
                                                    .into_any_element()
                                            } else {
                                                Button::new("ai-send-btn")
                                                    .xsmall()
                                                    .primary()
                                                    .disabled(!ai_enabled)
                                                    .label("↑ 发送")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.send_ai_prompt(window, cx);
                                                    }))
                                                    .into_any_element()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground.opacity(0.7))
                                    .child("Enter 发送 · Shift+Enter 换行 · 写操作与 DDL 需你确认"),
                            ),
                    )
                    .into_any_element()
            })
    }
    pub(crate) fn render_ai_settings_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.workspace.locale;
        let ai_enabled = self.settings.ai.enabled;
        let readonly_only = self.settings.ai.readonly_only;
        let has_saved_key = self.ai.has_saved_key;
        let ai_testing = self.ai.testing;
        let ai_test_status = self.ai.test_status.clone();

        div()
            .id("ai-settings-backdrop")
            .absolute()
            .inset_0()
            .bg(gpui_kit::hsla(0., 0., 0., 0.45))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ai.config_visible = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("ai-settings-dialog")
                    .w(px(480.))
                    .max_w(px(540.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    // Header
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child("AI 模型设置"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("独立管理 API Key、接口地址与模型参数"),
                                    ),
                            )
                            .child(
                                Button::new("ai-cfg-close")
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai.config_visible = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Body
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            // Enable AI toggle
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
                                            .child(locale.t("setting_ai_enabled")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap_1()
                                            .child(
                                                if ai_enabled {
                                                    Button::new("ai-cfg-en-on").xsmall().primary()
                                                } else {
                                                    Button::new("ai-cfg-en-on").xsmall().outline()
                                                }
                                                .label(locale.setting_on())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_ai_enabled(true, cx);
                                                })),
                                            )
                                            .child(
                                                if !ai_enabled {
                                                    Button::new("ai-cfg-en-off").xsmall().primary()
                                                } else {
                                                    Button::new("ai-cfg-en-off").xsmall().outline()
                                                }
                                                .label(locale.setting_off())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_ai_enabled(false, cx);
                                                })),
                                            ),
                                    ),
                            )
                            // Readonly safety toggle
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
                                            .child(locale.t("setting_ai_readonly")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap_1()
                                            .child(
                                                if readonly_only {
                                                    Button::new("ai-cfg-ro-on").xsmall().primary()
                                                } else {
                                                    Button::new("ai-cfg-ro-on").xsmall().outline()
                                                }
                                                .label(locale.setting_on())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_ai_readonly_only(true, cx);
                                                })),
                                            )
                                            .child(
                                                if !readonly_only {
                                                    Button::new("ai-cfg-ro-off").xsmall().primary()
                                                } else {
                                                    Button::new("ai-cfg-ro-off").xsmall().outline()
                                                }
                                                .label(locale.setting_off())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_ai_readonly_only(false, cx);
                                                })),
                                            ),
                                    ),
                            )
                            // Base URL
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(locale.t("setting_ai_base_url")),
                                    )
                                    .child(Input::new(&self.ai.base_url_input).small()),
                            )
                            // Model
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(locale.t("setting_ai_model")),
                                    )
                                    .child(Input::new(&self.ai.model_input).small()),
                            )
                            // API Key
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(locale.t("setting_ai_api_key")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(Input::new(&self.ai.api_key_input).small()),
                                            )
                                            .when(has_saved_key, |el| {
                                                el.child(
                                                    Button::new("ai-cfg-key-clear")
                                                        .xsmall()
                                                        .ghost()
                                                        .label(locale.t("setting_bg_clear"))
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            this.clear_ai_api_key(window, cx);
                                                        })),
                                                )
                                            }),
                                    ),
                            ),
                    )
                    // Footer
                    .child(
                        div()
                            .px_4()
                            .py_2p5()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().secondary.opacity(0.35))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(match &ai_test_status {
                                        Some((true, _)) => cx.theme().green,
                                        Some((false, _)) => cx.theme().red,
                                        None => cx.theme().muted_foreground,
                                    })
                                    .child(match ai_test_status {
                                        Some((_, msg)) => msg,
                                        None if has_saved_key => locale.t("setting_ai_key_saved"),
                                        None => String::new(),
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1p5()
                                    .child(
                                        Button::new("ai-cfg-test-btn")
                                            .xsmall()
                                            .outline()
                                            .disabled(ai_testing)
                                            .label(if ai_testing {
                                                locale.testing_btn().to_string()
                                            } else {
                                                locale.t("setting_ai_test_btn")
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.test_ai_config(window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ai-cfg-save-btn")
                                            .xsmall()
                                            .primary()
                                            .label(locale.t("setting_ai_save_btn"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.save_ai_config(window, cx);
                                            })),
                                    ),
                            ),
                    ),
            )
    }
}
