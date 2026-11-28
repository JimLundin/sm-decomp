//! The adjustable numbers of the colour effects.

/// Spec: `EffectStarts`. How many effects may run at once in the reference game.
const REFERENCE_PLACES: u8 = 8;

/// Spec: `EffectStarts`. How many places effects run in: 1 through 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceCount(u8);

impl PlaceCount {
    /// The reference game's 8 places.
    pub const REFERENCE: Self = Self(REFERENCE_PLACES);

    /// The count, if it is 1 through 255.
    #[must_use]
    pub const fn new(places: u8) -> Option<Self> {
        if places == 0 {
            None
        } else {
            Some(Self(places))
        }
    }

    /// How many places there are.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The numbers the model reads; `Rules::REFERENCE` holds the spec's vanilla values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Spec: `EffectStarts`, `places`. How many effects may run at once.
    pub places: PlaceCount,
}

impl Rules {
    /// The reference game.
    pub const REFERENCE: Self = Self {
        places: PlaceCount::REFERENCE,
    };
}
