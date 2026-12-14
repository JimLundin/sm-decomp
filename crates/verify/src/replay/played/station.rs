use crate::replay::result::Outcome;
use crate::replay::{ceres, ridley, shaft};
use game::production::played;

pub(super) fn seed(
    wram: &[u8],
    doors: Vec<actors::ceres::CeresDoor>,
    stage: actors::ceres::Stage,
) -> Result<played::station::State, Outcome> {
    use actors::ceres::HeadActor;
    let door_slots = if doors.is_empty() {
        Vec::new()
    } else {
        ceres::doors(wram)?
            .iter()
            .map(|slot| usize::from(slot.0))
            .collect()
    };
    let vent_slots: Vec<usize> = super::steam::slots(wram)?
        .into_iter()
        .map(usize::from)
        .collect();
    let ridley = ridley::seed(wram)?;
    let head = if ridley.is_some() {
        Some(HeadActor::Ridley)
    } else if ceres::shaft_overlay(wram)? {
        Some(HeadActor::Overlay)
    } else {
        None
    };
    let actors = played::station::in_room_order(
        head,
        door_slots.iter().copied().zip(doors),
        vent_slots.iter().copied(),
    );
    Ok(played::station::State {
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
