//! Keep local text editing ahead of application-level shortcuts.
use gpui::{App, Global, KeyBinding, KeyDownEvent, Keystroke, actions};

actions!(velorra_text, [Undo, Redo, Backspace, Delete]);
struct EditingBindings;
impl Global for EditingBindings {}

pub(crate) fn init(cx: &mut App) {
    if cx.try_global::<EditingBindings>().is_some() {
        return;
    }
    cx.set_global(EditingBindings);
    for context in ["VelorraTextInput", "VelorraTextArea"] {
        cx.bind_keys([
            KeyBinding::new("cmd-z", Undo, Some(context)),
            KeyBinding::new("ctrl-z", Undo, Some(context)),
            KeyBinding::new("cmd-shift-z", Redo, Some(context)),
            KeyBinding::new("ctrl-shift-z", Redo, Some(context)),
            KeyBinding::new("ctrl-y", Redo, Some(context)),
            KeyBinding::new("backspace", Backspace, Some(context)),
            KeyBinding::new("delete", Delete, Some(context)),
        ]);
    }
}

pub(crate) fn event(key: &'static str) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke::parse(key).expect("fixed editing shortcut"),
        is_held: false,
        prefer_character_input: false,
    }
}
