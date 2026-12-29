use super::{Beam, COMBINATIONS, Set, beams};

#[test]
fn a_combinations_bits_are_wave_ice_spazer_and_plasma_from_the_lowest() {
    assert_eq!(
        beams(0b1001),
        [Beam::Wave, Beam::Plasma]
            .into_iter()
            .collect::<Set<Beam>>()
    );
    for bits in 0..COMBINATIONS {
        assert_eq!(
            (0..bits).position(|earlier| beams(earlier) == beams(bits)),
            None
        );
    }
}
