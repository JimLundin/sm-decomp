use super::{ACTIVE, HOLD, REMAINING, Window, difference, reply, selection, word};
use crate::replay::{departure::ReceivingCut, played::frame, result::Outcome};
use flow::modes::{Admission, FirstWork, HandOn, Mode, OpeningEvent, WorkOpportunity};
use oracle_record::{Cut, FrameRecord, NmiKind};
use sound::MusicEffects;

fn interrupted(record: &FrameRecord) -> Option<u32> {
    match record.cut {
        Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested => None,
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
    let finished = interrupted(records.current).is_none();
    match window {
        Window::BootRelease | Window::ExtraTitle => Some(Mode::Title),
        Window::Menu(Mode::Title) if !uploading(records.current) => Some(Mode::Title),
        Window::Menu(Mode::FileSelect) if finished => Some(Mode::FileSelect),
        Window::Menu(Mode::Options)
            if !effects_underway(records.previous)
                && (finished || effects_underway(records.current)) =>
        {
            Some(Mode::Options)
        }
        Window::Intro(permissions) if permissions != scenes::intro::CutPermissions::NONE => {
            Some(Mode::Intro)
        }
        Window::Flight { .. } if finished => Some(Mode::FlightToCeres),
        Window::Menu(_) | Window::Intro(_) | Window::Flight { .. } | Window::Arrival => None,
    }
}

pub(super) fn compare(
    records: ReceivingCut<'_>,
    window: Window,
    events: &[OpeningEvent],
) -> Result<(), Outcome> {
    use OpeningEvent::{Admitted, Effects, LoadReturned, Service, Work};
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
    let mut observed_events = events
        .iter()
        .filter(|event| !matches!(event, Work(Mode::PowerOn) | Admitted(_)));
    let mut hold = word(before, HOLD)?;
    if matches!(window, Window::ExtraTitle) {
        if !matches!(observed_events.next(), Some(Work(Mode::Title))) {
            return Err(difference(cut, "music.work"));
        }
        while matches!(
            observed_events.clone().next(),
            Some(OpeningEvent::Offer { .. })
        ) {
            let _ = observed_events.next();
        }
        if observed_events.next() != Some(&Effects(effects(hold))) {
            return Err(difference(cut, "music.effects"));
        }
        hold = hold.saturating_sub(1);
    }
    if starts {
        let selected = if selects {
            Some(selection(word(before, ACTIVE)?)?)
        } else {
            None
        };
        if observed_events.next() != Some(&Service(selected)) {
            return Err(difference(cut, "music.service"));
        }
    }
    if returning {
        let set = reply(now)?
            .set
            .ok_or_else(|| difference(cut, "music.return"))?;
        if observed_events.next() != Some(&LoadReturned(set)) {
            return Err(difference(cut, "music.return"));
        }
    }
    let due = !effects_underway(previous)
        && if interrupted(current).is_some() {
            effects_underway(current)
        } else {
            let return_address = usize::from(current.cpu.s).saturating_add(3);
            word(&current.wram, return_address)? == 0x897d
        };
    if due {
        let expected = if selects || returning {
            MusicEffects::Held
        } else {
            effects(hold)
        };
        if observed_events.next_back() != Some(&Effects(expected)) {
            return Err(difference(cut, "music.effects"));
        }
    }
    if let Some(owner) = work(window, records)
        && observed_events.next() != Some(&Work(owner))
    {
        return Err(difference(cut, "music.work"));
    }
    if observed_events
        .any(|event| !matches!(event, OpeningEvent::Sample(..) | OpeningEvent::Offer { .. }))
    {
        return Err(difference(cut, "music.order"));
    }
    Ok(())
}

const fn effects(hold: u16) -> MusicEffects {
    if hold == 0 {
        MusicEffects::Unheld
    } else {
        MusicEffects::Held
    }
}
