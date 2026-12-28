use super::{
    AlternatingLook, COVER, ElevatorAtStart, FIRST_LOOK, Frames, HELD_HANDLER, HOLD, ID,
    INSTRUCTION, PAD, PadProgram, PadWait, SAMUS_NEW_STATE_HANDLER, SECOND_LOOK, SPRITEMAP, TIMER,
    Wrapping, X, Y, actual, expected, pad_and_cover,
};
use crate::replay::result::Outcome;
use crate::replay::tests::{Word, filled};

fn word(at: u16, value: u16) -> Word {
    Word {
        offset: usize::from(at),
        value,
    }
}

#[test]
fn the_pad_and_the_cover_are_read_from_their_slots_and_hold_her() {
    let slot_words = [
        word(ID + 0x22, PAD),
        word(TIMER + 0x22, 29),
        word(X + 0x22, 128),
        word(Y + 0x22, 28),
        word(INSTRUCTION + 0x22, 0xa295),
        word(HOLD + 0x22, 2),
        word(SPRITEMAP + 0x22, SECOND_LOOK),
        word(ID + 0x20, COVER),
        word(X + 0x20, 128),
        word(Y + 0x20, 97),
    ];
    let program = PadProgram::new(
        (AlternatingLook::First, Frames::ONE),
        [(AlternatingLook::Second, Frames::of::<3>())],
    );
    let unheld = filled(0x2000, &slot_words);
    let held_state = Outcome::Unsupported {
        cut: None,
        dependency: "her lock without the Ceres pad, or the pad without her lock".into(),
    };
    let pad_cursor = Outcome::Unsupported {
        cut: None,
        dependency: "Ceres pad's imported picture".into(),
    };
    assert_eq!(
        pad_and_cover(&unheld, &program).err(),
        Some(held_state.clone()),
        "the pad without her lock"
    );
    let lock = [word(SAMUS_NEW_STATE_HANDLER, HELD_HANDLER)];
    let wram = filled(0x2000, &[slot_words.as_slice(), &lock].concat());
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
    let longer_hold = filled(
        0x2000,
        &[slot_words.as_slice(), &lock, &[word(HOLD + 0x22, 4)]].concat(),
    );
    assert_eq!(
        pad_and_cover(&longer_hold, &program).err(),
        Some(pad_cursor.clone())
    );
    let first_look = [word(SPRITEMAP + 0x22, FIRST_LOOK)];
    let other_look = filled(
        0x2000,
        &[slot_words.as_slice(), &lock, &first_look].concat(),
    );
    assert_eq!(pad_and_cover(&other_look, &program).err(), Some(pad_cursor));
    assert_eq!(read.cover.unwrap().position.y, Wrapping(97));
    let no_pad = filled(
        0x2000,
        &[
            slot_words.as_slice(),
            &lock,
            &first_look,
            &[word(ID + 0x22, 0)],
        ]
        .concat(),
    );
    assert_eq!(
        pad_and_cover(&no_pad, &program).err(),
        Some(held_state),
        "her lock without the pad"
    );
}

#[test]
fn equal_art_does_not_hide_a_different_pad_row_or_hold() {
    let held_pad = [
        word(ID, PAD),
        word(SAMUS_NEW_STATE_HANDLER, HELD_HANDLER),
        word(INSTRUCTION, 0xa295),
        word(SPRITEMAP, FIRST_LOOK),
        word(HOLD, 2),
    ];
    let wram = filled(0x2000, &held_pad);
    let show = (AlternatingLook::First, Frames::of::<3>());
    let program = PadProgram::new(show, [show]);
    let held = pad_and_cover(&wram, &program).unwrap();
    let observed = actual(&held, &program).unwrap();
    assert_eq!(
        observed,
        expected(&wram, ElevatorAtStart::Unlocked).unwrap()
    );
    let [observed_pad, observed_cover] = observed;
    for change in [word(HOLD, 1), word(INSTRUCTION, 0xa291)] {
        let changed = filled(0x2000, &[held_pad.as_slice(), &[change]].concat());
        let [other_pad, other_cover] = expected(&changed, ElevatorAtStart::Unlocked).unwrap();
        assert_ne!(observed_pad, other_pad);
        assert_eq!(observed_cover, other_cover);
    }
}
