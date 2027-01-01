//! Lower a semantic tree using explicit geometry, bound commands and optional
//! app-defined graphics. The native side owns no selection or editing model.
use crate::{CellRow, grid_rows};
use rune::{Color, El, LineCap, Shape, TextStyle, canvas, el, grid, hex, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use serde::Deserialize;

#[derive(Deserialize)]
struct Image {
    columns: u16,
    rows: Vec<CellRow>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Block {
    pub name: String,
    pub role: String,
    #[serde(rename = "box")]
    pub bounds: Option<[f32; 4]>,
    pub label: String,
    pub tone: String,
    pub color: String,
    pub palette: Vec<String>,
    pub command: Option<String>,
    pub active: bool,
    pub light: bool,
    pub value: f32,
    pub samples: Vec<f32>,
    pub points: Vec<[f32; 5]>,
    pub faces: Vec<[usize; 3]>,
    pub children: Vec<Block>,
    image: Option<Image>,
}

pub struct BlockRenderer<S> {
    pub pitch: [f32; 2],
    pub dispatch: fn(&mut S, &str),
    pub graphics: fn(&Block, [f32; 2]) -> Option<El>,
}

struct Theme {
    light: bool,
    kit: Kit,
}

impl Theme {
    fn ink(&self, tone: &str) -> Color {
        let (dark, light) = match tone {
            "muted" => ("#a9a3a0", "#635e58"),
            "accent" => ("#ffac7c", "#a34713"),
            "success" => ("#7ed2a6", "#25613c"),
            "error" => ("#ff8980", "#95251e"),
            "warning" => ("#ffcf79", "#784d00"),
            "card" => ("#383838", "#e6e1db"),
            "panel" => ("#2a2a2a", "#faf6ef"),
            "base" => ("#242424", "#f5f2eb"),
            "line" => ("#4a4948", "#d4ccc4"),
            _ => ("#f4efeb", "#282623"),
        };
        hex(if self.light { light } else { dark }).unwrap_or(Color::WHITE)
    }
}

impl<S: 'static> BlockRenderer<S> {
    pub fn render(&self, root: &Block) -> El {
        let theme = Theme {
            light: root.light,
            kit: Kit::neutral(!root.light),
        };
        let [_, _, cols, rows] = root.bounds.unwrap_or_default();
        let size = [cols * self.pitch[0], rows * self.pitch[1]];
        self.build(root, size, &theme)
            .fill(theme.ink("base"))
            .size(size[0], size[1])
    }

    fn build(&self, node: &Block, [w, h]: [f32; 2], theme: &Theme) -> El {
        let accent = theme.ink("accent");
        let outline = if node.active {
            accent
        } else {
            theme.ink("line")
        };
        let color = hex(&node.color).unwrap_or_else(|| theme.ink(&node.tone));
        let mut body = match node.role.as_str() {
            "" | "group" => el(),
            "panel" => el().fill(theme.ink("panel")).radius(9.).border(1., outline),
            "card" | "input" => el().fill(theme.ink("card")).radius(6.).border(1., outline),
            "shade" => el().fill(Color::BLACK.alpha(0.60)).on_press(|_: &mut S| {}),
            "swatch" => el().fill(color).radius(6.).border(1., outline),
            "button" => self.button(node, h, theme),
            "subtitle" => row().center().child(
                text(node.label.clone())
                    .font(TextStyle::new(15., if node.active { 650. } else { 480. }).lh(18.))
                    .color(color.alpha(node.value.clamp(0., 1.)))
                    .max_lines(1),
            ),
            "heading" | "text" => {
                let style = if node.role == "heading" {
                    TextStyle::new(18., 660.)
                } else {
                    TextStyle::new(13., 450.).lh(17.)
                };
                row().center_y().child(
                    text(node.label.clone())
                        .font(style)
                        .color(color)
                        .w(w)
                        .max_lines(if h >= 34. { 2 } else { 1 }),
                )
            }
            "art" => {
                if let Some(image) = &node.image {
                    let rows = grid_rows(image.columns, &image.rows, self.pitch[1], 14.);
                    el().child(grid(image.columns, self.pitch[0], self.pitch[1], rows))
                } else {
                    el()
                }
            }
            "meter" => {
                let level = node.value.clamp(0., 1.);
                let mut meter = el().fill(theme.ink("card")).radius(4.).child(
                    el().absolute(0., 0.).size(level * w, h).fill(
                        if node.active {
                            accent
                        } else {
                            theme.ink("success")
                        }
                        .alpha(0.35),
                    ),
                );
                if !node.label.is_empty() {
                    meter = meter.child(
                        row().w_full().h_full().center().child(
                            text(node.label.clone())
                                .font(TextStyle::new(11., 620.))
                                .color(theme.ink("normal")),
                        ),
                    );
                }
                meter
            }
            "wave" => waveform(&node.samples, w, h, color),
            _ => (self.graphics)(node, [w, h])
                .unwrap_or_else(|| text(format!("Unsupported block: {}", node.name))),
        };
        for (index, child) in node.children.iter().enumerate() {
            let [dx, dy] = self.pitch;
            let [x, y, cw, ch] = child.bounds.map_or([0., 0., w, h], |[a, b, c, d]| {
                [a * dx, b * dy, c * dx, d * dy]
            });
            if cw <= 0. || ch <= 0. || x >= w || y >= h || x + cw <= 0. || y + ch <= 0. {
                continue;
            }
            let id = child
                .command
                .clone()
                .unwrap_or_else(|| format!("{}-{index}", child.name));
            let element = self
                .build(child, [cw, ch], theme)
                .absolute(x, y)
                .size(cw, ch)
                .key(id);
            body = body.child(element);
        }
        if node.bounds.is_some() {
            body.clip_soft(0.)
        } else {
            body
        }
    }

    fn button(&self, node: &Block, h: f32, theme: &Theme) -> El {
        let dispatch = self.dispatch;
        let command = node.command.clone();
        let size = if h < 23. {
            ControlSize::Mini
        } else if h < 30. {
            ControlSize::Small
        } else {
            ControlSize::Regular
        };
        Button::new(node.label.clone())
            .control_size(size)
            .variant(if node.active {
                ButtonVariant::Contrast
            } else if h < 22. {
                ButtonVariant::Ghost
            } else {
                ButtonVariant::Outline
            })
            .disabled(command.is_none())
            .on_press(move |s: &mut S| {
                if let Some(id) = command.as_ref() {
                    dispatch(s, id);
                }
            })
            .build(&theme.kit)
    }
}

fn waveform(samples: &[f32], w: f32, h: f32, ink: Color) -> El {
    let mut shape = Shape::new().line(
        [0., h / 2.],
        [w, h / 2.],
        1.,
        LineCap::Butt,
        ink.alpha(0.26),
    );
    let dx = w / (samples.len().saturating_sub(1).max(1) as f32);
    let mut x = 0.;
    for pair in samples.windows(2) {
        let y = |value: f32| h * (0.5 - 0.46 * value.clamp(-1., 1.));
        shape = shape.line(
            [x, y(pair[0])],
            [x + dx, y(pair[1])],
            1.6,
            LineCap::Round,
            ink,
        );
        x += dx;
    }
    canvas(shape)
}
