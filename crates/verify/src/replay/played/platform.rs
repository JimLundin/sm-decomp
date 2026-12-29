use super::background::{BackgroundPixel, TiledLayer};
use super::word;
use crate::replay::{data_failure, result::Outcome};
use crate::source;
use data::assets::art::BackgroundPriority;
use game::production::played::{ShaftBackground, room_video::RoomVideo};
use game::state::video::{BgMode, CgramWord, Layer};
use oracle_record::{Cut, FrameRecord, Nmi, NmiKind, PadPoll};
use rooms::doors::LAST_ARRIVING;
use rooms::doors::{Doors, Passage, PassageSounds, PassageWork, Phase, WorkFrames};
use rooms::shaft_entry::state::{ScreenLines, ViewSplit};
use types::Parity;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Controller {
    pub(crate) held: u16,
    pub(crate) pressed: u16,
}

impl Controller {
    pub(crate) fn pad(self) -> player::controls::ControllerSample {
        let buttons =
            |word: u16| types::Set::from_fn(|button| word & game::exact::pad::bit(button) != 0);
        player::controls::ControllerSample {
            held: buttons(self.held),
            pressed: buttons(self.pressed),
        }
    }

    pub(crate) fn seeded(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            held: word(wram, source::JOYPAD1_LASTKEYS)?,
            pressed: word(wram, source::JOYPAD1_NEWKEYS)?,
        })
    }

    pub(crate) fn check_poll(self, wram: &[u8], cut: u64) -> Result<(), Outcome> {
        if word(wram, source::JOYPAD1_LASTKEYS)? == self.held {
            Ok(())
        } else {
            Err(data_failure(None, "played pad alignment"))
        }?;
        if word(wram, source::JOYPAD1_NEWKEYS)? == self.pressed {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "controller.pressed".to_owned(),
            })
        }
    }

    pub(crate) const fn read(self, record: &FrameRecord) -> Self {
        if is_polled(record) {
            let oracle_record::Pad(pad) = record.pad;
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

pub(crate) const fn is_polled(record: &FrameRecord) -> bool {
    matches!(record.cut, Cut::NmiReturn(nmi) if matches!(nmi.pad_poll, PadPoll::Read))
}

pub(crate) const fn is_finished(record: &FrameRecord) -> bool {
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
    if read(0x0998)? == 11 {
        Ok(match read(0x099c)? {
            0xe38e | 0xe3c0 => Some(RoomLoadLeft::Tiles),
            0xe4a9 => Some(RoomLoadLeft::Contents),
            _ => None,
        })
    } else {
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActorFetch {
    Clearing(usize),
    Graphics,
    Place,
}

pub(crate) fn actor_fetch(record: &FrameRecord) -> ActorFetch {
    match record.cut {
        Cut::NmiReturn(Nmi {
            interrupted_pc: pc @ 0x00a0_8a7f..=0x00a0_8a87,
            ..
        }) => {
            let ahead = match pc {
                0x00a0_8a83 => 2,
                0x00a0_8a84 | 0x00a0_8a85 => 1,
                _ => 0,
            };
            ActorFetch::Clearing(usize::from(record.cpu.x).saturating_add(ahead).div_ceil(64))
        }
        Cut::NmiReturn(Nmi {
            interrupted_pc: 0x00a0_8aa9..=0x00a0_8ab0,
            ..
        }) => ActorFetch::Graphics,
        Cut::NmiReturn(_) | Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => {
            ActorFetch::Place
        }
    }
}

#[cfg(test)]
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

pub(crate) fn contents_readiness(doors: &Doors) -> PassageWork {
    match arriving(doors) {
        Some(n) if n.successor() == Some(WorkFrames::HIGHEST) => PassageWork::Ready,
        Some(_) | None => PassageWork::Pending,
    }
}

pub(crate) fn is_fetch_active(doors: &Doors) -> bool {
    matches!(arriving(doors), Some(n) if n != WorkFrames::LOWEST)
}

const fn arriving(doors: &Doors) -> Option<WorkFrames<LAST_ARRIVING>> {
    match doors {
        &Doors::Passing(Passage {
            phase: Phase::Arriving { n, .. },
            ..
        }) => Some(n),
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

fn music_waiting(wram: &[u8]) -> Result<sound::MusicWaiting, Outcome> {
    let bad = || data_failure(None, "played music queue");
    let timers = wram
        .get(MUSIC_TIMERS..)
        .and_then(|queue| queue.as_chunks::<2>().0.get(..MUSIC_ENTRIES))
        .ok_or_else(bad)?;
    let leaving = if word(wram, MUSIC_TIMER)? == 1 {
        Some(usize::from(word(wram, MUSIC_QUEUE_START)? / 2) % MUSIC_ENTRIES)
    } else {
        None
    };
    Ok(
        if timers
            .iter()
            .map(|&timer| u16::from_le_bytes(timer))
            .enumerate()
            .all(|(at, timer)| timer == 0 || Some(at) == leaving)
        {
            sound::MusicWaiting::Ready
        } else {
            sound::MusicWaiting::Pending
        },
    )
}

pub(crate) fn music_reply(wram: &[u8]) -> Result<sound::MusicReply, Outcome> {
    let waiting = music_waiting(wram)?;
    let reply = crate::replay::music_request::reply(wram)?;
    Ok(sound::MusicReply { waiting, ..reply })
}

const SOUND_QUEUE_STARTS: core::ops::Range<usize> = 0x0643..0x0646;
const SOUND_QUEUE_NEXTS: core::ops::Range<usize> = 0x0646..0x0649;

struct SoundQueue {
    start: u8,
    next: u8,
}

impl SoundQueue {
    const fn is_empty(&self) -> bool {
        self.next % 16 == self.start % 16
    }
}

pub(crate) fn passage_sounds(wram: &[u8]) -> Result<PassageSounds, Outcome> {
    let bad = || data_failure(None, "played sound queues");
    let [action, ambient, contact] = wram
        .get(SOUND_QUEUE_STARTS)
        .and_then(|cursors| cursors.try_into().ok())
        .ok_or_else(bad)?;
    let [next_action, next_ambient, next_contact] = wram
        .get(SOUND_QUEUE_NEXTS)
        .and_then(|cursors| cursors.try_into().ok())
        .ok_or_else(bad)?;
    Ok(
        if [
            SoundQueue {
                start: action,
                next: next_action,
            },
            SoundQueue {
                start: ambient,
                next: next_ambient,
            },
            SoundQueue {
                start: contact,
                next: next_contact,
            },
        ]
        .iter()
        .all(SoundQueue::is_empty)
        {
            PassageSounds::Sent
        } else {
            PassageSounds::Pending
        },
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn shaft_background(record: &FrameRecord, doors: &Doors) -> ShaftBackground {
    if is_fetch_active(doors) {
        match record.nmi().map(|nmi| nmi.interrupted_pc) {
            Some(0x0082_e06b | 0x0082_e06e) => {
                match word(&record.wram, source::DOOR_VRAM_UPDATE_DEST) {
                    Ok(0x5880) => ShaftBackground::EffectsPrepared,
                    Ok(_) | Err(_) => ShaftBackground::Pending,
                }
            }
            Some(0x0082_e591) => ShaftBackground::EffectsTransferred,
            Some(0x0082_e526 | 0x0082_e529) => ShaftBackground::BackgroundTransferred,
            _ => ShaftBackground::Pending,
        }
    } else {
        ShaftBackground::Pending
    }
}

pub(crate) fn ready_shaft_background(
    trace: &super::witnesses::shaft::Background,
    state: ShaftBackground,
    cut: u64,
) -> Result<ShaftBackground, Outcome> {
    let expected = expected_shaft_background(trace, cut);
    if expected == state {
        Ok(state)
    } else {
        Err(Outcome::Difference {
            cut,
            field: "shaft-entry.background-readiness".into(),
        })
    }
}

pub(crate) fn compare_shaft_background(
    state: ShaftBackground,
    room: &RoomVideo,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if state == ShaftBackground::BackgroundTransferred {
        compare_hud_backdrop(room, record, cut)?;
    }
    Ok(())
}

fn expected_shaft_background(
    trace: &super::witnesses::shaft::Background,
    cut: u64,
) -> ShaftBackground {
    struct BackgroundTransition {
        from_cut: u64,
        phase: ShaftBackground,
    }

    let transitions = [
        BackgroundTransition {
            from_cut: trace.tiles_from,
            phase: ShaftBackground::BackgroundTransferred,
        },
        BackgroundTransition {
            from_cut: trace.effects_transferred,
            phase: ShaftBackground::EffectsTransferred,
        },
        BackgroundTransition {
            from_cut: trace.effects_from,
            phase: ShaftBackground::EffectsPrepared,
        },
    ];
    let reached_transition = transitions
        .into_iter()
        .find(|transition| cut >= transition.from_cut);
    match reached_transition {
        Some(reached) => reached.phase,
        None => ShaftBackground::Pending,
    }
}

const FRONT_LAYER: usize = 0;
const BACK_LAYER: usize = 1;
const SCREEN_COLUMNS: usize = 256;
const HUD_DRAW_MODE: source::WramByte = source::WramByte {
    name: "published shaft HUD mode",
    offset: 0x07eb,
};

fn compare_hud_backdrop(room: &RoomVideo, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let setup = crate::replay::shaft_entry::observed(record)?.view;
    let display = crate::ppu::registers(&record.ppu);
    if super::cinematic::is_lit(&display) && display.main_screen.contains(Layer::Bg2) {
        compare_lit_backdrop(room, record, setup.room.split, cut)
    } else {
        Ok(())
    }
}

fn hud_rows(split: ViewSplit, cut: u64) -> Result<u16, Outcome> {
    let ViewSplit::HudAbove(ScreenLines(rows)) = split else {
        return Err(data_failure(Some(cut), "shaft HUD backdrop aperture"));
    };
    Ok(rows)
}

fn check_hud_mode(record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let mode = HUD_DRAW_MODE
        .read(&record.wram)
        .map_err(|_| data_failure(Some(cut), "shaft published HUD mode"))?;
    if crate::replay::shaft_entry::is_small_tiled(BgMode(mode)) {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "shaft tiled HUD backdrop"))
    }
}

fn painted_layer(
    room: &RoomVideo,
    display: &game::state::video::Registers,
) -> Result<TiledLayer, Outcome> {
    let video = &room.video;
    let layout = match room.standard_objects() {
        Some(_) => &video.committed,
        None => display,
    };
    TiledLayer::at(layout, BACK_LAYER, video.committed.scroll[BACK_LAYER])
}

fn compare_lit_backdrop(
    room: &RoomVideo,
    record: &FrameRecord,
    split: ViewSplit,
    cut: u64,
) -> Result<(), Outcome> {
    let display = crate::ppu::registers(&record.ppu);
    let rows = hud_rows(split, cut)?;
    check_hud_mode(record, cut)?;
    let back = TiledLayer::from_screen(&display, BACK_LAYER)?;
    let front = display.main_screen.contains(Layer::Bg1);
    let viewport = (1..=usize::from(rows)).flat_map(|y| (0..SCREEN_COLUMNS).map(move |x| [x, y]));
    let colours = room.video.memory.cgram.map(|CgramWord(word)| word);
    let painted = painted_layer(room, &display)?;
    let foreground = TiledLayer::from_screen(&display, FRONT_LAYER)?;
    for point in viewport {
        let foreground_pixel = if front {
            foreground.pixel(point, &record.vram, &record.cgram)?
        } else {
            None
        };
        let expected = visible_backdrop(
            back.pixel(point, &record.vram, &record.cgram)?,
            foreground_pixel,
        );
        let actual_pixel = visible_backdrop(
            painted.pixel(point, room.video.memory.vram.as_slice(), &colours)?,
            foreground_pixel,
        );
        if expected == actual_pixel {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "shaft-entry.hud-backdrop".into(),
            })
        }?;
    }
    Ok(())
}

const fn visible_backdrop(
    back: Option<BackgroundPixel>,
    front: Option<BackgroundPixel>,
) -> Option<render::Colour> {
    match (back, front) {
        (Some(BackgroundPixel { colour, .. }), None)
        | (
            Some(BackgroundPixel {
                priority: BackgroundPriority::Front,
                colour,
            }),
            Some(BackgroundPixel {
                priority: BackgroundPriority::Behind,
                ..
            }),
        ) => Some(colour),
        _ => None,
    }
}

#[cfg(test)]
mod shaft_background_tests;
