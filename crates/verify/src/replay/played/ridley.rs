pub(crate) mod flyby;
pub(crate) mod retreat;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::ridley;
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::tail::flight::{TAIL_SEGMENTS, TailSwish};
use game::production::played;
use oracle_record::FrameRecord;
use types::{Pair, Px};

pub(crate) fn placement(wram: &[u8]) -> Result<Observation, Outcome> {
    Ok(placement_field(i64::from(ridley::placed(wram)?)))
}

pub(crate) fn placed(ridley: Option<&CeresRidley>) -> Observation {
    placement_field(i64::from(ridley.is_some()))
}

fn placement_field(value: i64) -> Observation {
    Observation::quantity("ridley.placed", value)
}

pub(crate) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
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

pub(crate) fn actual(station: &played::station::State) -> Vec<Observation> {
    let Some(ridley) = station.actors.last_ridley() else {
        return ridley::observations(None);
    };
    let tail = ridley::modelled_tail_segments(ridley);
    ridley::observations(Some((ridley, ridley::Shows::of(ridley.phase), &tail)))
}

pub(crate) fn expected_swish(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Observation, Outcome> {
    let added = super::screens::Queues::read(previous)?
        .added(current, super::screens::SoundQueues::Common)?;
    Ok(swish_field(i64::from(added.contains(&[3, 0x21, 0]))))
}

pub(crate) fn swish(request: Option<TailSwish>) -> Observation {
    swish_field(i64::from(request.is_some()))
}

fn swish_field(requested: i64) -> Observation {
    Observation::quantity("ridley.tail.swish-request", requested)
}

pub(crate) fn places(
    published: &[Pair<Px>; TAIL_SEGMENTS],
) -> impl Iterator<Item = Observation> + '_ {
    published.iter().enumerate().map(|(index, Pair { x, y })| {
        Observation::quantity(
            format!("ridley.tail.place.{index}"),
            (i64::from(x.0) << 16) | i64::from(y.0),
        )
    })
}
