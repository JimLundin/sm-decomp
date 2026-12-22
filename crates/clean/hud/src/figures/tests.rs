use super::Digit;

#[test]
fn units_takes_the_last_decimal_digit() {
    for (number, units) in [(0, 0), (9, 9), (10, 0), (256, 6), (u32::MAX, 5)] {
        assert_eq!(Digit::units(number).value(), units, "number {number}");
    }
}
