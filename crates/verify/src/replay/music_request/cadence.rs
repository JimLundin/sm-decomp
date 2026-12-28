use super::{ACTIVE, HOLD, REMAINING, Window, difference, reply, selection, word};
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

pub(super) fn uploading(record: &FrameRecord) -> bool {
    matches!(interrupted(record), Some(0x0080_8024..=0x0080_810f))
}

fn effects_underway(record: &FrameRecord) -> bool {
    let Some(pc) = interrupted(record) else {
        return false;
    };
    let start = usize::from(record.cpu.s).saturating_add(1);
    let stack = record.wram.get(start..0x2000).unwrap_or_default();
    (0x0082_8972..0x0082_897e).contains(&pc)
        || stack
            .windows(3)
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
        Window::Menu(Mode::Title) => {
            if uploading(records.current) {
                None
            } else {
                Some(Mode::Title)
            }
        }
        Window::Menu(Mode::FileSelect) => match interruption {
            None => Some(Mode::FileSelect),
            Some(_) => None,
        },
        Window::Menu(Mode::Options) => {
            if !effects_underway(records.previous)
                && (interruption.is_none() || effects_underway(records.current))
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
    use OpeningEvent::{Admitted, Effects, LoadReturned, Offer, Sample, Service, Work};
    let ReceivingCut {
        previous,
        current,
        cut,
    } = records;
    if matches!(window, Window::Arrival) {
        return if events == [ARRIVAL] {
            Ok(())
        } else {
            Err(difference(cut, "music.handoff"))
        };
    }
    if matches!(window, Window::BootRelease)
        && !matches!(
            events,
            [
                Work(Mode::PowerOn),
                Admitted(HandOn {
                    owner: Mode::Title,
                    ..
                }),
                ..
            ]
        )
    {
        return Err(difference(cut, "music.handoff"));
    }
    let before = &previous.wram;
    let now = &current.wram;
    let loading = uploading(previous);
    let in_progress = uploading(current);
    let returning = loading && !in_progress;
    let starts = !loading && (in_progress || frame::random(before)? != frame::random(now)?);
    let selects = starts && word(before, REMAINING)? == 1;
    let mut observed = events
        .iter()
        .filter(|event| !matches!(event, Work(Mode::PowerOn) | Admitted(_)));
    let initial_hold = word(before, HOLD)?;
    let hold = if matches!(window, Window::ExtraTitle) {
        check_event(observed.next(), Work(Mode::Title), cut, "music.work")?;
        check_event(
            observed.find(|event| !matches!(event, Offer { .. })),
            Effects(effects(initial_hold)),
            cut,
            "music.effects",
        )?;
        initial_hold.saturating_sub(1)
    } else {
        initial_hold
    };
    if starts {
        let selected = if selects {
            Some(selection(word(before, ACTIVE)?)?)
        } else {
            None
        };
        check_event(observed.next(), Service(selected), cut, "music.service")?;
    }
    if returning {
        let set = reply(now)?
            .set
            .ok_or_else(|| difference(cut, "music.return"))?;
        check_event(observed.next(), LoadReturned(set), cut, "music.return")?;
    }

    if !effects_underway(previous)
        && if interrupted(current).is_some() {
            effects_underway(current)
        } else {
            let return_address = usize::from(current.cpu.s).saturating_add(3);
            word(&current.wram, return_address)? == 0x897d
        }
    {
        let expected = if selects || returning {
            MusicEffects::Held
        } else {
            effects(hold)
        };
        check_event(
            observed.next_back(),
            Effects(expected),
            cut,
            "music.effects",
        )?;
    }
    if let Some(owner) = work(window, records) {
        check_event(observed.next(), Work(owner), cut, "music.work")?;
    }
    if observed.all(|event| matches!(event, Sample(..) | Offer { .. })) {
        Ok(())
    } else {
        Err(difference(cut, "music.order"))
    }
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
