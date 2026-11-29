use super::{Slot, expected};
use crate::replay::compare::Observation;

fn write(wram: &mut [u8], at: usize, value: u16) {
    wram[at..at.saturating_add(2)].copy_from_slice(&value.to_le_bytes());
}

fn captured_door() -> Vec<u8> {
    let mut wram = vec![0; 0x20000];
    for (at, value) in [
        (0x0F78, 0xE23F),
        (0x0F92, 0xF57C),
        (0x0F94, 2),
        (0x0F8E, 0xFAA7),
        (0x0F86, 0x8500),
    ] {
        write(&mut wram, at, value);
    }
    wram
}

#[test]
fn expected_flags_and_figure_are_observed_independently_of_phase() {
    let mut wram = captured_door();
    // Deliberately inconsistent with the phase: expected values must retain the
    // captured figure and flags, rather than asking the model to reconstruct them.
    write(&mut wram, 0x0F8E, 0xFA13);
    write(&mut wram, 0x0F86, 0x8000);
    let observed = expected(&wram, Slot::try_from(0).unwrap()).unwrap();
    assert!(observed.contains(&Observation::quantity("ceres.figure", 11)));
    assert!(observed.contains(&Observation::quantity("ceres.shown", 1)));
    assert!(observed.contains(&Observation::quantity("ceres.solid", 1)));
}
