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

#[derive(Clone, Copy)]
enum Checks {
    Standing,
    Scene,
}

fn checks(case: &Case) -> Checks {
    if case.rules.iter().any(|rule| rule == standing::RULE) {
        Checks::Standing
    } else {
        Checks::Scene
    }
}

fn origin(case: &Case, record: &oracle_record::FrameRecord) -> Result<Origin, Outcome> {
    let bad = || data_failure(Some(record.index), "blackout elevator origin");
    if elevator_room(record)? == Room::Elevator {
        Ok(())
    } else {
        Err(bad())
    }?;
    match checks(case) {
        Checks::Standing => match super::played::explosion::shaft::starts(record)? {
            Some(Entry::Ordinary) => Ok(Origin::Standing),
            Some(Entry::Suspended) => Ok(Origin::SuspendedStanding),
            None => Err(bad()),
        },
        Checks::Scene => unlocked_origin(case, record),
    }
}

fn unlocked_origin(case: &Case, record: &oracle_record::FrameRecord) -> Result<Origin, Outcome> {
    let bad = || data_failure(Some(record.index), "blackout elevator origin");
    let expected = if case.checked_expectations(&NAMES)?.has_field(PLATFORM_TILES) {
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
        match (super::played::explosion::shaft::starts(record)?, expected) {
            (Some(Entry::Suspended), Entry::Suspended) => Ok(Origin::Suspended),
            (Some(Entry::Ordinary), Entry::Ordinary) => Ok(Origin::Locked),
            (Some(_) | None, _) => Err(bad()),
        }
    }
}

fn standing_art(
    origin: Origin,
    art: data::assets::samus::body::Standing,
) -> Option<data::assets::samus::body::Standing> {
    if has_standing_body(origin) {
        Some(art)
    } else {
        None
    }
}

const fn has_standing_body(origin: Origin) -> bool {
    matches!(origin, Origin::Standing | Origin::SuspendedStanding)
}

fn admission_failure(frame: u64, why: &game::production::AdmissionFault) -> Outcome {
    data_failure(
        Some(frame),
        &format!("blackout admission {}", crate::replay::failure_text(why)),
    )
}

fn locked_look(
    origin: Origin,
    previous: &oracle_record::FrameRecord,
    clips: &import::samus::clips::Clips,
) -> Result<Option<standing::LockedLook>, Outcome> {
    if origin == Origin::Standing {
        standing::LockedLook::read(previous, clips).map(Some)
    } else {
        Ok(None)
    }
}

pub(crate) fn admit(
    case: &Case,
    operations: &super::index::Operations,
    sources: &Sources,
) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame } = case.start else {
        return Err(data_failure(None, "blackout seed"));
    };
    let mut cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let rom = super::cartridge::open(&sources.rom)?;
    let super::cartridge::ContentWithPlaces { assets, places } =
        super::cartridge::with_places(&rom)?;
    let format = game::exact::save_files::Format(assets.save.clone());
    let previous = record(&mut cache, frame)?;
    let origin = origin(case, &previous)?;
    origin.check(case, operations, frame)?;
    let entry = Entry::from_checkpoint_origin(origin);
    let mut owners = seed::read(&previous, rom.lorom(), &format, entry)?;
    let locked_look = locked_look(origin, &previous, &places.samus_clips)?;
    if has_standing_body(origin) && entry == Entry::Suspended {
        let standing_sources = &places.samus_standing_sources;
        standing::prepare_suspended_art(
            &previous,
            &mut owners.video,
            rom.lorom(),
            standing_sources,
        )?;
    }
    let art = standing_art(origin, assets.standing_samus);
    let content = blackout_content(assets.looks.clock, format, art, &previous)?;
    let production = admit_production(frame, owners, content)?;
    let reader = CutReader {
        cache,
        previous,
        origin,
        first: frame.saturating_add(1),
        locked_look,
        checks: checks(case),
        entry,
        inputs: Vec::new(),
        expected: Vec::new(),
    };
    admitted_case(production, reader, case.end.cut_inclusive, rom.lorom())
}

fn blackout_content(
    figures: data::assets::countdown::Figures,
    format: game::exact::save_files::Format,
    standing: Option<data::assets::samus::body::Standing>,
    previous: &oracle_record::FrameRecord,
) -> Result<game::production::SceneContent, Outcome> {
    Ok(game::production::SceneContent::Blackout(Box::new(
        blackout::Content {
            figures,
            format,
            standing,
            hud: None,
            ordinary: Some(seed::ordinary(previous)?),
            scoped_supplies: Some(seed::supplies(previous)?),
        },
    )))
}

fn admit_production(
    frame: u64,
    seed::StartOwners {
        state,
        video,
        cartridge,
        clock,
    }: seed::StartOwners,
    content: game::production::SceneContent,
) -> Result<Production, Outcome> {
    Production::admit_scene_state(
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
    .map_err(|why| admission_failure(frame, &why))
}

fn admitted_case(
    production: Production,
    reader: CutReader,
    last: u64,
    rom: import::rom::Lorom<'_>,
) -> Result<AdmittedCase, Outcome> {
    let first = reader.first;
    let origin = reader.origin;
    let entry = reader.entry;
    let schedule: Vec<u64> = (first..=last).collect();
    let CutReader {
        inputs, expected, ..
    } = schedule
        .iter()
        .try_fold(reader, |read, &cut| read.admitted(cut, rom))?;
    Ok(AdmittedCase {
        production,
        schedule,
        inputs: InputReader::Blackout(CutTape::new(first, inputs)),
        expected: ExpectedReader::RecordedCuts(CutTape::new(first, expected)),
        actual: if has_standing_body(origin) {
            ActualReader::StandingBody
        } else {
            ActualReader::Blackout(entry)
        },
    })
}

struct CutReader {
    cache: crate::cache::Cache,
    previous: oracle_record::FrameRecord,
    origin: Origin,
    first: u64,
    locked_look: Option<standing::LockedLook>,
    checks: Checks,
    entry: Entry,
    inputs: Vec<blackout::Cut>,
    expected: Vec<ExpectedCut>,
}

impl CutReader {
    fn admitted(mut self, cut: u64, rom: import::rom::Lorom<'_>) -> Result<Self, Outcome> {
        let previous = std::mem::replace(&mut self.previous, record(&mut self.cache, cut)?);
        let current = &self.previous;
        let worked = work(&previous, current, self.elevator(cut))?;
        self.inputs.push(blackout::Cut {
            standing: match (&self.locked_look, worked.work) {
                (Some(look), blackout::Work::Fresh(_)) => Some(look.drawing(&previous)?),
                _ => worked.standing,
            },
            ..worked
        });
        self.expected.push(match self.checks {
            Checks::Standing => standing::expected(current, rom)?,
            Checks::Scene => observe::expected(&previous, current, self.entry)?,
        });
        Ok(self)
    }

    fn elevator(&self, cut: u64) -> Elevator {
        if self.origin == Origin::Reach && cut == self.first {
            Elevator::Reached
        } else {
            Elevator::Continuing
        }
    }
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

pub(crate) fn is_final_overrun(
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
        Cut::NmiReturn(prior) => match (prior.interrupted_pc, nmi.kind) {
            (FINAL_ROOM_WAIT, _) => blackout::Work::VerticalEnded,
            (0x0081_8066, NmiKind::Requested) => blackout::Work::SaveCompleted,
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
            blackout::PassagePublication::Publishes
        } else {
            blackout::PassagePublication::Held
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

fn packed_decimal(n: u8) -> u32 {
    u32::from(n >> 4)
        .saturating_mul(10)
        .saturating_add(u32::from(n & 15))
}

fn digits(r: &[u8]) -> Result<u32, Outcome> {
    let decimal = |at| {
        r.get(at)
            .copied()
            .map(packed_decimal)
            .ok_or_else(|| data_failure(None, "timer digits"))
    };
    Ok(decimal(0x947)?
        .saturating_mul(6000)
        .saturating_add(decimal(0x946)?.saturating_mul(100))
        .saturating_add(decimal(0x945)?))
}

#[cfg(test)]
mod owned_standing;
