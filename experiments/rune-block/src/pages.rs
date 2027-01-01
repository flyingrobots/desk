//! Desk-specific GPU primitives. They use the same phase, bounds and colors
//! as the terminal title. No terminal text or texture is sampled here.
use super::{Scene, ink, invoke};
use bijou_rune::{Block, BlockRenderer};
use rune::{El, ElementShader, ShaderSpec, Shape, canvas, el};

thread_local! {
    static DIAL: ShaderSpec = ShaderSpec::new(include_str!("dial.wgsl"));
    static PORTRAIT: ShaderSpec = ShaderSpec::new(include_str!("portrait.wgsl"));
    static PRINT: ShaderSpec = ShaderSpec::new(include_str!("gallery.wgsl"));
    static FIELD: ShaderSpec = ShaderSpec::new(include_str!("contours.wgsl"));
}

pub(super) fn prewarm(tx: &mut rune::Tx) {
    FIELD.with(|spec| tx.prewarm_shader(spec.clone()));
}

pub(super) fn widgets(scene: &Scene, pitch: [f32; 2], reduced: bool) -> El {
    BlockRenderer {
        pitch,
        dispatch: invoke,
        graphics: if reduced {
            graphics::<false>
        } else {
            graphics::<true>
        },
    }
    .render(&scene.root)
}

fn graphics<const MOTION: bool>(block: &Block, [width, height]: [f32; 2]) -> Option<El> {
    match block.role.as_str() {
        "dial" if (1..=8).contains(&block.palette.len()) => {
            let [x, y, w, h] = block.bounds?;
            let [holder, human, touches @ ..] = block.samples.as_slice() else {
                return None;
            };
            let mut shader = DIAL.with(|spec| ElementShader::new(spec)).uniform_vec4([
                block.palette.len() as f32,
                block.value,
                *holder,
                *human,
            ]);
            for (color, touch) in block.palette.iter().zip(touches) {
                shader = shader.uniform_color(ink(color)).uniform_vec4([
                    if MOTION { *touch } else { 0. },
                    0.,
                    0.,
                    0.,
                ]);
            }
            let size = width.min(height);
            Some(el().label(block.label.clone()).shader(shader).on_press(
                move |state: &mut super::State, tx: &mut rune::Tx| {
                    if let Some(at) = tx.press_point() {
                        let col = x + w * (0.5 + (at.x - width * 0.5) / size) - 0.5;
                        let row = y + h * (0.5 + (at.y - height * 0.5) / size) - 0.5;
                        super::send(
                            state,
                            serde_json::json!({"type":"click","col":col,"row":row}),
                        );
                    }
                },
            ))
        }
        "portrait" if block.points.len() == 10 => {
            let [from, _, dx, dy, half] = block.samples.as_slice() else {
                return None;
            };
            let mut shader = PORTRAIT
                .with(|spec| ElementShader::new(spec))
                .uniform_vec4([block.value, *from, if MOTION { *half } else { 236. }, 0.]);
            for (i, &[x, y, morph, rgb, settled]) in block.points.iter().enumerate() {
                let layer = if MOTION {
                    [x, y, morph, rgb]
                } else {
                    [i as f32 * dx, i as f32 * dy, 1., settled]
                };
                shader = shader.uniform_vec4(layer);
            }
            let command = block.command.clone()?;
            Some(
                el().label(block.label.clone())
                    .shader(shader)
                    .on_press(move |state: &mut super::State| invoke(state, &command)),
            )
        }
        "title-art" if block.palette.len() == 8 => {
            let mut shader = PRINT.with(|spec| ElementShader::new(spec)).uniform_vec4([
                *block.samples.first()?,
                if MOTION { block.value } else { 0. },
                0.,
                0.,
            ]);
            for hex in &block.palette {
                shader = shader.uniform_color(ink(hex));
            }
            Some(el().shader(shader))
        }
        "contours" if block.palette.len() == 5 => {
            let mut shader = FIELD
                .with(|spec| ElementShader::new(spec))
                .uniform_vec4([block.value, 0., 0., 0.])
                .uniform_color(ink(&block.color));
            for hex in &block.palette {
                shader = shader.uniform_color(ink(hex));
            }
            Some(el().fill(ink(&block.color)).shader(shader))
        }
        "brand" => {
            // Bounds of the Space Grotesk outline produced by wordmark.mjs.
            let w = 314.506;
            let h = 96.;
            let scale = ((width - 12.) / w).min((height - 12.) / h).max(0.01);
            let mark = Shape::new().fill_svg(include_str!("desk.path"), ink(&block.color));
            let plate = ink(block.palette.first()?);
            Some(
                el().fill(plate)
                    .radius(6.)
                    .label(block.label.clone())
                    .child(
                        canvas(mark)
                            .size(w, h)
                            .scale(scale)
                            .absolute((width - w) * 0.5, (height - h) * 0.5),
                    ),
            )
        }
        "mesh" => super::stage::mesh(block, width, height),
        "stars" => super::stage::stars(block, width, height),
        _ => None,
    }
}
