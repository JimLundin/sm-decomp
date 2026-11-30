//! Checked ranges: a quantity's number, kept between two inclusive bounds.
//!
//! `Bounded<Storage, MIN, MAX>` holds a number from `MIN` to `MAX`, two words, in one of three
//! storage forms: a byte (`u8`), a word (`u16`) or a positive word (`num::NonZeroU16`, whose 0 an
//! `Option` uses for none). A value can be made only when the range holds values: its minimum at
//! most its maximum, and both numbers the storage holds. Then its checked constructor and its
//! load accept only the numbers from `MIN` to `MAX`, and a named constant outside them fails to
//! build. It saves as its number alone: one byte, or one word. The storage traits are sealed:
//! no other crate adds a form.
//!
//! A quantity keeps its own type around one of these, declared with `bounded_quantity!`, and its
//! own rule for a step past either bound. A quantity whose rule stops at either end takes its
//! two ends and its two stopping steps from `bounded_end_steps!`.

use core::fmt;
use core::num;

use serde::{Deserialize, Serialize};

/// A number from `MIN` to `MAX`, both included, held in `S`, a `Storage`. It is read from and
/// written as its number, which loading checks as construction does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    try_from = "S::Number",
    into = "S::Number",
    bound(
        serialize = "S::Number: Serialize, Self: Into<S::Number>",
        deserialize = "S::Number: Deserialize<'de>, Self: TryFrom<S::Number, Error = OutOfRange>"
    )
)]
pub struct Bounded<S: Storage, const MIN: u16, const MAX: u16>(S);

/// A storage form: what a range's value is held in.
///
/// Only the three forms this module names are storage: the trait is sealed, so no other crate
/// can add a form whose value differs from the number it was checked as.
pub trait Storage: Copy + sealed::Sealed {
    /// The number it holds, as a caller gives and reads it.
    type Number: Copy;
}

/// The seal that keeps storage to this module's three forms: a public trait in a private
/// module, which other crates can name in no `impl`.
mod sealed {
    use core::num;

    /// A storage form this module supports.
    pub trait Sealed {}

    impl Sealed for u8 {}
    impl Sealed for u16 {}
    impl Sealed for num::NonZeroU16 {}
}

/// A storage form's value of the number `N`, or none when the storage can't hold `N`. Sealed
/// with `Storage`, so its values are only the three forms' own.
pub trait Holds<const N: u16>: Storage {
    /// The value of `N`, if the storage holds it.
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

/// A number as a byte, if it is one. The standard checked `u8::try_from` can't run in a
/// constant, and a range's bounds are read in constants.
const fn byte(number: u16) -> Option<u8> {
    match number.to_be_bytes() {
        [0, low] => Some(low),
        _ => None,
    }
}

/// A number its range refuses: the number, and the range's minimum and maximum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRange {
    /// The number refused.
    pub number: u16,
    /// The range's minimum.
    pub min: u16,
    /// The range's maximum.
    pub max: u16,
}

impl fmt::Display for OutOfRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { number, min, max } = self;
        write!(formatter, "{number} lies outside its range, {min} to {max}")
    }
}

impl<S: Holds<MIN> + Holds<MAX>, const MIN: u16, const MAX: u16> Bounded<S, MIN, MAX> {
    /// The range's ends as stored, or none when the range holds no value.
    const ENDS: Option<(S, S)> = match (<S as Holds<MIN>>::VALUE, <S as Holds<MAX>>::VALUE) {
        (Some(lowest), Some(highest)) if MIN <= MAX => Some((lowest, highest)),
        _ => None,
    };
    /// Whether the range holds any value: its minimum at most its maximum, and both numbers the
    /// storage holds. A range that doesn't makes no value.
    pub const HOLDS_VALUES: bool = Self::ENDS.is_some();
    /// The minimum, as a value.
    pub const LOWEST: Self = Self::constant::<MIN>();
    /// The maximum, as a value.
    pub const HIGHEST: Self = Self::constant::<MAX>();

    /// The value `N`, for a named constant: one outside the range fails to build.
    #[must_use]
    pub const fn constant<const N: u16>() -> Self
    where
        S: Holds<N>,
    {
        const {
            match <S as Holds<N>>::VALUE {
                Some(value) if Self::HOLDS_VALUES && MIN <= N && N <= MAX => Self(value),
                _ => panic!("a named constant lies outside its range"),
            }
        }
    }
}

/// The checked operations of one storage form, written once: `$storage` holds a `$number`,
/// `$store` puts a number into storage, if the storage holds it, and `$read` reads it back.
macro_rules! storage_form {
    ($storage:ty, $number:ty, $store:path, $read:path) => {
        impl<const MIN: u16, const MAX: u16> Bounded<$storage, MIN, MAX> {
            /// The value of `number`, if the range admits it.
            #[must_use]
            pub const fn new(number: $number) -> Option<Self> {
                match (Self::ENDS, $store(number)) {
                    (Some((lowest, highest)), Some(stored))
                        if $read(lowest) <= number && number <= $read(highest) =>
                    {
                        Some(Self(stored))
                    }
                    _ => None,
                }
            }

            /// Its number.
            #[must_use]
            pub const fn get(self) -> $number {
                $read(self.0)
            }

            /// The value one below, or none at the minimum.
            #[must_use]
            pub const fn predecessor(self) -> Option<Self> {
                match self.get().checked_sub(1) {
                    Some(number) => Self::new(number),
                    None => None,
                }
            }

            /// The value one above, or none at the maximum.
            const fn successor(self) -> Option<Self> {
                match self.get().checked_add(1) {
                    Some(number) => Self::new(number),
                    None => None,
                }
            }

            /// The value one below, staying at the minimum.
            #[must_use]
            pub const fn saturating_predecessor(self) -> Self {
                match self.predecessor() {
                    Some(value) => value,
                    None => self,
                }
            }

            /// The value one above, staying at the maximum.
            #[must_use]
            pub const fn saturating_successor(self) -> Self {
                match self.successor() {
                    Some(value) => value,
                    None => self,
                }
            }
        }

        impl<const MIN: u16, const MAX: u16> TryFrom<$number> for Bounded<$storage, MIN, MAX> {
            type Error = OutOfRange;

            fn try_from(number: $number) -> Result<Self, Self::Error> {
                Self::new(number).ok_or(OutOfRange {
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
    };
}

storage_form!(u8, u8, Some, core::convert::identity);
storage_form!(u16, u16, Some, core::convert::identity);
storage_form!(
    num::NonZeroU16,
    u16,
    num::NonZeroU16::new,
    num::NonZeroU16::get
);

/// Declares a quantity: its own type around a `Bounded` range, with the range's checked
/// construction (`new`), its reading (`get`), and conversion from and into its number.
///
/// `pub struct Level(Bounded<u8, 0, FULL_LEVEL>) as u8;` declares `Level`, given and read as a
/// `u8`: the storage's number, which the compiler holds it to. Each bound is one token: a
/// literal, a constant's name or a block. It is read from and written as its number, which
/// loading checks as construction does; the crate that declares one saves with serde. The
/// quantity's own constants and steps stay with it, built from the range's:
/// `Self(Bounded::LOWEST)`, `Self::admitted(self.0.predecessor())`.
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
            /// The quantity of this number, if its range admits it.
            #[must_use]
            $visibility const fn new(
                number: $number,
            ) -> Option<Self> {
                Self::admitted($crate::bounded::Bounded::<$storage, $min, $max>::new(number))
            }

            /// Its number.
            #[must_use]
            $visibility const fn get(self) -> $number {
                self.0.get()
            }

            /// A value of its range, if there is one, as this quantity.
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
            type Error = $crate::bounded::OutOfRange;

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

/// Gives a declared quantity its two ends and its two steps that stop there, for a quantity
/// whose rule stops at either end of its range.
///
/// The four items come in this order, each with its own name and doc: the lowest value, the
/// highest value, the step one above (staying at the highest) and the step one below (staying at
/// the lowest). A quantity whose rule does something else at an end writes its own.
///
/// ```ignore
/// bounded_end_steps! {
///     impl Level {
///         /// Black: level 0.
///         pub const BLACK = LOWEST;
///         /// Full: level 15.
///         pub const FULL = HIGHEST;
///         /// One level brighter, stopping at full.
///         pub fn brighter = ONE_ABOVE;
///         /// One level darker, stopping at black.
///         pub fn darker = ONE_BELOW;
///     }
/// }
/// ```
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

#[cfg(test)]
mod tests;
