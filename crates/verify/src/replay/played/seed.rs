use super::word;
use crate::replay::{data_failure, movement, ordinary, progress, result::Outcome};
use crate::source;
use ::save_files::{BatteryImage, SaveFilesState};
use data::{assets::world, room::RoomKey};
use game::production::{played, room_loading};
use game::{exact::save_files::Format, production::save_files};
use import::rom::RomAddress;
use rooms::doors::ItemVisibility;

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
        let image = BatteryImage::new(record.sram.clone()).ok_or_else(bad)?;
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
        if output.image.as_slice() == record.sram.as_slice() {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "save-files.battery".into(),
            })
        }
    }
}

fn serviced_block(wram: &[u8], offset: u16) -> Result<i16, Outcome> {
    word(
        wram,
        source::WramWord {
            name: "last serviced room block",
            offset,
        },
    )
    .map(u16::cast_signed)
}

pub(crate) fn room_exposure(wram: &[u8]) -> Result<camera::ExposureState, Outcome> {
    let [x, y] = [0x08ff, 0x0901].map(|offset| serviced_block(wram, offset));
    Ok(camera::ExposureState {
        serviced: types::Pair { x: x?, y: y? },
    })
}

pub(crate) fn room_picture(
    seed: &oracle_record::FrameRecord,
    video: &mut played::room_video::RoomVideo,
    room: &played::passage::Room,
    stage: actors::population::stage::Stage,
) -> Result<(), Outcome> {
    use game::state::video::CgramWord;
    let colours: [u16; render::PALETTE_SLOTS] = seed
        .cgram
        .as_slice()
        .try_into()
        .map_err(|_| data_failure(Some(seed.index), "seed room displayed colours"))?;
    let SeededPicture {
        front,
        back,
        picture,
    } = seeded_picture(seed, room, stage)?;
    if stage.has_ridley_fled()
        && matches!(
            room.id,
            world::rooms::FALLING_TILE_ROOM | world::rooms::CERES_RIDLEY_ROOM
        )
    {
        admit_escape_objects(seed, &mut video.video, room.id)?;
    }
    let shown = &mut video.video;
    shown.memory.show_colours(colours.map(CgramWord));
    shown.batch.registers.set_front_scroll(front);
    shown.batch.registers.set_back_scroll(back);
    video.show_picture(picture);
    admit_display(seed, video)
}

fn admit_display(
    seed: &oracle_record::FrameRecord,
    video: &mut played::room_video::RoomVideo,
) -> Result<(), Outcome> {
    let [_, [live_x, live_y], ..] = seed.ppu.bg_scroll;
    video
        .video
        .committed
        .set_back_scroll(game::state::video::Scroll {
            x: live_x,
            y: live_y,
        });
    let _ = video
        .published_light
        .replace(super::arrival::screen_light(seed.ppu.inidisp)?);
    let _ = video.published_back.replace(types::Pair {
        x: core::num::Wrapping(live_x),
        y: core::num::Wrapping(live_y),
    });
    Ok(())
}

fn admit_escape_objects(
    seed: &oracle_record::FrameRecord,
    video: &mut game::state::video::Video,
    room: rooms::loader::RoomId,
) -> Result<(), Outcome> {
    use game::state::video::ObjectSelect;

    if room == world::rooms::FALLING_TILE_ROOM {
        const OBJECT_PAGE: std::ops::Range<usize> = 0x6000..0x8000;
        let words = seed
            .vram
            .get(OBJECT_PAGE)
            .ok_or_else(|| data_failure(Some(seed.index), "escape seed object art"))?;
        video
            .memory
            .vram
            .as_mut_slice()
            .get_mut(OBJECT_PAGE)
            .ok_or_else(|| data_failure(Some(seed.index), "escape seed object destination"))?
            .copy_from_slice(words);
    }
    let objects = ObjectSelect(seed.ppu.obsel);
    video.seed_objects(objects);
    Ok(())
}

struct SeededPicture {
    front: game::state::video::Scroll,
    back: game::state::video::Scroll,
    picture: render::level_lines::BackgroundPicture,
}

pub(super) fn front_alignment(
    record: &oracle_record::FrameRecord,
) -> Result<render::level_lines::FrontAlignment, Outcome> {
    let [x, y] = FRONT_ALIGNMENT.map(|at| word(&record.wram, at));
    Ok(render::level_lines::FrontAlignment(types::Pair {
        x: core::num::Wrapping(x?),
        y: core::num::Wrapping(y?),
    }))
}

pub(super) fn front_scroll(
    record: &oracle_record::FrameRecord,
) -> Result<game::state::video::Scroll, Outcome> {
    let [x, y] = FRONT_SCROLL.map(|at| word(&record.wram, at));
    Ok(game::state::video::Scroll { x: x?, y: y? })
}

fn seeded_picture(
    seed: &oracle_record::FrameRecord,
    room: &played::passage::Room,
    stage: actors::population::stage::Stage,
) -> Result<SeededPicture, Outcome> {
    use game::state::video::Scroll;
    use render::level_lines::BackgroundPicture;

    let alignment = front_alignment(seed)?;
    let anchor = shaft_anchor(&seed.wram, room, stage)?;
    let front = front_scroll(seed)?;
    let [prepared_x, prepared_y] = super::room_video::prepared_back_scroll(seed)?;
    Ok(SeededPicture {
        front,
        back: Scroll {
            x: prepared_x,
            y: prepared_y,
        },
        picture: BackgroundPicture {
            alignment,
            prepared_front: types::Pair {
                x: core::num::Wrapping(front.x),
                y: core::num::Wrapping(front.y),
            },
            anchor,
            prepared: types::Pair {
                x: core::num::Wrapping(prepared_x),
                y: core::num::Wrapping(prepared_y),
            },
        },
    })
}

fn shaft_anchor(
    wram: &[u8],
    room: &played::passage::Room,
    stage: actors::population::stage::Stage,
) -> Result<Option<render::level_lines::ShaftAnchor>, Outcome> {
    if stage == actors::population::stage::Stage::Escape
        && room.entered_through == Some(world::doorways::falling_tile::TO_ELEVATOR)
    {
        let [back_x, back_y] = BACK_OFFSET.map(|at| word(wram, at));
        Ok(Some(render::level_lines::ShaftAnchor(types::Pair {
            x: core::num::Wrapping(back_x?.wrapping_neg()),
            y: core::num::Wrapping(back_y?.wrapping_neg()),
        })))
    } else {
        Ok(None)
    }
}

const FRONT_ALIGNMENT: [source::WramWord; 2] = [
    source::WramWord {
        name: "front picture alignment",
        offset: 0x091d,
    },
    source::WramWord {
        name: "front picture alignment",
        offset: 0x091f,
    },
];

const FRONT_SCROLL: [source::WramWord; 2] = [
    source::WramWord {
        name: "prepared front scroll",
        offset: 0xb1,
    },
    source::WramWord {
        name: "prepared front scroll",
        offset: 0xb3,
    },
];

const BACK_OFFSET: [source::WramWord; 2] = [
    source::WramWord {
        name: "shaft back picture offset",
        offset: 0x0921,
    },
    source::WramWord {
        name: "shaft back picture offset",
        offset: 0x0923,
    },
];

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
    pub(crate) inputs: ordinary::HeldTurn,
    pub(crate) ceres: actors::population::stage::Stage,
    pub(crate) hud: super::hud::Held,
    pub(crate) map_location: hud::Room,
    pub(crate) area: types::Area,
    pub(crate) seeded_inside_contents: Option<types::DoorwayId>,
}

pub(super) struct RecordedRoom {
    pub(super) held: Room,
    pub(super) passage: played::passage::Room,
    pub(super) progress: session::progress::Progress,
}

pub(super) fn room(
    record: &oracle_record::FrameRecord,
    content: &ordinary::Content,
    world: &world::World,
) -> Result<RecordedRoom, Outcome> {
    let seed = &record.wram;
    if word(seed, source::CINEMATIC_ACTIVE)? != 0
        || word(seed, source::ELEVATOR_STATUS)? != 0
        || crate::replay::camera::time(seed)? == ::camera::CameraTime::Stopped
    {
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "played seed outside ordinary play".into(),
        })
    } else {
        ordinary_room(record, content, world)
    }
}

fn ordinary_room(
    record: &oracle_record::FrameRecord,
    content: &ordinary::Content,
    world: &world::World,
) -> Result<RecordedRoom, Outcome> {
    let seed = &record.wram;
    let SeededWorld {
        items,
        inside,
        geometry,
    } = seeded_world(record, content, world)?;
    let room = world
        .room(seeded_room_id(seed)?)
        .ok_or_else(room_doors_failure)?;
    let inputs = ordinary::HeldTurn::seed(seed, items)?;
    let SeededPassage {
        passage,
        map_location,
        progress,
    } = seeded_passage(record, room, geometry)?;
    Ok(RecordedRoom {
        held: Room {
            inputs,
            map_location,
            area: passage.area,
            seeded_inside_contents: inside.map(|fetch| fetch.passage.door.doorway),
            hud: super::hud::held(seed)?,
            ceres: ceres_stage(seed)?,
        },
        passage,
        progress,
    })
}

struct SeededPassage {
    passage: played::passage::Room,
    map_location: hud::Room,
    progress: session::progress::Progress,
}

fn seeded_passage(
    record: &oracle_record::FrameRecord,
    room: &world::Room,
    geometry: game::production::world::MovementWorld,
) -> Result<SeededPassage, Outcome> {
    let seed = &record.wram;
    let game::production::world::Geometry { cells, enemies } = geometry.into_geometry();
    let area = types::Area::try_from(room.place.area)
        .map_err(|_| data_failure(None, "played room area"))?;
    let map_location = game::content::loader::room_map(room);
    let progress = progress::decode(seed)?;
    let doorway = incoming_doorway(seed)?;
    let version = version_choice(room, doorway, &progress)
        .ok_or_else(|| data_failure(None, "played room version"))?;
    let passage = played::passage::Room {
        id: room.id,
        version,
        area,
        entered_through: doorway,
        tileset: room.selected(version).map(|selected| selected.tileset),
        entry: crate::replay::shaft_entry::seeded(record)?,
        blocks: seeded_blocks(seed, cells)?,
        content: game::content::loader::room_content(room)
            .map_err(|_| data_failure(None, "played room doors"))?,
        enemies,
        camera: ordinary::camera_room(seed)?,
        music: played::passage::NO_MUSIC_NAMED,
    };
    Ok(SeededPassage {
        passage,
        map_location,
        progress,
    })
}

struct SeededWorld {
    items: types::Set<types::Item>,
    inside: Option<ReturnFetch>,
    geometry: game::production::world::MovementWorld,
}

fn seeded_world(
    record: &oracle_record::FrameRecord,
    content: &ordinary::Content,
    world: &world::World,
) -> Result<SeededWorld, Outcome> {
    let seed = &record.wram;
    let items = movement::items(word(seed, source::EQUIPPED_ITEMS)?);
    let inside =
        return_fetch(record, world)?.filter(|candidate| candidate.actors == ReturnActors::Awaited);
    let geometry = match inside {
        Some(_) => movement::level_world(seed, content, Vec::new())?,
        None => movement::borrowed(seed, seed, content)?.world,
    };
    Ok(SeededWorld {
        items,
        inside,
        geometry,
    })
}

fn incoming_doorway(seed: &[u8]) -> Result<Option<types::DoorwayId>, Outcome> {
    let entrance = word(
        seed,
        source::WramWord {
            name: "played incoming door",
            offset: 0x078d,
        },
    )?;
    Ok(import::world::doorway(RomAddress::new(0x83, entrance)))
}

fn seeded_blocks(seed: &[u8], cells: tilemap::RoomCells) -> Result<tilemap::State, Outcome> {
    Ok(tilemap::State {
        cells,
        places: tilemap::Places::default(),
        screens: screens(seed)?,
    })
}

fn ceres_stage(seed: &[u8]) -> Result<actors::population::stage::Stage, Outcome> {
    match word(seed, source::CERES_STATUS)? {
        0 => Ok(actors::population::stage::Stage::Calm),
        1 => Ok(actors::population::stage::Stage::Getaway),
        2 => Ok(actors::population::stage::Stage::Escape),
        _ => Err(Outcome::Unsupported {
            cut: None,
            dependency: "played seed in the Ceres escape".into(),
        }),
    }
}

fn seeded_room_id(seed: &[u8]) -> Result<rooms::loader::RoomId, Outcome> {
    import::world::id(RoomKey::from_room_pointer(word(seed, source::ROOM_PTR)?))
        .ok_or_else(room_doors_failure)
}

fn room_doors_failure() -> Outcome {
    data_failure(None, "played room doors")
}

fn screens_failure() -> Outcome {
    data_failure(None, "played blocks screens")
}

fn screens_size(seed: &[u8], offset: u16) -> Result<u8, Outcome> {
    word(
        seed,
        source::WramWord {
            name: "played room screens",
            offset,
        },
    )
    .and_then(|screens| u8::try_from(screens).map_err(|_| screens_failure()))
}

fn screens(seed: &[u8]) -> Result<tilemap::Screens, Outcome> {
    Ok(tilemap::Screens {
        size: tilemap::ScreensSize::new(screens_size(seed, 0x07a9)?, screens_size(seed, 0x07ab)?)
            .ok_or_else(screens_failure)?,
        kinds: screen_kinds(seed)?
            .try_into()
            .map_err(|_| screens_failure())?,
    })
}

pub(crate) fn screen_kinds(wram: &[u8]) -> Result<Vec<types::ScreenKind>, Outcome> {
    Ok(crate::source::SCROLLS
        .read(wram)
        .map_err(|_| data_failure(None, "played blocks screens"))?
        .iter()
        .map(|&byte| data::level::ScrollArea::from(byte).screen())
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
    let read = |offset| return_word(&record.wram, offset);
    if read(0x0998)? != 11 || read(0x099c)? != 0xe4a9 {
        Ok(None)
    } else {
        at_return_door(record, world)
    }
}

fn return_word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    word(
        wram,
        source::WramWord {
            name: "return passage",
            offset,
        },
    )
}

fn at_return_door(
    record: &oracle_record::FrameRecord,
    world: &world::World,
) -> Result<Option<ReturnFetch>, Outcome> {
    use data::assets::world::doorways::ridley;

    let pointer = import::world::doorway(RomAddress::new(0x83, return_word(&record.wram, 0x078d)?));
    if pointer == Some(ridley::TO_ESCAPE_58) {
        return_phase(record, world)
    } else {
        Ok(None)
    }
}

fn return_phase(
    record: &oracle_record::FrameRecord,
    world: &world::World,
) -> Result<Option<ReturnFetch>, Outcome> {
    let read = |offset| return_word(&record.wram, offset);
    let slide_frames = read(0x0925)?;
    let slide_status = read(0x0931)?;
    let actors = if !has_slide_ended(slide_status)
        && matches!(
            super::platform::actor_fetch(record),
            super::platform::ActorFetch::Clearing(_) | super::platform::ActorFetch::Graphics
        )
        && read(0x0f78)? == 0
        && read(0x0fb8)? == 0
        && read(0x0ff8)? == 0
        && read(0x1038)? == 0
    {
        ReturnActors::Awaited
    } else {
        ReturnActors::Other
    };
    let Some(phase) = return_phase_of(record, slide_status, actors) else {
        return Ok(None);
    };
    return_passage(
        record,
        world,
        ReturnStart {
            phase,
            slide_frames,
        },
        actors,
    )
    .map(Some)
}

const fn return_phase_of(
    record: &oracle_record::FrameRecord,
    slide_status: u16,
    actors: ReturnActors,
) -> Option<rooms::doors::Phase> {
    use rooms::doors::{LandingFrames, Phase};

    if has_slide_ended(slide_status) && super::is_finished(record) {
        Some(Phase::Landing(LandingFrames::LOWEST))
    } else {
        arriving_phase(record, slide_status, actors)
    }
}

const fn has_slide_ended(slide_status: u16) -> bool {
    slide_status & 0x8000 != 0
}

const fn arriving_phase(
    record: &oracle_record::FrameRecord,
    slide_status: u16,
    actors: ReturnActors,
) -> Option<rooms::doors::Phase> {
    if matches!(actors, ReturnActors::Awaited)
        || (!has_slide_ended(slide_status)
            && matches!(record.nmi(), Some(nmi) if nmi.interrupted_pc == 0x0082_e529))
    {
        Some(rooms::doors::Phase::Arriving {
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: rooms::doors::ArrivingFrames::HIGHEST,
        })
    } else {
        None
    }
}

struct ReturnStart {
    phase: rooms::doors::Phase,
    slide_frames: u16,
}

fn return_passage(
    record: &oracle_record::FrameRecord,
    world: &world::World,
    start: ReturnStart,
    actors: ReturnActors,
) -> Result<ReturnFetch, Outcome> {
    use data::assets::world::{doorways::ridley, rooms::CERES_RIDLEY_ROOM};

    let read = |offset| return_word(&record.wram, offset);
    let bad = || data_failure(Some(record.index), "played return passage seed");
    let from = world.room(CERES_RIDLEY_ROOM).ok_or_else(bad)?;
    let through = world.doorway(ridley::TO_ESCAPE_58).ok_or_else(bad)?;
    let here = import::world::id(RoomKey::from_room_pointer(read(0x079b)?));
    if here != Some(through.room)
        || read(0x093f)? != 2
        || !from
            .doors
            .iter()
            .any(|door| door.exit == world::Door::To(ridley::TO_ESCAPE_58))
    {
        Err(bad())
    } else {
        returning(record, world, start, actors)
    }
}

fn returning(
    record: &oracle_record::FrameRecord,
    world: &world::World,
    ReturnStart {
        phase,
        slide_frames,
    }: ReturnStart,
    actors: ReturnActors,
) -> Result<ReturnFetch, Outcome> {
    use data::assets::world::doorways::ridley;
    use rooms::doors::Passage;

    let read = |offset| return_word(&record.wram, offset);
    let door = rooms::doors::Door {
        doorway: ridley::TO_ESCAPE_58,
        items_dark: if (read(0x07b3)? | read(0x07b1)?) & 1 == 0 {
            ItemVisibility::Visible
        } else {
            ItemVisibility::Dark
        },
    };
    let arrival = room_loading::arrival(world, ridley::TO_ESCAPE_58)
        .map_err(|_| data_failure(Some(record.index), "played return passage seed"))?;
    let passage = Passage {
        phase,
        door,
        arrival: Some(arrival),
        slide_frames,
        contents: rooms::doors::ContentsProgress::BeforeSet,
        pending_draws: 0,
        pending_music: Vec::new(),
    };
    Ok(ReturnFetch { passage, actors })
}

pub(crate) fn version_choice(
    room: &world::Room,
    entered_by: Option<types::DoorwayId>,
    progress: &session::progress::Progress,
) -> Option<session::progress::Version> {
    let entered = session::progress::EnteredRoom {
        area: types::Area::try_from(room.place.area).ok()?,
        entered_by,
    };
    Some(
        entered.choose(
            progress,
            &room
                .conditional
                .iter()
                .map(|entry| entry.condition)
                .collect::<Vec<session::progress::Condition>>(),
        ),
    )
}
