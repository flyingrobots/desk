//! Draw the terminal face and map its hit targets with the displayed cell size.
use super::{Screen, State, invoke, send};
use rune::{El, Tx, el, grid};
use serde_json::json;

pub(super) fn terminal(screen: &Screen, [dx, dy]: [f32; 2]) -> El {
    let cells = grid(screen.columns, dx, dy, screen.rows.clone())
        .key("desk.grid")
        .on_press(move |state: &mut State, tx: &mut Tx| {
            if let Some(at) = tx.press_point() {
                send(
                    state,
                    json!({"type":"click","col":(at.x / dx).floor(),"row":(at.y / dy).floor()}),
                );
            }
        });
    let mut body = el().child(cells);
    if let Some(scene) = &screen.scene
        && scene.page == "inspector"
    {
        for item in &scene.elements {
            if let Some(action) = &item.action
                && action.enabled
            {
                let command = action.command.clone();
                body = body.child(
                    el().key(command.clone())
                        .label(format!("{} ({})", item.label, action.key))
                        .absolute(f32::from(action.x) * dx, f32::from(action.y) * dy)
                        .size(f32::from(action.width) * dx, dy)
                        .on_press(move |state: &mut State| invoke(state, &command)),
                );
            }
        }
    }
    body
}
