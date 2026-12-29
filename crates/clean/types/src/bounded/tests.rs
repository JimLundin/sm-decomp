use serde::de::IntoDeserializer;
use serde::de::value::Error;

use super::{Bounded, Carry, RangeError, add_words, byte_index, num, word_index};

fn load_byte<T: serde::de::DeserializeOwned>(number: u8) -> Result<T, Error> {
    T::deserialize(number.into_deserializer())
}

fn load_word<T: serde::de::DeserializeOwned>(number: u16) -> Result<T, Error> {
    T::deserialize(number.into_deserializer())
}

#[test]
fn a_byte_holds_0_to_255() {
    assert_eq!(
        Bounded::<u8, 0, 255>::new(0).map(Bounded::<u8, 0, 255>::get),
        Some(0)
    );
    assert_eq!(
        Bounded::<u8, 0, 255>::new(255).map(Bounded::<u8, 0, 255>::get),
        Some(255)
    );
    assert_eq!(Bounded::<u8, 0, 255>::LOWEST.get(), 0);
    assert_eq!(Bounded::<u8, 0, 255>::HIGHEST.get(), 255);
}

#[test]
fn a_word_holds_0_to_65535() {
    assert_eq!(
        Bounded::<u16, 0, 65_535>::new(0).map(Bounded::<u16, 0, 65_535>::get),
        Some(0)
    );
    assert_eq!(
        Bounded::<u16, 0, 65_535>::new(u16::MAX).map(Bounded::<u16, 0, 65_535>::get),
        Some(u16::MAX)
    );
    assert_eq!(Bounded::<u16, 0, 65_535>::HIGHEST.get(), u16::MAX);
}

#[test]
fn addition_carries_at_the_declared_limit() {
    let four = Bounded::<u16, 0, 9>::constant::<4>();
    let five = Bounded::<u16, 0, 9>::constant::<5>();
    let six = Bounded::<u16, 0, 9>::constant::<6>();
    let last = four.add_with_overflow(five);
    assert_eq!(last.value, Bounded::<u16, 0, 9>::HIGHEST);
    assert_eq!(last.carry, Carry::Clear);
    let next = four.add_with_overflow(six);
    assert_eq!(next.value, Bounded::<u16, 0, 9>::LOWEST);
    assert_eq!(next.carry, Carry::Set);
    let twice = Bounded::<u16, 0, 9>::HIGHEST.add_with_overflow(Bounded::<u16, 0, 9>::HIGHEST);
    assert_eq!(twice.value.get(), 8);
    assert_eq!(twice.carry, Carry::Set);
}

#[test]
fn word_addition_keeps_the_remainder_and_the_carry() {
    let zero = add_words(0, 0);
    assert_eq!(zero.value, Bounded::<u16, 0, 65_535>::LOWEST);
    assert_eq!(zero.carry, Carry::Clear);
    for left in 1..=u16::MAX {
        let last = u16::MAX.strict_sub(left);
        for right in [0, last, last.strict_add(1), u16::MAX] {
            let total = u32::from(left).strict_add(u32::from(right));
            let actual = add_words(left, right);
            assert_eq!(u32::from(actual.value.get()), total % 65_536);
            assert_eq!(u32::from(actual.carry.bit()), total / 65_536);
        }
    }
}

#[test]
fn a_positive_word_holds_1_to_65535_and_never_0() {
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::new(1)
            .map(Bounded::<num::NonZeroU16, 1, 65_535>::get),
        Some(1)
    );
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::new(u16::MAX)
            .map(Bounded::<num::NonZeroU16, 1, 65_535>::get),
        Some(u16::MAX)
    );
    assert_eq!(Bounded::<num::NonZeroU16, 1, 65_535>::new(0), None);
    assert_eq!(Bounded::<num::NonZeroU16, 1, 65_535>::LOWEST.get(), 1);
    assert_eq!(
        size_of::<Option<Bounded<num::NonZeroU16, 1, 65_535>>>(),
        size_of::<u16>(),
        "none is the 0 a positive word never holds"
    );
}

#[test]
fn a_range_refuses_the_numbers_outside_it() {
    assert_eq!(Bounded::<u8, 3, 9>::new(2), None);
    assert_eq!(
        Bounded::<u8, 3, 9>::new(3).map(Bounded::<u8, 3, 9>::get),
        Some(3)
    );
    assert_eq!(
        Bounded::<u8, 3, 9>::new(9).map(Bounded::<u8, 3, 9>::get),
        Some(9)
    );
    assert_eq!(Bounded::<u8, 3, 9>::new(10), None);
    assert_eq!(Bounded::<u16, 0, 32_768>::new(32_769), None);
}

#[test]
fn a_range_of_inverted_bounds_holds_no_value() {
    assert_eq!(Bounded::<u8, 9, 3>::COUNT, 0);
    for number in [0, 3, 6, 9, 255] {
        assert_eq!(Bounded::<u8, 9, 3>::new(number), None);
    }
}

#[test]
fn a_range_past_its_storage_holds_no_value() {
    assert_eq!(Bounded::<u8, 0, 256>::COUNT, 0);
    assert_eq!(Bounded::<num::NonZeroU16, 0, 5>::COUNT, 0);
    assert_eq!(Bounded::<u8, 0, 256>::new(0), None);
    assert_eq!(Bounded::<u8, 0, 256>::new(255), None);
    assert_eq!(Bounded::<num::NonZeroU16, 0, 5>::new(1), None);
    assert_eq!(Bounded::<num::NonZeroU16, 0, 5>::new(5), None);
    assert_eq!(load_byte::<Bounded<u8, 0, 256>>(0).ok(), None);
}

#[test]
fn widening_preserves_values_at_both_endpoints() {
    const LOW: Bounded<u8, 0, 255> = Bounded::<u8, 3, 9>::LOWEST.widened();
    const HIGH: Bounded<u8, 0, 255> = Bounded::<u8, 3, 9>::HIGHEST.widened();
    assert_eq!(LOW.get(), 3);
    assert_eq!(HIGH.get(), 9);

    let low: Bounded<num::NonZeroU16, 1, 65_535> =
        Bounded::<num::NonZeroU16, 2, 1000>::LOWEST.widened();
    let high: Bounded<num::NonZeroU16, 1, 65_535> =
        Bounded::<num::NonZeroU16, 2, 1000>::HIGHEST.widened();
    assert_eq!(low.get(), 2);
    assert_eq!(high.get(), 1000);
}

#[test]
fn the_minimum_has_no_predecessor() {
    assert_eq!(Bounded::<u8, 0, 255>::LOWEST.predecessor(), None);
    assert_eq!(Bounded::<u16, 0, 65_535>::LOWEST.predecessor(), None);
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::LOWEST.predecessor(),
        None
    );
    assert_eq!(Bounded::<u8, 3, 9>::LOWEST.predecessor(), None);
    let four = Bounded::<u8, 3, 9>::new(4).unwrap();
    assert_eq!(four.predecessor(), Some(Bounded::<u8, 3, 9>::LOWEST));
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::HIGHEST
            .predecessor()
            .map(Bounded::<num::NonZeroU16, 1, 65_535>::get),
        Some(65_534)
    );
}

#[test]
fn the_saturating_steps_stay_at_either_end() {
    assert_eq!(
        Bounded::<u8, 0, 255>::HIGHEST.saturating_successor(),
        Bounded::<u8, 0, 255>::HIGHEST
    );
    assert_eq!(
        Bounded::<u16, 0, 65_535>::HIGHEST.saturating_successor(),
        Bounded::<u16, 0, 65_535>::HIGHEST
    );
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::HIGHEST.saturating_successor(),
        Bounded::<num::NonZeroU16, 1, 65_535>::HIGHEST
    );
    assert_eq!(
        Bounded::<u8, 3, 9>::HIGHEST.saturating_successor(),
        Bounded::<u8, 3, 9>::HIGHEST
    );
    assert_eq!(Bounded::<u8, 3, 9>::LOWEST.saturating_successor().get(), 4);
    assert_eq!(
        Bounded::<u8, 3, 9>::LOWEST.saturating_predecessor(),
        Bounded::<u8, 3, 9>::LOWEST
    );
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::LOWEST.saturating_predecessor(),
        Bounded::<num::NonZeroU16, 1, 65_535>::LOWEST
    );
    assert_eq!(
        Bounded::<u8, 3, 9>::HIGHEST.saturating_predecessor().get(),
        8
    );
}

#[test]
fn a_named_constant_is_its_number() {
    assert_eq!(
        Bounded::<u16, 0, 65_535>::constant::<32_768>().get(),
        32_768
    );
    assert_eq!(Bounded::<u8, 3, 9>::constant::<5>().get(), 5);
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::constant::<300>().get(),
        300
    );
}

#[test]
fn loading_admits_the_range_and_refuses_the_rest() {
    assert_eq!(
        load_byte::<Bounded<u8, 0, 255>>(255).unwrap(),
        Bounded::<u8, 0, 255>::HIGHEST
    );
    assert_eq!(
        load_byte::<Bounded<u8, 3, 9>>(9).unwrap(),
        Bounded::<u8, 3, 9>::HIGHEST
    );
    assert_eq!(load_byte::<Bounded<u8, 3, 9>>(2).ok(), None);
    assert_eq!(load_byte::<Bounded<u8, 3, 9>>(10).ok(), None);
    assert_eq!(
        load_word::<Bounded<u8, 0, 255>>(256).ok(),
        None,
        "a byte loads no word past 255"
    );
    assert_eq!(
        load_word::<Bounded<u16, 0, 65_535>>(u16::MAX).unwrap(),
        Bounded::<u16, 0, 65_535>::HIGHEST
    );
    assert_eq!(load_word::<Bounded<u16, 0, 32_768>>(32_769).ok(), None);
    assert_eq!(
        load_word::<Bounded<num::NonZeroU16, 1, 65_535>>(1).unwrap(),
        Bounded::<num::NonZeroU16, 1, 65_535>::LOWEST
    );
    assert_eq!(
        load_word::<Bounded<num::NonZeroU16, 1, 65_535>>(0).ok(),
        None
    );
}

#[test]
fn a_conversion_admits_the_range_and_names_what_it_refuses() {
    assert_eq!(
        Bounded::<u8, 3, 9>::try_from(9),
        Ok(Bounded::<u8, 3, 9>::HIGHEST)
    );
    assert_eq!(u8::from(Bounded::<u8, 3, 9>::HIGHEST), 9);
    assert_eq!(
        Bounded::<num::NonZeroU16, 1, 65_535>::try_from(0),
        Err(RangeError {
            number: 0,
            min: 1,
            max: u16::MAX
        })
    );
    assert_eq!(
        Bounded::<u8, 3, 9>::try_from(10),
        Err(RangeError {
            number: 10,
            min: 3,
            max: 9
        })
    );
}

bounded_quantity! {
    struct Declared(Bounded<u8, 3, 9>) as u8;
}

#[test]
fn a_declared_quantity_checks_converts_and_saves_as_its_range() {
    assert_eq!(Declared::new(2), None);
    assert_eq!(Declared::new(9).map(Declared::get), Some(9));
    assert_eq!(Declared::try_from(10).map(Declared::get).ok(), None);
    assert_eq!(Declared::try_from(3).map(u8::from), Ok(3));
    assert_eq!(load_byte::<Declared>(4).map(Declared::get).ok(), Some(4));
    assert_eq!(load_byte::<Declared>(10).ok(), None);
    assert_eq!(
        load_word::<Declared>(4).err(),
        None,
        "a saved word within the byte loads"
    );
    assert_eq!(load_word::<Declared>(260).ok(), None);
}

bounded_end_steps! {
    impl Declared {
        const BOTTOM = LOWEST;
        const TOP = HIGHEST;
        fn raised = ONE_ABOVE;
        fn lowered = ONE_BELOW;
    }
}

#[test]
fn the_end_steps_stop_at_either_end() {
    assert_eq!(Declared::BOTTOM.get(), 3);
    assert_eq!(Declared::TOP.get(), 9);
    assert_eq!(Declared::BOTTOM.raised().get(), 4);
    assert_eq!(Declared::TOP.lowered().get(), 8);
    assert_eq!(Declared::TOP.raised(), Declared::TOP);
    assert_eq!(Declared::BOTTOM.lowered(), Declared::BOTTOM);
}

#[test]
fn play_time_parts_refuse_the_first_value_after_rollover() {
    use crate::{PlayFrames, PlayHours, PlayMinutes, PlaySeconds};

    assert_eq!(load_byte::<PlayHours>(99).unwrap(), PlayHours::MAX);
    assert_eq!(load_byte::<PlayHours>(100).ok(), None);
    assert_eq!(load_byte::<PlayMinutes>(59).unwrap(), PlayMinutes::MAX);
    assert_eq!(load_byte::<PlayMinutes>(60).ok(), None);
    assert_eq!(load_byte::<PlaySeconds>(59).unwrap(), PlaySeconds::MAX);
    assert_eq!(load_byte::<PlaySeconds>(60).ok(), None);
    assert_eq!(load_byte::<PlayFrames>(59).unwrap(), PlayFrames::MAX);
    assert_eq!(load_byte::<PlayFrames>(60).ok(), None);
}

#[test]
fn a_span_includes_both_endpoints_even_across_the_pixel_wrap() {
    use crate::SpanLength;
    use core::num::Wrapping;

    assert_eq!(
        SpanLength::across(Wrapping(0), Wrapping(15)),
        SpanLength::ONE
    );
    assert_eq!(SpanLength::across(Wrapping(16), Wrapping(15)).get(), 4096);
    assert_eq!(load_word::<SpanLength>(0).ok(), None);
    assert_eq!(load_word::<SpanLength>(4097).ok(), None);
}

#[test]
fn a_derived_word_stays_within_both_ends() {
    assert_eq!(
        Bounded::<u16, 1, 4096>::clamped(0),
        Bounded::<u16, 1, 4096>::LOWEST
    );
    assert_eq!(
        Bounded::<u16, 1, 4096>::clamped(1),
        Bounded::<u16, 1, 4096>::LOWEST
    );
    assert_eq!(Bounded::<u16, 1, 4096>::clamped(25).get(), 25);
    assert_eq!(
        Bounded::<u16, 1, 4096>::clamped(4096),
        Bounded::<u16, 1, 4096>::HIGHEST
    );
    assert_eq!(
        Bounded::<u16, 1, 4096>::clamped(u16::MAX),
        Bounded::<u16, 1, 4096>::HIGHEST
    );
}

#[test]
fn joining_admitted_rows_combines_their_bits() {
    for left in 0..=7 {
        let first = Bounded::<u8, 0, 7>::new(left).unwrap();
        for right in 0..=7 {
            let second = Bounded::<u8, 0, 7>::new(right).unwrap();
            assert_eq!(first.joined(second).get(), left | right);
        }
    }
}

#[test]
fn constant_indexes_match_lossless_widening() {
    for value in u8::MIN..=u8::MAX {
        assert_eq!(byte_index(value), usize::from(value));
    }
    for value in u16::MIN..=u16::MAX {
        assert_eq!(word_index(value), usize::from(value));
    }
}

#[test]
fn counts_include_both_endpoints_and_only_representable_values() {
    assert_eq!(Bounded::<u8, 0, 255>::COUNT, 256);
    assert_eq!(Bounded::<u16, 0, 65_535>::COUNT, 65_536);
    assert_eq!(Bounded::<num::NonZeroU16, 1, 65_535>::COUNT, 65_535);
    assert_eq!(Declared::COUNT, 7);
    assert_eq!(Bounded::<u16, 1, 1>::COUNT, 1);
    assert_eq!(Bounded::<u8, 9, 3>::COUNT, 0);
    assert_eq!(Bounded::<u8, 0, 256>::COUNT, 0);
    assert_eq!(Bounded::<num::NonZeroU16, 0, 1>::COUNT, 0);
    assert_eq!(byte_index(u8::MAX), 255);
    assert_eq!(word_index(u16::MAX), 65_535);
}
