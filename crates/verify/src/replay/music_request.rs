mod cadence;
use super::{data_failure, result::Outcome};
use data::assets::music::{set_at, set_number, track_at, track_number};
use sound::{
    ActiveMusicChange, MusicChange, MusicEffectHold, MusicHeard, MusicPasses, MusicPassesLeft,
    MusicQueueSize, MusicReply, MusicRequest, MusicRequestCheckpoint, MusicRequestState,
    MusicSelection, WaitingMusicChange,
};
use std::sync::Arc;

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

pub(crate) fn entry(change: &MusicChange) -> Option<u16> {
    match change {
        MusicChange::Silence => Some(0),
        MusicChange::Set(set) => Some(SET_ENTRY | set_number(set)?),
        MusicChange::Track(track) => data::assets::music::named_track_number(track),
        MusicChange::SelectedTrack(selection) => track_number(selection),
    }
}

pub(crate) fn words(request: &MusicRequest) -> Result<[u16; 2], Outcome> {
    let command = entry(&request.change).ok_or_else(|| data_failure(None, "music offer"))?;
    Ok([command, request.delay.get()])
}

pub(super) fn selection(command: u16) -> Result<MusicSelection, Outcome> {
    match command {
        0xff01..=0xffff => set_at(command & 0xff).map(MusicSelection::Set),
        0x80 => Some(MusicSelection::Silence),
        track => track_at(track).map(|heard| match heard {
            MusicHeard::Silence => MusicSelection::Silence,
            MusicHeard::Track(track) => MusicSelection::Track(track),
        }),
    }
    .ok_or_else(|| data_failure(None, "music queue command"))
}

fn cursor(wram: &[u8], at: usize) -> Result<usize, Outcome> {
    let bytes = usize::from(word(wram, at)?);
    if !bytes.is_multiple_of(2) || bytes / 2 >= CAPACITY {
        return Err(data_failure(None, "music queue cursor"));
    }
    Ok(bytes / 2)
}

fn queued(wram: &[u8], slot: usize) -> Result<[u16; 2], Outcome> {
    let at = (slot % CAPACITY).wrapping_mul(2);
    Ok([
        word(wram, COMMANDS.wrapping_add(at))?,
        word(wram, DELAYS.wrapping_add(at))?,
    ])
}

pub(crate) fn queued_since(previous: &[u8], current: &[u8]) -> Result<Vec<[u16; 2]>, Outcome> {
    let first = cursor(previous, NEXT)?;
    let last = cursor(current, NEXT)?;
    (0..last.wrapping_sub(first) % CAPACITY)
        .map(|distance| queued(current, first.wrapping_add(distance)))
        .collect()
}

pub(crate) fn room_words(request: &MusicRequest) -> Result<[u16; 2], Outcome> {
    if request.change == MusicChange::Silence
        && request.admission == sound::MusicAdmission::KeepAtSeven
    {
        return Ok([0x80, request.delay.get()]);
    }
    words(request)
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
            Self::Intro(permissions) if permissions.new_work.offered() => Some(Mode::Intro),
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
    use flow::modes::OpeningEvent;
    cadence::compare(records, window, &report.events)?;
    let previous = &records.previous.wram;
    let current = &records.current.wram;
    let cut = records.cut;
    let written = queued_since(previous, current)?;
    let mut offers = written.iter();
    let mut reading = window.sample();
    for event in &report.events {
        if let OpeningEvent::Offer { request, result } = event
            && (*result != sound::MusicOfferResult::Joined
                || offers.next() != Some(&words(request)?))
        {
            return Err(difference(cut, "music.offer"));
        }
        let OpeningEvent::Sample(owner, sample) = event else {
            continue;
        };
        if reading.take() != Some(*owner) || offers.len() != written.len() {
            return Err(difference(cut, "music.sample"));
        }
        compare_sample(previous, current, written.len(), (cut, sample))?;
    }
    if offers.next().is_some() {
        return Err(difference(cut, "music.offer"));
    }
    if reading.is_some() {
        return Err(difference(cut, "music.sample"));
    }
    Ok(())
}

fn compare_sample(
    previous: &[u8],
    current: &[u8],
    appended: usize,
    (cut, sample): (u64, &MusicReply),
) -> Result<(), Outcome> {
    let mut expected = reply(current)?;
    let start = cursor(previous, NEXT)?;
    expected.waiting = sound::MusicWaiting::Ready;
    for offset in appended..CAPACITY {
        if queued(current, start.wrapping_add(offset))?[1] != 0 {
            expected.waiting = sound::MusicWaiting::Pending;
        }
    }
    if sample != &expected {
        return Err(difference(cut, "music.sample"));
    }
    Ok(())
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
    let field = if heard.waiting != actual_reply.waiting {
        "music.waiting"
    } else if heard.set != actual_reply.set {
        "music.set"
    } else if heard.track != actual_reply.track {
        "music.track"
    } else if expected.active != state.active {
        "music.active"
    } else if expected.waiting != state.waiting || expected.left_behind != state.left_behind {
        "music.queue"
    } else if expected.hold != state.hold {
        "music.effect-hold"
    } else if state != expected {
        "music.state"
    } else {
        return Ok(());
    };
    Err(difference(cut, field))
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
    let pass = if super::played::platform::finished(record) {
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
    let upload = if cadence::uploading(record) {
        SetUpload::InProgress
    } else {
        SetUpload::Idle
    };
    read_state(&record.wram, upload)
}

enum SetUpload {
    Idle,
    InProgress,
}

fn read_state(wram: &[u8], upload: SetUpload) -> Result<MusicRequestCheckpoint, Outcome> {
    let bad = || data_failure(None, "music queue state");
    let first = cursor(wram, START)?;
    let next = cursor(wram, NEXT)?;
    let heard = reply(wram)?;
    let active = match (upload, word(wram, REMAINING)?) {
        (SetUpload::Idle, 0) => None,
        (SetUpload::Idle, remaining) => Some(ActiveMusicChange::Counting {
            change: selection(word(wram, ACTIVE)?)?,
            remaining: MusicPassesLeft::new(remaining).ok_or_else(bad)?,
        }),
        (SetUpload::InProgress, 0)
            if selection(word(wram, ACTIVE)?)?
                == MusicSelection::Set(heard.set.clone().ok_or_else(bad)?) =>
        {
            Some(ActiveMusicChange::LoadingSet)
        }
        (SetUpload::InProgress, _) => return Err(bad()),
    };
    let playable = if next == first && active.is_some() {
        CAPACITY
    } else {
        next.wrapping_sub(first) % CAPACITY
    };
    let mut waiting = std::collections::VecDeque::new();
    let mut behind = 0_u8;
    for index in 0..CAPACITY {
        let [command, passes] = queued(wram, first.wrapping_add(index))?;
        if passes == 0 && index >= playable {
            continue;
        }
        let delay = MusicPasses::new(passes).ok_or_else(bad)?;
        let change = selection(command)?;
        if index >= playable {
            behind = behind.wrapping_add(1);
        } else if index != 0 || active.is_none() {
            waiting.push_back(WaitingMusicChange { change, delay });
        }
    }
    let hold = u8::try_from(word(wram, HOLD)?).map_err(|_| bad())?;
    let checkpoint = MusicRequestCheckpoint {
        active,
        waiting,
        left_behind: MusicQueueSize::new(behind).ok_or_else(bad)?,
        set: heard.set,
        track: heard.track,
        hold: MusicEffectHold::new(hold).ok_or_else(bad)?,
    };
    checkpoint.validate_queue().map_err(|_| bad())?;
    Ok(checkpoint)
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    wram.get(at..at.saturating_add(2))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "current music"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sound::{MusicSet, MusicTrack, MusicTrackSelection};

    fn restore(wram: &[u8], upload: SetUpload) -> MusicRequestState {
        bank()
            .unwrap()
            .restore(read_state(wram, upload).unwrap())
            .unwrap()
    }

    #[test]
    fn the_bank_reads_back_the_numbers_it_writes() {
        let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x07, 0]);
        let reply = super::reply(&wram).unwrap();
        assert!(!reply.waiting.is_waiting());
        assert_eq!(reply.set, Some(MusicSet::CERES));
        assert_eq!(reply.track, track_at(7).unwrap());
        assert_eq!(
            super::entry(&MusicChange::Track(MusicTrack::ESCAPE)),
            Some(0x0007)
        );
        assert_eq!(
            super::entry(&MusicChange::Set(MusicSet::CERES)),
            Some(0xff2d)
        );
        assert_eq!(super::entry(&MusicChange::Silence), Some(0));
    }

    #[test]
    fn a_shared_track_is_named_in_any_set() {
        let mut wram = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        wram.splice(0x07f3..0x07f7, [0x2d, 0, 0x03, 0]);
        let reply = super::reply(&wram).unwrap();
        assert_eq!(
            reply.track,
            MusicHeard::Track(MusicTrackSelection::Shared(MusicTrack::new(
                std::borrow::Cow::Borrowed("elevator")
            )))
        );
        wram.splice(0x07f5..0x07f7, [0x08, 0]);
        let reply = super::reply(&wram).unwrap();
        assert_eq!(reply.track, track_at(8).unwrap());
    }

    #[test]
    fn queued_room_changes_keep_write_order_across_the_ring() {
        let mut previous = Vec::from_iter(std::iter::repeat_n(0_u8, 0x0800));
        previous[0x0639] = 14;
        let mut current = previous.clone();
        current[0x0639] = 6;
        current[0x0627..0x0629].copy_from_slice(&0_u16.to_le_bytes());
        current[0x0619..0x061b].copy_from_slice(&0xff2d_u16.to_le_bytes());
        current[0x061b..0x061d].copy_from_slice(&0x0007_u16.to_le_bytes());
        current[0x061d..0x061f].copy_from_slice(&0x0080_u16.to_le_bytes());
        assert_eq!(
            queued_since(&previous, &current).unwrap(),
            [[0, 0], [0xff2d, 0], [7, 0], [0x80, 0]]
        );
        assert_eq!(
            queued_since(&current, &current).unwrap(),
            Vec::<[u16; 2]>::new()
        );
        let mut request = MusicRequest::stop();
        assert_eq!(room_words(&request).unwrap(), [0, 8]);
        request.admission = sound::MusicAdmission::KeepAtSeven;
        assert_eq!(room_words(&request).unwrap(), [0x80, 8]);
    }

    #[test]
    fn invented_names_and_room_silence_are_invalid_active_choices() {
        let mut wram = vec![0; 0x800];
        wram[CURRENT_TRACK] = 0x80;
        assert!(reply(&wram).is_err());
        wram[CURRENT_TRACK] = 9;
        wram[CURRENT_SET] = 0x2e;
        assert!(reply(&wram).is_err());
        wram[CURRENT_SET] = 0x2d;
        assert_eq!(reply(&wram).unwrap().track, track_at(9).unwrap());
        assert!(
            words(&MusicRequest::usual(MusicChange::Track(MusicTrack::new(
                "invented".into()
            ))))
            .is_err()
        );
    }

    #[test]
    fn a_saved_countdown_keeps_the_active_command_and_waiting_order() {
        let mut wram = vec![0; 0x800];
        wram[START] = 14;
        wram[NEXT] = 2;
        wram[ACTIVE] = 7;
        wram[REMAINING] = 3;
        wram[COMMANDS + 14] = 7;
        wram[DELAYS + 14] = 8;
        wram[DELAYS] = 14;
        wram[COMMANDS] = 5;
        wram[HOLD] = 4;
        let mut state = restore(&wram, SetUpload::Idle);
        assert!(state.reply().waiting.is_waiting());
        assert_eq!(state.checkpoint().hold.get(), 4);
        assert_eq!(state.checkpoint().waiting.len(), 1);
        for _ in 0..3 {
            state.service();
        }
        assert_eq!(state.reply().track, track_at(7).unwrap());
        for _ in 0..14 {
            state.service();
        }
        assert_eq!(state.reply().track, track_at(5).unwrap());
        assert!(!state.reply().waiting.is_waiting());
        for (offset, value) in [
            (START, 1),
            (NEXT, 16),
            (DELAYS, 7),
            (DELAYS + 14, 0),
            (HOLD, 9),
        ] {
            let mut bad = wram.clone();
            bad[offset] = value;
            assert!(read_state(&bad, SetUpload::Idle).is_err());
        }
        assert!(read_state(&wram, SetUpload::InProgress).is_err());
    }

    #[test]
    fn a_pending_set_load_is_distinct_from_a_queued_set() {
        let mut wram = vec![0; 0x800];
        wram[NEXT] = 2;
        wram[CURRENT_SET] = 0x2d;
        wram[COMMANDS..COMMANDS + 2].copy_from_slice(&0xff2d_u16.to_le_bytes());
        wram[ACTIVE..ACTIVE + 2].copy_from_slice(&0xff2d_u16.to_le_bytes());
        wram[DELAYS] = 8;
        assert_eq!(
            restore(&wram, SetUpload::InProgress).set_loading(),
            Some(&MusicSet::CERES)
        );
        assert_eq!(restore(&wram, SetUpload::Idle).set_loading(), None);
        wram[NEXT] = 0;
        let stranded = restore(&wram, SetUpload::Idle);
        assert_eq!(stranded.checkpoint().left_behind.get(), 1);
        assert!(stranded.reply().waiting.is_waiting());
        assert!(read_state(&wram, SetUpload::InProgress).is_err());
    }
}
