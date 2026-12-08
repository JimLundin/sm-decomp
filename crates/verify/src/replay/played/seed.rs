use super::word;
use crate::replay::{connected, data_failure, movement, progress, result::Outcome};
use crate::source;
use ::save_files::{BatteryImage, SaveFilesState};
use data::{assets::world, room::RoomKey};
use game::production::connected::inputs::Inputs;
use game::production::{played, room_loading};
use game::{exact::save_files::Format, production::save_files};
use import::rom::RomAddress;

pub(super) struct Battery {
    format: Format,
    state: SaveFilesState,
}

impl Battery {
    pub(super) fn load(
        record: &oracle_record::FrameRecord,
        layout: data::save_files::Layout,
    ) -> Result<Self, Outcome> {
        let bad = || data_failure(None, "played cartridge seed");
        let format = Format(layout);
        let image = BatteryImage::new(record.sram.to_vec()).ok_or_else(bad)?;
        let state = save_files::power_on(&format, &image);
        Ok(Self { format, state })
    }

    pub(super) fn held(
        &mut self,
        record: &oracle_record::FrameRecord,
        cut: u64,
    ) -> Result<(), Outcome> {
        let output = save_files::advance(&mut self.state, &self.format, save_files::Input::Hold)
            .map_err(|_| data_failure(Some(cut), "played cartridge hold"))?;
        if output.image.as_slice() != record.sram.as_ref() {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.battery".into(),
            });
        }
        Ok(())
    }
}

pub(super) fn bg1_offset(wram: &[u8]) -> Result<game::state::video::Scroll, Outcome> {
    let offset = |offset| {
        word(
            wram,
            source::WramWord {
                name: "BG1 scroll offset",
                offset,
            },
        )
    };
    Ok(game::state::video::Scroll {
        x: offset(0x091d)?,
        y: offset(0x091f)?,
    })
}

pub(super) fn language(wram: &[u8]) -> Result<types::options::Language, Outcome> {
    let japanese = word(
        wram,
        source::WramWord {
            name: "warning language",
            offset: 0x09e2,
        },
    )?;
    Ok(if japanese == 0 {
        types::options::Language::English
    } else {
        types::options::Language::Japanese
    })
}

pub(super) fn station_selector(wram: &[u8]) -> Result<types::StationId, Outcome> {
    word(
        wram,
        source::WramWord {
            name: "station selector",
            offset: 0x078b,
        },
    )
    .map(types::StationId)
}

#[derive(Clone)]
pub(super) struct Room {
    pub(super) inputs: Inputs,
    pub(super) ceres: actors::ceres::Stage,
    pub(super) hud: super::hud::Held,
    pub(super) map: (hud::Room, types::Area),
    /// Inside the passage's contents work, the load whose contents call the seed takes whole.
    pub(super) contents: Option<rooms::loader::RoomLoadState>,
}

pub(super) fn room(
    record: &oracle_record::FrameRecord,
    content: &connected::Content,
    world: &world::World,
) -> Result<(Room, played::passage::Room, session::progress::Progress), Outcome> {
    let seed = &record.wram;
    let unsupported = word(seed, source::CINEMATIC_ACTIVE)? != 0
        || word(seed, source::ELEVATOR_STATUS)? != 0
        || crate::replay::hud::time_stopped(seed)?;
    if unsupported {
        return Err(Outcome::Unsupported {
            cut: None,
            dependency: "played seed outside ordinary play".into(),
        });
    }
    let items = movement::items(word(seed, source::EQUIPPED_ITEMS)?);
    let inside_contents = return_fetch(record, world)?.filter(|seed| seed.awaiting_actors);
    let geometry = if inside_contents.is_some() {
        movement::level_world(seed, &content.movement, Vec::new())?
    } else {
        movement::borrowed(seed, seed, &content.movement)?.world
    };
    let room = imported_room(seed, world)?;
    let geometry = game::production::world::MovementWorld::new(
        geometry.cells().clone(),
        game::content::loader::room_content(room),
        geometry.enemies().to_vec(),
    )
    .map_err(|_| data_failure(None, "played room geometry"))?;
    let inputs = connected::seed_inputs(seed, items, geometry)?;
    let area = types::Area::try_from(room.place.area)
        .map_err(|_| data_failure(None, "played room area"))?;
    let map = (map_room(room), area);
    let progress = progress::decode(seed)?;
    let entrance = word(
        seed,
        source::WramWord {
            name: "played incoming door",
            offset: 0x078d,
        },
    )?;
    let entrance = import::world::doorway(RomAddress::new(0x83, entrance));
    let tileset = version_of(room, entrance, &progress).map(|version| version.tileset);
    let contents = match (inside_contents, chosen_version(room, entrance, &progress)) {
        (None, _) => None,
        (Some(pending), Some(version)) => Some(rooms::loader::RoomLoadState {
            kind: rooms::loader::LoadKind::Passage(pending.passage.door.doorway),
            ready: rooms::loader::LoadReady::Tiles(rooms::loader::RoomVersion {
                room: rooms::loader::RoomId(room.id.0),
                version,
            }),
        }),
        (Some(_), None) => return Err(data_failure(None, "played contents seed version")),
    };
    let played = played::passage::Room {
        id: room.id,
        area,
        entered_through: entrance,
        tileset,
        entry: crate::replay::shaft_entry::seeded(record)?,
        blocks: tilemap::State {
            cells: inputs.geometry.cells().clone(),
            places: tilemap::Places::default(),
            screens: screens(seed)?,
        },
        content: inputs.geometry.content().clone(),
        enemies: inputs.geometry.enemies().to_vec(),
        camera: connected::camera_room(seed)?,
    };
    let held = Room {
        inputs,
        map,
        contents,
        hud: super::hud::held(seed)?,
        ceres: match word(seed, source::CERES_STATUS)? {
            0 => actors::ceres::Stage::Calm,
            1 => actors::ceres::Stage::Getaway,
            2 => actors::ceres::Stage::Escape,
            _ => {
                return Err(Outcome::Unsupported {
                    cut: None,
                    dependency: "played seed in the Ceres escape".into(),
                });
            }
        },
    };
    Ok((held, played, progress))
}

fn imported_room<'a>(seed: &[u8], world: &'a world::World) -> Result<&'a world::Room, Outcome> {
    let bad = || data_failure(None, "played room doors");
    let id = import::world::id(RoomKey::from_room_pointer(word(seed, source::ROOM_PTR)?))
        .ok_or_else(bad)?;
    world.room(id).ok_or_else(bad)
}

fn screens(seed: &[u8]) -> Result<tilemap::Screens, Outcome> {
    let bad = || data_failure(None, "played blocks screens");
    let size = |offset| {
        word(
            seed,
            source::WramWord {
                name: "played room screens",
                offset,
            },
        )
        .and_then(|screens| u8::try_from(screens).map_err(|_| bad()))
    };
    Ok(tilemap::Screens {
        size: tilemap::ScreensSize::new(size(0x07a9)?, size(0x07ab)?).ok_or_else(bad)?,
        kinds: screen_kinds(seed)?.try_into().map_err(|_| bad())?,
    })
}

pub(super) fn screen_kinds(wram: &[u8]) -> Result<Vec<types::ScreenKind>, Outcome> {
    Ok(crate::source::SCROLLS
        .read(wram)
        .map_err(|_| data_failure(None, "played blocks screens"))?
        .iter()
        .map(|byte| data::level::ScrollArea::from(*byte).screen())
        .collect())
}

#[derive(Clone, Copy)]
pub(super) struct ReturnFetch {
    pub(super) passage: rooms::doors::Passage,
    pub(super) awaiting_actors: bool,
}

pub(super) fn return_fetch(
    record: &oracle_record::FrameRecord,
    world: &world::World,
) -> Result<Option<ReturnFetch>, Outcome> {
    use data::assets::world::{doorways::RIDLEY_TO_ESCAPE_58, rooms::CERES_RIDLEY_ROOM};
    use rooms::doors::{Fetching, Passage, Phase, WorkFrames};

    let wram = &record.wram;
    let read = |offset| {
        word(
            wram,
            source::WramWord {
                name: "return passage",
                offset,
            },
        )
    };
    if read(0x0998)? != 11 || read(0x099c)? != 0xe4a9 {
        return Ok(None);
    }
    let pointer = import::world::doorway(RomAddress::new(0x83, read(0x078d)?));
    if pointer != Some(RIDLEY_TO_ESCAPE_58) {
        return Ok(None);
    }
    let slide_frames = read(0x0925)?;
    let ended = read(0x0931)? & 0x8000 != 0;
    let awaiting_actors = !ended
        && matches!(
            super::platform::actor_fetch(record),
            super::platform::ActorFetch::Clearing(_) | super::platform::ActorFetch::Graphics
        )
        && read(0x0f78)? == 0
        && read(0x0fb8)? == 0
        && read(0x0ff8)? == 0
        && read(0x1038)? == 0;
    let phase = if ended && super::finished(record) {
        Phase::Landing(WorkFrames::LOWEST)
    } else if awaiting_actors
        || (!ended && matches!(record.nmi(), Some(nmi) if nmi.interrupted_pc == 0x0082_e529))
    {
        Phase::Arriving {
            placed: true,
            fetching: Fetching::Done,
        }
    } else {
        return Ok(None);
    };
    let bad = || data_failure(Some(record.index), "played return passage seed");
    let from = world.room(CERES_RIDLEY_ROOM).ok_or_else(bad)?;
    let through = world.doorway(RIDLEY_TO_ESCAPE_58).ok_or_else(bad)?;
    let here = import::world::id(RoomKey::from_room_pointer(read(0x079b)?));
    if here != Some(through.room) || read(0x093f)? != 2 {
        return Err(bad());
    }
    if !from
        .doors
        .iter()
        .any(|door| door.exit == world::Door::To(RIDLEY_TO_ESCAPE_58))
    {
        return Err(bad());
    }
    let door = rooms::doors::Door {
        doorway: types::DoorwayId(RIDLEY_TO_ESCAPE_58.0),
        items_dark: (read(0x07b3)? | read(0x07b1)?) & 1 != 0,
    };
    let arrival = room_loading::arrival(world, RIDLEY_TO_ESCAPE_58).map_err(|_| bad())?;
    let passage = Passage {
        phase,
        door,
        arrival: Some(arrival),
        slide_frames,
    };
    Ok(Some(ReturnFetch {
        passage,
        awaiting_actors,
    }))
}

#[cfg(test)]
pub(super) fn door_reached(
    world: &world::World,
    room: &played::passage::Room,
    through: types::DoorwayId,
) -> Result<rooms::doors::Door, Outcome> {
    let bad = || data_failure(None, "played room doors");
    let door_cells = room_loading::door_cells(world, room.id, &room.blocks.cells, &room.content)
        .map_err(|_| bad())?;
    let cell = door_cells
        .iter()
        .find(|door| {
            matches!(door.leads, rooms::doors::Leads::Doorway { doorway: d, .. } if d == through)
        })
        .ok_or_else(bad)?
        .cell;
    rooms::doors::FrameOfPlay {
        reached: &[types::Touch {
            cell,
            way: types::Way::Look,
        }],
        door_cells: &door_cells,
        here_dark: room_loading::items_dark(world, room.id).map_err(|_| bad())?,
    }
    .door_gone_through()
    .ok_or_else(bad)
}

fn map_room(room: &world::Room) -> hud::Room {
    hud::Room {
        cell: types::Pair {
            x: i32::from(room.place.x),
            y: i32::from(room.place.y).saturating_add(1),
        },
        blocks: types::Pair {
            x: room.size.blocks_across(),
            y: u16::from(room.size.height).wrapping_mul(16),
        },
    }
}

pub(super) fn version_of<'a>(
    room: &'a world::Room,
    entered_by: Option<types::DoorwayId>,
    progress: &session::progress::Progress,
) -> Option<&'a world::Version> {
    let place = match chosen_version(room, entered_by, progress)? {
        session::progress::Version::Conditional(place) => place,
        session::progress::Version::Default => room.conditional.len(),
    };
    room.version(place)
}

fn chosen_version(
    room: &world::Room,
    entered_by: Option<types::DoorwayId>,
    progress: &session::progress::Progress,
) -> Option<session::progress::Version> {
    let conditions: Vec<_> = room
        .conditional
        .iter()
        .map(|entry| entry.condition)
        .collect();
    let entered = session::progress::EnteredRoom {
        area: types::Area::try_from(room.place.area).ok()?,
        entered_by,
    };
    Some(
        session::progress::RoomStates {
            conditional: &conditions,
        }
        .choose(progress, entered),
    )
}
