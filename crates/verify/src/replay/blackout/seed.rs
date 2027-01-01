use super::{Outcome, data_failure, digits, production, word};
use crate::replay::{health_tail, hud, save_files::Capture};
use ::save_files::{RunSnapshot, Stored, WorkingRun};
use data::assets::shaft::PlatformTile;
use game::exact::save_files::BatteryImage;
use game::exact::save_files::Format;
use game::production::blackout::{Owners, Platform, State};
use game::production::played::front_end::Cartridge;
use game::state::video::{
    CgramWord, NmiBatch, NmiRequest, Oam, Registers, Video, VideoMemory, Vram, VramStep,
    VramTransfer, VramWord,
};
use import::rom::{Lorom, RomAddress};
use oracle_record::FrameRecord;
use render::light::{Level, ScreenLight};

use scenes::blackout::{
    BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, OrdinaryHudInputs,
    PreparedPicture, RoomName, ShaftStage, StatusBarStock, TimerActivity, TimerCentiseconds,
    TimerSprite, WorkPass,
};
use std::num::Wrapping;
use types::supplies::{Reserve, Supplies};
use types::{Pair, WholeEnergy, file_select::Slot};

fn oam(bytes: &[u8]) -> Option<Oam> {
    let (low, high) = bytes.split_at_checked(512)?;
    let oam = Oam {
        high: high.try_into().ok()?,
        low: super::super::sprites::oam_low(low)?,
    };
    Some(oam)
}

pub(crate) struct StartOwners {
    pub(crate) state: State,
    pub(crate) video: Box<Video>,
    pub(crate) cartridge: Box<Cartridge>,
    pub(crate) clock: game::production::played::frame::State,
}

fn start_fault(r: &FrameRecord) -> Outcome {
    data_failure(Some(r.index), "blackout start owners")
}

struct StartPicture {
    video: Video,
    platform: Option<Platform>,
}

fn screen_light(n: u8) -> ScreenLight {
    match Level::new(n).filter(|&level| level != Level::BLACK) {
        Some(level) => ScreenLight::Lit(level),
        None => ScreenLight::BLACK,
    }
}

fn timer_sprites(o: &Oam) -> Vec<TimerSprite> {
    o.low
        .iter()
        .take(17)
        .map(|e| TimerSprite(u16::from_le_bytes([e.tile, e.attributes])))
        .collect()
}

fn active_slot(r: &FrameRecord) -> Result<Slot, Outcome> {
    match word(&r.wram, 0x952)? {
        0 => Ok(Slot::First),
        1 => Ok(Slot::Second),
        2 => Ok(Slot::Third),
        _ => Err(start_fault(r)),
    }
}

fn start_files(
    r: &FrameRecord,
    format: &Format,
    capture: &Capture,
    slot: Slot,
) -> Result<Cartridge, Outcome> {
    let battery = BatteryImage::new(r.sram.clone()).ok_or_else(|| start_fault(r))?;
    let mut files = Cartridge::power_on(format, &battery);
    files.state.commit(save_files::SaveFilesState {
        active: Some(slot),
        working: WorkingRun {
            profile: capture.profile.clone(),
            maps: capture.maps.clone(),
        },
        ..files.state.clone()
    });
    Ok(files)
}

fn suspended_picture(
    r: &FrameRecord,
    rom: Lorom<'_>,
    shown: Video,
) -> Result<StartPicture, Outcome> {
    let ram = &r.wram;
    let batch = shown.batch;
    let video = Video {
        batch: NmiBatch {
            vram: uploads(r)?,
            ..batch
        },
        ..shown
    };
    if word(ram, 0x334)? != 9 || word(ram, 0x2d4)? != 4 || super::byte(ram, 0x2d0)? != 128 {
        Err(start_fault(r))
    } else {
        Ok(())
    }?;
    let source = RomAddress::new(super::byte(ram, 0x2d3)?, word(ram, 0x2d1)?);
    let start = VramWord(word(ram, 0x2d6)?);
    let tiles: [u8; 4] = rom
        .read(source, 4)
        .map_err(|_| start_fault(r))?
        .try_into()
        .map_err(|_| start_fault(r))?;
    let platform = Platform {
        start,
        tiles: tiles.map(PlatformTile),
    };
    Ok(StartPicture {
        video,
        platform: Some(platform),
    })
}

fn recorded_phase(r: &FrameRecord) -> Result<BlackoutPhase, Outcome> {
    let ram = &r.wram;
    match word(ram, 0x998)? {
        8 => Ok(BlackoutPhase::Shaft),
        32 => Ok(BlackoutPhase::Hold(
            scenes::blackout::WaitPasses::new(
                u8::try_from(word(ram, 0xaa0)?).map_err(|_| start_fault(r))?,
            )
            .ok_or_else(|| start_fault(r))?,
        )),
        33 => Ok(BlackoutPhase::Fade),
        _ => Err(start_fault(r)),
    }
}

fn start_picture(
    r: &FrameRecord,
    rom: Lorom<'_>,
    entry: super::Entry,
) -> Result<StartPicture, Outcome> {
    let shown = display(r)?;
    Ok(if entry == super::Entry::Suspended {
        suspended_picture(r, rom, shown)?
    } else {
        StartPicture {
            video: shown,
            platform: None,
        }
    })
}

fn start_scene(
    r: &FrameRecord,
    video: &Video,
    entry: super::Entry,
) -> Result<BlackoutState, Outcome> {
    let ram = &r.wram;
    Ok(BlackoutState {
        phase: if entry == super::Entry::Suspended {
            BlackoutPhase::AwaitBlank
        } else {
            recorded_phase(r)?
        },
        light: screen_light(super::byte(ram, 0x51)? & 15),
        published: BlackoutPicture {
            light: screen_light(r.ppu.inidisp & 15),
            timer_sprites: timer_sprites(&video.memory.oam),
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
    })
}

fn admitted_tables(
    r: &FrameRecord,
    video: &Video,
) -> Result<game::production::blackout::Tables, Outcome> {
    use game::exact::sprites::table::admit;
    let rules = video.batch.sprites.rules;
    Ok(game::production::blackout::Tables {
        prepared: admit(rules, &video.batch.oam).map_err(|_| video_origin_failure(r))?,
        published: admit(rules, &video.memory.oam).map_err(|_| video_origin_failure(r))?,
    })
}

fn recorded_colours(
    r: &FrameRecord,
    video: &Video,
) -> Result<game::exact::encode::staged::Staged<render::Palette, render::Palette>, Outcome> {
    use game::exact::encode::colours::read_palette;
    Ok(game::exact::encode::staged::Staged {
        prepared: read_palette(&video.batch.cgram).ok_or_else(|| video_origin_failure(r))?,
        published: read_palette(&video.memory.cgram).ok_or_else(|| video_origin_failure(r))?,
    })
}

pub(crate) fn read(
    r: &FrameRecord,
    rom: Lorom<'_>,
    format: &Format,
    entry: super::Entry,
) -> Result<StartOwners, Outcome> {
    let ram = &r.wram;
    let capture = Capture::from_record(r).ok_or_else(|| start_fault(r))?;
    let slot = active_slot(r)?;
    let files = start_files(r, format, &capture, slot)?;
    let decoded = files.state.cartridge.slots[slot].payload.run.clone();
    let run = RunSnapshot {
        profile: capture.profile,
        progress: capture.progress,
        maps: capture.maps,
        ..decoded
    };
    let StartPicture { video, platform } = start_picture(r, rom, entry)?;
    let scene = start_scene(r, &video, entry)?;
    let state = State {
        colours: recorded_colours(r, &video)?,
        cursor: video.batch.sprites,
        sprites: admitted_tables(r, &video)?,
        owners: Owners {
            scene,
            countdown: hud::countdown_origin(ram)?,
            run,
            live_map: capture.live_map,
            location: capture.location,
            health: health_tail::decode(ram, Some(r.index))?,
        },
        platform,
        hud: None,
    };
    Ok(StartOwners {
        state,
        video: Box::new(video),
        cartridge: Box::new(files),
        clock: crate::replay::played::frame::seed(ram)?,
    })
}

pub(crate) struct EntryHud {
    pub(crate) stock: StatusBarStock,
    pub(crate) room: RoomName,
}

pub(crate) fn entry_hud(r: &FrameRecord) -> Result<EntryHud, Outcome> {
    let room = import::room::RoomKey::from_room_pointer(word(&r.wram, 0x079b)?);
    let name = import::world::id(room)
        .and_then(|id| data::assets::world::rooms::ROOMS.name(id))
        .ok_or_else(|| data_failure(Some(r.index), "blackout stock and room name"))?;
    Ok(EntryHud {
        stock: StatusBarStock(word(&r.wram, 0x09a2)?),
        room: RoomName(name.to_owned()),
    })
}

pub(crate) fn ordinary(r: &FrameRecord) -> Result<OrdinaryHudInputs, Outcome> {
    let ram = &r.wram;
    let capture = Capture::from_record(r)
        .ok_or_else(|| data_failure(Some(r.index), "blackout ordinary HUD inputs"))?;
    let facing = hud::facing(ram)?;
    let EntryHud { stock, room } = entry_hud(r)?;
    Ok(OrdinaryHudInputs {
        stock,
        facing,
        position: Pair {
            x: Wrapping(word(ram, 0x0af6)?),
            y: Wrapping(word(ram, 0x0afa)?),
        },
        room,
        map: capture.live_map,
        mini_map_turn: match word(ram, 0x0a44)? {
            0xe725 | 0xe7f5 | 0xe86a | 0xe8dc | 0xe8ec | 0xe8aa => ::hud::MiniMapTurn::Runs,
            _ => ::hud::MiniMapTurn::Held,
        },
        mini_map_power: if word(ram, 0x05f7)? == 0 {
            ::hud::MiniMapPower::On
        } else {
            ::hud::MiniMapPower::Off
        },
    })
}

fn transfer_failure(record: &FrameRecord) -> Outcome {
    data_failure(Some(record.index), "pending regular room transfer")
}

fn uploads(record: &FrameRecord) -> Result<Vec<VramTransfer>, Outcome> {
    use crate::source::{VRAM_QUEUE_TAIL, VRAM_WRITE_QUEUE};
    let ram = &record.wram;
    let length = VRAM_QUEUE_TAIL
        .read(ram)
        .map_err(|_| transfer_failure(record))?;
    let (queue, partial) = VRAM_WRITE_QUEUE
        .read(ram)
        .map_err(|_| transfer_failure(record))?
        .get(..usize::from(length))
        .ok_or_else(|| transfer_failure(record))?
        .as_chunks::<7>();
    let [] = partial else {
        return Err(transfer_failure(record));
    };
    queue
        .iter()
        .map(|&entry| transfer(ram, entry).ok_or_else(|| transfer_failure(record)))
        .collect()
}

fn transfer(ram: &[u8], [ll, lh, sl, sh, bank, dl, dh]: [u8; 7]) -> Option<VramTransfer> {
    let bytes = usize::from(u16::from_le_bytes([ll, lh]));
    let in_bank = usize::from(u16::from_le_bytes([sl, sh]));
    let source = match bank {
        0x7e => Some(in_bank),
        0x7f => Some((1 << 16) | in_bank),
        _ => None,
    }?;
    let (pairs, []) = ram.get(source..)?.get(..bytes)?.as_chunks::<2>() else {
        return None;
    };
    let destination = u16::from_le_bytes([dl, dh]);
    Some(VramTransfer {
        to: VramWord(destination & 0x7fff),
        step: if destination & 0x8000 == 0 {
            VramStep::Row
        } else {
            VramStep::Column
        },
        words: pairs.iter().copied().map(u16::from_le_bytes).collect(),
    })
}

fn video_origin_failure(record: &FrameRecord) -> Outcome {
    data_failure(Some(record.index), "blackout video origin")
}

fn recorded_memory(r: &FrameRecord) -> Result<VideoMemory, Outcome> {
    let vram = Vram::try_from(r.vram.clone()).map_err(|_| video_origin_failure(r))?;
    let cgram = r
        .cgram
        .iter()
        .copied()
        .map(CgramWord)
        .collect::<Vec<CgramWord>>()
        .try_into()
        .map_err(|_| video_origin_failure(r))?;
    Ok(VideoMemory {
        vram,
        cgram,
        oam: oam(&r.oam).ok_or_else(|| video_origin_failure(r))?,
    })
}

fn display(r: &FrameRecord) -> Result<Video, Outcome> {
    let ram = &r.wram;
    let memory = recorded_memory(r)?;
    let committed = crate::ppu::registers(&r.ppu);
    let batch_oam = oam(crate::source::OAM
        .read(ram)
        .map_err(|_| video_origin_failure(r))?)
    .ok_or_else(|| video_origin_failure(r))?;
    let (palette, _) = crate::source::PALETTE_BUFFER
        .read(ram)
        .map_err(|_| video_origin_failure(r))?
        .as_chunks::<2>();
    let batch_cgram = std::array::from_fn(|index| match palette.get(index) {
        Some(&bytes) => CgramWord(u16::from_le_bytes(bytes)),
        None => CgramWord::default(),
    });
    Ok(Video {
        memory,
        committed,
        published: Registers::default(),
        batch: NmiBatch {
            registers: committed,
            oam: batch_oam,
            cgram: batch_cgram,
            ..NmiBatch::default()
        },
        nmi_requested: NmiRequest::Idle,
    })
}

fn supplies_fault(r: &FrameRecord) -> Outcome {
    data_failure(Some(r.index), "blackout supplies")
}

pub(crate) fn supplies(r: &FrameRecord) -> Result<Supplies, Outcome> {
    let capture = Capture::from_record(r).ok_or_else(|| supplies_fault(r))?;
    let whole = |count| WholeEnergy::new(count).ok_or_else(|| supplies_fault(r));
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
