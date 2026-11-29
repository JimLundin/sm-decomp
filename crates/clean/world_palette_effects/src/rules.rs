//! The adjustable numbers of the colour effects.

use core::num;

/// Spec: `EffectStarts`. How many effects may run at once in the reference game.
const REFERENCE_PLACES: u8 = 8;

/// The numbers the model reads; `Rules::REFERENCE` holds the spec's vanilla values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Spec: `EffectStarts`, `places`. How many places effects run in, so how many may run at
    /// once: 1 through 255.
    pub places: num::NonZeroU8,
}

impl Rules {
    /// The reference game.
    pub const REFERENCE: Self = Self {
        places: num::NonZeroU8::new(REFERENCE_PLACES).unwrap(),
    };
}
