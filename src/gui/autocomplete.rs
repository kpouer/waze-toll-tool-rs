use egui::{
    Key, Modifiers, Popup, PopupCloseBehavior, Response, ScrollArea, SetOpenCommand, TextEdit, Ui,
};

/// Maximum number of suggestions rendered in the popup.
const MAX_SUGGESTIONS: usize = 200;

/// Single line text field with a suggestion popup.
///
/// The popup lists the `candidates` containing the typed text (case-insensitive).
/// A suggestion can be picked with the mouse, or with the Up/Down arrows and Enter.
/// The field fills the available width and shows `hint` while empty.
pub(crate) fn autocomplete(
    ui: &mut Ui,
    id_salt: &str,
    text: &mut String,
    hint: &str,
    candidates: &[String],
) -> Response {
    let edit_id = ui.make_persistent_id(id_salt);
    let popup_id = edit_id.with("popup");
    let selected_id = edit_id.with("selected");

    let query = text.to_uppercase();
    let matches: Vec<&String> = candidates
        .iter()
        .filter(|candidate| candidate.to_uppercase().contains(&query))
        .take(MAX_SUGGESTIONS)
        .collect();

    let mut selected: Option<usize> = ui.data(|d| d.get_temp(selected_id)).flatten();
    let popup_open = Popup::is_id_open(ui.ctx(), popup_id);

    // Keyboard navigation, consumed before the TextEdit sees the keys.
    if popup_open && ui.memory(|m| m.has_focus(edit_id)) && !matches.is_empty() {
        let (down, up) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
            )
        });
        if down {
            selected = Some(selected.map_or(0, |s| (s + 1).min(matches.len() - 1)));
        }
        if up {
            selected = selected.and_then(|s| s.checked_sub(1));
        }
    }
    if selected.is_some_and(|s| s >= matches.len()) {
        selected = None;
    }

    let mut response = ui.add(
        TextEdit::singleline(text)
            .id(edit_id)
            .hint_text(hint)
            .desired_width(ui.available_width()),
    );

    if response.changed() {
        selected = None;
    }

    let mut picked: Option<String> = None;
    if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        picked = selected.and_then(|s| matches.get(s)).map(|s| (*s).clone());
    }

    let popup_hovered = ui
        .ctx()
        .read_response(popup_id)
        .is_some_and(|r| r.contains_pointer());
    let command = if picked.is_some() {
        Some(false)
    } else if response.gained_focus() || response.changed() || response.clicked() {
        Some(true)
    } else if !response.has_focus() && !popup_hovered {
        Some(false)
    } else {
        None
    };

    if picked.is_none() && !matches.is_empty() {
        Popup::from_response(&response)
            .id(popup_id)
            .open_memory(command.map(SetOpenCommand::Bool))
            .close_behavior(PopupCloseBehavior::IgnoreClicks)
            .width(response.rect.width())
            .show(|ui| {
                ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                    for (index, candidate) in matches.iter().enumerate() {
                        let is_selected = selected == Some(index);
                        let item = ui.selectable_label(is_selected, candidate.as_str());
                        if is_selected {
                            item.scroll_to_me(None);
                        }
                        if item.clicked() {
                            picked = Some((*candidate).clone());
                        }
                    }
                });
            });
    } else {
        Popup::close_id(ui.ctx(), popup_id);
    }

    if let Some(value) = picked {
        *text = value;
        selected = None;
        Popup::close_id(ui.ctx(), popup_id);
        response.mark_changed();
    }

    ui.data_mut(|d| d.insert_temp::<Option<usize>>(selected_id, selected));
    response
}
