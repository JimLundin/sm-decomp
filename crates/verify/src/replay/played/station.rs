use crate::replay::result::Outcome;
use crate::replay::{ridley, shaft};
use actors::population::roster::RoomActor;
use game::production::played;

struct RoomSlot {
    slot: usize,
    occupant: RoomActor,
}

const fn room_slot(entry: &RoomSlot) -> usize {
    entry.slot
}

fn room_slots(
    doors: Vec<super::ceres_doors::SlottedDoor>,
    vents: Vec<super::steam::SlottedVent>,
) -> Vec<RoomSlot> {
    by_room_slot(
        doors
            .into_iter()
            .map(|entry| RoomSlot {
                slot: usize::from(entry.slot.index()),
                occupant: RoomActor::Door(entry.door),
            })
            .chain(vents.into_iter().map(|entry| RoomSlot {
                slot: usize::from(entry.slot),
                occupant: RoomActor::Vent(entry.vent),
            }))
            .collect(),
    )
}

fn by_room_slot(mut rest: Vec<RoomSlot>) -> Vec<RoomSlot> {
    rest.sort_by_key(room_slot);
    rest
}

pub(crate) fn seed(
    wram: &[u8],
    doors: Vec<super::ceres_doors::SlottedDoor>,
    stage: actors::population::stage::Stage,
    content: &played::Content,
) -> Result<played::station::State, Outcome> {
    use actors::population::roster::{HeadActor, StationActor, StationActors};
    let vents = super::steam::decode_station(wram, &content.vent_content.programs)?;
    let ridley = ridley::seed(wram, &content.ridley)?;
    let head = match ridley {
        Some(seeded_ridley) => Some(HeadActor::Ridley(seeded_ridley)),
        None => super::shaft_native::overlay_picture::seed(wram, &content.overlay_program)?
            .map(HeadActor::Overlay),
    };
    let rest = room_slots(doors, vents);
    let roster = head
        .into_iter()
        .map(|actor| StationActor::Head(Box::new(actor)))
        .chain(
            rest.into_iter()
                .map(|entry| StationActor::Room(entry.occupant)),
        )
        .collect();
    let actors = StationActors::new(roster).map_err(|reason| Outcome::Unsupported {
        cut: None,
        dependency: format!("Ceres seed population: {reason}"),
    })?;
    Ok(played::station::State {
        warning_wait: None,
        contacts: None,
        supplementary: actors::SupplementaryActors::empty(),
        actors,
        pad_cover: shaft::pad_cover(wram, &content.pad_program)?,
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
