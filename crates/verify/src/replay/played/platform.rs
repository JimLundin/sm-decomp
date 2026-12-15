use super::word;
use crate::replay::{data_failure, result::Outcome};
use crate::source;
use oracle_record::{Cut, FrameRecord, NmiKind};
use rooms::doors::{Doors, Passage, Phase, WorkFrames};
use types::Parity;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Controller {
    pub(crate) held: u16,
    pub(crate) pressed: u16,
}

impl Controller {
    pub(crate) fn seeded(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            held: word(wram, source::JOYPAD1_LASTKEYS)?,
            pressed: word(wram, source::JOYPAD1_NEWKEYS)?,
        })
    }

    pub(crate) fn check_poll(self, wram: &[u8], cut: u64) -> Result<(), Outcome> {
        if word(wram, source::JOYPAD1_LASTKEYS)? != self.held {
            return Err(data_failure(None, "played pad alignment"));
        }
        if word(wram, source::JOYPAD1_NEWKEYS)? != self.pressed {
            return Err(Outcome::Difference {
                cut,
                field: "controller.pressed".to_owned(),
            });
        }
        Ok(())
    }

    pub(crate) const fn read(self, record: &FrameRecord) -> Self {
        if polled(record) {
            let pad = record.pad.0;
            Self {
                held: pad,
                pressed: pad & !self.held,
            }
        } else {
            self
        }
    }
}

pub(crate) const fn parity(counter: u16) -> Parity {
    if counter & 1 == 0 {
        Parity::Even
    } else {
        Parity::Odd
    }
}

pub(crate) const fn polled(record: &FrameRecord) -> bool {
    matches!(record.cut, Cut::NmiReturn(nmi) if nmi.polled)
}

pub(crate) const fn finished(record: &FrameRecord) -> bool {
    matches!(record.cut, Cut::NmiReturn(nmi) if matches!(nmi.kind, NmiKind::Requested))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoomLoadLeft {
    Tiles,
    Contents,
}

pub(crate) fn room_load_left(record: &FrameRecord) -> Result<Option<RoomLoadLeft>, Outcome> {
    let read = |offset| {
        word(
            &record.wram,
            source::WramWord {
                name: "room load work",
                offset,
            },
        )
    };
    if read(0x0998)? != 11 {
        return Ok(None);
    }
    Ok(match read(0x099c)? {
        0xe38e | 0xe3c0 => Some(RoomLoadLeft::Tiles),
        0xe4a9 => Some(RoomLoadLeft::Contents),
        _ => None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActorFetch {
    Clearing(usize),
    Graphics,
    Place,
}

pub(crate) fn actor_fetch(record: &FrameRecord) -> ActorFetch {
    match record.cut {
        Cut::NmiReturn(nmi) if matches!(nmi.interrupted_pc, 0x00a0_8a7f..=0x00a0_8a87) => {
            let ahead = match nmi.interrupted_pc {
                0x00a0_8a83 => 2,
                0x00a0_8a84 | 0x00a0_8a85 => 1,
                _ => 0,
            };
            ActorFetch::Clearing(usize::from(record.cpu.x).saturating_add(ahead).div_ceil(64))
        }
        Cut::NmiReturn(nmi) if matches!(nmi.interrupted_pc, 0x00a0_8aa9..=0x00a0_8ab0) => {
            ActorFetch::Graphics
        }
        Cut::NmiReturn(_) | Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => {
            ActorFetch::Place
        }
    }
}

pub(crate) fn door_enemy_tiles(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> game::production::played::passage::EnemyTileTransfer {
    use game::production::played::passage::EnemyTileTransfer;
    let ready = |record: &FrameRecord| {
        matches!(record.cut, Cut::NmiReturn(nmi) if matches!(nmi.interrupted_pc, 0x0082_e02c..=0x0082_e02f))
            && matches!(word(&record.wram, source::ROOM_PTR), Ok(0xe0b5))
            && matches!(
                word(&record.wram, source::DOOR_VRAM_UPDATE_DEST),
                Ok(0x6d00)
            )
            && matches!(
                word(&record.wram, source::DOOR_VRAM_UPDATE_SIZE),
                Ok(0x0600)
            )
    };
    if ready(current) && !ready(previous) {
        EnemyTileTransfer::Published
    } else {
        EnemyTileTransfer::Waiting
    }
}

pub(crate) fn fetching_contents(doors: &Doors) -> bool {
    matches!(arriving(doors), Some(n) if n.successor() == Some(WorkFrames::HIGHEST))
}

pub(crate) fn fetch_under_way(doors: &Doors) -> bool {
    matches!(arriving(doors), Some(n) if n != WorkFrames::LOWEST)
}

const fn arriving(doors: &Doors) -> Option<WorkFrames<{ rooms::doors::LAST_ARRIVING }>> {
    match doors {
        Doors::Passing(Passage {
            phase: Phase::Arriving { n, .. },
            ..
        }) => Some(*n),
        Doors::Passing(_) | Doors::Play => None,
    }
}

const MUSIC_TIMERS: usize = 0x0629;
const MUSIC_QUEUE_START: source::WramWord = source::WramWord {
    name: "MUSIC_QUEUE_START",
    offset: 0x063B,
};
const MUSIC_TIMER: source::WramWord = source::WramWord {
    name: "MUSIC_TIMER",
    offset: 0x063F,
};
const MUSIC_ENTRIES: usize = 8;

fn music_ready(wram: &[u8]) -> Result<bool, Outcome> {
    let bad = || data_failure(None, "played music queue");
    let mut timers = wram
        .get(MUSIC_TIMERS..)
        .and_then(|queue| queue.as_chunks::<2>().0.get(..MUSIC_ENTRIES))
        .ok_or_else(bad)?
        .iter()
        .map(|word| u16::from_le_bytes(*word))
        .collect::<Vec<_>>();
    if word(wram, MUSIC_TIMER)? == 1 {
        let start = usize::from(word(wram, MUSIC_QUEUE_START)? / 2) % MUSIC_ENTRIES;
        if let Some(leaving) = timers.get_mut(start) {
            *leaving = 0;
        }
    }
    Ok(timers.iter().all(|&timer| timer == 0))
}

pub(crate) fn music_reply(wram: &[u8]) -> Result<sound::MusicReply, Outcome> {
    Ok(sound::MusicReply {
        waiting: sound::MusicWaiting::from(!music_ready(wram)?),
        ..crate::replay::music_request::reply(wram)?
    })
}

const SOUND_QUEUE_STARTS: usize = 0x0643;
const SOUND_QUEUE_NEXTS: usize = 0x0646;
const SOUND_LIBRARIES: usize = 3;

pub(crate) fn sounds_sent(wram: &[u8]) -> Result<bool, Outcome> {
    let bad = || data_failure(None, "played sound queues");
    let starts = wram
        .get(SOUND_QUEUE_STARTS..SOUND_QUEUE_STARTS + SOUND_LIBRARIES)
        .ok_or_else(bad)?;
    let nexts = wram
        .get(SOUND_QUEUE_NEXTS..SOUND_QUEUE_NEXTS + SOUND_LIBRARIES)
        .ok_or_else(bad)?;
    Ok(starts
        .iter()
        .zip(nexts)
        .all(|(start, next)| next.wrapping_sub(*start) % 16 == 0))
}

#[cfg(test)]
mod tests;

pub(crate) fn shaft_raster(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<game::production::played::passage::ShaftRaster, Outcome> {
    use game::production::played::passage::ShaftRaster;
    const HANDLER: source::WramWord = source::WramWord {
        name: "door transition handler",
        offset: 0x099c,
    };
    const POSITION_AFTER_SCROLL: u16 = 0xe6a2;
    const FADE_IN: u16 = 0xe737;
    if finished(current)
        && word(&previous.wram, HANDLER)? == POSITION_AFTER_SCROLL
        && word(&current.wram, HANDLER)? == FADE_IN
    {
        Ok(ShaftRaster::Finished)
    } else {
        Ok(ShaftRaster::Pending)
    }
}

pub(crate) fn room_hdma(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<game::production::played::passage::RoomHdma, Outcome> {
    use game::production::played::passage::RoomHdma;

    const HANDLER: source::WramWord = source::WramWord {
        name: "door transition handler",
        offset: 0x099c,
    };
    const BUILD_ROOM: u16 = 0xe36e;
    const CHANNEL_FOUR_TABLE: source::WramWord = source::WramWord {
        name: "channel four HDMA object's table",
        offset: 0x18dc,
    };
    const RIDLEY_MAIN_SCREEN_TABLE: u16 = 0xd8fd;
    let level_decode = matches!(
        current.cut,
        Cut::NmiReturn(nmi) if (0x0082_ea73..=0x0082_eb0f).contains(&nmi.interrupted_pc)
    );
    if level_decode && finished(previous) && word(&previous.wram, HANDLER)? == BUILD_ROOM {
        return Ok(RoomHdma::Reset);
    }
    let armed = matches!(source::REG_HDMAEN.read(&previous.wram), Ok(mask) if mask & 0x10 != 0);
    if finished(current)
        && armed
        && word(&previous.wram, CHANNEL_FOUR_TABLE)? == RIDLEY_MAIN_SCREEN_TABLE
    {
        return Ok(RoomHdma::RidleyMainScreenComplete);
    }
    Ok(RoomHdma::Hold)
}

pub(crate) fn shaft_background(
    record: &FrameRecord,
    doors: &Doors,
) -> game::production::played::room_tiles::ShaftBackground {
    use game::production::played::room_tiles::ShaftBackground;
    if !fetch_under_way(doors) {
        return ShaftBackground::Pending;
    }
    match record.nmi().map(|nmi| nmi.interrupted_pc) {
        Some(0x0082_e06b | 0x0082_e06e)
            if matches!(
                word(&record.wram, source::DOOR_VRAM_UPDATE_DEST),
                Ok(0x5880)
            ) =>
        {
            ShaftBackground::EffectsPrepared
        }
        Some(0x0082_e591) => ShaftBackground::EffectsTransferred,
        Some(0x0082_e526 | 0x0082_e529) => ShaftBackground::BackgroundTransferred,
        _ => ShaftBackground::Pending,
    }
}

pub(crate) fn compare_shaft_background(
    trace: &super::witnesses::shaft::Background,
    (state, video): (
        game::production::played::room_tiles::ShaftBackground,
        &game::state::video::Video,
    ),
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let difference = |field| Outcome::Difference {
        cut,
        field: format!("shaft-entry.{field}"),
    };
    if cut >= trace.effects_from && !trace.interrupted_shadow.contains(&cut) {
        let shadow = source::BG_TILEMAP_BUFFER
            .read(&record.wram)
            .map_err(|_| data_failure(Some(cut), "shaft background shadow"))?;
        let words = shadow
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes);
        let Some(value) = state.shadow_word() else {
            return Err(difference("bg1-shadow"));
        };
        if words.into_iter().any(|word| word != value) {
            return Err(difference("bg1-shadow"));
        }
    }
    if cut >= trace.effects_from {
        let expected = record
            .vram
            .get(0x5880..0x6000)
            .ok_or_else(|| data_failure(Some(cut), "shaft effects VRAM"))?;
        if video.memory.vram.get(0x5880..0x6000) != Some(expected) {
            return Err(difference("effects"));
        }
    }
    if cut >= trace.tiles_from {
        let expected = record
            .vram
            .get(0x4800..0x5000)
            .ok_or_else(|| data_failure(Some(cut), "shaft background VRAM"))?;
        if video.memory.vram.get(0x4800..0x5000) != Some(expected) {
            return Err(difference("background"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod shaft_background_tests;
