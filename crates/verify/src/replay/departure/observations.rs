use crate::replay::compare::{Observation, encode, framed};
use crate::replay::{
    data_failure,
    explosion::word,
    landing_site,
    played::{explosion as joined, rows::Rows},
    readers::ExpectedCut,
    result::Outcome,
};
use data::assets::landing_site::Graphics;
use game::exact::direct_dma::{PendingWrite, Transfer};
use game::production::{
    Production,
    played::{
        departure::{Room, Scene},
        landing_site::{Area, AreaMaps, Entrance, Phase, ShadowTilemaps},
        zebes,
    },
};
use game::state::video::{DmaChannel, Registers, VramWord};
use oracle_record::FrameRecord;
use types::DoorwayId;
use types::supplies::{Ammo, ReserveMode};

fn bytes(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("departure.{field}"),
        bytes,
    }
}
fn words(field: &str, values: impl IntoIterator<Item = u16>) -> Observation {
    bytes(
        field,
        values.into_iter().flat_map(u16::to_le_bytes).collect(),
    )
}
#[derive(Clone, Copy)]
struct Arrival<'a> {
    area: Area,
    maps: &'a AreaMaps,
    shadow: &'a ShadowTilemaps,
    entrance: Entrance,
}

fn room(
    mut room: Room,
    door: Option<DoorwayId>,
    arrival: Arrival<'_>,
) -> Result<Observation, Outcome> {
    let Arrival {
        area,
        maps,
        shadow,
        entrance,
    } = arrival;
    if entrance == Entrance::LandingSite {
        room.station = 0x12;
    }
    let mut data: Vec<_> = landing_site::placement_words(room.placement, door)?
        .into_iter()
        .chain([room.station])
        .flat_map(u16::to_le_bytes)
        .collect();
    data.push(u8::from(area));
    data.extend(encode("departure.room", maps)?);
    data.extend(encode("departure.room", shadow)?);
    Ok(bytes("room", data))
}
fn progress_fields(
    progress: &session::progress::Progress,
    energy: u16,
) -> Result<Observation, Outcome> {
    let inventory = &progress.inventory;
    let supplies = &inventory.supplies;
    let reserve = supplies.reserve;
    let ammo = supplies.ammunition;
    let capacities = [
        supplies.energy_capacity.get(),
        reserve.capacity.get(),
        ammo[Ammo::Missiles].capacity,
        ammo[Ammo::SuperMissiles].capacity,
        ammo[Ammo::PowerBombs].capacity,
    ];
    let held = [
        energy,
        reserve.energy.get(),
        ammo[Ammo::Missiles].count,
        ammo[Ammo::SuperMissiles].count,
        ammo[Ammo::PowerBombs].count,
    ];
    let mode = match reserve.mode {
        ReserveMode::NoTank => 0_u8,
        ReserveMode::Automatic => 1,
        ReserveMode::Manual => 2,
    };
    let maps = progress.maps.into_array().map(|status| match status {
        session::progress::MapStatus::Unmapped => 0_u8,
        session::progress::MapStatus::Downloaded => 1,
        session::progress::MapStatus::OnArrival => 2,
    });
    let stations = progress
        .stations
        .as_array()
        .each_ref()
        .map(|found| found.iter().map(|station| station.0).collect::<Vec<_>>());
    let emptied: Vec<_> = progress.emptied.0.iter().map(|place| place.0).collect();
    let opened: Vec<_> = progress.opened.0.iter().map(|door| door.0).collect();
    Observation::unframed(
        "departure.progress",
        &(
            inventory.items.into_array(),
            inventory.items_switched_on.into_array(),
            inventory.beams.into_array(),
            inventory.beams_switched_on.into_array(),
            capacities,
            held,
            mode,
            progress.events.into_array(),
            progress.zebetites.get(),
            progress
                .defeated
                .into_array()
                .map(enum_map::EnumMap::into_array),
            emptied,
            opened,
            maps,
            stations,
            progress.items_placed.0,
        ),
    )
}

fn plane(r: &Registers) -> Observation {
    words(
        "plane",
        r.mode7
            .matrix
            .into_iter()
            .chain(r.mode7.centre)
            .map(i16::cast_unsigned)
            .chain(r.scroll.into_iter().flat_map(|s| [s.x, s.y])),
    )
}
fn channels(channels: [DmaChannel; 8]) -> Observation {
    bytes(
        "dma",
        channels
            .into_iter()
            .enumerate()
            .filter(|(i, _)| !matches!(i, 2 | 3))
            .flat_map(|(_, channel)| landing_site::io_bytes(channel))
            .collect(),
    )
}
fn palette(values: impl IntoIterator<Item = u16>) -> Observation {
    words("palette", values)
}
fn payload(fields: Vec<Observation>, outputs: Vec<Observation>) -> ExpectedCut {
    ExpectedCut {
        semantics: fields.clone(),
        semantic_count: fields.len(),
        output_count: outputs.len(),
        fields: fields.into_iter().chain(outputs).collect(),
        replies: 0,
    }
}

const SPRITE_DESTINATION: VramWord = VramWord(0x6000);

fn sprite_bytes(vram: &[u16], length: u16) -> Option<Vec<u8>> {
    let start = usize::from(SPRITE_DESTINATION.0);
    let size = usize::from(length);
    Some(
        vram.get(start..start.checked_add(size.div_ceil(2))?)?
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .take(size)
            .collect(),
    )
}

fn pending_write(before: &[u8], during: &[u8], after: &[u8]) -> Option<PendingWrite> {
    let last_changed = before.iter().zip(during).rposition(|(a, b)| a != b)?;
    let first_remaining = during.iter().zip(after).position(|(a, b)| a != b)?;
    if last_changed.checked_add(1)? != first_remaining {
        return None;
    }
    Some(PendingWrite {
        offset: u16::try_from(first_remaining).ok()?,
        value: *after.get(first_remaining)?,
    })
}

fn observed_sprite_transfer(
    previous: &FrameRecord,
    current: &FrameRecord,
    successor: &FrameRecord,
    graphics: &Graphics,
) -> Result<Transfer, Outcome> {
    let bad = || {
        data_failure(
            Some(current.index),
            "visible landing sprite transfer frontier",
        )
    };
    if successor.video_frame != current.video_frame.wrapping_add(1) {
        return Err(bad());
    }
    let span =
        |record: &FrameRecord| sprite_bytes(&record.vram, graphics.sprite_length).ok_or_else(bad);
    let following = span(successor)?;
    let pending = pending_write(&span(previous)?, &span(current)?, &following).ok_or_else(bad)?;
    let accepted = pending.offset.checked_add(1).ok_or_else(bad)?;
    let prefix = ..usize::from(accepted);
    if graphics.sprites.get(prefix) != following.get(prefix) {
        return Err(bad());
    }
    let address = graphics.sprite_source.advanced(accepted);
    let channel = landing_site::channel(current.ppu.dma[1]);
    let selected = if channel.source == address.advanced(1).offset {
        Some(address)
    } else if channel.source == address.offset {
        None
    } else {
        return Err(bad());
    };
    if channel.source_bank != address.bank {
        return Err(bad());
    }
    Ok(Transfer {
        source: graphics.sprite_source,
        destination: SPRITE_DESTINATION,
        length: graphics.sprite_length,
        accepted,
        committed: pending.offset,
        pending: Some(pending),
        selected,
    })
}

pub(crate) fn native(
    receiving: super::ReceivingCut<'_>,
    graphics: &Graphics,
    rows: &mut Rows<'_>,
) -> Result<ExpectedCut, Outcome> {
    let super::ReceivingCut {
        previous,
        current: record,
        cut,
    } = receiving;
    let w = |at| word(record, at);
    let (placement, door, area, maps, shadow) = joined::carry::room(record)?;
    let loading = w(0x0998)? == 6;
    let receiving = loading && previous.ppu.bgmode & 7 != 1 && record.ppu.bgmode & 7 == 1;
    let phase = if receiving {
        4
    } else if loading {
        3
    } else {
        match w(0x1f51)? {
            0xc699 => 1,
            0xc79c | 0xc7ca | 0xa38f | 0xc9f9 | 0xca36 | 0xca85 | 0xcad0 | 0xcade | 0xcadf => 2,
            _ => 0,
        }
    };
    let progress = crate::replay::progress::decode(&record.wram)?;
    let health = crate::replay::health_tail::decode(&record.wram, Some(record.index))?;
    let fields = Vec::from([
        words(
            "schedule",
            [phase, w(0x05b6)?, w(0xd914)?, w(0x09c4)?, w(0x09e2)?],
        ),
        bytes("health", framed("departure.health", &health)?),
        words("random", [w(0x05e5)?]),
        progress_fields(&progress, health.energy.whole.get())?,
        room(
            placement,
            door,
            Arrival {
                area,
                maps: &maps,
                shadow: &shadow,
                entrance: Entrance::Carried,
            },
        )?,
    ]);
    let mut outputs = Vec::new();
    let transfer = if receiving {
        let successor = cut
            .checked_add(1)
            .ok_or_else(|| data_failure(Some(cut), "landing successor"))?;
        Some(observed_sprite_transfer(
            previous,
            record,
            &rows.record(successor)?,
            graphics,
        )?)
    } else {
        None
    };
    outputs.push(Observation::unframed("departure.pipeline", &transfer)?);
    if receiving
        || crate::replay::played::platform::finished(record) && !matches!(w(0x1f51)?, 0xc11b)
    {
        outputs.extend([
            words("vram", record.vram.iter().copied()),
            bytes("oam", record.oam.to_vec()),
            palette(record.cgram.iter().copied()),
            plane(&crate::ppu::registers(&record.ppu)),
        ]);
    }
    if receiving {
        outputs.extend([
            Observation::unframed("departure.display", &crate::ppu::registers(&record.ppu))?,
            Observation::unframed("departure.published", &crate::ppu::registers(&previous.ppu))?,
            bytes("mirrors", landing_site::observed_mirrors(record)?),
            channels(record.ppu.dma.map(landing_site::channel)),
        ]);
    }
    Ok(payload(fields, outputs))
}

pub(crate) fn actual(production: &Production, cut: u64) -> Result<Vec<Observation>, Outcome> {
    let run = joined::state(production, cut)?;
    let carry = &run.carry;
    let progress = production
        .world()
        .progress
        .as_ref()
        .ok_or_else(|| data_failure(Some(cut), "departure progress"))?;
    let maximum = progress.inventory.supplies.energy_capacity.get();
    let clock = production
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(Some(cut), "departure clock"))?;
    let (phase, destination, japanese, health) = match &run.scene {
        Scene::Station(s) => (
            u16::from(s.model.scene.stage == scenes::explosion::state::ExplosionStage::Complete),
            crate::replay::zebes::destination_word(s.model.carried.destination)?,
            s.subtitles_enabled(),
            &s.model.carried.health,
        ),
        Scene::Flight(s) => {
            let phase = if !matches!(carry.landing.phase(), Phase::Pending) {
                4
            } else if matches!(s.flow, zebes::Flow::Loading(_)) {
                3
            } else if s.scene.stage == scenes::zebes::ZebesStage::Pending {
                1
            } else {
                2
            };
            (
                phase,
                crate::replay::zebes::destination_word(s.flow.destination())?,
                s.subtitles_enabled(),
                &s.health,
            )
        }
    };
    let video = production
        .video()
        .ok_or_else(|| data_failure(Some(cut), "departure video"))?;
    let result = Vec::from([
        words(
            "schedule",
            [
                phase,
                clock.finished_frames,
                destination,
                maximum,
                u16::from(japanese),
            ],
        ),
        bytes("health", framed("departure.health", health)?),
        words("random", [clock.random.number.0]),
        progress_fields(progress, health.energy.whole.get())?,
        room(
            carry.room.clone(),
            run.departure.entry_door,
            Arrival {
                area: carry.landing.area(),
                maps: &carry
                    .landing
                    .maps()
                    .ok_or_else(|| data_failure(None, "landing active map"))?,
                shadow: &carry.landing.shadow(),
                entrance: carry.landing.entrance(),
            },
        )?,
        Observation::unframed(
            "departure.pipeline",
            &match carry.landing.phase() {
                Phase::Sprites(t) => Some(t),
                Phase::Pending | Phase::Ready => None,
            },
        )?,
        words("vram", video.memory.vram.iter().copied()),
        bytes(
            "oam",
            video
                .memory
                .oam
                .low
                .iter()
                .flat_map(|s| [s.x, s.y, s.tile, s.attributes])
                .chain(video.memory.oam.high)
                .collect(),
        ),
        palette(video.memory.cgram.iter().map(|c| c.0)),
        plane(&video.committed),
        Observation::unframed("departure.display", &video.committed)?,
        Observation::unframed("departure.published", &video.published)?,
        bytes(
            "mirrors",
            landing_site::display_mirrors(&video.batch, carry.landing.control()),
        ),
        channels(*video.dma()),
    ]);
    Ok(result)
}

#[cfg(test)]
mod tests;
