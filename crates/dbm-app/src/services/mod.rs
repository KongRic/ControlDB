pub mod ai_client;
pub mod driver_pool;
pub mod file_dialog;
pub mod sql_completion;
pub mod ssh_tunnel;

pub use ai_client::{
    AgentAction, AiChatMessage, AiRequestConfig, EditorWriteMode, build_schema_system_prompt,
    chat_completion_stream, extract_sql_from_reply, format_query_result_for_llm,
    parse_agent_action, test_ai_connection,
};
pub use driver_pool::DriverPool;
pub use sql_completion::{
    COMPLETION_VISIBLE_ROWS, CompletionKind, CompletionMatch, compute_completions,
    detect_qualifier_database,
};
