#[test]
fn exactly_one_button_decodes_each_bound_bit() {
    for (button, mask) in super::bits() {
        assert_eq!(super::single_button(mask), Some(button));
    }
    for other in [0, 1, 0x30, u16::MAX] {
        assert_eq!(super::single_button(other), None);
    }
}
