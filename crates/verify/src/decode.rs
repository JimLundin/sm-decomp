use crate::source;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("work RAM ends before {region}")]
    WramTooShort { region: &'static str },
}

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
