//! This module detects a pause in 16 kHz mono speech using 10 ms energy windows.
const FRAME: usize = 160;
const QUIET_FRAMES: usize = 50;
const MIN_ACTIVE: usize = 12;

#[derive(Default)]
pub(super) struct Endpoint {
    processed: usize,
    active: usize,
    quiet: usize,
}

impl Endpoint {
    pub(super) fn paused(&mut self, samples: &[f32]) -> bool {
        for frame in samples
            .get(self.processed..)
            .unwrap_or_default()
            .as_chunks::<FRAME>()
            .0
        {
            self.processed += FRAME;
            let energy = frame.iter().map(|x| x * x).sum::<f32>();
            if energy >= 160.0 * 0.005_f32.powi(2) {
                self.active += 1;
                self.quiet = 0;
            } else {
                self.quiet += 1;
                if self.quiet >= QUIET_FRAMES {
                    if self.active >= MIN_ACTIVE {
                        return true;
                    }
                    self.active = 0;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_half_a_second_of_quiet_after_sustained_input_finishes_a_turn() {
        let mut endpoint = Endpoint::default();
        let mut samples = vec![0.001; 16000];
        assert!(!endpoint.paused(&samples));
        samples.extend([0.6; 160]);
        samples.extend([0.0; 8000]);
        assert!(!endpoint.paused(&samples));
        samples.extend([0.1; 3200]);
        samples.extend([0.0; 7840]);
        assert!(!endpoint.paused(&samples));
        samples.extend([0.1; 1600]);
        samples.extend([0.0; 7999]);
        assert!(!endpoint.paused(&samples));
        samples.push(0.0);
        assert!(endpoint.paused(&samples));
    }
}
