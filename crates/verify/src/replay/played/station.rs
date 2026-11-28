//! The Ceres station's State as the seed holds it. Its actors' compared fields are their own
//! modules': `ceres_doors`, `ridley` and `shaft`.

use crate::replay::result::Outcome;
use crate::replay::{ceres, ridley, shaft};
use game::production::played;

/// The station as the seed holds it, with the seed room's Ceres `doors` and the held `stage`.
/// Its list is the room's actors in their slots' order: Ridley or the shaft's overlay at the
/// head, then its doors and vents. A seed part-way through a clearing holds the slots before its
/// first actor as cleared.
pub(super) fn seed(
    wram: &[u8],
    doors: Vec<boss_ceres_ridley::CeresDoor>,
    stage: boss_ceres_ridley::Stage,
) -> Result<played::station::State, Outcome> {
    use boss_ceres_ridley::HeadActor;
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
    } else {
        ceres::shaft_overlay(wram)?.then_some(HeadActor::Overlay)
    };
    let actors = played::station::in_room_order(
        head,
        door_slots.iter().copied().zip(doors),
        vent_slots.iter().copied(),
    );
    let first_slot = door_slots.iter().chain(&vent_slots).min().copied();
    let cleared = if head.is_some() {
        0
    } else {
        first_slot.unwrap_or(0)
    };
    Ok(played::station::State {
        actors,
        cleared,
        vents: super::steam::decode(wram)?,
        pad_and_cover: shaft::pad_and_cover(wram)?,
        escape_shaft: None,
        ridley,
        ridley_clock: ridley::clock(wram)?,
        warning: None,
        stage,
    })
}
