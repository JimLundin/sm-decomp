use super::{Beam, COMBINATIONS, beams};

#[test]
fn a_combinations_bits_are_wave_ice_spazer_and_plasma_from_the_lowest() {
    let on = beams(0b1001);
    assert!(on.contains(Beam::Wave) && on.contains(Beam::Plasma));
    assert!(!on.contains(Beam::Ice) && !on.contains(Beam::Spazer) && !on.contains(Beam::Charge));
    for bits in 0..COMBINATIONS {
        assert_eq!(
            (0..bits).position(|earlier| beams(earlier) == beams(bits)),
            None
        );
    }
}
