//! Lower projected geometry to one Rune triangle batch per mesh.
use super::ink;
use bijou_rune::Block;
use rune::{El, Shape, canvas};

pub(super) fn mesh(block: &Block, w: f32, h: f32) -> Option<El> {
    let [base, pigment, light, glow] = block.palette.as_slice() else {
        return None;
    };
    let (base, pigment, light, glow) = (ink(base), ink(pigment), ink(light), ink(glow));
    let mut faces = Vec::with_capacity(block.faces.len());
    for &[a, b, c] in &block.faces {
        let vertices = [
            block.points.get(a)?,
            block.points.get(b)?,
            block.points.get(c)?,
        ];
        let depth = vertices.iter().map(|p| p[2]).sum::<f32>();
        faces.push((depth, vertices));
    }
    // The terminal uses a depth buffer. Rune's indexed canvas accepts
    // opaque triangles in paint order, so submit the far faces first.
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut points = Vec::with_capacity(3 * faces.len());
    let mut colors = Vec::with_capacity(faces.len());
    for (_, face) in faces {
        let lit = face.iter().map(|p| p[3]).sum::<f32>() / 3.;
        let rim = face.iter().map(|p| p[4]).sum::<f32>() / 3.;
        let surface = base.mix(pigment.mix(light, 0.75 * lit), 0.09 + 0.91 * lit);
        colors.push(surface.mix(glow, (rim * block.value).clamp(0., 1.)));
        points.extend(face.map(|p| [p[0] * w, p[1] * h]));
    }
    Some(canvas(Shape::new().triangles(points, colors)))
}

pub(super) fn stars(block: &Block, w: f32, h: f32) -> Option<El> {
    let [far, near, bright] = block.palette.as_slice() else {
        return None;
    };
    let (far, near, bright) = (ink(far), ink(near), ink(bright));
    let mut field = Shape::new();
    for &[x, y, z, twinkle, streak] in &block.points {
        let color = if twinkle > 0. {
            bright
        } else {
            far.mix(near, (1. - z).clamp(0., 1.))
        };
        let d = 1. + (1. - z) * 1.7 + twinkle;
        field = field.rounded_rect([x * w, y * h, d + streak * 5., d], d * 0.5, color);
    }
    Some(canvas(field))
}
