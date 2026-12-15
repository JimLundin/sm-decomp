use super::word;
use crate::replay::compare::Observation;
use crate::replay::{data_failure, result::Outcome};
use crate::source;
use game::production::played::{self, front_end::ModeKind};
use oracle_record::{Cut, FrameRecord};
use render::light::{FadeCount, Level, ScreenLight};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};

const FADE_COUNTER: source::WramWord = source::WramWord {
    name: "SCREEN_FADE_COUNTER",
    offset: 0x0725,
};
const PREPARING: u16 = 0x1F;
const FADING_IN: u16 = 0x07;
const PLAYING: core::ops::RangeInclusive<u16> = 0x08..=0x0B;
const LOCKED: u16 = 0x20;
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0F;

pub(crate) fn handoff(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<ModeKind>, Outcome> {
    let before = word(&previous.wram, source::GAME_STATE)?;
    let after = word(&current.wram, source::GAME_STATE)?;
    Ok(match (before, after) {
        (FADING_IN, after) if PLAYING.contains(&after) => Some(ModeKind::Rooms),
        (before, LOCKED) if before != LOCKED => Some(ModeKind::Blackout),
        _ => None,
    })
}

fn stage(wram: &[u8]) -> Result<ArrivalStage, Outcome> {
    match word(wram, source::GAME_STATE)? {
        PREPARING => Ok(ArrivalStage::Preparing),
        FADING_IN => Ok(ArrivalStage::FadingIn),
        state if PLAYING.contains(&state) => Ok(ArrivalStage::Playing),
        _ => Err(Outcome::Unsupported {
            cut: None,
            dependency: "played game state outside the arrival and play".into(),
        }),
    }
}

fn brightness(wram: &[u8]) -> Result<ScreenLight, Outcome> {
    let bad = || data_failure(None, "played brightness");
    let mirror = source::REG_INIDISP.read(wram).map_err(|_| bad())?;
    let level = Level::new(mirror & LEVEL).ok_or_else(bad)?;
    Ok(if mirror & BLANK == 0 {
        ScreenLight::Lit(level)
    } else {
        ScreenLight::Blank(level)
    })
}

const HUD_FIRST_CELL: source::WramWord = source::WramWord {
    name: "HUD_TILEMAP",
    offset: 0xc608,
};

fn status_bar_up(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(word(wram, HUD_FIRST_CELL)? != 0)
}

fn arrival(wram: &[u8]) -> Result<ArrivalState, Outcome> {
    Ok(ArrivalState {
        stage: stage(wram)?,
        brightness: brightness(wram)?,
        count: FadeCount::new(word(wram, FADE_COUNTER)?)
            .ok_or_else(|| data_failure(None, "played fade count"))?,
        status_bar: if status_bar_up(wram)? {
            StatusBarWait::Up
        } else {
            StatusBarWait::NotBegun
        },
    })
}

pub(crate) fn seed(wram: &[u8]) -> Result<played::arrival::State, Outcome> {
    let arrival = arrival(wram)?;
    Ok(played::arrival::State {
        preparation: if arrival.stage == ArrivalStage::Preparing {
            played::arrival::Begun::Not
        } else {
            played::arrival::Begun::UnderWay
        },
        arrival,
    })
}

pub(crate) fn start(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<played::arrival::Readiness, Outcome> {
    use played::arrival::Readiness;
    if word(&previous.wram, source::GAME_STATE)? != PREPARING {
        return Ok(Readiness::NotYet);
    }
    if let Some(accepted) = standard_objects_started(current) {
        return Ok(Readiness::StandardBackground { accepted });
    }
    if standard_objects_started(previous).is_some() && standard_objects_finished(current) {
        return Ok(Readiness::StandardObjectsFinished);
    }
    if startup_beam_published(previous, current) {
        return Ok(Readiness::BeamGraphics);
    }
    if room_effects_initialized(current) && !room_effects_initialized(previous) {
        return Ok(Readiness::RoomEffects);
    }
    if enemy_tiles_written(previous, current)?.is_some() {
        return Ok(Readiness::EnemyGraphics);
    }
    if super::finished(current)
        && source::ENEMY_LOAD_PROGRESS.read(&previous.wram) == Ok(0xfffe)
        && source::ENEMY_LOAD_PROGRESS.read(&current.wram) == Ok(0xffff)
    {
        return Ok(Readiness::EnemyActors);
    }
    if word(&current.wram, source::GAME_STATE)? == FADING_IN {
        return Ok(Readiness::Ready);
    }
    Ok(
        if final_music_wait(current) && !final_music_wait(previous) {
            Readiness::FinalMusicWait
        } else {
            Readiness::NotYet
        },
    )
}

fn standard_objects_started(record: &FrameRecord) -> Option<u16> {
    let [_, bus, from_lo, from_hi, bank, left_lo, left_hi, ..] = *record.ppu.dma.get(1)?;
    let source = u16::from_le_bytes([from_lo, from_hi]);
    let remaining = u16::from_le_bytes([left_lo, left_hi]);
    let accepted = 0x4000_u16.checked_sub(remaining)?;
    let started = matches!(record.cut, Cut::VblankWithoutNmi)
        && record.cpu.k == 0x82
        && record.cpu.pc == 0x8327
        && bus == 0x18
        && bank == 0x9a
        && remaining != 0
        && source == 0xd200_u16.checked_add(accepted)?.checked_add(1)?;
    if started { Some(accepted) } else { None }
}

fn standard_objects_finished(record: &FrameRecord) -> bool {
    matches!(record.cut, Cut::VblankWithoutNmi)
        && matches!(
            record.ppu.dma.get(1),
            Some([1, 0x18, 0, 0x48, 0x7e, 0, 0, ..])
        )
}

fn startup_beam_published(previous: &FrameRecord, current: &FrameRecord) -> bool {
    super::finished(current)
        && source::VRAM_WRITE_QUEUE_TAIL.read(&previous.wram) == Ok(7)
        && matches!(source::VRAM_WRITE_QUEUE.read(&previous.wram), Ok(queue)
            if queue.get(..2) == Some(&0x100_u16.to_le_bytes())
                && queue.get(5..7) == Some(&0x6300_u16.to_le_bytes()))
}

fn room_effects_initialized(record: &FrameRecord) -> bool {
    let stack_base = usize::from(record.cpu.s);
    let return_address = |offset: usize, address: u16| {
        let start = stack_base.saturating_add(offset);
        record.wram.get(start..start.saturating_add(2)) == Some(&address.to_le_bytes())
    };
    matches!(record.cut, Cut::NmiReturn(nmi) if nmi.interrupted_pc == 0x0080_835a)
        && return_address(3, 0xa131)
        && return_address(7, 0xa0d4)
}

pub(crate) fn enemy_tiles_written(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<usize>, Outcome> {
    const SOURCE: source::WramWord = source::WramWord {
        name: "ENEMY_TILE_SOURCE",
        offset: 0x0e7c,
    };
    const DESTINATION: source::WramWord = source::WramWord {
        name: "ENEMY_TILE_DESTINATION",
        offset: 0x0e7e,
    };
    if !super::finished(current) || word(&previous.wram, source::GAME_STATE)? != PREPARING {
        return Ok(None);
    }
    let next = word(&current.wram, SOURCE)?;
    if !(0x7800..=0x9800).contains(&next) || !next.is_multiple_of(0x800) {
        return Ok(None);
    }
    let prior = if next == 0x7800 {
        0
    } else {
        next.saturating_sub(0x800)
    };
    let words = usize::from(next.saturating_sub(0x7000)) / 2;
    let to = word(&current.wram, DESTINATION)?;
    let reached = to == 0x6c00_u16.saturating_add(u16::try_from(words).unwrap_or_default())
        && word(&previous.wram, SOURCE)? == prior;
    Ok(if reached { Some(words) } else { None })
}

fn final_music_wait(record: &FrameRecord) -> bool {
    const WAIT_FOR_NMI: core::ops::RangeInclusive<u32> = 0x0080_8343..=0x0080_8346;
    const MUSIC_CALLER: u16 = 0xa119;
    const CALLER_OFFSET: usize = 9;
    let Cut::NmiReturn(nmi) = record.cut else {
        return false;
    };
    let address = usize::from(record.cpu.s).saturating_add(CALLER_OFFSET);
    super::finished(record)
        && WAIT_FOR_NMI.contains(&nmi.interrupted_pc)
        && record.wram.get(address..address.saturating_add(2)) == Some(&MUSIC_CALLER.to_le_bytes())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CountObservation {
    Included,
    Omitted,
}

pub(crate) fn expected(
    wram: &[u8],
    counted: CountObservation,
) -> Result<Vec<Observation>, Outcome> {
    Ok(observations(arrival(wram)?, counted))
}

pub(crate) fn actual(state: played::arrival::State) -> Vec<Observation> {
    observations(state.arrival, counted(state))
}

pub(crate) fn counted(state: played::arrival::State) -> CountObservation {
    if state.preparing() {
        CountObservation::Omitted
    } else {
        CountObservation::Included
    }
}

fn observations(arrival: ArrivalState, counted: CountObservation) -> Vec<Observation> {
    let part = |field: &str, value: String| Observation {
        field: field.into(),
        bytes: value.into_bytes(),
    };
    let stage = match arrival.stage {
        ArrivalStage::Preparing => "Preparing",
        ArrivalStage::FadingIn => "FadingIn",
        ArrivalStage::Playing => "Playing",
    };
    let mut fields = Vec::from([
        part("arrival.stage", stage.to_owned()),
        part("arrival.brightness", brightness_text(arrival.brightness)),
        Observation::quantity(
            "arrival.status-bar-up",
            i64::from(arrival.status_bar == StatusBarWait::Up),
        ),
    ]);
    if counted == CountObservation::Included {
        fields.push(Observation::quantity(
            "arrival.fade-count",
            i64::from(arrival.count.get()),
        ));
    }
    fields
}

fn brightness_text(light: ScreenLight) -> String {
    let blanking = match light {
        ScreenLight::Blank(_) => "Blanked",
        ScreenLight::Lit(_) => "Shown",
    };
    format!(
        "Brightness {{ level: Level({}), blanking: {blanking} }}",
        light.level().get()
    )
}

#[cfg(test)]
mod tests;
