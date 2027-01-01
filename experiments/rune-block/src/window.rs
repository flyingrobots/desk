//! Host the live Bijou surface and native views of the same Desk session.
#![forbid(unsafe_code)]

mod pages;
mod stage;
mod terminal;
mod window_io;

use bijou_rune::{Block, CellRow, CellTurn, grid_rows};

use pages::widgets;
use rune::{App, AppSpec, Chrome, Cx, El, GridRow, Key, Tx, col, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::Deserialize;
use serde_json::json;
use std::rc::Rc;
use terminal::terminal;
use window_io::Pipe;

const CELL_H: f32 = 18.0;
const SIZE: (f32, f32) = (900., 612.);

#[derive(Deserialize)]
struct Scene {
    page: String,
    receipt: String,
    presentation: String,
    root: Block,
    shortcut: String,
    dock: bool,
    elements: Vec<HitLabel>,
}

#[derive(Deserialize)]
struct HitLabel {
    label: String,
    action: Option<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    command: String,
    key: String,
    enabled: bool,
    x: u16,
    y: u16,
    width: u16,
}

#[derive(Deserialize)]
struct Frame {
    columns: u16,
    rows: Vec<CellRow>,
    scene: Option<Scene>,
}

struct Screen {
    columns: u16,
    rows: Vec<Rc<GridRow>>,
    scene: Option<Scene>,
}

impl From<Frame> for Screen {
    fn from(frame: Frame) -> Self {
        let rows = grid_rows(frame.columns, &frame.rows, CELL_H, 14.);
        Self {
            columns: frame.columns,
            rows,
            scene: frame.scene,
        }
    }
}

type State = Result<(Pipe, Screen, CellTurn), String>;

fn ink(value: &str) -> rune::Color {
    rune::hex(value).unwrap_or(rune::Color::WHITE)
}

// Only an ordinary interactive launch can join the real room. Rune tooling
// (including --script, --video and --snap) must never submit real prompts.
fn live_launch(args: &[std::ffi::OsString]) -> Result<bool, &'static str> {
    match args {
        [] => Ok(true),
        [arg] if arg == "--live" => Ok(true),
        _ if args.iter().any(|arg| arg == "--live") => {
            Err("Run Desk on its own for live chat. Scripted captures use the offline preview.")
        }
        _ => Ok(false),
    }
}

fn live() -> bool {
    live_launch(&std::env::args_os().skip(1).collect::<Vec<_>>()).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    })
}

fn start() -> State {
    let (pipe, frame) = Pipe::open(live())?;
    let native = selected(&frame.scene);
    Ok((pipe, frame.into(), CellTurn::new(native)))
}

fn send(state: &mut State, event: serde_json::Value) {
    if let Ok((pipe, ..)) = state
        && let Err(error) = pipe.send(event)
    {
        *state = Err(error);
    }
}

fn invoke(state: &mut State, command: &str) {
    if let Ok((_, screen, _)) = state
        && let Some(scene) = &screen.scene
    {
        let request = json!({"type":"action","command":command,"basis":scene.receipt});
        send(state, request);
    }
}

fn key(state: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    let mods = event.mods;
    if mods.logo {
        return false;
    }
    let key = match &event.key {
        Key::Text(s) => s.clone(),
        Key::Function(n) => format!("f{n}"),
        Key::Command(c) if mods.ctrl => c.to_string(),
        Key::Enter => "enter".into(),
        Key::Tab => "tab".into(),
        Key::Escape => "escape".into(),
        Key::Backspace => "backspace".into(),
        Key::Delete => "delete".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        _ => return false,
    };
    send(
        state,
        json!({"type":"key","key":key,"ctrl":mods.ctrl,"shift":mods.shift,"alt":mods.alt}),
    );
    // Only the next presented frame changes the UI.
    if state.is_ok() {
        tx.live_only();
    }
    true
}

fn selected(scene: &Option<Scene>) -> bool {
    scene.as_ref().is_some_and(|s| s.presentation == "native")
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let root = col()
        .w_full()
        .h_full()
        .center()
        .fill(ink("#0a101b"))
        .on_layout(|state: &mut State, [_, _, width, height]| {
            send(
                state,
                json!({"type":"resize","width":width,"height":height}),
            );
        });
    let (screen, turn) = match state {
        Ok((_, screen, turn)) => (screen, turn),
        Err(message) => return root.child(text(message.clone()).color(ink("#ff9c99"))),
    };
    // The window can change between two complete bridge frames. Fit the
    // displayed frame to the current drawable and use its pitch for hits too.
    let (width, height) = cx.window_size();
    let pitch = [
        width / f32::from(screen.columns.max(1)),
        height / f32::from(u16::try_from(screen.rows.len()).unwrap_or(u16::MAX).max(1)),
    ];
    let Some(scene) = &screen.scene else {
        return root.child(terminal(screen, pitch));
    };
    let face = |native: bool, content: El| {
        let (id, name) = if native {
            ("native", "Bijou")
        } else {
            ("bijou", "Rune")
        };
        col()
            .key(format!("{}.{}", scene.page, id))
            .w_full()
            .h_full()
            .center()
            .fill(ink("#0a101b"))
            .child(content)
            .child(
                Button::new(format!("Switch to {name}  ·  {}", scene.shortcut))
                    .variant(ButtonVariant::Contrast)
                    .on_press(|state: &mut State| invoke(state, "view.flip"))
                    .build(&Kit::neutral(true))
                    .key("view.flip")
                    .absolute(
                        (width - 174.).max(0.),
                        if scene.dock {
                            (height - 72.).max(0.)
                        } else {
                            12.
                        },
                    ),
            )
    };
    root.child(turn.present(
        selected(&screen.scene),
        pitch,
        cx.is_reduced_motion(),
        || face(false, terminal(screen, pitch)),
        || face(true, widgets(scene, pitch, cx.is_reduced_motion())),
    ))
}

fn poll(state: &mut State, _: f64, tx: &mut Tx) -> bool {
    let Ok((pipe, screen, turn)) = state else {
        return false;
    };
    if screen
        .scene
        .as_ref()
        .is_some_and(|scene| scene.page == "boot")
    {
        pages::prewarm(tx);
    }
    let fresh = match pipe.take() {
        Ok(Some(frame)) => {
            if frame.scene.as_ref().map(|s| &s.page) != screen.scene.as_ref().map(|s| &s.page) {
                *turn = CellTurn::new(selected(&frame.scene));
            }
            *screen = frame.into();
            true
        }
        Ok(None) => false,
        Err(error) if error.is_empty() => {
            tx.quit();
            return false;
        }
        Err(error) => {
            *state = Err(error);
            return true;
        }
    };
    turn.poll(selected(&screen.scene), tx) || fresh
}

fn main() {
    App::new(AppSpec {
        min_size: Some((720., 432.)),
        setup: Some(|s: &mut State, waker| {
            if let Ok((pipe, ..)) = s {
                pipe.setup(waker);
            }
        }),
        poll: Some(poll),
        on_key: Some(key),
        ..AppSpec::new(
            if live() {
                "Desk  ·  Live room"
            } else {
                "Desk  ·  Bijou on Rune  ·  Offline preview"
            },
            SIZE,
            start,
            view,
        )
    })
    // Give macOS sole ownership of title-bar double-clicks. Rune otherwise
    // synthesizes zoom for empty hits in the full-size content band.
    .chrome(Chrome {
        full_size_content: false,
        ..Chrome::DEFAULT
    })
    .run();
}

#[cfg(test)]
mod viewport_tests;

#[cfg(test)]
mod tests {
    use super::live_launch;

    #[test]
    fn normal_launch_joins_the_room_and_preserves_the_explicit_live_alias() {
        assert_eq!(live_launch(&[]), Ok(true));
        assert_eq!(live_launch(&["--live".into()]), Ok(true));
    }

    #[test]
    fn captures_and_previews_never_join_the_room() {
        for flag in ["--offline", "--script", "--snap", "--video", "--unknown"] {
            assert_eq!(live_launch(&[flag.into()]), Ok(false));
            assert!(live_launch(&[flag.into(), "--live".into()]).is_err());
        }
    }
}
