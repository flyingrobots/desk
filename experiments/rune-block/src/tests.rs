//! Hit-test the rendered controls through Rune, including the Bijou cell rectangles.
use super::{FLIP, Frame, Presentation, SIZE, State, start, view};
use rune::{Env, Runtime};

fn click(rt: &mut Runtime<State>, id: &str) -> Result<(), String> {
    let (x, y) = rt.find(id).ok_or_else(|| format!("Missing {id}"))?;
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    Ok(())
}

fn frame(rt: &Runtime<State>) -> Result<&Frame, String> {
    rt.state
        .as_ref()
        .map(|(_, frame, _)| frame)
        .map_err(Clone::clone)
}

#[test]
fn pointer_switch_keeps_the_selected_commit_in_both_directions() -> Result<(), String> {
    let mut rt = Runtime::new(start(), view, SIZE, Env::new(true, 2.0));
    rt.frame(0.0);
    assert_eq!(frame(&rt)?.presentation, Presentation::Bijou);
    let head = frame(&rt)?.commit.clone();
    click(&mut rt, "inspect.parent")?;
    let middle = frame(&rt)?.commit.clone();
    assert_ne!(head, middle, "Bijou's Older hit rectangle navigates");
    let before = frame(&rt)?.receipt.clone();
    click(&mut rt, FLIP)?;
    assert_eq!(frame(&rt)?.presentation, Presentation::Native);
    assert_ne!(
        frame(&rt)?.receipt,
        before,
        "Switch requires its own Echo receipt"
    );
    assert_eq!(frame(&rt)?.commit, middle);
    click(&mut rt, "inspect.child")?;
    assert_eq!(frame(&rt)?.commit, head, "Rune's Newer button navigates");
    click(&mut rt, FLIP)?;
    assert_eq!(frame(&rt)?.presentation, Presentation::Bijou);
    assert_eq!(frame(&rt)?.commit, head);
    Ok(())
}
