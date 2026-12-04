use gpui_kit::component::input::{Enter, InputEvent, Textarea, TextareaState};
use gpui_kit::{
    App, Context, Div, Entity, InteractiveElement as _, KeyBinding, ParentElement as _,
    SharedString, Styled as _, Window, div,
};

pub const CHAT_INPUT_KEY_CONTEXT: &str = "ChatInput";
const CHAT_INPUT_MIN_ROWS: usize = 1;
const CHAT_INPUT_MAX_ROWS: usize = 6;

/// Keybindings for chat composers: `Cmd+Enter` and `Ctrl+Enter` insert a newline
/// instead of submitting by setting `shift: true` on `input::Enter`.
pub fn chat_input_key_bindings() -> [KeyBinding; 2] {
    [
        KeyBinding::new(
            "cmd-enter",
            Enter {
                secondary: true,
                shift: true,
            },
            Some("ChatInput > Input"),
        ),
        KeyBinding::new(
            "ctrl-enter",
            Enter {
                secondary: true,
                shift: true,
            },
            Some("ChatInput > Input"),
        ),
    ]
}

/// Registers chat input keybindings. Must be called after `gpui_kit::init(cx)`
/// so these bindings take precedence over `gpui-base`'s `secondary-enter` binding.
pub fn bind_chat_input_keys(cx: &mut App) {
    cx.bind_keys(chat_input_key_bindings());
}

/// Creates an auto-growing multi-line `TextareaState` configured to submit on plain `Enter`.
pub fn new_chat_input_state(
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<TextareaState>,
) -> TextareaState {
    TextareaState::new(window, cx)
        .auto_grow(CHAT_INPUT_MIN_ROWS, CHAT_INPUT_MAX_ROWS)
        .submit_on_enter(true)
        .placeholder(placeholder)
}

/// Returns `true` only when plain `Enter` (no `Shift` or `Cmd`/`Ctrl` secondary modifier)
/// was pressed, so modifier+Enter inserts a newline without sending.
pub fn should_submit_chat_input(event: &InputEvent) -> bool {
    matches!(
        event,
        InputEvent::PressEnter {
            secondary: false,
            shift: false,
        }
    )
}

/// Renders a chat `Textarea` inside the `ChatInput` key context.
pub fn render_chat_input(state: &Entity<TextareaState>, disabled: bool) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .key_context(CHAT_INPUT_KEY_CONTEXT)
        .child(Textarea::new(state).disabled(disabled))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{KeyContext, Keymap, Keystroke};

    fn resolve_enter(keymap: &Keymap, keystroke: &str, contexts: &[KeyContext]) -> (bool, bool) {
        let parsed = Keystroke::parse(keystroke).expect("valid keystroke");
        let (bindings, _) = keymap.bindings_for_input(&[parsed], contexts);
        let first = bindings.first().expect("expected matching binding");
        let enter = first
            .action()
            .as_any()
            .downcast_ref::<Enter>()
            .expect("expected Enter action");
        (enter.secondary, enter.shift)
    }

    #[test]
    fn should_submit_only_on_plain_enter() {
        assert!(should_submit_chat_input(&InputEvent::PressEnter {
            secondary: false,
            shift: false,
        }));
        assert!(!should_submit_chat_input(&InputEvent::PressEnter {
            secondary: true,
            shift: false,
        }));
        assert!(!should_submit_chat_input(&InputEvent::PressEnter {
            secondary: false,
            shift: true,
        }));
        assert!(!should_submit_chat_input(&InputEvent::PressEnter {
            secondary: true,
            shift: true,
        }));
        assert!(!should_submit_chat_input(&InputEvent::Change));
        assert!(!should_submit_chat_input(&InputEvent::Focus));
        assert!(!should_submit_chat_input(&InputEvent::Blur));
    }

    #[test]
    fn chat_input_bindings_override_secondary_enter_for_newline() {
        let mut keymap = Keymap::default();
        keymap.add_bindings([
            KeyBinding::new(
                "enter",
                Enter {
                    secondary: false,
                    shift: false,
                },
                Some("Input"),
            ),
            KeyBinding::new(
                "shift-enter",
                Enter {
                    secondary: false,
                    shift: true,
                },
                Some("Input"),
            ),
            KeyBinding::new(
                "secondary-enter",
                Enter {
                    secondary: true,
                    shift: false,
                },
                Some("Input"),
            ),
        ]);
        keymap.add_bindings(chat_input_key_bindings());

        let chat_contexts = [
            KeyContext::parse(CHAT_INPUT_KEY_CONTEXT).expect("valid ChatInput context"),
            KeyContext::parse("Input").expect("valid Input context"),
        ];

        assert_eq!(
            resolve_enter(&keymap, "enter", &chat_contexts),
            (false, false)
        );
        assert_eq!(
            resolve_enter(&keymap, "shift-enter", &chat_contexts),
            (false, true)
        );
        assert_eq!(
            resolve_enter(&keymap, "cmd-enter", &chat_contexts),
            (true, true)
        );
        assert_eq!(
            resolve_enter(&keymap, "ctrl-enter", &chat_contexts),
            (true, true)
        );

        let non_chat_contexts = [KeyContext::parse("Input").expect("valid Input context")];
        assert_eq!(
            resolve_enter(&keymap, "secondary-enter", &non_chat_contexts),
            (true, false)
        );
    }
}
