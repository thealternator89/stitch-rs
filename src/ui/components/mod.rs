pub mod auth_modal;
pub mod autocomplete_input;
pub mod chat_feed;
pub mod chat_input;
pub mod file_actions;
pub mod markdown_view;
pub mod model_dropdown;
pub mod page_header;
pub mod session_context;
pub mod ticket_card;
pub mod timeout_modal;
pub mod tool_guide;
pub mod tool_reset;
pub mod update_modal;
pub mod usage_toast;

pub use autocomplete_input::{
    AutocompleteEvent, AutocompleteInput, AutocompleteOption, DirectIdMode,
};
pub use chat_feed::{
    ChatSender, render_copilot_chat_bubble, render_feed_empty_spinner,
    render_feed_working_indicator, render_status_feed_pill, render_suggestion_chips,
    render_user_chat_bubble,
};
pub use chat_input::{
    bind_chat_input_keys, new_chat_input_state, render_chat_input, should_submit_chat_input,
};
pub use file_actions::{
    CopyFeedbackState, browse_single_directory, copy_text_with_feedback, save_markdown_file_dialog,
    suggested_markdown_file_name,
};
pub use markdown_view::MarkdownView;
#[allow(unused_imports)]
pub use model_dropdown::{ModelDropdown, ModelDropdownEvent, ModelDropdownMode};
pub use page_header::render_tool_header;
pub use session_context::{
    display_repo_name, render_active_error_banner, render_context_pill, render_inline_error_box,
    render_inline_success_box, render_notice_banner, summarize_single_line,
};
pub use ticket_card::{render_fetched_ticket_card, ticket_id_mode_for};
pub use timeout_modal::open_timeout_modal;
pub use tool_guide::{has_tool_guide, open_tool_guide_modal, render_tool_guide_button};
pub use tool_reset::{
    ResetState, normalize_default_model, open_reset_confirm_modal, render_tool_reset_button,
};
pub use update_modal::open_update_modal;
pub use usage_toast::{
    UsageToastData, cache_percentage, format_multiplier, format_token_count,
    render_usage_stats_toast,
};
