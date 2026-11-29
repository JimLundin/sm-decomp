use super::*;

#[test]
fn signed_clamp_keeps_the_fractional_word() {
    let minus_sixteen_and_a_quarter = num::Wrapping(0xFFEF_C000);
    let by = displacement(
        types::ZERO,
        Side::Left,
        minus_sixteen_and_a_quarter,
        num::Wrapping(15),
    );
    // Whole word −15, fraction C000, i.e. −14.25 px (decimal).
    assert_eq!(by, num::Wrapping(0xFFF1_C000));
}

#[test]
fn slowdown_uses_the_wrapped_sum_as_unsigned() {
    let halves = Slowdown::new(1).unwrap();
    assert_eq!(
        displacement(
            halves.reduce(num::Wrapping(0xFFFF_0001_u32) + num::Wrapping(0x0002_0000)),
            Side::Right,
            types::ZERO,
            num::Wrapping(15),
        ),
        num::Wrapping(0x0000_8000)
    );
    assert_eq!(
        displacement(
            halves.reduce(num::Wrapping(0x8001_0003)),
            Side::Right,
            types::ZERO,
            num::Wrapping(15),
        ),
        num::Wrapping(0x000F_8001)
    );
}
