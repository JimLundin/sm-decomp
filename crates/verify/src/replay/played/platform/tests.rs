use super::Controller;

#[test]
fn a_polling_read_reports_only_buttons_that_went_down() {
    let first = Controller::default().read(0x0180, true);
    assert_eq!((first.held, first.pressed), (0x0180, 0x0180));
    let second = first.read(0x8180, true);
    assert_eq!((second.held, second.pressed), (0x8180, 0x8000));
    let released = second.read(0x0100, true);
    assert_eq!((released.held, released.pressed), (0x0100, 0));
}

#[test]
fn a_button_held_through_the_seed_is_not_pressed_on_the_first_cut() {
    let mut wram = vec![0; 0x100];
    wram[0x8b..0x8d].copy_from_slice(&0x0180_u16.to_le_bytes());
    wram[0x8f..0x91].copy_from_slice(&0x0100_u16.to_le_bytes());
    let seeded = Controller::seeded(&wram).unwrap();
    assert_eq!((seeded.held, seeded.pressed), (0x0180, 0x0100));
    assert_eq!(seeded.read(0x0180, true).pressed, 0);
}

#[test]
fn a_lag_nmi_keeps_the_previous_read() {
    let read = Controller::default().read(0x0080, true);
    assert_eq!(read.read(0x0100, false), read);
}
