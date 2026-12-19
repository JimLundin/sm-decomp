use crate::replay::result::Outcome;
use crate::replay::{ceres, ridley, shaft};
use game::production::played;

pub(crate) fn seed(
    wram: &[u8],
    doors: Vec<actors::door::CeresDoor>,
    stage: actors::population::stage::Stage,
) -> Result<played::station::State, Outcome> {
    use actors::population::roster::{HeadActor, RoomActor, StationActor, StationActors};
    let door_slots = if doors.is_empty() {
        Vec::new()
    } else {
        ceres::doors(wram)?
            .iter()
            .map(|slot| usize::from(slot.0))
            .collect()
    };
    let vent_slots = super::steam::slots(wram)?.into_iter().map(usize::from);
    let ridley = ridley::seed(wram)?;
    let head = match &ridley {
        Some(_) => Some(HeadActor::Ridley),
        None if ceres::shaft_overlay(wram)? => Some(HeadActor::Overlay),
        None => None,
    };
    let mut rest: Vec<_> = door_slots
        .into_iter()
        .zip(doors)
        .map(|(slot, door)| (slot, RoomActor::Door(door)))
        .chain(vent_slots.map(|slot| (slot, RoomActor::Vent)))
        .collect();
    rest.sort_by_key(|&(slot, _)| slot);
    let roster = head
        .into_iter()
        .map(StationActor::Head)
        .chain(rest.into_iter().map(|(_, actor)| StationActor::Room(actor)))
        .collect();
    let actors = StationActors::new(roster).map_err(|reason| Outcome::Unsupported {
        cut: None,
        dependency: format!("Ceres seed population: {reason}"),
    })?;
    Ok(played::station::State {
        supplementary: actors::SupplementaryActors::empty(),
        actors,
        vents: super::steam::decode(wram)?,
        pad_and_cover: shaft::pad_and_cover(wram)?,
        escape_shaft: None,
        ridley,
        ridley_clock: ridley::clock(wram)?,
        warning: None,
        stage,
    })
}
