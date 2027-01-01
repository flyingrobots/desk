//! Exercise the actual Rune layout before the resized Bijou frame arrives.
use super::{CellTurn, Pipe, SIZE, view};
use rune::{Env, Runtime};

#[test]
fn resizing_fills_the_viewport_before_the_next_bridge_frame() -> Result<(), String> {
    let (pipe, frame) = Pipe::open(false)?;
    let state = Ok((pipe, frame.into(), CellTurn::new(false)));
    let mut rt = Runtime::new(state, view, SIZE, Env::new(true, 2.0));
    rt.frame(0.);
    rt.set_viewport((2561., 1513.), 2.);
    rt.frame(0.05);
    let grid = rt
        .elements()
        .into_iter()
        .find(|item| item.key.as_deref() == Some("desk.grid"))
        .ok_or("missing Bijou grid")?;
    assert_eq!(
        grid.rect,
        [0., 0., 2561., 1513.],
        "grid must reach every edge"
    );
    Ok(())
}
