use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::shaft;
use game::production::played;

pub(crate) fn expected(
    wram: &[u8],
    elevator: shaft::ElevatorHold,
) -> Result<[Observation; 2], Outcome> {
    shaft::observations(&shaft::pad_cover_with_elevator(wram, elevator)?)
}

pub(crate) fn actual(station: &played::station::State) -> Result<[Observation; 2], Outcome> {
    shaft::observations(&station.pad_and_cover)
}
