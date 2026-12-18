use super::word;
use crate::replay::{data_failure, movement, ordinary, progress, result::Outcome};
use crate::source;
use ::save_files::{BatteryImage, SaveFilesState};
use data::{assets::world, room::RoomKey};
use game::production::played::Inputs;
use game::production::{played, room_loading};
use game::{exact::save_files::Format, production::save_files};
use import::rom::RomAddress;

pub(crate) struct Battery {
    format: Format,
    state: SaveFilesState,
}

impl Battery {
    pub(crate) fn load(
        record: &oracle_record::FrameRecord,
        layout: data::save_files::Layout,
    ) -> Result<Self, Outcome> {
        let bad = || data_failure(None, "played cartridge seed");
        let format = Format(layout);
        let image = BatteryImage::new(record.sram.to_vec()).ok_or_else(bad)?;
        let state = save_files::power_on(&format, &image);
        Ok(Self { format, state })
    }

    pub(crate) fn held(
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

pub(crate) fn room_exposure(wram: &[u8]) -> Result<camera::ExposureState, Outcome> {
    let [x, y] = [0x08ff, 0x0901].map(|offset| {
        word(
            wram,
            source::WramWord {
                name: "last serviced room block",
                offset,
            },
        )
        .map(u16::cast_signed)
    });
    Ok(camera::ExposureState {
        serviced: types::Pair { x: x?, y: y? },
    })
}

pub(crate) fn room_picture(
    seed: &oracle_record::FrameRecord,
    video: &mut played::room_video::RoomVideo,
    room: &played::passage::Room,
    stage: actors::ceres::Stage,
) -> Result<(), Outcome> {
    use game::state::video::Scroll;
    use render::level_lines::{BackgroundPicture, FrontAlignment, ShaftAnchor};

    let words = |[x, y]: [u16; 2], name| {
        [x, y].map(|offset| word(&seed.wram, source::WramWord { name, offset }))
    };
    let [x, y] = words([0x091d, 0x091f], "front picture alignment");
    let alignment = FrontAlignment(types::Pair {
        x: core::num::Wrapping(x?),
        y: core::num::Wrapping(y?),
    });
    let anchor = if stage == actors::ceres::Stage::Escape
        && room.entered_through == Some(world::doorways::FALLING_TILE_TO_ELEVATOR)
    {
        let [x, y] = words([0x0921, 0x0923], "shaft back picture offset");
        Some(ShaftAnchor(types::Pair {
            x: core::num::Wrapping(x?.wrapping_neg()),
            y: core::num::Wrapping(y?.wrapping_neg()),
        }))
    } else {
        None
    };
    let [x, y] = words([0xb1, 0xb3], "prepared front scroll");
    video.video.batch.registers.scroll[0] = Scroll { x: x?, y: y? };
    let [x, y] = super::room_video::prepared_back_scroll(seed)?;
    video.video.batch.registers.scroll[1] = Scroll { x, y };
    let prepared = types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    };
    let [x, y] = seed.ppu.bg_scroll[1];
    video.video.committed.scroll[1] = Scroll { x, y };
    video.picture = BackgroundPicture {
        alignment,
        anchor,
        prepared,
    };
    Ok(())
}

pub(crate) fn language(wram: &[u8]) -> Result<types::options::Language, Outcome> {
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

pub(crate) fn station_selector(wram: &[u8]) -> Result<types::StationId, Outcome> {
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
pub(crate) struct Room {
    pub(crate) inputs: Inputs,
    pub(crate) ceres: actors::ceres::Stage,
    pub(crate) hud: super::hud::Held,
    pub(crate) map: (hud::Room, types::Area),
    pub(crate) seeded_inside_contents: Option<types::DoorwayId>,
}

pub(crate) fn room(
    record: &oracle_record::FrameRecord,
    content: &ordinary::Content,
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
    let inside_contents =
        return_fetch(record, world)?.filter(|seed| seed.actors == ReturnActors::Awaited);
    let geometry = match inside_contents {
        Some(_) => movement::level_world(seed, &content.movement, Vec::new())?,
        None => movement::borrowed(seed, seed, &content.movement)?.world,
    };
    let room = imported_room(seed, world)?;
    let geometry = game::production::world::MovementWorld::new(
        geometry.cells().clone(),
        game::content::loader::room_content(room),
        geometry.enemies().to_vec(),
    )
    .map_err(|_| data_failure(None, "played room geometry"))?;
    let inputs = ordinary::seed_inputs(seed, items, geometry)?;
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
        camera: ordinary::camera_room(seed)?,
        music: played::passage::NO_MUSIC_NAMED,
    };
    let held = Room {
        inputs,
        map,
        seeded_inside_contents: inside_contents.map(|seed| seed.passage.door.doorway),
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

pub(crate) fn screen_kinds(wram: &[u8]) -> Result<Vec<types::ScreenKind>, Outcome> {
    Ok(crate::source::SCROLLS
        .read(wram)
        .map_err(|_| data_failure(None, "played blocks screens"))?
        .iter()
        .map(|byte| data::level::ScrollArea::from(*byte).screen())
        .collect())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReturnActors {
    Awaited,
    Other,
}

#[derive(Clone)]
pub(crate) struct ReturnFetch {
    pub(crate) passage: rooms::doors::Passage,
    actors: ReturnActors,
}

pub(crate) fn return_fetch(
    record: &oracle_record::FrameRecord,
    world: &world::World,
) -> Result<Option<ReturnFetch>, Outcome> {
    use data::assets::world::{doorways::RIDLEY_TO_ESCAPE_58, rooms::CERES_RIDLEY_ROOM};
    use rooms::doors::{Passage, Phase, WorkFrames};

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
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: WorkFrames::HIGHEST,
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
        items_dark: ((read(0x07b3)? | read(0x07b1)?) & 1 != 0).into(),
    };
    let arrival = room_loading::arrival(world, RIDLEY_TO_ESCAPE_58).map_err(|_| bad())?;
    let passage = Passage {
        phase,
        door,
        arrival: Some(arrival),
        slide_frames,
        contents: rooms::doors::ContentsProgress::BeforeSet,
        pending_music: Vec::new(),
    };
    Ok(Some(ReturnFetch {
        passage,
        actors: if awaiting_actors {
            ReturnActors::Awaited
        } else {
            ReturnActors::Other
        },
    }))
}

#[cfg(test)]
pub(crate) fn door_reached(
    loader: &rooms::loader::LoaderContent,
    world: &world::World,
    room: &played::passage::Room,
    through: types::DoorwayId,
) -> Result<rooms::doors::Door, Outcome> {
    let bad = || data_failure(None, "played room doors");
    let door_cells = room_loading::door_cells(loader, room.id, &room.blocks.cells, &room.content)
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

pub(crate) fn version_of<'a>(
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
