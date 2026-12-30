use core::num;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bounded<S: Storage, const MIN: u16, const MAX: u16>(S);

pub trait Storage: Copy + sealed::Sealed {
    type Number: Copy;
}

mod sealed {
    use core::num;

    pub trait Sealed {}

    impl Sealed for u8 {}
    impl Sealed for u16 {}
    impl Sealed for num::NonZeroU16 {}
}

pub trait Holds<const N: u16>: Storage {
    const VALUE: Option<Self>;
}

impl Storage for u8 {
    type Number = Self;
}

impl<const N: u16> Holds<N> for u8 {
    const VALUE: Option<Self> = byte(N);
}

impl Storage for u16 {
    type Number = Self;
}

impl<const N: u16> Holds<N> for u16 {
    const VALUE: Option<Self> = Some(N);
}

impl Storage for num::NonZeroU16 {
    type Number = u16;
}

impl<const N: u16> Holds<N> for num::NonZeroU16 {
    const VALUE: Option<Self> = Self::new(N);
}

#[must_use]
pub const fn byte_index(value: u8) -> usize {
    word_index(u16::from_le_bytes([value, 0]))
}

#[must_use]
pub const fn word_index(value: u16) -> usize {
    let mut bytes = 0_usize.to_le_bytes();
    if let Some((word, _)) = bytes.split_at_mut_checked(size_of::<u16>()) {
        word.copy_from_slice(&value.to_le_bytes());
    }
    usize::from_le_bytes(bytes)
}

const fn held<S: Holds<N>, const N: u16>() -> Option<S> {
    S::VALUE
}

const fn byte(number: u16) -> Option<u8> {
    match number.to_be_bytes() {
        [0, low] => Some(low),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{number} lies outside its range, {min} to {max}")]
pub struct RangeError {
    pub number: u16,
    pub min: u16,
    pub max: u16,
}

struct Endpoints<S> {
    lowest: S,
    highest: S,
}

impl<S: Holds<MIN> + Holds<MAX>, const MIN: u16, const MAX: u16> Bounded<S, MIN, MAX> {
    const ENDS: Option<Endpoints<S>> = match (held::<S, MIN>(), held::<S, MAX>()) {
        (Some(lowest), Some(highest)) if MIN <= MAX => Some(Endpoints { lowest, highest }),
        _ => None,
    };
    pub const COUNT: usize = if Self::has_values() {
        word_index(MAX).strict_sub(word_index(MIN)).strict_add(1)
    } else {
        0
    };
    pub const LOWEST: Self = Self::constant::<MIN>();
    pub const HIGHEST: Self = Self::constant::<MAX>();

    #[must_use]
    pub const fn has_values() -> bool {
        Self::ENDS.is_some()
    }

    #[must_use]
    pub const fn constant<const N: u16>() -> Self
    where
        S: Holds<N>,
    {
        const {
            match held::<S, N>() {
                Some(value) if Self::has_values() && MIN <= N && N <= MAX => Self(value),
                _ => panic!("a named constant lies outside its range"),
            }
        }
    }
}

impl<S: Storage, const MIN: u16, const MAX: u16> Bounded<S, MIN, MAX> {
    #[must_use]
    pub const fn widened<const WIDE_MIN: u16, const WIDE_MAX: u16>(
        self,
    ) -> Bounded<S, WIDE_MIN, WIDE_MAX>
    where
        S: Holds<WIDE_MIN> + Holds<WIDE_MAX>,
    {
        const {
            assert!(
                Bounded::<S, WIDE_MIN, WIDE_MAX>::has_values(),
                "the wider range fits its storage"
            );
            assert!(
                WIDE_MIN <= MIN && MAX <= WIDE_MAX,
                "a wider range holds the narrower"
            );
        };
        Bounded(self.0)
    }
}

macro_rules! storage_form {
    ($storage:ty, $number:ty, $store:path, $read:path) => {
        impl<const MIN: u16, const MAX: u16> Bounded<$storage, MIN, MAX> {
            #[must_use]
            pub const fn new(number: $number) -> Option<Self> {
                match (Self::ENDS, $store(number)) {
                    (Some(Endpoints { lowest, highest }), Some(stored))
                        if $read(lowest) <= number && number <= $read(highest) =>
                    {
                        Some(Self(stored))
                    }
                    _ => None,
                }
            }

            #[must_use]
            pub const fn get(self) -> $number {
                $read(self.0)
            }

            #[must_use]
            pub const fn predecessor(self) -> Option<Self> {
                match self.get().checked_sub(1) {
                    Some(number) => Self::new(number),
                    None => None,
                }
            }

            #[must_use]
            pub const fn successor(self) -> Option<Self> {
                match self.get().checked_add(1) {
                    Some(number) => Self::new(number),
                    None => None,
                }
            }

            #[must_use]
            pub const fn saturating_predecessor(self) -> Self {
                match self.predecessor() {
                    Some(value) => value,
                    None => self,
                }
            }

            #[must_use]
            pub const fn saturating_successor(self) -> Self {
                match self.successor() {
                    Some(value) => value,
                    None => self,
                }
            }
        }

        impl<const MIN: u16, const MAX: u16> TryFrom<$number> for Bounded<$storage, MIN, MAX> {
            type Error = RangeError;

            fn try_from(number: $number) -> Result<Self, Self::Error> {
                Self::new(number).ok_or(RangeError {
                    number: u16::from(number),
                    min: MIN,
                    max: MAX,
                })
            }
        }

        impl<const MIN: u16, const MAX: u16> From<Bounded<$storage, MIN, MAX>> for $number {
            fn from(value: Bounded<$storage, MIN, MAX>) -> Self {
                value.get()
            }
        }

        impl<const MIN: u16, const MAX: u16> Serialize for Bounded<$storage, MIN, MAX> {
            fn serialize<W: serde::Serializer>(&self, serializer: W) -> Result<W::Ok, W::Error> {
                self.get().serialize(serializer)
            }
        }

        impl<'de, const MIN: u16, const MAX: u16> Deserialize<'de> for Bounded<$storage, MIN, MAX> {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let number: $number = Deserialize::deserialize(deserializer)?;
                Self::try_from(number).map_err(serde::de::Error::custom)
            }
        }
    };
}

storage_form!(u8, u8, Some, core::convert::identity);
storage_form!(u16, u16, Some, core::convert::identity);

#[must_use]
pub const fn next_byte(value: u8) -> u8 {
    const BYTE_MAX: u16 = u16::from_le_bytes([u8::MAX, 0]);
    let current = Bounded::<u8, 0, BYTE_MAX>(value);
    match current.successor() {
        Some(next) => next,
        None => Bounded::<u8, 0, BYTE_MAX>::LOWEST,
    }
    .get()
}

impl<const MAX: u16> Bounded<u8, 0, MAX> {
    const LOW_BITS: () = assert!(
        Self::has_values() && MAX.count_ones() == MAX.trailing_ones(),
        "the bound must fit in a byte and have all its low bits set"
    );

    #[must_use]
    pub const fn from_wrapped(number: u16) -> Self {
        let () = Self::LOW_BITS;
        let [low, _] = (number & MAX).to_le_bytes();
        Self(low)
    }

    #[must_use]
    pub const fn joined(self, other: Self) -> Self {
        let () = Self::LOW_BITS;
        let Self(bits) = other;
        Self(self.0 | bits)
    }
}

impl<const MIN: u16, const MAX: u16> Bounded<u16, MIN, MAX> {
    #[must_use]
    pub const fn clamped(number: u16) -> Self {
        const { assert!(MIN <= MAX) };
        match Self::new(number) {
            Some(within) => within,
            None if number < MIN => Self::LOWEST,
            None => Self::HIGHEST,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    Clear,
    Set,
}

impl Carry {
    #[must_use]
    pub const fn bit(self) -> u16 {
        match self {
            Self::Clear => 0,
            Self::Set => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sum<const MAX: u16> {
    pub value: Bounded<u16, 0, MAX>,
    pub carry: Carry,
}

enum Difference {
    Exact(Bounded<u16, 0, WORD_MAX>),
    Borrowed(Bounded<u16, 0, WORD_MAX>),
}

impl Difference {
    const fn modular_value(self) -> Bounded<u16, 0, WORD_MAX> {
        match self {
            Self::Exact(value) | Self::Borrowed(value) => value,
        }
    }
}

const WORD_MAX: u16 = u16::MAX;

#[must_use]
pub const fn subtract_words(left: u16, right: u16) -> u16 {
    Bounded(left).subtract(Bounded(right)).modular_value().get()
}

impl Bounded<u16, 0, WORD_MAX> {
    const fn subtract(self, other: Self) -> Difference {
        let left = self.get();
        let right = other.get();
        if left < right {
            let excess = right.strict_sub(left).strict_sub(1);
            Difference::Borrowed(Self(WORD_MAX.strict_sub(excess)))
        } else {
            Difference::Exact(Self(left.strict_sub(right)))
        }
    }
}

#[must_use]
pub const fn add_words(left: u16, right: u16) -> Sum<WORD_MAX> {
    Bounded(left).add_with_overflow(Bounded(right))
}

impl<const MAX: u16> Bounded<u16, 0, MAX> {
    #[must_use]
    pub const fn add_with_overflow(self, other: Self) -> Sum<MAX> {
        let remaining = MAX.strict_sub(self.get());
        if other.get() > remaining {
            Sum {
                value: Self(other.get().strict_sub(remaining).strict_sub(1)),
                carry: Carry::Set,
            }
        } else {
            let spare = remaining.strict_sub(other.get());
            Sum {
                value: Self(MAX.strict_sub(spare)),
                carry: Carry::Clear,
            }
        }
    }

    #[must_use]
    pub fn from_byte(number: u8) -> Self {
        const { assert!(MAX >= u16::from_le_bytes([u8::MAX, 0])) };
        Self(u16::from(number))
    }
}
storage_form!(
    num::NonZeroU16,
    u16,
    num::NonZeroU16::new,
    num::NonZeroU16::get
);

#[macro_export]
macro_rules! bounded_quantity {
    (
        $(#[$attribute:meta])*
        $visibility:vis struct $name:ident(Bounded<$storage:ty, $min:tt, $max:tt>) as $number:ty;
    ) => {
        $(#[$attribute])*
        #[derive(
            Clone,
            Copy,
            Debug,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[serde(transparent)]
        $visibility struct $name($crate::bounded::Bounded<$storage, $min, $max>);

        impl $name {
            $visibility const COUNT: usize =
                $crate::bounded::Bounded::<$storage, $min, $max>::COUNT;

            #[must_use]
            $visibility const fn new(
                number: $number,
            ) -> Option<Self> {
                Self::admitted($crate::bounded::Bounded::<$storage, $min, $max>::new(number))
            }

            #[must_use]
            $visibility const fn get(self) -> $number {
                self.0.get()
            }

            const fn admitted(
                value: Option<$crate::bounded::Bounded<$storage, $min, $max>>,
            ) -> Option<Self> {
                match value {
                    Some(value) => Some(Self(value)),
                    None => None,
                }
            }
        }

        impl TryFrom<$number> for $name {
            type Error = $crate::bounded::RangeError;

            fn try_from(
                number: $number,
            ) -> Result<Self, Self::Error> {
                $crate::bounded::Bounded::try_from(number).map(Self)
            }
        }

        impl From<$name> for $number {
            fn from(quantity: $name) -> Self {
                quantity.get()
            }
        }
    };
}

#[macro_export]
macro_rules! bounded_end_steps {
    (
        impl $name:ident {
            $(#[$lowest_attribute:meta])*
            $lowest_visibility:vis const $lowest:ident = LOWEST;
            $(#[$highest_attribute:meta])*
            $highest_visibility:vis const $highest:ident = HIGHEST;
            $(#[$above_attribute:meta])*
            $above_visibility:vis fn $above:ident = ONE_ABOVE;
            $(#[$below_attribute:meta])*
            $below_visibility:vis fn $below:ident = ONE_BELOW;
        }
    ) => {
        impl $name {
            $(#[$lowest_attribute])*
            $lowest_visibility const $lowest: Self = Self($crate::bounded::Bounded::LOWEST);
            $(#[$highest_attribute])*
            $highest_visibility const $highest: Self = Self($crate::bounded::Bounded::HIGHEST);

            $(#[$above_attribute])*
            #[must_use]
            $above_visibility const fn $above(self) -> Self {
                Self(self.0.saturating_successor())
            }

            $(#[$below_attribute])*
            #[must_use]
            $below_visibility const fn $below(self) -> Self {
                Self(self.0.saturating_predecessor())
            }
        }
    };
}

pub use bounded_end_steps;
pub use bounded_quantity;

#[cfg(test)]
mod tests;
