use super::{QUARTER_SINE, UNIT};

/// Each entry is 256 sin(2π k / 256) rounded toward zero.
#[test]
fn the_quarter_table_is_the_sine_rounded_toward_zero() {
    for (step, entry) in (0_u32..).zip(QUARTER_SINE) {
        let exact = f64::from(UNIT) * (std::f64::consts::TAU * f64::from(step) / 256.0).sin();
        assert!(
            f64::from(entry) <= exact + 1e-9 && exact < f64::from(entry) + 1.0,
            "step {step}: {entry} for {exact}"
        );
    }
}
