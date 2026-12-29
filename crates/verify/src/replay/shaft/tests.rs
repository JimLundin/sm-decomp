use super::{
    AlternatingLook, COVER, ElevatorAtStart, FIRST_LOOK, Frames, HELD_HANDLER, HOLD, ID,
    INSTRUCTION, PAD, PadProgram, PadWait, SAMUS_STATE_HANDLER, SECOND_LOOK, SPRITEMAP, TIMER,
    Wrapping, X, Y, actual, expected, pad_and_cover,
};
use crate::replay::result::Outcome;
use actors::shaft::pad::PadFrame;

fn write(wram: &mut [u8], at: u16, value: u16) {
    let index = usize::from(at);
    wram.get_mut(index..index + 2)
        .expect("a word inside the synthetic WRAM")
        .copy_from_slice(&value.to_le_bytes());
}

fn pad_cover_wram() -> Vec<u8> {
    crate::replay::tests::FixtureWram::from_bytes(Vec::from_iter(std::iter::repeat_n(0, 0x2000)))
        .word(usize::from(ID + 0x22), PAD)
        .word(usize::from(TIMER + 0x22), 29)
        .word(usize::from(X + 0x22), 128)
        .word(usize::from(Y + 0x22), 28)
        .word(usize::from(INSTRUCTION + 0x22), 0xa295)
        .word(usize::from(HOLD + 0x22), 2)
        .word(usize::from(SPRITEMAP + 0x22), SECOND_LOOK)
        .word(usize::from(ID + 0x20), COVER)
        .word(usize::from(X + 0x20), 128)
        .word(usize::from(Y + 0x20), 97)
        .bytes()
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.into(),
    }
}

fn two_look_program() -> PadProgram {
    PadProgram::new(
        PadFrame {
            look: AlternatingLook::First,
            hold: Frames::ONE,
        },
        Vec::from([PadFrame {
            look: AlternatingLook::Second,
            hold: Frames::of::<3>(),
        }]),
    )
}

#[test]
fn the_pad_and_the_cover_are_read_from_their_slots_and_hold_her() {
    let mut wram = pad_cover_wram();
    let program = two_look_program();
    let held_state = unsupported("her lock without the Ceres pad, or the pad without her lock");
    let pad_cursor = unsupported("Ceres pad's imported picture");
    assert_eq!(
        pad_and_cover(&wram, &program).err(),
        Some(held_state.clone()),
        "the pad without her lock"
    );
    write(&mut wram, SAMUS_STATE_HANDLER, HELD_HANDLER);
    let read = pad_and_cover(&wram, &program).unwrap();
    let pad = read.pad.unwrap();
    assert_eq!(pad.wait, PadWait::new(29).unwrap());
    assert_eq!(pad.position.y, Wrapping(28));
    assert_eq!(pad.cursor.hold.get(), 2);
    assert_eq!(pad.figure(&program).unwrap().look, AlternatingLook::Second);
    assert_eq!(
        actual(&read, &program).unwrap(),
        expected(&wram, ElevatorAtStart::Unlocked).unwrap()
    );
    write(&mut wram, HOLD + 0x22, 4);
    assert_eq!(
        pad_and_cover(&wram, &program).err(),
        Some(pad_cursor.clone())
    );
    write(&mut wram, HOLD + 0x22, 2);
    write(&mut wram, SPRITEMAP + 0x22, FIRST_LOOK);
    assert_eq!(pad_and_cover(&wram, &program).err(), Some(pad_cursor));
    assert_eq!(read.cover.unwrap().position.y, Wrapping(97));
    write(&mut wram, ID + 0x22, 0);
    assert_eq!(
        pad_and_cover(&wram, &program).err(),
        Some(held_state),
        "her lock without the pad"
    );
}

#[test]
fn equal_art_does_not_hide_a_different_pad_row_or_hold() {
    let wram = crate::replay::tests::FixtureWram::from_bytes(Vec::from_iter(std::iter::repeat_n(
        0, 0x2000,
    )))
    .word(usize::from(ID), PAD)
    .word(usize::from(SAMUS_STATE_HANDLER), HELD_HANDLER)
    .word(usize::from(INSTRUCTION), 0xa295)
    .word(usize::from(SPRITEMAP), FIRST_LOOK)
    .word(usize::from(HOLD), 2)
    .bytes();
    let show = PadFrame {
        look: AlternatingLook::First,
        hold: Frames::of::<3>(),
    };
    let program = PadProgram::new(show, Vec::from([show]));
    let held = pad_and_cover(&wram, &program).unwrap();
    let observed = actual(&held, &program).unwrap();
    assert_eq!(
        observed,
        expected(&wram, ElevatorAtStart::Unlocked).unwrap()
    );
    let [observed_pad, observed_cover] = observed;
    for (address, value) in [(HOLD, 1), (INSTRUCTION, 0xa291)] {
        let changed = crate::replay::tests::FixtureWram::from_bytes(wram.clone())
            .word(usize::from(address), value)
            .bytes();
        let [other_pad, other_cover] = expected(&changed, ElevatorAtStart::Unlocked).unwrap();
        assert_ne!(observed_pad, other_pad);
        assert_eq!(observed_cover, other_cover);
    }
}
