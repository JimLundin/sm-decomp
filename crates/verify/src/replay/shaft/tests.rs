use super::*;

fn write(wram: &mut [u8], at: u16, value: u16) {
    let at = usize::from(at);
    wram[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn the_pad_and_the_cover_are_read_from_their_slots_and_hold_her() {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x2000));
    write(&mut wram, ID + 0x22, PAD);
    write(&mut wram, TIMER + 0x22, 29);
    write(&mut wram, X + 0x22, 128);
    write(&mut wram, Y + 0x22, 28);
    write(&mut wram, SPRITEMAP + 0x22, SECOND_LOOK);
    write(&mut wram, ID + 0x20, COVER);
    write(&mut wram, X + 0x20, 128);
    write(&mut wram, Y + 0x20, 97);
    assert!(pad_and_cover(&wram).is_err(), "the pad without her lock");
    write(&mut wram, SAMUS_NEW_STATE_HANDLER, HELD_HANDLER);
    let read = pad_and_cover(&wram).unwrap();
    let pad = read.pad.unwrap();
    assert_eq!(pad.wait, PadWait::new(29).unwrap());
    assert_eq!(pad.position.y, Wrapping(28));
    assert_eq!(pad.look, Some(AlternatingLook::Second));
    assert_eq!(read.cover.unwrap().position.y, Wrapping(97));
    write(&mut wram, ID + 0x22, 0);
    assert!(pad_and_cover(&wram).is_err(), "her lock without the pad");
}
