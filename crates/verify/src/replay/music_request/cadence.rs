use super::{ACTIVE, HOLD, REMAINING, SetUpload, Window, difference, reply, selection, word};
use crate::replay::{departure::ReceivingCut, played::frame, result::Outcome};
use flow::modes::{Admission, FirstWork, HandOn, Mode, OpeningEvent, WorkOpportunity};
use oracle_record::{Cut, FrameRecord, NmiKind};
use sound::MusicEffects;

fn interrupted(record: &FrameRecord) -> Option<u32> {
    match record.cut {
        Cut::NmiReturn(oracle_record::Nmi {
            kind: NmiKind::Requested,
            ..
        }) => None,
        Cut::NmiReturn(oracle_record::Nmi { interrupted_pc, .. })
        | Cut::NmiStillRunning { interrupted_pc } => Some(interrupted_pc),
        Cut::VblankWithoutNmi => Some(u32::from(record.cpu.k) << 16 | u32::from(record.cpu.pc)),
    }
}

pub(super) fn upload(record: &FrameRecord) -> SetUpload {
    match interrupted(record) {
        Some(0x0080_8024..=0x0080_810f) => SetUpload::InProgress,
        _ => SetUpload::Idle,
    }
}

fn has_effects_underway(record: &FrameRecord) -> bool {
    matches!(
        interrupted(record),
        Some(pc) if (0x0082_8972..0x0082_897e).contains(&pc) || has_effects_return(record)
    )
}

fn has_effects_return(record: &FrameRecord) -> bool {
    let start = usize::from(record.cpu.s).saturating_add(1);
    record
        .wram
        .get(start..0x2000)
        .into_iter()
        .flat_map(|stack| stack.windows(3))
        .any(|site| matches!(site, [0x75 | 0x79 | 0x7d, 0x89, 0x82]))
}

const ARRIVAL: OpeningEvent = OpeningEvent::Admitted(HandOn {
    owner: Mode::Arrival,
    opportunity: WorkOpportunity {
        admission: Admission::FollowingCut,
        first_work: FirstWork::FollowingCut,
    },
    entry: (),
});

fn work(window: Window, records: ReceivingCut<'_>) -> Option<Mode> {
    let interruption = interrupted(records.current);
    match window {
        Window::BootRelease | Window::ExtraTitle => Some(Mode::Title),
        Window::Menu(Mode::Title) => match upload(records.current) {
            SetUpload::InProgress => None,
            SetUpload::Idle => Some(Mode::Title),
        },
        Window::Menu(Mode::FileSelect) => match interruption {
            None => Some(Mode::FileSelect),
            Some(_) => None,
        },
        Window::Menu(Mode::Options) => {
            if !has_effects_underway(records.previous)
                && (interruption.is_none() || has_effects_underway(records.current))
            {
                Some(Mode::Options)
            } else {
                None
            }
        }
        Window::Intro(scenes::intro::CutPermissions::NONE) | Window::Menu(_) | Window::Arrival => {
            None
        }
        Window::Intro(_) => Some(Mode::Intro),
        Window::Flight { .. } => match interruption {
            None => Some(Mode::FlightToCeres),
            Some(_) => None,
        },
    }
}

pub(super) fn compare(
    records: ReceivingCut<'_>,
    window: Window,
    events: &[OpeningEvent],
) -> Result<(), Outcome> {
    match window {
        Window::Arrival => arrival(events, records.cut),
        Window::BootRelease => boot_release(records, events),
        Window::ExtraTitle | Window::Menu(_) | Window::Intro(_) | Window::Flight { .. } => {
            ordered(records, window, events)
        }
    }
}

fn arrival(events: &[OpeningEvent], cut: u64) -> Result<(), Outcome> {
    if events == [ARRIVAL] {
        Ok(())
    } else {
        Err(difference(cut, "music.handoff"))
    }
}

fn boot_release(records: ReceivingCut<'_>, events: &[OpeningEvent]) -> Result<(), Outcome> {
    use OpeningEvent::{Admitted, Work};
    if matches!(
        events,
        [
            Work(Mode::PowerOn),
            Admitted(HandOn {
                owner: Mode::Title,
                ..
            }),
            ..
        ]
    ) {
        ordered(records, Window::BootRelease, events)
    } else {
        Err(difference(records.cut, "music.handoff"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Selects,
    Keeps,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CutMusic {
    Idle,
    Loading,
    Returning,
    Starting(Pick),
}

impl CutMusic {
    fn read(previous: &FrameRecord, current: &FrameRecord) -> Result<Self, Outcome> {
        match (upload(previous), upload(current)) {
            (SetUpload::InProgress, SetUpload::Idle) => Ok(Self::Returning),
            (SetUpload::InProgress, SetUpload::InProgress) => Ok(Self::Loading),
            (SetUpload::Idle, SetUpload::InProgress) => Self::starting(&previous.wram),
            (SetUpload::Idle, SetUpload::Idle) => Self::reseeded(previous, current),
        }
    }

    fn reseeded(previous: &FrameRecord, current: &FrameRecord) -> Result<Self, Outcome> {
        if frame::random(&previous.wram)? == frame::random(&current.wram)? {
            Ok(Self::Idle)
        } else {
            Self::starting(&previous.wram)
        }
    }

    fn starting(before: &[u8]) -> Result<Self, Outcome> {
        match word(before, REMAINING)? {
            1 => Ok(Self::Starting(Pick::Selects)),
            _ => Ok(Self::Starting(Pick::Keeps)),
        }
    }

    const fn effects(self, hold: u16) -> MusicEffects {
        match self {
            Self::Starting(Pick::Selects) | Self::Returning => MusicEffects::Held,
            Self::Idle | Self::Loading | Self::Starting(Pick::Keeps) => effects(hold),
        }
    }
}

#[derive(PartialEq, Eq)]
enum EffectsEntry {
    Entering,
    Elsewhere,
}

impl EffectsEntry {
    fn read(previous: &FrameRecord, current: &FrameRecord) -> Result<Self, Outcome> {
        if has_effects_underway(previous) {
            Ok(Self::Elsewhere)
        } else {
            Self::current(current)
        }
    }

    fn current(current: &FrameRecord) -> Result<Self, Outcome> {
        match interrupted(current) {
            Some(_) => Ok(Self::underway(current)),
            None => Ok(Self::returning(word(
                &current.wram,
                usize::from(current.cpu.s).saturating_add(3),
            )?)),
        }
    }

    fn underway(record: &FrameRecord) -> Self {
        if has_effects_underway(record) {
            Self::Entering
        } else {
            Self::Elsewhere
        }
    }

    const fn returning(address: u16) -> Self {
        match address {
            0x897d => Self::Entering,
            _ => Self::Elsewhere,
        }
    }
}

fn ordered(
    records: ReceivingCut<'_>,
    window: Window,
    events: &[OpeningEvent],
) -> Result<(), Outcome> {
    use OpeningEvent::{Admitted, Effects, Offer, Work};
    let ReceivingCut { previous, cut, .. } = records;
    let music = CutMusic::read(previous, records.current)?;
    let mut observed = events
        .iter()
        .filter(|event| !matches!(event, Work(Mode::PowerOn) | Admitted(_)))
        .collect::<Vec<&OpeningEvent>>()
        .into_iter();
    let initial_hold = word(&previous.wram, HOLD)?;
    let hold = match window {
        Window::ExtraTitle => {
            check_event(observed.next(), Work(Mode::Title), cut, "music.work")?;
            check_event(
                observed.find(|event| !matches!(event, Offer { .. })),
                Effects(effects(initial_hold)),
                cut,
                "music.effects",
            )?;
            initial_hold.saturating_sub(1)
        }
        Window::BootRelease
        | Window::Menu(_)
        | Window::Intro(_)
        | Window::Flight { .. }
        | Window::Arrival => initial_hold,
    };
    let following = Following {
        music,
        effects: music.effects(hold),
        owner: work(window, records),
    };
    check_following(&mut observed, records, following)
}

struct Following {
    music: CutMusic,
    effects: MusicEffects,
    owner: Option<Mode>,
}

fn check_following(
    observed: &mut std::vec::IntoIter<&OpeningEvent>,
    records: ReceivingCut<'_>,
    Following {
        music,
        effects,
        owner,
    }: Following,
) -> Result<(), Outcome> {
    use OpeningEvent::{Effects, Offer, Sample, Work};
    let ReceivingCut {
        previous,
        current,
        cut,
    } = records;
    if let CutMusic::Starting(pick) = music {
        check_service(observed.next(), pick, &previous.wram, cut)?;
    }
    if music == CutMusic::Returning {
        check_return(observed.next(), &current.wram, cut)?;
    }
    if EffectsEntry::read(previous, current)? == EffectsEntry::Entering {
        check_event(observed.next_back(), Effects(effects), cut, "music.effects")?;
    }
    if let Some(mode) = owner {
        check_event(observed.next(), Work(mode), cut, "music.work")?;
    }
    if observed.all(|event| matches!(event, Sample(..) | Offer { .. })) {
        Ok(())
    } else {
        Err(difference(cut, "music.order"))
    }
}

fn check_service(
    observed: Option<&OpeningEvent>,
    pick: Pick,
    before: &[u8],
    cut: u64,
) -> Result<(), Outcome> {
    let selected = match pick {
        Pick::Selects => Some(selection(word(before, ACTIVE)?)?),
        Pick::Keeps => None,
    };
    check_event(
        observed,
        OpeningEvent::Service(selected),
        cut,
        "music.service",
    )
}

fn check_return(observed: Option<&OpeningEvent>, now: &[u8], cut: u64) -> Result<(), Outcome> {
    let set = reply(now)?
        .set
        .ok_or_else(|| difference(cut, "music.return"))?;
    check_event(
        observed,
        OpeningEvent::LoadReturned(set),
        cut,
        "music.return",
    )
}

fn check_event(
    observed: Option<&OpeningEvent>,
    expected: OpeningEvent,
    cut: u64,
    field: &str,
) -> Result<(), Outcome> {
    if observed == Some(&expected) {
        Ok(())
    } else {
        drop(expected);
        Err(difference(cut, field))
    }
}

const fn effects(hold: u16) -> MusicEffects {
    if hold == 0 {
        MusicEffects::Unheld
    } else {
        MusicEffects::Held
    }
}
