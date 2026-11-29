use super::{Beam, COMBINATIONS, beams};

#[test]
fn a_combinations_bits_are_wave_ice_spazer_and_plasma_from_the_lowest() {
    let on = beams(0b1001);
    assert!(on[Beam::Wave] && on[Beam::Plasma]);
    assert!(!on[Beam::Ice] && !on[Beam::Spazer] && !on[Beam::Charge]);
    for bits in 0..COMBINATIONS {
        assert!((0..bits).all(|earlier| beams(earlier) != beams(bits)));
    }
}
