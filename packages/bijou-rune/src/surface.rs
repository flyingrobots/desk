//! Convert the packed rows emitted by packSurface into Rune text grids.
use rune::{Color, GridRow, TextStyle, hex};
use serde::Deserialize;
use std::rc::Rc;

/// One row of a Bijou surface. All offsets are terminal cells, never bytes.
#[derive(Deserialize)]
pub struct CellRow {
    glyphs: Vec<(u16, u16, String, String, bool)>,
    fills: Vec<(u16, u16, String)>,
}

/// Shape each grapheme at its own cell origin. Reconstruct a plain reading
/// line as well so assistive technology receives more than the spacer text.
pub fn grid_rows(columns: u16, rows: &[CellRow], height: f32, points: f32) -> Vec<Rc<GridRow>> {
    let blank = " ".repeat(usize::from(columns));
    let style = TextStyle::new(points, 400.).mono().lh(height);
    let bold = TextStyle::new(points, 700.).mono().lh(height);
    rows.iter()
        .map(|data| {
            let mut line = GridRow::new(blank.clone(), Vec::new(), style);
            for (start, end, bg) in &data.fills {
                line = line.fill(*start, *end, hex(bg).unwrap_or(Color::BLACK));
            }
            let mut reading = String::new();
            let mut column = 0;
            for (x, width, glyph, fg, strong) in &data.glyphs {
                reading.push_str(&" ".repeat(usize::from(x.saturating_sub(column))));
                reading.push_str(glyph);
                column = x.saturating_add(*width);
                line = line.cell(
                    *x,
                    *width,
                    glyph.clone(),
                    if *strong { bold } else { style },
                    hex(fg).unwrap_or(Color::WHITE),
                );
            }
            Rc::new(line.reading_line(reading))
        })
        .collect()
}
