pub(crate) mod hud;
pub(crate) mod observe;
pub(crate) mod seed;
pub(crate) mod standing;
use super::borrowed::escape::Origin;
use super::index::{Case, Start};
use super::readers::{
    ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, Tape, record,
};
use super::{Sources, data_failure, production_failure, result::Outcome};
use game::production::{self, Production, ProductionOutputs, blackout};
#[cfg(test)]
use import::rom::Rom;
pub(crate) use observe::actual;
use oracle_record::{Cut, NmiKind};

pub(crate) const MEMORY: &str = "blackout.memory";
pub(crate) const NAMES: [&str; 6] = [
    "blackout.scene",
    "blackout.room",
    "blackout.timer-drawing",
    "blackout.battery",
    "blackout.requests",
    MEMORY,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    Ordinary,
    Suspended,
}

impl From<bool> for Entry {
    fn from(suspended: bool) -> Self {
        if suspended {
            Self::Suspended
        } else {
            Self::Ordinary
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Elevator {
    Reached,
    Continuing,
}

fn standing_body(case: &Case) -> bool {
    case.rules.iter().any(|rule| rule == standing::RULE)
}

impl Tape<blackout::Cut> {
    pub(crate) fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        production
            .advance(game::production::SceneFrame::Blackout(*self.at(cut)?).into())
            .map_err(|why| production_failure(cut, why))
    }
}

fn origin(case: &Case, record: &oracle_record::FrameRecord) -> Result<Origin, Outcome> {
    let bad = || data_failure(Some(record.index), "blackout elevator origin");
    if !elevator_room(record)? {
        return Err(bad());
    }
    let memory = !standing_body(case) && case.declares(&NAMES, MEMORY)?;
    if word(&record.wram, 0x998)? == 8
        && word(&record.wram, 0x93f)? & 0x8000 != 0
        && matches!(record.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested)
        && !standing_body(case)
        && !memory
    {
        return Ok(Origin::Reach);
    }
    let late = super::played::explosion::shaft_interrupted(record)?;
    if !super::played::explosion::shaft_starts(record)? || (!standing_body(case) && memory != late)
    {
        return Err(bad());
    }
    Ok(match (standing_body(case), late) {
        (true, true) => Origin::SuspendedStanding,
        (true, false) => Origin::Standing,
        (false, true) => Origin::Suspended,
        (false, false) => Origin::Locked,
    })
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame } = case.start else {
        return Err(data_failure(None, "blackout seed"));
    };
    let mut cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let rom = super::cartridge::open(&sources.rom)?;
    let (assets, places) = super::cartridge::with_places(&rom)?;
    let format = game::exact::save_files::Format(assets.save.clone());
    let figures = assets.looks.clock.clone();
    let mut previous = record(&mut cache, frame)?;
    let body = standing_body(case);
    let origin = origin(case, &previous)?;
    origin.check(case, frame)?;
    let entry = Entry::from(matches!(
        origin,
        Origin::Suspended | Origin::SuspendedStanding
    ));
    let (state, mut video, cartridge, clock) = seed::read(&previous, rom.lorom(), &format, entry)?;
    let locked_look = if body && entry == Entry::Ordinary {
        Some(standing::LockedLook::read(&previous, &places.samus_clips)?)
    } else {
        None
    };
    let art = if body {
        standing::prepare_art(&previous, &mut video, rom.lorom(), entry)?;
        Some(assets.standing_samus)
    } else {
        None
    };
    let content = game::production::SceneContent::Blackout(Box::new(blackout::Content {
        figures,
        format,
        graphics: data::dma::Graphics::default(),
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
    let schedule: Vec<_> = (frame.saturating_add(1)..=case.end.cut_inclusive).collect();
    let mut inputs = Vec::new();
    let mut expected = Vec::new();
    for &cut in &schedule {
        let current = record(&mut cache, cut)?;
        let mut input = work(
            &previous,
            &current,
            if origin == Origin::Reach && cut == frame.saturating_add(1) {
                Elevator::Reached
            } else {
                Elevator::Continuing
            },
        )?;
        if matches!(input.work, blackout::Work::Fresh(_))
            && let Some(look) = &locked_look
        {
            input.standing = Some(look.drawing(&previous)?);
        }
        inputs.push(input);
        expected.push(if body {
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
        inputs: InputReader::Blackout(Tape::new(first, inputs)),
        expected: ExpectedReader::Blackout(Tape::new(first, expected)),
        actual: if body {
            ActualReader::StandingBody
        } else {
            ActualReader::Blackout(entry)
        },
    })
}

pub(crate) fn elevator_room(record: &oracle_record::FrameRecord) -> Result<bool, Outcome> {
    let room = data::room::RoomKey::from_room_pointer(word(&record.wram, 0x079b)?);
    Ok(import::world::id(room) == Some(data::assets::world::rooms::CERES_ELEVATOR_ROOM))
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
            _ if prior.kind == NmiKind::Requested => blackout::Work::Fresh(match elevator {
                Elevator::Reached => blackout::ElevatorArrival::Reached,
                Elevator::Continuing => blackout::ElevatorArrival::Continuing,
            }),
            _ => blackout::Work::Interrupted,
        },
        Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => blackout::Work::Interrupted,
    };
    Ok(blackout::Cut {
        work,
        publication: if nmi.kind == NmiKind::Requested {
            blackout::Publication::Requested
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
    r.get(at..)
        .and_then(<[_]>::first_chunk::<2>)
        .map(|b| u16::from_le_bytes(*b))
        .ok_or_else(|| data_failure(None, "blackout record word"))
}

fn digits(r: &[u8]) -> Result<u32, Outcome> {
    let decimal = |at| {
        r.get(at)
            .copied()
            .map(|n: u8| {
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
