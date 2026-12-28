pub(crate) mod hud;
pub(crate) mod observe;
pub(crate) mod seed;
pub(crate) mod standing;
use super::borrowed::escape::Origin;
use super::index::{Case, Start};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader, record,
};
use super::{Sources, data_failure, production_failure, read_le_word, result::Outcome};
use game::production::{self, Production, blackout};
#[cfg(test)]
use import::rom::Rom;
pub(crate) use observe::actual;
use oracle_record::{Cut, NmiKind};

pub(crate) const PLATFORM_TILES: &str = "blackout.platform-tiles";
pub(crate) const NAMES: [&str; 18] = [
    "blackout.scene",
    "blackout.room",
    "blackout.frozen-clock",
    "blackout.timer-drawing",
    "blackout.timer-colours",
    "blackout.battery",
    "blackout.requests",
    "blackout.sprite-view",
    "blackout.standing",
    "blackout.overlay",
    "blackout.room-sprite-colours",
    "blackout.backdrop",
    PLATFORM_TILES,
    "blackout.platform-pending",
    "blackout.hud-grid",
    "blackout.hud-transfer",
    "blackout.beacon",
    "blackout.prepared-room-sprites",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    Ordinary,
    Suspended,
}

impl Entry {
    const fn from_checkpoint_origin(origin: Origin) -> Self {
        match origin {
            Origin::Suspended | Origin::SuspendedStanding => Self::Suspended,
            Origin::Standing | Origin::Reach | Origin::Locked => Self::Ordinary,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Elevator {
    Reached,
    Continuing,
}

fn has_standing_rule(case: &Case) -> bool {
    case.rules.iter().any(|rule| rule == standing::RULE)
}

fn origin(case: &Case, record: &oracle_record::FrameRecord) -> Result<Origin, Outcome> {
    let bad = || data_failure(Some(record.index), "blackout elevator origin");
    if elevator_room(record)? == Room::Elevator {
        Ok(())
    } else {
        Err(bad())
    }?;
    if has_standing_rule(case) {
        match super::played::explosion::shaft_starts(record)? {
            Some(Entry::Ordinary) => Ok(Origin::Standing),
            Some(Entry::Suspended) => Ok(Origin::SuspendedStanding),
            None => Err(bad()),
        }
    } else {
        unlocked_origin(case, record)
    }
}

fn unlocked_origin(case: &Case, record: &oracle_record::FrameRecord) -> Result<Origin, Outcome> {
    let bad = || data_failure(Some(record.index), "blackout elevator origin");
    let expected = if case.checked_expectations(&NAMES)?.declares(PLATFORM_TILES) {
        Entry::Suspended
    } else {
        Entry::Ordinary
    };
    if word(&record.wram, 0x998)? == 8
        && word(&record.wram, 0x93f)? & 0x8000 != 0
        && matches!(record.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested)
        && expected == Entry::Ordinary
    {
        Ok(Origin::Reach)
    } else {
        match (super::played::explosion::shaft_starts(record)?, expected) {
            (Some(Entry::Suspended), Entry::Suspended) => Ok(Origin::Suspended),
            (Some(Entry::Ordinary), Entry::Ordinary) => Ok(Origin::Locked),
            (Some(_) | None, _) => Err(bad()),
        }
    }
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame } = case.start else {
        return Err(data_failure(None, "blackout seed"));
    };
    let mut cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let rom = super::cartridge::open(&sources.rom)?;
    let super::cartridge::ContentWithPlaces { assets, places } =
        super::cartridge::with_places(&rom)?;
    let format = game::exact::save_files::Format(assets.save.clone());
    let mut previous = record(&mut cache, frame)?;
    let origin = origin(case, &previous)?;
    let body = matches!(origin, Origin::Standing | Origin::SuspendedStanding);
    origin.check(case, frame)?;
    let entry = Entry::from_checkpoint_origin(origin);
    let seed::StartOwners {
        state,
        mut video,
        cartridge,
        clock,
    } = seed::read(&previous, rom.lorom(), &format, entry)?;
    let locked_look = if origin == Origin::Standing {
        Some(standing::LockedLook::read(&previous, &places.samus_clips)?)
    } else {
        None
    };
    let art = if body {
        standing::prepare_art(
            &previous,
            &mut video,
            (rom.lorom(), &places.samus_standing_sources),
            entry,
        )?;
        Some(assets.standing_samus)
    } else {
        None
    };
    let content = game::production::SceneContent::Blackout(Box::new(blackout::Content {
        figures: assets.looks.clock,
        format,
        standing: art,
        hud: None,
        ordinary: Some(seed::ordinary(&previous)?),
        scoped_supplies: Some(seed::supplies(&previous)?),
    }));
    let production = Production::admit_scene_state(
        game::State {
            mode: Some(game::ModeState::Blackout(Box::new(state))),
            video: Some(video.into()),
            cartridge: Some(cartridge),
            frame_clock: Some(clock),
            ..game::State::default()
        },
        content,
        game::production::Rules::default(),
    )
    .map_err(|why| {
        data_failure(
            Some(frame),
            &format!("blackout admission {}", crate::replay::failure_text(&why)),
        )
    })?;
    let schedule: Vec<u64> = (frame.saturating_add(1)..=case.end.cut_inclusive).collect();
    let mut inputs = Vec::new();
    let mut expected = Vec::new();
    for &cut in &schedule {
        let current = record(&mut cache, cut)?;
        let input = work(
            &previous,
            &current,
            if origin == Origin::Reach && cut == frame.saturating_add(1) {
                Elevator::Reached
            } else {
                Elevator::Continuing
            },
        )?;
        inputs.push(blackout::Cut {
            standing: match (&locked_look, input.work) {
                (Some(look), blackout::Work::Fresh(_)) => Some(look.drawing(&previous)?),
                _ => input.standing,
            },
            ..input
        });
        expected.push(if has_standing_rule(case) {
            standing::expected(&current, rom.lorom())?
        } else {
            observe::expected(&previous, &current, entry)?
        });
        previous = current;
    }
    let first = frame.saturating_add(1);
    Ok(AdmittedCase {
        production,
        schedule,
        inputs: InputReader::Blackout(CutTape::new(first, inputs)),
        expected: ExpectedReader::RecordedCuts(CutTape::new(first, expected)),
        actual: if body {
            ActualReader::StandingBody
        } else {
            ActualReader::Blackout(entry)
        },
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Room {
    Elevator,
    Elsewhere,
}

pub(crate) fn elevator_room(record: &oracle_record::FrameRecord) -> Result<Room, Outcome> {
    let room = data::room::RoomKey::from_room_pointer(word(&record.wram, 0x079b)?);
    if import::world::id(room) == Some(data::assets::world::rooms::CERES_ELEVATOR_ROOM) {
        Ok(Room::Elevator)
    } else {
        Ok(Room::Elsewhere)
    }
}

const FINAL_ROOM_WAIT: u32 = 0x0080_82ce;

pub(crate) fn final_room_overrun(
    previous: &oracle_record::FrameRecord,
    current: &oracle_record::FrameRecord,
) -> bool {
    matches!(previous.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested)
        && matches!(current.cut, Cut::NmiReturn(nmi)
            if nmi.kind == NmiKind::Overrun && nmi.interrupted_pc == FINAL_ROOM_WAIT)
}

pub(crate) fn work(
    previous: &oracle_record::FrameRecord,
    current: &oracle_record::FrameRecord,
    elevator: Elevator,
) -> Result<blackout::Cut, Outcome> {
    let Cut::NmiReturn(nmi) = current.cut else {
        return Err(data_failure(Some(current.index), "blackout NMI"));
    };
    let work = match previous.cut {
        Cut::NmiReturn(prior) => match prior.interrupted_pc {
            FINAL_ROOM_WAIT => blackout::Work::VerticalEnded,
            0x0081_8066 if nmi.kind == NmiKind::Requested => blackout::Work::SaveCompleted,
            _ => {
                if prior.kind == NmiKind::Requested {
                    blackout::Work::Fresh(match elevator {
                        Elevator::Reached => blackout::ElevatorArrival::Reached,
                        Elevator::Continuing => blackout::ElevatorArrival::Continuing,
                    })
                } else {
                    blackout::Work::Interrupted
                }
            }
        },
        Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => blackout::Work::Interrupted,
    };
    Ok(blackout::Cut {
        work,
        publication: if nmi.kind == NmiKind::Requested {
            blackout::Publication::Publishes
        } else {
            blackout::Publication::Held
        },
        standing: None,
    })
}

fn byte(r: &[u8], at: usize) -> Result<u8, Outcome> {
    r.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "blackout record byte"))
}
pub(crate) fn word(r: &[u8], at: usize) -> Result<u16, Outcome> {
    read_le_word(r, at).ok_or_else(|| data_failure(None, "blackout record word"))
}

fn digits(r: &[u8]) -> Result<u32, Outcome> {
    let decimal = |at| {
        r.get(at)
            .copied()
            .map(|n| {
                u32::from(n >> 4)
                    .saturating_mul(10)
                    .saturating_add(u32::from(n & 15))
            })
            .ok_or_else(|| data_failure(None, "timer digits"))
    };
    Ok(decimal(0x947)?
        .saturating_mul(6000)
        .saturating_add(decimal(0x946)?.saturating_mul(100))
        .saturating_add(decimal(0x945)?))
}

#[cfg(test)]
mod owned_standing;
