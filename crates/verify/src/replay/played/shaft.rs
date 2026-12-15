use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::shaft;
use game::production::played;

pub(crate) fn expected(wram: &[u8], elevator: bool) -> Result<[Observation; 2], Outcome> {
    Ok(shaft::observations(&shaft::pad_cover_with_elevator(
        wram,
        shaft::ElevatorHold::from(elevator),
    )?))
}

pub(crate) fn actual(station: &played::station::State) -> [Observation; 2] {
    shaft::observations(&station.pad_and_cover)
}
