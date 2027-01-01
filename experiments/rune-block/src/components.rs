//! Map the same inspector actions to Rune Kit in either demo.
use rune::{Color, El, TextStyle, col, el, hex, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Element {
    pub label: String,
    pub role: String,
    pub color: String,
    pub action: Option<Action>,
}

#[derive(Deserialize)]
pub struct Action {
    pub command: String,
    pub key: String,
    pub enabled: bool,
    pub x: u16,
    pub y: u16,
    pub width: u16,
}

pub fn ink(value: &str) -> Color {
    hex(value).unwrap_or(Color::WHITE)
}

pub fn native<S: 'static>(elements: &[Element], kit: &Kit, dispatch: fn(&mut S, &str)) -> El {
    let mut labels = col().gap(10.0).w(576.0);
    let mut buttons = row().gap(10.0);
    for element in elements {
        if let Some(action) = &element.action {
            let command = action.command.clone();
            let button = Button::new(element.label.clone())
                .control_size(ControlSize::Large)
                .variant(ButtonVariant::Outline)
                .disabled(!action.enabled)
                .on_press(move |state: &mut S| dispatch(state, &command))
                .build(kit)
                .key(action.command.clone());
            buttons = buttons.child(button);
            continue;
        }
        let font = match element.role.as_str() {
            "title" => TextStyle::new(29.0, 650.0),
            "body" => TextStyle::new(14.0, 400.0).mono(),
            "muted" => TextStyle::new(15.0, 450.0),
            _ => TextStyle::new(13.0, 600.0).mono(),
        };
        labels = labels.child(
            text(element.label.clone())
                .color(ink(&element.color))
                .font(font),
        );
    }
    labels.child(el().h(2.0)).child(buttons)
}
