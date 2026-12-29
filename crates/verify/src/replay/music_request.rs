mod cadence;
use super::{data_failure, result::Outcome};
use data::assets::music::{set_at, set_number, track_at, track_number};
use sound::{
    ActiveMusicChange, MusicChange, MusicEffectHold, MusicHeard, MusicPasses, MusicPassesLeft,
    MusicQueueSize, MusicReply, MusicRequest, MusicRequestCheckpoint, MusicRequestState,
    MusicSelection, WaitingMusicChange,
};
use std::{ops::Range, sync::Arc};

pub(crate) const READY_IN_SILENCE: MusicReply = MusicReply {
    waiting: sound::MusicWaiting::Ready,
    set: None,
    track: MusicHeard::Silence,
};

const SET_ENTRY: u16 = 0xff00;
const CURRENT_SET: usize = 0x07f3;
const CURRENT_TRACK: usize = 0x07f5;
const START: usize = 0x063b;
const NEXT: usize = 0x0639;
const ACTIVE: usize = 0x063d;
const REMAINING: usize = 0x063f;
const HOLD: usize = 0x0686;
const COMMANDS: usize = 0x0619;
const DELAYS: usize = 0x0629;
const CAPACITY: usize = 8;

fn entry(change: &MusicChange) -> Option<u16> {
    match change {
        MusicChange::Silence => Some(0),
        MusicChange::Set(set) => Some(SET_ENTRY | set_number(set)?),
        MusicChange::Track(track) => data::assets::music::named_track_number(track),
        MusicChange::SelectedTrack(selection) => track_number(selection),
    }
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct QueueCommand(u16);

impl QueueCommand {
    pub(crate) fn requested(request: &MusicRequest) -> Result<Self, Outcome> {
        entry(&request.change)
            .map(Self)
            .ok_or_else(|| data_failure(None, "music offer"))
    }

    pub(crate) fn appended(previous: &[u8], current: &[u8]) -> Result<Vec<Self>, Outcome> {
        appended_slots(previous, current)?
            .map(|slot| QueueEntry::read(current, slot).map(QueueEntry::into_command))
            .collect()
    }

    pub(crate) fn selection(self) -> Result<MusicSelection, Outcome> {
        let Self(command) = self;
        selection(command)
    }

    pub(crate) const fn into_le_bytes(self) -> [u8; 2] {
        let Self(command) = self;
        command.to_le_bytes()
    }
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct QueueEntry {
    pub(crate) command: QueueCommand,
    pub(crate) passes: u16,
}

impl QueueEntry {
    pub(crate) fn requested(request: &MusicRequest) -> Result<Self, Outcome> {
        Ok(Self {
            command: QueueCommand::requested(request)?,
            passes: request.delay.get(),
        })
    }

    pub(crate) fn for_room(request: &MusicRequest) -> Result<Self, Outcome> {
        if request.change == MusicChange::Silence
            && request.admission == sound::MusicAdmission::KeepAtSeven
        {
            Ok(Self {
                command: QueueCommand(0x80),
                passes: request.delay.get(),
            })
        } else {
            Self::requested(request)
        }
    }

    fn read(wram: &[u8], slot: usize) -> Result<Self, Outcome> {
        let at = (slot % CAPACITY).wrapping_mul(2);
        Ok(Self {
            command: QueueCommand(word(wram, COMMANDS.wrapping_add(at))?),
            passes: word(wram, DELAYS.wrapping_add(at))?,
        })
    }

    pub(crate) fn appended(previous: &[u8], current: &[u8]) -> Result<Vec<Self>, Outcome> {
        appended_slots(previous, current)?
            .map(|slot| Self::read(current, slot))
            .collect()
    }

    const fn into_command(self) -> QueueCommand {
        self.command
    }

    pub(crate) const fn stop_passes(&self) -> Option<u16> {
        match self.command {
            QueueCommand(0) => Some(self.passes),
            QueueCommand(_) => None,
        }
    }

    pub(crate) const fn into_le_bytes(self) -> [u8; 4] {
        let [command_low, command_high] = self.command.into_le_bytes();
        let [passes_low, passes_high] = self.passes.to_le_bytes();
        [command_low, command_high, passes_low, passes_high]
    }
}

fn selection(command: u16) -> Result<MusicSelection, Outcome> {
    match command {
        0xff01..=0xffff => set_at(command & 0xff).map(MusicSelection::Set),
        0x80 => Some(MusicSelection::Silence),
        track => track_at(track).map(|heard| match heard {
            MusicHeard::Silence => MusicSelection::Silence,
            MusicHeard::Track(selected) => MusicSelection::Track(selected),
        }),
    }
    .ok_or_else(|| data_failure(None, "music queue command"))
}

fn cursor(wram: &[u8], at: usize) -> Result<usize, Outcome> {
    let bytes = usize::from(word(wram, at)?);
    if !bytes.is_multiple_of(2) || bytes / 2 >= CAPACITY {
        Err(data_failure(None, "music queue cursor"))
    } else {
        Ok(bytes / 2)
    }
}

fn appended_slots(previous: &[u8], current: &[u8]) -> Result<Range<usize>, Outcome> {
    let first = cursor(previous, NEXT)?;
    let last = cursor(current, NEXT)?;
    let end = first.wrapping_add(last.wrapping_sub(first) % CAPACITY);
    Ok(first..end)
}

#[derive(Clone, Copy)]
pub(crate) enum MusicSample {
    Sampled,
    Unread,
}

#[derive(Clone, Copy)]
pub(crate) enum Window {
    BootRelease,
    ExtraTitle,
    Menu(flow::modes::Mode),
    Intro(scenes::intro::CutPermissions),
    Flight { reading: MusicSample },
    Arrival,
}

impl Window {
    const fn sample(self) -> Option<flow::modes::Mode> {
        use flow::modes::Mode;
        match self {
            Self::Intro(scenes::intro::CutPermissions {
                new_work: scenes::intro::Offer::Offered,
                ..
            }) => Some(Mode::Intro),
            Self::Flight {
                reading: MusicSample::Sampled,
            } => Some(Mode::FlightToCeres),
            Self::BootRelease
            | Self::ExtraTitle
            | Self::Menu(_)
            | Self::Intro(_)
            | Self::Flight {
                reading: MusicSample::Unread,
            }
            | Self::Arrival => None,
        }
    }
}

pub(crate) fn compare_opening(
    records: super::departure::ReceivingCut<'_>,
    window: Window,
    report: &flow::modes::OpeningCutReport,
) -> Result<(), Outcome> {
    cadence::compare(records, window, &report.events)?;
    let previous = &records.previous.wram;
    let current = &records.current.wram;
    let cut = records.cut;
    let written = QueueEntry::appended(previous, current)?;
    let opening = report.events.iter().try_fold(
        Opening {
            offered: 0,
            reading: window.sample(),
        },
        |opening, event| opening.read(event, records, &written),
    )?;
    match (written.get(opening.offered), opening.reading) {
        (Some(_), _) => Err(difference(cut, "music.offer")),
        (None, Some(_)) => Err(difference(cut, "music.sample")),
        (None, None) => Ok(()),
    }
}

#[derive(Clone, Copy)]
struct Opening {
    offered: usize,
    reading: Option<flow::modes::Mode>,
}

impl Opening {
    fn read(
        self,
        event: &flow::modes::OpeningEvent,
        records: super::departure::ReceivingCut<'_>,
        written: &[QueueEntry],
    ) -> Result<Self, Outcome> {
        use flow::modes::OpeningEvent;
        match event {
            OpeningEvent::Offer {
                request,
                result: sound::MusicOfferResult::Joined,
            } => self
                .offer(request, written)?
                .ok_or_else(|| difference(records.cut, "music.offer")),
            OpeningEvent::Offer { .. } => Err(difference(records.cut, "music.offer")),
            OpeningEvent::Sample(owner, sample) => {
                let &mode = owner;
                let sampled = self
                    .sampled(mode)
                    .ok_or_else(|| difference(records.cut, "music.sample"))?;
                compare_sample(records, written.len(), sample)?;
                Ok(sampled)
            }
            OpeningEvent::Work(_)
            | OpeningEvent::Service(_)
            | OpeningEvent::LoadReturned(_)
            | OpeningEvent::Effects(_)
            | OpeningEvent::Admitted(_) => Ok(self),
        }
    }

    fn offer(
        self,
        request: &MusicRequest,
        written: &[QueueEntry],
    ) -> Result<Option<Self>, Outcome> {
        Ok(
            if written.get(self.offered) == Some(&QueueEntry::requested(request)?) {
                Some(Self {
                    offered: self.offered.saturating_add(1),
                    reading: self.reading,
                })
            } else {
                None
            },
        )
    }

    fn sampled(self, owner: flow::modes::Mode) -> Option<Self> {
        if self.reading == Some(owner) && self.offered == 0 {
            Some(Self {
                offered: self.offered,
                reading: None,
            })
        } else {
            None
        }
    }
}

fn compare_sample(
    records: super::departure::ReceivingCut<'_>,
    appended: usize,
    sample: &MusicReply,
) -> Result<(), Outcome> {
    let previous = &records.previous.wram;
    let current = &records.current.wram;
    let cut = records.cut;
    let MusicReply { set, track, .. } = reply(current)?;
    let start = cursor(previous, NEXT)?;
    let keep_waiting = |waiting, offset| {
        let entry = QueueEntry::read(current, start.wrapping_add(offset))?;
        Ok(if entry.passes != 0 {
            sound::MusicWaiting::Pending
        } else {
            waiting
        })
    };
    let waiting = (appended..CAPACITY).try_fold(sound::MusicWaiting::Ready, keep_waiting)?;
    let expected = MusicReply {
        waiting,
        set,
        track,
    };
    if sample == &expected {
        Ok(())
    } else {
        Err(difference(cut, "music.sample"))
    }
}

fn difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: field.into(),
    }
}

pub(crate) fn reply(wram: &[u8]) -> Result<MusicReply, Outcome> {
    let set = match word(wram, CURRENT_SET)? {
        0 => None,
        id => Some(set_at(id).ok_or_else(|| data_failure(None, "music set"))?),
    };
    let track =
        track_at(word(wram, CURRENT_TRACK)?).ok_or_else(|| data_failure(None, "music track"))?;
    let delays = wram
        .get(DELAYS..NEXT)
        .ok_or_else(|| data_failure(None, "music delays"))?;
    Ok(MusicReply {
        waiting: if delays.iter().any(|&byte| byte != 0) {
            sound::MusicWaiting::Pending
        } else {
            sound::MusicWaiting::Ready
        },
        set,
        track,
    })
}

pub(crate) fn compare(
    record: &oracle_record::FrameRecord,
    cut: u64,
    actual: &MusicRequestState,
    actual_reply: &MusicReply,
) -> Result<(), Outcome> {
    let expected = recorded(record).map_err(|error| super::result::at(cut, error))?;
    let heard = reply(&record.wram).map_err(|error| super::result::at(cut, error))?;
    let state = actual.checkpoint();
    if heard.waiting != actual_reply.waiting {
        Err(difference(cut, "music.waiting"))
    } else if heard.set != actual_reply.set {
        Err(difference(cut, "music.set"))
    } else if heard.track != actual_reply.track {
        Err(difference(cut, "music.track"))
    } else if expected.active != state.active {
        Err(difference(cut, "music.active"))
    } else if expected.waiting != state.waiting || expected.left_behind != state.left_behind {
        Err(difference(cut, "music.queue"))
    } else if expected.hold != state.hold {
        Err(difference(cut, "music.effect-hold"))
    } else if state != expected {
        Err(difference(cut, "music.state"))
    } else {
        Ok(())
    }
}

pub(crate) fn bank() -> Result<Arc<sound::MusicBank>, Outcome> {
    data::assets::music::bank()
        .map(Arc::new)
        .ok_or_else(|| data_failure(None, "music bank"))
}

pub(crate) fn seed(
    record: &oracle_record::FrameRecord,
    mode: flow::modes::Mode,
) -> Result<flow::modes::OpeningMusicState, Outcome> {
    use flow::modes::{OpeningMusicCheckpoint, OpeningMusicPass, OpeningMusicState};
    let pass = if super::played::platform::is_finished(record) {
        OpeningMusicPass::AwaitingPass
    } else {
        OpeningMusicPass::Open
    };
    let checkpoint = OpeningMusicCheckpoint {
        pass,
        pending_end: None,
        dispatched_file: None,
        music: recorded(record)?,
    };
    OpeningMusicState::admit(checkpoint, mode, bank()?.as_ref())
        .map_err(|_| data_failure(None, "music at seed"))
}

pub(crate) fn recorded(
    record: &oracle_record::FrameRecord,
) -> Result<MusicRequestCheckpoint, Outcome> {
    read_state(&record.wram, cadence::upload(record))
}

enum SetUpload {
    Idle,
    InProgress,
}

fn read_state(wram: &[u8], upload: SetUpload) -> Result<MusicRequestCheckpoint, Outcome> {
    let first = cursor(wram, START)?;
    let next = cursor(wram, NEXT)?;
    let heard = reply(wram)?;
    let active = read_active(wram, upload, &heard)?;
    let playable = if next == first && active.is_some() {
        CAPACITY
    } else {
        next.wrapping_sub(first) % CAPACITY
    };
    let slots = (0..CAPACITY)
        .map(|index| queue_slot(wram, first, index, playable))
        .filter_map(Result::transpose)
        .collect::<Result<Vec<QueueSlot>, Outcome>>()?;
    let behind = slots.iter().filter(|slot| slot.index >= playable).count();
    let waiting = slots
        .into_iter()
        .filter(|slot| slot.index < playable && (slot.index != 0 || active.is_none()))
        .map(|slot| slot.change)
        .collect();
    let hold = u8::try_from(word(wram, HOLD)?).map_err(|_| queue_state_failure())?;
    let checkpoint = MusicRequestCheckpoint {
        active,
        waiting,
        left_behind: u8::try_from(behind)
            .ok()
            .and_then(MusicQueueSize::new)
            .ok_or_else(queue_state_failure)?,
        set: heard.set,
        track: heard.track,
        hold: MusicEffectHold::new(hold).ok_or_else(queue_state_failure)?,
    };
    checkpoint
        .validate_queue()
        .map_err(|_| queue_state_failure())?;
    Ok(checkpoint)
}

struct QueueSlot {
    index: usize,
    change: WaitingMusicChange<MusicSelection>,
}

fn queue_slot(
    wram: &[u8],
    first: usize,
    index: usize,
    playable: usize,
) -> Result<Option<QueueSlot>, Outcome> {
    let QueueEntry { command, passes } = QueueEntry::read(wram, first.wrapping_add(index))?;
    if passes == 0 && index >= playable {
        Ok(None)
    } else {
        let delay = MusicPasses::new(passes).ok_or_else(queue_state_failure)?;
        let change = command.selection()?;
        Ok(Some(QueueSlot {
            index,
            change: WaitingMusicChange { change, delay },
        }))
    }
}

fn read_active(
    wram: &[u8],
    upload: SetUpload,
    heard: &MusicReply,
) -> Result<Option<ActiveMusicChange<MusicSelection>>, Outcome> {
    match (upload, word(wram, REMAINING)?) {
        (SetUpload::Idle, 0) => Ok(None),
        (SetUpload::Idle, remaining) => Ok(Some(ActiveMusicChange::Counting {
            change: selection(word(wram, ACTIVE)?)?,
            remaining: MusicPassesLeft::new(remaining).ok_or_else(queue_state_failure)?,
        })),
        (SetUpload::InProgress, 0) => loading_set(wram, heard),
        (SetUpload::InProgress, _) => Err(queue_state_failure()),
    }
}

fn loading_set(
    wram: &[u8],
    heard: &MusicReply,
) -> Result<Option<ActiveMusicChange<MusicSelection>>, Outcome> {
    if selection(word(wram, ACTIVE)?)?
        == MusicSelection::Set(heard.set.clone().ok_or_else(queue_state_failure)?)
    {
        Ok(Some(ActiveMusicChange::LoadingSet))
    } else {
        Err(queue_state_failure())
    }
}

fn queue_state_failure() -> Outcome {
    data_failure(None, "music queue state")
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    wram.get(at..at.saturating_add(2))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "current music"))
}

#[cfg(test)]
mod tests;
