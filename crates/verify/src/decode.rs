use crate::source;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    WramTooShort { source: &'static str },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WramTooShort { source } => write!(formatter, "work RAM ends before {source}"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub fn directional_travel(
    wram: &[u8],
) -> Result<player::movement::DirectionalTravels, DecodeError> {
    let mut travels = player::movement::DirectionalTravels::default();
    for source::DirectionalTravelWords {
        direction,
        whole,
        fraction,
    } in source::SAMUS_DIRECTIONAL_TRAVEL
    {
        travels[direction] = player::movement::TravelDistance(types::fixed(
            core::num::Wrapping(whole.read(wram)?),
            fraction.read(wram)?,
        ));
    }
    Ok(travels)
}
