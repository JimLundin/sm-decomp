use crate::replay::explosion::word;
use crate::replay::{data_failure, result::Outcome};
use data::map::{MAP_BIT_BYTES, MapCells};
use game::production::played::landing_site::{
    self, Area, AreaMaps, Entrance, ExploredMap, ShadowTilemaps,
};
use game::production::played::{
    departure::{Carry, Room, Run, Scene},
    explosion::Cut,
};
use game::state::video::VideoMemory;
use oracle_record::FrameRecord;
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
                available: (w(0x0789)? != 0).into(),
            },
            crateria: ExploredMap {
                cells: cells(0xcd52)?,
                available: (crate::source::CRATERIA_MAP_STATION
                    .read(&record.wram)
                    .map_err(|_| data_failure(Some(record.index), "Crateria map flag"))?
                    != 0)
                    .into(),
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
    for (equal, field) in [
        (room.placement.room == native_room.placement.room, "room"),
        (door == native_door, "door"),
        (
            room.placement.camera == native_room.placement.camera,
            "camera",
        ),
        (room.placement.samus == native_room.placement.samus, "samus"),
        (room.station == native_room.station, "station"),
        (area == native_area, "area"),
        (maps.active == native_maps.active, "active-map"),
        (maps.crateria == native_maps.crateria, "crateria-map"),
    ] {
        if !equal {
            return Err(Outcome::Difference {
                cut,
                field: format!("departure.{field}"),
            });
        }
    }
    Ok(())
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
    let video = game::exact::encode::dma::seeded(
        VideoMemory {
            vram: record.vram.to_vec(),
            oam: sprites,
            cgram,
        },
        crate::ppu::registers(&record.ppu),
        record.ppu.dma.map(crate::replay::landing_site::channel),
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
    timing: &Cut,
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
    let (health, settled) = match &run.scene {
        Scene::Station(state) => (
            &state.model.carried.health,
            !matches!(state.model.scene.stage, ExplosionStage::Pending(_)),
        ),
        Scene::Flight(state) => (
            &state.health,
            state.scene.stage != scenes::zebes::ZebesStage::Pending,
        ),
    };
    if *health != crate::replay::health_tail::decode(&record.wram, Some(cut))? {
        return Err(differs("health"));
    }
    if (settled && matches!(timing, Cut::Finished { .. }))
        || carry.landing.entrance() == Entrance::LandingSite
    {
        if let Some(i) = video
            .memory
            .vram
            .iter()
            .zip(&record.vram)
            .position(|(a, b)| a != b)
        {
            return Err(differs(&format!("vram[{i}]")));
        }
        let actual = &video.committed;
        let native = crate::ppu::registers(&record.ppu);
        if actual.mode7 != native.mode7 || actual.scroll != native.scroll {
            return Err(differs("affine"));
        }
        if matches!(&run.scene, Scene::Flight(_)) && *actual != native {
            return Err(differs("display"));
        }
        let oam = &video.memory.oam;
        if matches!(&run.scene, Scene::Station(_)) {
            station_oam(oam, record, cut)?;
        } else if let Some(i) = oam
            .low
            .iter()
            .flat_map(|e| [e.x, e.y, e.tile, e.attributes])
            .chain(oam.high)
            .zip(record.oam.iter().copied())
            .position(|(a, b)| a != b)
        {
            return Err(differs(&format!("oam[{i}]")));
        }
        if video
            .memory
            .cgram
            .iter()
            .map(|c| c.0)
            .ne(record.cgram.iter().copied())
        {
            return Err(differs("palette"));
        }
    }
    Ok(())
}

fn station_oam(
    oam: &game::state::video::Oam,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let (low, high) = record
        .oam
        .split_at_checked(512)
        .ok_or_else(|| data_failure(Some(cut), "departure OAM"))?;
    let shown = crate::replay::explosion::visible(
        oam.low.iter().map(|e| [e.x, e.y, e.tile, e.attributes]),
        &oam.high,
    );
    if shown != crate::replay::explosion::visible(low.as_chunks::<4>().0.iter().copied(), high) {
        return Err(Outcome::Difference {
            cut,
            field: "departure.oam".into(),
        });
    }
    Ok(())
}
