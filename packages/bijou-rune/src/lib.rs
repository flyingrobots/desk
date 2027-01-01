//! Present a Bijou cell grid and a native Rune tree as opposite faces of a
//! single display. The caller owns the selected face and all application state.
#![forbid(unsafe_code)]

use rune::{El, ElementShader, ShaderSpec, Tx, el};
use std::time::Duration;

mod blocks;
mod surface;
pub use blocks::{Block, BlockRenderer};
pub use surface::{CellRow, grid_rows};

const SHADER: &str = include_str!("cells.wgsl");
const TRAVEL: f32 = 0.96;

/// Disposable interpolation between two externally selected presentations.
/// A second request can reverse a wave without replacing either subtree.
pub struct CellTurn {
    shader: ShaderSpec,
    progress: f32,
    native: bool,
    last: Option<f64>,
}

impl CellTurn {
    /// Start settled on the requested face.
    pub fn new(native: bool) -> Self {
        Self {
            shader: ShaderSpec::new(SHADER),
            progress: if native { 1.0 } else { 0.0 },
            native,
            last: None,
        }
    }

    /// Advance once per Rune poll. The animation clock only drives painting.
    pub fn poll(&mut self, native: bool, tx: &mut Tx) -> bool {
        if self.last.is_none() {
            tx.prewarm_shader(self.shader.clone());
        }
        let changed = self.advance_to(native, tx.t());
        if self.moving() {
            tx.wake_after(Duration::ZERO);
        }
        changed
    }

    /// Drive from an external display clock in seconds instead of Rune's
    /// poll hook. Elapsed time belongs to the previous destination, so a
    /// reversal begins at the current angle even after a long idle period.
    pub fn advance_to(&mut self, native: bool, now: f64) -> bool {
        let Some(last) = self.last.replace(now) else {
            self.native = native;
            self.progress = if native { 1.0 } else { 0.0 };
            return false;
        };
        let old = self.progress;
        let dt = Duration::try_from_secs_f64(now - last)
            .unwrap_or_default()
            .as_secs_f32();
        let direction = if self.native { 1.0 } else { -1.0 };
        self.progress = (old + direction * dt / TRAVEL).clamp(0.0, 1.0);
        let changed = self.native != native || old != self.progress;
        self.native = native;
        changed
    }

    /// Whether any cells still have to move to reach the selected face.
    pub fn moving(&self) -> bool {
        if self.native {
            self.progress < 1.0
        } else {
            self.progress > 0.0
        }
    }

    /// Both closures must describe the same cut. At rest only the visible
    /// closure runs. While turning, both full-size faces are inert so an
    /// occluded control cannot handle a pointer press. The destination is
    /// painted last for hosts that omit custom shaders.
    pub fn present(
        &self,
        selected_native: bool,
        cell: [f32; 2],
        reduced_motion: bool,
        grid: impl FnOnce() -> El,
        widgets: impl FnOnce() -> El,
    ) -> El {
        if reduced_motion || !self.moving() {
            return if selected_native { widgets() } else { grid() };
        }
        let face = |tree: El, side: f32, id: &'static str| {
            let shader = ElementShader::new(&self.shader).uniform_vec4([
                self.progress,
                side,
                cell[0],
                cell[1],
            ]);
            el().absolute(0.0, 0.0)
                .key(id)
                .w_full()
                .h_full()
                .child(tree)
                .inert()
                .shader(shader)
        };
        let front = face(grid(), 0.0, "bijou.turn.front");
        let back = face(widgets(), 1.0, "bijou.turn.back");
        let well = el()
            .key("bijou.turn")
            .w_full()
            .h_full()
            .fill(rune::Color::BLACK);
        if self.native {
            well.child(front).child(back)
        } else {
            well.child(back).child(front)
        }
    }
}
