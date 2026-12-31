#[test]
fn exactly_one_button_decodes_each_bound_bit() {
    for (button, mask) in super::bits() {
        assert_eq!(super::single_button(mask), Some(button));
    }
    for other in [0, 1, 0x30, u16::MAX] {
        assert_eq!(super::single_button(other), None);
    }
}

#[test]
fn movie_words_admit_only_controller_buttons() {
    use types::{ControllerButton, Set, set_of};
    assert_eq!(super::decode(0), Some(Set::default()));
    assert_eq!(
        super::decode(0x8110),
        Some(set_of([
            ControllerButton::B,
            ControllerButton::Right,
            ControllerButton::R
        ]))
    );
    assert_eq!(super::decode(0x8111), None);
}
