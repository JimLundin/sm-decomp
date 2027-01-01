use crate::replay::explosion::word;
use crate::replay::{data_failure, result::Outcome};
use data::map::{MAP_BIT_BYTES, MapCells};
use flow::modes::OpeningMusicState;
use game::production::played::departure::{Carry, Room, Run, Scene};
use game::production::played::landing_site::{
    self, Area, AreaMaps, Entrance, ExploredMap, ShadowTilemaps,
};
use game::state::video::{VideoMemory, Vram};
use oracle_record::FrameRecord;
use rooms::landing_load::MapAvailability;
use scenes::explosion::state::ExplosionStage;
use types::DoorwayId;

pub(super) struct RecordedRoom {
    pub(super) placement: DeparturePlacement,
    pub(super) shadow: ShadowTilemaps,
}

pub(super) struct DeparturePlacement {
    pub(super) room: Room,
    pub(super) door: Option<DoorwayId>,
    pub(super) area: Area,
    pub(super) maps: AreaMaps,
}

pub(super) fn room(record: &FrameRecord) -> Result<RecordedRoom, Outcome> {
    let placement = departure_placement(record)?;
    let shadow = |at| {
        Ok(ram(record, at, 0x800)?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect())
    };
    Ok(RecordedRoom {
        placement,
        shadow: ShadowTilemaps {
            bg1: shadow(0x4000)?,
            bg2: shadow(0x3000)?,
        },
    })
}

fn departure_placement(record: &FrameRecord) -> Result<DeparturePlacement, Outcome> {
    let w = |at| word(record, at);
    let area = u8::try_from(w(0x079f)?)
        .ok()
        .and_then(|id| Area::try_from(id).ok())
        .ok_or_else(|| data_failure(Some(record.index), "departure area"))?;
    let crate::replay::landing_site::RecordedRoom {
        placement,
        entry_door: door,
    } = crate::replay::landing_site::placement(record)?;
    Ok(DeparturePlacement {
        room: Room {
            placement,
            station: w(0x078b)?,
        },
        door,
        area,
        maps: AreaMaps {
            active: ExploredMap {
                cells: explored_cells(record, 0x07f7)?,
                available: availability(w(0x0789)?),
            },
            crateria: ExploredMap {
                cells: explored_cells(record, 0xcd52)?,
                available: availability(u16::from(
                    crate::source::CRATERIA_MAP_STATION
                        .read(&record.wram)
                        .map_err(|_| data_failure(Some(record.index), "Crateria map flag"))?,
                )),
            },
        },
    })
}

fn explored_cells(record: &FrameRecord, at: usize) -> Result<MapCells, Outcome> {
    Ok(MapCells::from_bitmap(
        ram(record, at, MAP_BIT_BYTES)?
            .try_into()
            .map_err(|_| data_failure(Some(record.index), "departure map extent"))?,
    ))
}

const fn availability(station: u16) -> MapAvailability {
    if station == 0 {
        MapAvailability::Unmapped
    } else {
        MapAvailability::Mapped
    }
}

fn ram(record: &FrameRecord, at: usize, count: usize) -> Result<&[u8], Outcome> {
    record
        .wram
        .get(at..at.saturating_add(count))
        .ok_or_else(|| data_failure(Some(record.index), "departure RAM extent"))
}

pub(in crate::replay::played) fn check_departure(
    live: &super::super::Room<'_>,
    selected: &::save_files::RunSnapshot,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let game::production::played::departure::DepartureRoom {
        room,
        entered_through: door,
        area,
        maps,
    } = live
        .state
        .departure_room(selected, live.progress)
        .ok_or_else(|| Outcome::Unsupported {
            cut: Some(cut),
            dependency: "live departure room and exploration".into(),
        })?;
    let native = departure_placement(record)?;
    check_placement(&room, door, &native, cut)?;
    check_maps(area, &maps, &native, cut)
}

fn check_placement(
    room: &Room,
    door: Option<DoorwayId>,
    native: &DeparturePlacement,
    cut: u64,
) -> Result<(), Outcome> {
    let [live, recorded] = [&room.placement, &native.room.placement];
    if live.room == recorded.room {
        Ok(())
    } else {
        Err(differs(cut, "room"))
    }?;
    if door == native.door {
        Ok(())
    } else {
        Err(differs(cut, "door"))
    }?;
    if live.camera == recorded.camera {
        Ok(())
    } else {
        Err(differs(cut, "camera"))
    }?;
    if live.samus == recorded.samus {
        Ok(())
    } else {
        Err(differs(cut, "samus"))
    }?;
    if room.station == native.room.station {
        Ok(())
    } else {
        Err(differs(cut, "station"))
    }
}

fn check_maps(
    area: Area,
    maps: &AreaMaps,
    native: &DeparturePlacement,
    cut: u64,
) -> Result<(), Outcome> {
    if area == native.area {
        Ok(())
    } else {
        Err(differs(cut, "area"))
    }?;
    if maps.active == native.maps.active {
        Ok(())
    } else {
        Err(differs(cut, "active-map"))
    }?;
    if maps.crateria == native.maps.crateria {
        Ok(())
    } else {
        Err(differs(cut, "crateria-map"))
    }
}

fn initial_sprites(
    station: &game::production::played::explosion::State,
) -> game::state::video::Oam {
    game::exact::sprites::table::encode(
        &station.model.carried.sprites,
        &game::state::video::Oam::default(),
    )
}

pub(super) fn origin(
    station: game::production::played::explosion::State,
    record: &FrameRecord,
) -> Result<game::State<OpeningMusicState>, Outcome> {
    let RecordedRoom { placement, shadow } = room(record)?;
    let sprites = initial_sprites(&station);
    let cgram = game::exact::encode::colours::palette(&station.model.carried.palette);
    let carry = Carry {
        room: placement.room,
        landing: landing_site::State::new(placement.area, placement.maps, shadow),
    };
    let video = game::state::video::Video::seeded(
        VideoMemory {
            vram: Vram::try_from(record.vram.clone())
                .map_err(|_| data_failure(Some(record.index), "departure video origin"))?,
            oam: sprites,
            cgram,
        },
        crate::ppu::registers(&record.ppu),
        game::state::video::NmiBatch {
            fixed_colour: crate::replay::landing_site::queued_colour(record)?
                .map(game::state::video::ColourWrite),
            cgram,
            oam: sprites,
            registers: crate::ppu::registers(&record.ppu),
            ..game::state::video::NmiBatch::default()
        },
    );
    let departure = flow::modes::DepartureState::dispatched(placement.door);
    let run = Run::from_station(station, departure, carry);
    let escape = game::production::escape_departure::State::Departure(Box::new(run));
    Ok(game::State {
        mode: Some(game::ModeState::Escape(Box::new(escape))),
        video: Some(Box::new(video).into()),
        progress: Some(crate::replay::progress::decode(&record.wram)?),
        frame_clock: Some(crate::replay::played::frame::seed(&record.wram)?),
        ..game::State::default()
    })
}

pub(crate) fn check(
    run: &Run,
    production: &game::production::Production,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let video = production
        .video()
        .ok_or_else(|| data_failure(Some(cut), "departure video"))?;
    let progress = production
        .progress()
        .ok_or_else(|| data_failure(Some(cut), "departure progress"))?;
    let clock = production
        .frame_clock()
        .ok_or_else(|| data_failure(Some(cut), "departure clock"))?;
    check_room(run, clock, record, cut)?;
    if progress == &crate::replay::progress::decode(&record.wram)? {
        Ok(())
    } else {
        Err(differs(cut, "progress"))
    }?;
    check_scene(run, video, record, cut)
}

fn differs(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: format!("departure.{field}"),
    }
}

fn check_room(
    run: &Run,
    clock: game::production::played::frame::State,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let carry = &run.carry;
    if clock.random.number == shared_random::RandomNumber(word(record, 0x05e5)?) {
        Ok(())
    } else {
        Err(differs(cut, "random"))
    }?;
    let RecordedRoom { placement, shadow } = room(record)?;
    if run.departure.entry_door == placement.door {
        Ok(())
    } else {
        Err(differs(cut, "entry-door"))
    }?;
    let room = carry.room.clone();
    let actual_room = Room {
        station: if carry.landing.entrance() == Entrance::LandingSite {
            0x12
        } else {
            room.station
        },
        ..room
    };
    if actual_room != placement.room
        || placement.area != carry.landing.area()
        || Some(placement.maps) != carry.landing.maps()
        || shadow != carry.landing.shadow()
    {
        Err(differs(cut, "room-map"))
    } else {
        Ok(())
    }
}

fn check_scene(
    run: &Run,
    video: &game::state::video::Video,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let carry = &run.carry;
    let expected_health = crate::replay::health_tail::decode(&record.wram, Some(cut))?;
    let check_health = |health| {
        if health == &expected_health {
            Ok(())
        } else {
            Err(differs(cut, "health"))
        }
    };
    match &run.scene {
        Scene::Station(state) => {
            check_health(&state.model.carried.health)?;
            if !matches!(state.model.scene.stage, ExplosionStage::Pending(_))
                && carry.landing.entrance() == Entrance::Carried
            {
                super::super::cinematic::departure(record, video, cut)?;
            }
        }
        Scene::Flight(state) => {
            check_health(&state.health)?;
            if state.scene.stage != scenes::zebes::ZebesStage::Pending
                && carry.landing.entrance() == Entrance::Carried
            {
                super::super::cinematic::zebes(record, video, cut)?;
            }
        }
    }
    Ok(())
}
