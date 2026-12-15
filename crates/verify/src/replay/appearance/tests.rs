use super::*;

fn write(wram: &mut [u8], at: usize, value: u16) {
    wram[at..at.saturating_add(2)].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn admission_ignores_animation_owned_outputs_but_rejects_producer_changes() {
    let mut prior = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    for (at, value) in [(0x0998, 8), (0x0a1c, 1), (0x0a44, 0xe725)] {
        write(&mut prior, at, value);
    }
    let mut current = prior.clone();
    write(&mut current, 0x05b6, 1);
    for at in [0x0a94, 0x0a96, 0x0b3e, 0x0a2c, 0x0a32] {
        write(&mut current, at, 99);
    }
    assert!(validate_step(&prior, &current).is_ok());
    write(&mut current, 0x09a2, 8);
    assert!(matches!(
        validate_step(&prior, &current),
        Err(Outcome::Unsupported { .. })
    ));
    assert!(matches!(
        validate_step(&[], &[]),
        Err(Outcome::DataFailure { .. })
    ));
}
