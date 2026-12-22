use crate::replay::explosion::word;
use crate::replay::{data_failure, result::Outcome};
use data::map::{MAP_BIT_BYTES, MapCells};
use game::production::played::departure::{Carry, Room, Run, Scene};
use game::production::played::landing_site::{
    self, Area, AreaMaps, Entrance, ExploredMap, ShadowTilemaps,
};
use game::state::video::{VideoMemory, Vram};
use oracle_record::FrameRecord;
use rooms::landing_load::MapAvailability;
use scenes::explosion::state::ExplosionStage;
use types::DoorwayId;

pub(crate) fn room(
    record: &FrameRecord,
) -> Result<(Room, Option<DoorwayId>, Area, AreaMaps, ShadowTilemaps), Outcome> {
    let (room, door, area, maps) = placement_and_maps(record)?;
    let shadow = |at| {
        Ok(ram(record, at, 0x800)?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect())
    };
    Ok((
        room,
        door,
        area,
        maps,
        ShadowTilemaps {
            bg1: shadow(0x4000)?,
            bg2: shadow(0x3000)?,
        },
    ))
}

fn placement_and_maps(
    record: &FrameRecord,
) -> Result<(Room, Option<DoorwayId>, Area, AreaMaps), Outcome> {
    let w = |at| word(record, at);
    let cells = |at| {
        Ok(MapCells::from_bitmap(
            ram(record, at, MAP_BIT_BYTES)?
                .try_into()
                .map_err(|_| data_failure(Some(record.index), "departure map extent"))?,
        ))
    };
    let area = u8::try_from(w(0x079f)?)
        .ok()
        .and_then(|id| Area::try_from(id).ok())
        .ok_or_else(|| data_failure(Some(record.index), "departure area"))?;
    let (placement, door) = crate::replay::landing_site::placement(record)?;
    Ok((
        Room {
            placement,
            station: w(0x078b)?,
        },
        door,
        area,
        AreaMaps {
            active: ExploredMap {
                cells: cells(0x07f7)?,
                available: if w(0x0789)? == 0 {
                    MapAvailability::Unmapped
                } else {
                    MapAvailability::Mapped
                },
            },
            crateria: ExploredMap {
                cells: cells(0xcd52)?,
                available: if crate::source::CRATERIA_MAP_STATION
                    .read(&record.wram)
                    .map_err(|_| data_failure(Some(record.index), "Crateria map flag"))?
                    == 0
                {
                    MapAvailability::Unmapped
                } else {
                    MapAvailability::Mapped
                },
            },
        },
    ))
}

fn ram(record: &FrameRecord, at: usize, count: usize) -> Result<&[u8], Outcome> {
    record
        .wram
        .get(at..at.saturating_add(count))
        .ok_or_else(|| data_failure(Some(record.index), "departure RAM extent"))
}

pub(crate) fn check_placement_and_maps(
    (state, progress): (
        &game::production::played::State,
        &session::progress::Progress,
    ),
    selected: &::save_files::RunSnapshot,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let (room, door, area, maps) =
        state
            .departure_room(selected, progress)
            .ok_or_else(|| Outcome::Unsupported {
                cut: Some(cut),
                dependency: "live departure room and exploration".into(),
            })?;
    let (native_room, native_door, native_area, native_maps) = placement_and_maps(record)?;
    let field = if room.placement.room != native_room.placement.room {
        "room"
    } else if door != native_door {
        "door"
    } else if room.placement.camera != native_room.placement.camera {
        "camera"
    } else if room.placement.samus != native_room.placement.samus {
        "samus"
    } else if room.station != native_room.station {
        "station"
    } else if area != native_area {
        "area"
    } else if maps.active != native_maps.active {
        "active-map"
    } else if maps.crateria != native_maps.crateria {
        "crateria-map"
    } else {
        return Ok(());
    };
    Err(Outcome::Difference {
        cut,
        field: format!("departure.{field}"),
    })
}

pub(super) fn origin(
    station: game::production::played::explosion::State,
    record: &FrameRecord,
) -> Result<game::State, Outcome> {
    let (room, door, area, maps, shadow) = room(record)?;
    let sprites = station.model.carried.sprites;
    let cgram = game::exact::encode::colours::palette(&station.model.carried.palette);
    let carry = Carry {
        room,
        landing: landing_site::State::new(area, maps, shadow),
    };
    let video = game::state::video::Video::seeded(
        VideoMemory {
            vram: Vram::try_from(record.vram.to_vec())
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
    let departure = flow::modes::DepartureState::dispatched(door);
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
    (run, video, progress, clock): (
        &Run,
        &game::state::video::Video,
        &session::progress::Progress,
        game::production::played::frame::State,
    ),
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let carry = &run.carry;
    let differs = |field: &str| Outcome::Difference {
        cut,
        field: format!("departure.{field}"),
    };
    if clock.random.number.0 != word(record, 0x05e5)? {
        return Err(differs("random"));
    }
    let (observed_room, door, area, maps, shadow) = room(record)?;
    if run.departure.entry_door != door {
        return Err(differs("entry-door"));
    }
    let mut actual_room = carry.room.clone();
    if carry.landing.entrance() == Entrance::LandingSite {
        actual_room.station = 0x12;
    }
    if actual_room != observed_room
        || area != carry.landing.area()
        || Some(maps) != carry.landing.maps()
        || shadow != carry.landing.shadow()
    {
        return Err(differs("room-map"));
    }
    if *progress != crate::replay::progress::decode(&record.wram)? {
        return Err(differs("progress"));
    }
    let health = match &run.scene {
        Scene::Station(state) => &state.model.carried.health,
        Scene::Flight(state) => &state.health,
    };
    let settled = match &run.scene {
        Scene::Station(state) => !matches!(state.model.scene.stage, ExplosionStage::Pending(_)),
        Scene::Flight(state) => state.scene.stage != scenes::zebes::ZebesStage::Pending,
    };
    if *health != crate::replay::health_tail::decode(&record.wram, Some(cut))? {
        return Err(differs("health"));
    }
    if settled && carry.landing.entrance() == Entrance::Carried {
        match &run.scene {
            Scene::Station(_) => super::super::cinematic::departure(record, video, cut)?,
            Scene::Flight(_) => super::super::cinematic::zebes(record, video, cut)?,
        }
    }
    Ok(())
}
