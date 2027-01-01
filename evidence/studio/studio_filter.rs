// Place under tests/studio_filter.rs in the Studio checkout.
// This test expects a *fixed* filter and should fail at the investigated revision.
use studio_dsp::dsp::SvfLowpass;

#[test]
fn allowed_lowpass_settings_do_not_run_away() {
    for cutoff in [1_200.0, 12_000.0] {
        let mut filter = SvfLowpass::default();
        for n in 0..4096 {
            let impulse = if n == 0 { 1.0 } else { 0.0 };
            let sample = filter.process(impulse, cutoff, 0.2, 44_100.0);
            assert!(sample.is_finite(), "cutoff {cutoff} first nonfinite output at {n}");
        }
    }
}
