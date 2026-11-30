pub(super) mod flyby;
pub(super) mod retreat;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{data_failure, ridley};
use boss_ceres_ridley::{RidleyContent, TAIL_SEGMENTS};
use data::assets::actors::CeresRidleyColours;
use game::production::{played, ridley as production};
use oracle_record::FrameRecord;
use types::{Pair, Px};

pub(super) fn content(
    colours: &CeresRidleyColours,
    art: &data::assets::ridley_flyby::Flyby,
) -> Result<RidleyContent, Outcome> {
    production::content(colours, art)
        .map_err(|production::ColourFault| data_failure(None, "Ceres Ridley content"))
}

pub(super) fn placement(wram: &[u8]) -> Result<Observation, Outcome> {
    Ok(placed(ridley::placed(wram)?))
}

pub(super) fn placed(value: bool) -> Observation {
    Observation::quantity("ridley.placed", i64::from(value))
}

pub(super) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let Some((ridley, seen)) = ridley::observed(wram)? else {
        return Ok(ridley::observations(None));
    };
    let tail = ridley::tail_segments(wram, ridley.phase)?;
    let mut fields = ridley::observations(Some((&ridley, seen, &tail)));
    if (ridley.phase.tail_at_rest() || ridley.phase.moving())
        && let Some(flight) = ridley.flight_tail
    {
        fields.extend(places(&flight.places()));
    }
    Ok(fields)
}

pub(super) fn actual(station: &played::station::State) -> Vec<Observation> {
    let Some(ridley) = station.ridley.as_ref() else {
        return ridley::observations(None);
    };
    let tail = ridley::modelled_tail_segments(ridley);
    ridley::observations(Some((ridley, ridley::Shows::of(ridley.phase), &tail)))
}

pub(super) fn expected_swish(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Observation, Outcome> {
    let added = super::screens::Queues::read(previous)?.added(current, false)?;
    Ok(swish(added.contains(&[3, 0x21, 0])))
}

pub(super) fn swish(requested: bool) -> Observation {
    Observation::quantity("ridley.tail.swish-request", i64::from(requested))
}

pub(super) fn places(
    published: &[Pair<Px>; TAIL_SEGMENTS],
) -> impl Iterator<Item = Observation> + '_ {
    published.iter().enumerate().map(|(index, Pair { x, y })| {
        Observation::quantity(
            format!("ridley.tail.place.{index}"),
            (i64::from(x.0) << 16) | i64::from(y.0),
        )
    })
}
