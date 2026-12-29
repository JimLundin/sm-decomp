#![cfg(test)]

use super::Controller;
use oracle_record::{Cut, FrameRecord, Nmi, NmiKind, Pad, PadPoll};

fn polled_pad(value: u16) -> FrameRecord {
    FrameRecord {
        pad: Pad(value),
        cut: Cut::NmiReturn(Nmi {
            kind: NmiKind::Requested,
            interrupted_pc: 0,
            pad_poll: PadPoll::Read,
        }),
        ..oracle_record::lsnes::blank()
    }
}

#[test]
fn a_polling_read_reports_only_buttons_that_went_down() {
    let first = Controller::default().read(&polled_pad(0x0180));
    assert_eq!((first.held, first.pressed), (0x0180, 0x0180));
    let second = first.read(&polled_pad(0x8180));
    assert_eq!((second.held, second.pressed), (0x8180, 0x8000));
    let released = second.read(&polled_pad(0x0100));
    assert_eq!((released.held, released.pressed), (0x0100, 0));
}

#[test]
fn a_button_held_through_the_seed_is_not_pressed_on_the_first_cut() {
    let mut wram = [0; 0x100];
    wram.get_mut(0x8b..0x8d)
        .expect("held pad bytes")
        .copy_from_slice(&0x0180_u16.to_le_bytes());
    wram.get_mut(0x8f..0x91)
        .expect("pressed pad bytes")
        .copy_from_slice(&0x0100_u16.to_le_bytes());
    let seeded = Controller::seeded(&wram).unwrap();
    assert_eq!((seeded.held, seeded.pressed), (0x0180, 0x0100));
    assert_eq!(seeded.read(&polled_pad(0x0180)).pressed, 0);
}

#[test]
fn a_lag_nmi_keeps_the_previous_read() {
    let read = Controller::default().read(&polled_pad(0x0080));
    let lagged = FrameRecord {
        pad: Pad(0x0100),
        cut: Cut::NmiReturn(Nmi {
            kind: NmiKind::Overrun,
            interrupted_pc: 0,
            pad_poll: PadPoll::Skipped,
        }),
        ..oracle_record::lsnes::blank()
    };
    assert_eq!(read.read(&lagged), read);
}
