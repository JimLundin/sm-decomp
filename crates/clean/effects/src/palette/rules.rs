use core::num;

const REFERENCE_PLACES: u8 = 8;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub places: num::NonZeroU8,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        places: num::NonZeroU8::new(REFERENCE_PLACES).unwrap(),
    };
}
