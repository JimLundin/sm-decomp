use crate::replay::result::Outcome;
use crate::replay::{ceres, ridley, shaft};
use game::production::played;

pub(crate) fn seed(
    wram: &[u8],
    doors: Vec<actors::door::CeresDoor>,
    stage: actors::population::stage::Stage,
    content: &played::Content,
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
    let vents = super::steam::decode(wram, &content.vent_content.programs)?;
    let ridley = ridley::seed(wram, &content.ridley)?;
    let head = match ridley {
        Some(seeded_ridley) => Some(HeadActor::Ridley(seeded_ridley)),
        None => super::shaft_native::overlay_picture::seed(wram, &content.overlay_program)?
            .map(HeadActor::Overlay),
    };
    let mut rest: Vec<_> = door_slots
        .into_iter()
        .zip(doors)
        .map(|(slot, door)| (slot, RoomActor::Door(door)))
        .chain(
            vent_slots
                .zip(vents)
                .map(|(slot, vent)| (slot, RoomActor::Vent(vent))),
        )
        .collect();
    rest.sort_by_key(|&(slot, _)| slot);
    let roster = head
        .into_iter()
        .map(|actor| StationActor::Head(Box::new(actor)))
        .chain(rest.into_iter().map(|(_, actor)| StationActor::Room(actor)))
        .collect();
    let actors = StationActors::new(roster).map_err(|reason| Outcome::Unsupported {
        cut: None,
        dependency: format!("Ceres seed population: {reason}"),
    })?;
    Ok(played::station::State {
        supplementary: actors::SupplementaryActors::empty(),
        actors,
        pad_and_cover: shaft::pad_and_cover(wram, &content.pad_program)?,
        escape_shaft: None,
        stage,
    })
}

#[derive(serde::Serialize)]
pub(super) enum ObservedStage {
    Known(actors::population::stage::Stage),
    Unrecognized(u16),
}

impl ObservedStage {
    pub(super) const fn read(word: u16) -> Self {
        use actors::population::stage::Stage;
        match word {
            0 => Self::Known(Stage::Calm),
            1 => Self::Known(Stage::Getaway),
            2 => Self::Known(Stage::Escape),
            other => Self::Unrecognized(other),
        }
    }
}
