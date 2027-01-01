//! Switch between a Bijou surface and Rune Kit controls in one Rune window.
#![forbid(unsafe_code)]

mod bridge;
mod components;
use components::{ink, native};
#[cfg(test)]
mod tests;

use bijou_rune::{CellTurn, grid_rows};
use bridge::{Bridge, Frame, Presentation};
use rune::{AppSpec, Cx, El, Key, TextStyle, col, el, grid, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

const SIZE: (f32, f32) = (736.0, 494.0);
const FLIP: &str = "inspect.flip";
type State = Result<(Bridge, Frame, CellTurn), String>;

fn start() -> State {
    let bridge = Bridge::start()?;
    let frame = bridge.read()?;
    Ok((bridge, frame, CellTurn::new(false)))
}

fn dispatch(state: &mut State, command: &str) {
    let Ok((bridge, frame, _)) = state else {
        return;
    };
    match bridge.send(command) {
        Ok(next)
            if command == FLIP
                && (next.commit != frame.commit
                    || next.receipt == frame.receipt
                    || next.presentation == frame.presentation) =>
        {
            *state = Err("Switch lost the selected revision".into())
        }
        Ok(next) => *frame = next,
        Err(error) => *state = Err(error),
    }
}

fn terminal(frame: &Frame) -> El {
    const W: f32 = 9.5;
    const H: f32 = 22.0;
    let rows = grid_rows(frame.columns, &frame.rows, H, 15.);
    let mut panel = el().child(grid(frame.columns, W, H, rows));
    for element in &frame.elements {
        if let Some(action) = &element.action
            && action.enabled
        {
            let command = action.command.clone();
            let hit = el()
                .absolute(f32::from(action.x) * W, f32::from(action.y) * H)
                .size(f32::from(action.width) * W, H)
                .key(command.clone())
                .role("button")
                .label(element.label.clone())
                .focusable(true)
                .on_press(move |state: &mut State| dispatch(state, &command));
            panel = panel.child(hit);
        }
    }
    panel
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let (frame, turn) = match state {
        Ok((_, frame, turn)) => (frame, turn),
        Err(message) => {
            return col()
                .w_full()
                .h_full()
                .center()
                .child(text(message.clone()).color(ink("#ff9c99")));
        }
    };
    turn.present(
        frame.presentation == Presentation::Native,
        [9.5, 22.0],
        cx.is_reduced_motion(),
        || face(frame, Presentation::Bijou),
        || face(frame, Presentation::Native),
    )
}

fn face(frame: &Frame, presentation: Presentation) -> El {
    let root = col()
        .w_full()
        .h_full()
        .center()
        .gap(17.0)
        .fill(ink("#0a101b"));
    let kit = Kit::neutral(true);
    let (mode, switch, content) = match presentation {
        Presentation::Bijou => ("Bijou TUI", "Switch to Rune", terminal(frame)),
        Presentation::Native => (
            "Rune native",
            "Switch to Bijou",
            native(&frame.elements, &kit, dispatch),
        ),
    };
    let header = row()
        .w(660.0)
        .center_y()
        .gap(12.0)
        .child(
            text("Desk")
                .font(TextStyle::new(22.0, 700.0))
                .color(ink("#f4f7ff")),
        )
        .child(
            text("/   WARP inspector")
                .font(TextStyle::new(16.0, 500.0))
                .color(ink("#a2b1ca")),
        )
        .child(el().grow(1.0))
        .child(el().size(7.0, 7.0).radius(4.0).fill(ink("#7ce7c4")))
        .child(
            text(mode)
                .font(TextStyle::new(14.0, 550.0))
                .color(ink("#7ce7c4")),
        )
        .child(
            Button::new(switch)
                .control_size(ControlSize::Large)
                .variant(ButtonVariant::Contrast)
                .on_press(|state: &mut State| dispatch(state, FLIP))
                .build(&kit)
                .key(FLIP),
        );
    let card = col()
        .size(664.0, 330.0)
        .radius(16.0)
        .fill(ink("#131d2e"))
        .border(1.0, ink("#2a3850"))
        .center()
        .child(content);
    let footer = row()
        .w(656.0)
        .center_y()
        .child(
            text("V   Switch view       [   Older       ]   Newer")
                .font(TextStyle::new(13.0, 450.0).mono())
                .color(ink("#a2b1ca")),
        )
        .child(el().grow(1.0))
        .child(
            text("Sample project")
                .font(TextStyle::new(13.0, 400.0))
                .color(ink("#a2b1ca")),
        );
    root.child(header).child(card).child(footer)
}

fn main() {
    rune::run(AppSpec {
        min_size: Some(SIZE),
        poll: Some(|s: &mut State, _, tx| {
            s.as_mut().is_ok_and(|(_, frame, turn)| {
                turn.poll(frame.presentation == Presentation::Native, tx)
            })
        }),
        scenes: &[
            ("native", |s| dispatch(s, FLIP)),
            ("middle", |s| dispatch(s, "inspect.parent")),
            ("middle-native", |s| {
                dispatch(s, "inspect.parent");
                dispatch(s, FLIP);
            }),
        ],
        on_key: Some(|state, ev, _| {
            let Key::Text(key) = &ev.key else {
                return false;
            };
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            if key.eq_ignore_ascii_case("v") {
                dispatch(state, FLIP);
                return true;
            }
            let command = state.as_ref().ok().and_then(|(_, frame, _)| {
                frame
                    .elements
                    .iter()
                    .filter_map(|e| e.action.as_ref())
                    .find(|a| a.enabled && a.key == *key)
                    .map(|a| a.command.clone())
            });
            if let Some(cmd) = command {
                dispatch(state, &cmd);
                return true;
            }
            false
        }),
        ..AppSpec::new("Desk · WARP inspector", SIZE, start, view)
    });
}
