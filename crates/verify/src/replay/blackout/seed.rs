use super::{Outcome, data_failure, digits, production, word};
use crate::replay::{health_tail, hud, save_files::Capture};
use ::save_files::{BatteryImage, PendingAction, Stored};
use game::exact::save_files::Format;
use game::production::blackout::{Owners, Platform, State};
use game::state::video::{CgramWord, Oam, OamEntry, Video, VramWord};
use import::rom::{Lorom, RomAddress};
use oracle_record::FrameRecord;
use render::light::{Level, ScreenLight};
use save_files::SaveFormat;
use scenes::blackout::{
    BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, FinishedPasses,
    OrdinaryHudInputs, PreparedPicture, RoomName, ShaftStage, StatusBarFrames, StatusBarStock,
    TimerActivity, TimerCentiseconds, TimerSprite, WorkPass,
};
use shared_random::{RandomNumber, RandomSequence};
use std::num::Wrapping;
use types::supplies::{Reserve, Supplies};
use types::{Pair, WholeEnergy, file_select::Slot};

fn oam(bytes: &[u8]) -> Option<Oam> {
    let (low, high) = bytes.split_at_checked(512)?;
    let mut oam = Oam {
        high: high.try_into().ok()?,
        ..Oam::default()
    };
    for (entry, &[x, y, tile, attributes]) in oam.low.iter_mut().zip(low.as_chunks::<4>().0) {
        *entry = OamEntry {
            x,
            y,
            tile,
            attributes,
        };
    }
    Some(oam)
}

pub(crate) fn read(
    r: &FrameRecord,
    rom: Lorom<'_>,
    format: &Format,
    entry: super::Entry,
) -> Result<(State, Box<Video>), Outcome> {
    let bad = || data_failure(Some(r.index), "blackout start owners");
    let ram = &r.wram;
    let light = |n| {
        let Some(level) = Level::new(n).filter(|level| *level != Level::BLACK) else {
            return ScreenLight::BLACK;
        };
        ScreenLight::Lit(level)
    };
    let timer_sprites = |o: &Oam| {
        o.low
            .iter()
            .take(17)
            .map(|e| TimerSprite(u16::from_le_bytes([e.tile, e.attributes])))
            .collect()
    };
    let capture = Capture::from_record(r).ok_or_else(bad)?;
    let battery = BatteryImage::new(r.sram.to_vec()).ok_or_else(bad)?;
    let mut files = production::save_files::power_on(format, &battery);
    let slot = match word(ram, 0x952)? {
        0 => Slot::First,
        1 => Slot::Second,
        2 => Slot::Third,
        _ => return Err(bad()),
    };
    files.active = Some(slot);
    files.pending = PendingAction::Idle;
    let mut run = format.decode(&files.cartridge.slots[slot].payload);
    run.profile = capture.profile;
    run.progress = capture.progress;
    run.maps = capture.maps;
    files.working.profile = run.profile.clone();
    files.working.maps = run.maps.clone();
    let mut video = display(r)?;
    let platform = if entry == super::Entry::Suspended {
        video.batch.vram = uploads(r)?;
        if word(ram, 0x334)? != 9 || word(ram, 0x2d4)? != 4 || super::byte(ram, 0x2d0)? != 128 {
            return Err(bad());
        }
        let source = RomAddress::new(super::byte(ram, 0x2d3)?, word(ram, 0x2d1)?);
        Some(Platform {
            start: VramWord(word(ram, 0x2d6)?),
            tiles: import::countdown::platform_tiles(rom, source).map_err(|_| bad())?,
        })
    } else {
        None
    };
    let scene = BlackoutState {
        phase: if entry == super::Entry::Suspended {
            BlackoutPhase::AwaitBlank
        } else {
            match word(ram, 0x998)? {
                8 => BlackoutPhase::Shaft,
                32 => BlackoutPhase::Hold(
                    scenes::blackout::WaitPasses::new(
                        u8::try_from(word(ram, 0xaa0)?).map_err(|_| bad())?,
                    )
                    .ok_or_else(bad)?,
                ),
                33 => BlackoutPhase::Fade,
                _ => return Err(bad()),
            }
        },
        light: light(super::byte(ram, 0x51)? & 15),
        published: BlackoutPicture {
            light: light(r.ppu.inidisp & 15),
            timer_sprites: timer_sprites(&video.memory.oam),
            colours: colours(r)?,
        },
        pass: if entry == super::Entry::Suspended {
            WorkPass::Prepared(PreparedPicture {
                timer_sprites: timer_sprites(&video.batch.oam),
            })
        } else {
            WorkPass::Finished
        },
        timer: BlackoutTimer {
            activity: TimerActivity::Active,
            time: TimerCentiseconds(digits(ram)?),
        },
        shaft: ShaftStage::Rotating,
        finished: FinishedPasses(word(ram, 0x5b6)?),
        status_bar_frames: StatusBarFrames(super::byte(ram, 0x5b5)?),
    };
    Ok((
        State {
            owners: Owners {
                scene,
                countdown: hud::countdown_origin(ram)?,
                files: production::save_files::State::new(files),
                run,
                live_map: capture.live_map,
                location: (capture.area, capture.station),
                health: health_tail::decode(ram, Some(r.index))?,
                random: RandomSequence {
                    number: RandomNumber(word(ram, 0x5e5)?),
                },
            },
            platform,
            hud: None,
        },
        video,
    ))
}

fn colours(r: &FrameRecord) -> Result<render::Palette, Outcome> {
    let bad = || data_failure(Some(r.index), "blackout published colours");
    let mut palette = render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]);
    for (slot, word) in palette.0.iter_mut().zip(r.cgram.iter()) {
        *slot = render::Colour::new(*word).ok_or_else(bad)?;
    }
    Ok(palette)
}

pub(crate) fn unproduced(r: &FrameRecord) -> Result<(StatusBarStock, RoomName), Outcome> {
    let bad = || data_failure(Some(r.index), "blackout stock and room name");
    let room = data::room::RoomKey::from_room_pointer(word(&r.wram, 0x079b)?);
    let name = import::world::id(room)
        .and_then(data::assets::world::rooms::name)
        .ok_or_else(bad)?;
    Ok((
        StatusBarStock(word(&r.wram, 0x09a2)?),
        RoomName(name.to_owned()),
    ))
}

pub(crate) fn ordinary(r: &FrameRecord) -> Result<OrdinaryHudInputs, Outcome> {
    let bad = || data_failure(Some(r.index), "blackout ordinary HUD inputs");
    let ram = &r.wram;
    let capture = Capture::from_record(r).ok_or_else(bad)?;
    let facing = hud::facing(ram)?;
    let (stock, room) = unproduced(r)?;
    Ok(OrdinaryHudInputs {
        stock,
        facing,
        position: Pair {
            x: Wrapping(word(ram, 0x0af6)?),
            y: Wrapping(word(ram, 0x0afa)?),
        },
        room,
        map: capture.live_map,
        mini_map_turn: matches!(
            word(ram, 0x0a44)?,
            0xe725 | 0xe7f5 | 0xe86a | 0xe8dc | 0xe8ec | 0xe8aa
        )
        .into(),
        mini_map_power: if word(ram, 0x05f7)? == 0 {
            ::hud::MiniMapPower::On
        } else {
            ::hud::MiniMapPower::Off
        },
    })
}

fn uploads(record: &FrameRecord) -> Result<Vec<game::state::video::VramTransfer>, Outcome> {
    use crate::source::{VRAM_WRITE_QUEUE, VRAM_WRITE_QUEUE_TAIL};
    use game::state::video::{BusAddress, VramSource, VramStep, VramTransfer};
    let bad = || data_failure(Some(record.index), "pending regular room transfer");
    let ram = &record.wram;
    let length = VRAM_WRITE_QUEUE_TAIL.read(ram).map_err(|_| bad())?;
    let (queue, partial) = VRAM_WRITE_QUEUE
        .read(ram)
        .map_err(|_| bad())?
        .get(..usize::from(length))
        .ok_or_else(bad)?
        .as_chunks::<7>();
    if !partial.is_empty() {
        return Err(bad());
    }
    queue
        .iter()
        .map(|&[ll, lh, sl, sh, bank, dl, dh]| {
            let length = u16::from_le_bytes([ll, lh]);
            let offset = u16::from_le_bytes([sl, sh]);
            let source = usize::from(bank.checked_sub(0x7e).filter(|n| *n < 2).ok_or_else(bad)?)
                << 16
                | usize::from(offset);
            let raw = ram
                .get(source..)
                .and_then(|data| data.get(..usize::from(length)))
                .ok_or_else(bad)?;
            let (pairs, partial) = raw.as_chunks::<2>();
            if !partial.is_empty() {
                return Err(bad());
            }
            let destination = u16::from_le_bytes([dl, dh]);
            Ok(VramTransfer {
                to: VramWord(destination & 0x7fff),
                step: if destination & 0x8000 == 0 {
                    VramStep::Row
                } else {
                    VramStep::Column
                },
                source: VramSource::Words {
                    from: BusAddress { bank, offset },
                    words: pairs.iter().copied().map(u16::from_le_bytes).collect(),
                },
            })
        })
        .collect()
}

fn display(r: &FrameRecord) -> Result<Box<Video>, Outcome> {
    let bad = || data_failure(Some(r.index), "blackout video origin");
    let ram = &r.wram;
    let mut video = Box::<Video>::default();
    video.memory.vram = r.vram.to_vec();
    video.memory.cgram = r
        .cgram
        .iter()
        .copied()
        .map(CgramWord)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| bad())?;
    video.memory.oam = oam(&r.oam).ok_or_else(bad)?;
    video.committed = crate::ppu::registers(&r.ppu);
    video.batch.registers = video.committed;
    video.batch.oam = oam(crate::source::OAM.read(ram).map_err(|_| bad())?).ok_or_else(bad)?;
    for (colour, bytes) in video.batch.cgram.iter_mut().zip(
        crate::source::PALETTE_BUFFER
            .read(ram)
            .map_err(|_| bad())?
            .as_chunks::<2>()
            .0,
    ) {
        *colour = CgramWord(u16::from_le_bytes(*bytes));
    }

    Ok(video)
}

pub(crate) fn supplies(r: &FrameRecord) -> Result<Supplies, Outcome> {
    let bad = || data_failure(Some(r.index), "blackout supplies");
    let capture = Capture::from_record(r).ok_or_else(bad)?;
    let whole = |count| WholeEnergy::new(count).ok_or_else(bad);
    let Stored::Known(mode) = capture.profile.reserve_mode else {
        return Err(super::production_failure(
            r.index,
            production::ProductionFault::Unsupported(production::Unsupported::Blackout(
                production::blackout::Fault::Hud,
            )),
        ));
    };
    Ok(Supplies {
        energy_capacity: whole(capture.profile.energy.capacity)?,
        reserve: Reserve {
            energy: whole(capture.profile.reserves.count)?,
            capacity: whole(capture.profile.reserves.capacity)?,
            mode,
        },
        ammunition: capture.profile.ammunition,
    })
}
