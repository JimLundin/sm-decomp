use super::rows::RowLocation;
use super::word;
use crate::replay::compare::Observation;
use crate::replay::{data_failure, result::Outcome};
use crate::source;
use game::production::played::{self, front_end::Mode};
#[cfg(test)]
use oracle_record::Cut;
use oracle_record::FrameRecord;
use played::arrival::Readiness;
use render::light::{FadeCount, Level, ScreenLight};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};

const FADE_COUNTER: source::WramWord = source::WramWord {
    name: "SCREEN_FADE_COUNTER",
    offset: 0x0725,
};
const PREPARING: u16 = 0x1F;
const FADING_IN: u16 = 0x07;
const PLAYING_FIRST: u16 = 0x08;
const PLAYING_LAST: u16 = 0x0B;
const LOCKED: u16 = 0x20;
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0F;

pub(crate) fn handoff(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<Mode>, Outcome> {
    let before = word(&previous.wram, source::GAME_STATE)?;
    let after = word(&current.wram, source::GAME_STATE)?;
    Ok(match (before, after) {
        (FADING_IN, PLAYING_FIRST..=PLAYING_LAST) => Some(Mode::Rooms),
        (LOCKED, LOCKED) => None,
        (_, LOCKED) => Some(Mode::Blackout),
        _ => None,
    })
}

fn stage(wram: &[u8]) -> Result<ArrivalStage, Outcome> {
    match word(wram, source::GAME_STATE)? {
        PREPARING => Ok(ArrivalStage::Preparing),
        FADING_IN => Ok(ArrivalStage::FadingIn),
        PLAYING_FIRST..=PLAYING_LAST => Ok(ArrivalStage::Playing),
        _ => Err(Outcome::Unsupported {
            cut: None,
            dependency: "played game state outside the arrival and play".into(),
        }),
    }
}

fn brightness(wram: &[u8]) -> Result<ScreenLight, Outcome> {
    let bad = || data_failure(None, "played brightness");
    let mirror = source::REG_INIDISP.read(wram).ok().ok_or_else(bad)?;
    screen_light(mirror)
}

pub(super) fn screen_light(display: u8) -> Result<ScreenLight, Outcome> {
    let level =
        Level::new(display & LEVEL).ok_or_else(|| data_failure(None, "played brightness"))?;
    Ok(if display & BLANK == 0 {
        ScreenLight::Lit(level)
    } else {
        ScreenLight::Blank(level)
    })
}

const HUD_FIRST_CELL: source::WramWord = source::WramWord {
    name: "HUD_TILEMAP",
    offset: 0xc608,
};

fn status_bar(wram: &[u8]) -> Result<StatusBarWait, Outcome> {
    Ok(match word(wram, HUD_FIRST_CELL)? {
        0 => StatusBarWait::NotBegun,
        _ => StatusBarWait::Up,
    })
}

fn arrival(wram: &[u8]) -> Result<ArrivalState, Outcome> {
    Ok(ArrivalState {
        stage: stage(wram)?,
        brightness: brightness(wram)?,
        count: FadeCount::new(word(wram, FADE_COUNTER)?)
            .ok_or_else(|| data_failure(None, "played fade count"))?,
        status_bar: status_bar(wram)?,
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

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preparation {
    row: String,
    work: Vec<CutWork>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct CutWork {
    cut: u64,
    readiness: Readiness,
}

impl CutWork {
    const fn is_before(&self, next: &Self) -> bool {
        self.cut < next.cut
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreparationFault {
    NoWork,
    NoRow,
    Unfinished,
    Missing(Readiness),
    StartsAtZero,
    Unordered,
    Early(Readiness),
}

impl Preparation {
    pub(super) fn is_valid(&self) -> bool {
        self.fault().is_none()
    }

    fn fault(&self) -> Option<PreparationFault> {
        match self.work.last() {
            None => Some(PreparationFault::NoWork),
            Some(&CutWork {
                readiness: last, ..
            }) => self
                .row_fault()
                .or_else(|| unfinished(last))
                .or_else(|| self.missing_work())
                .or_else(|| self.cut_fault())
                .or_else(|| self.early_work()),
        }
    }

    const fn row_fault(&self) -> Option<PreparationFault> {
        if self.row.is_empty() {
            Some(PreparationFault::NoRow)
        } else {
            None
        }
    }

    fn missing_work(&self) -> Option<PreparationFault> {
        let earlier = self
            .work
            .split_last()
            .map(|(_, rest)| rest)
            .unwrap_or_default();
        [
            Readiness::StandardBackground,
            Readiness::StandardObjectsFinished,
            Readiness::BeamGraphics,
            Readiness::RoomEffects,
            Readiness::FinalMusicWait,
            Readiness::EnemyGraphics,
            Readiness::EnemyActors,
        ]
        .into_iter()
        .find(|&needed| earlier.iter().all(|work| work.readiness != needed))
        .map(PreparationFault::Missing)
    }

    fn cut_fault(&self) -> Option<PreparationFault> {
        match self.work.first() {
            Some(&CutWork { cut: 0, .. }) | None => Some(PreparationFault::StartsAtZero),
            Some(_) => self.order_fault(),
        }
    }

    fn order_fault(&self) -> Option<PreparationFault> {
        if self.work.is_sorted_by(CutWork::is_before) {
            None
        } else {
            Some(PreparationFault::Unordered)
        }
    }

    fn early_work(&self) -> Option<PreparationFault> {
        self.work
            .iter()
            .take(self.work.len().saturating_sub(1))
            .map(|work| work.readiness)
            .find(|work| matches!(work, Readiness::Ready | Readiness::NotYet))
            .map(PreparationFault::Early)
    }
}

const fn unfinished(last: Readiness) -> Option<PreparationFault> {
    if matches!(last, Readiness::Ready) {
        None
    } else {
        Some(PreparationFault::Unfinished)
    }
}

impl Preparation {
    pub(super) fn at(&self, place: RowLocation<&str>, cut: u64) -> Result<Readiness, Outcome> {
        let row = place.row;
        if row == self.row {
            Ok(())
        } else {
            Err(Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("room preparation timing for {row}"),
            })
        }?;
        let Some(work) = self.work.iter().find(|work| work.cut == place.local_cut) else {
            return Ok(Readiness::NotYet);
        };
        Ok(work.readiness)
    }
}

#[cfg(test)]
pub(crate) fn start(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<played::arrival::Readiness, Outcome> {
    if word(&previous.wram, source::GAME_STATE)? == PREPARING {
        prepared_work(previous, current)
    } else {
        Ok(Readiness::NotYet)
    }
}

#[cfg(test)]
fn prepared_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    if has_started_objects(current) {
        Ok(Readiness::StandardBackground)
    } else {
        object_work(previous, current)
    }
}

#[cfg(test)]
fn object_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    if has_finished_objects(previous, current) {
        Ok(Readiness::StandardObjectsFinished)
    } else {
        beam_work(previous, current)
    }
}

#[cfg(test)]
fn beam_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    if has_published_beam(previous, current) {
        Ok(Readiness::BeamGraphics)
    } else {
        effects_work(previous, current)
    }
}

#[cfg(test)]
fn effects_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    if has_new_effects(previous, current) {
        Ok(Readiness::RoomEffects)
    } else {
        loaded_work(previous, current)
    }
}

#[cfg(test)]
const fn has_finished_objects(previous: &FrameRecord, current: &FrameRecord) -> bool {
    has_started_objects(previous) && matches!(current.cut, Cut::VblankWithoutNmi)
}

#[cfg(test)]
fn has_new_effects(previous: &FrameRecord, current: &FrameRecord) -> bool {
    has_initialized_effects(current) && !has_initialized_effects(previous)
}

#[cfg(test)]
fn loaded_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    match enemy_tiles_written(previous, current)? {
        Some(_) => Ok(Readiness::EnemyGraphics),
        None => actor_work(previous, current),
    }
}

#[cfg(test)]
fn actor_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    if super::is_finished(current)
        && source::ENEMY_LOAD_PROGRESS.read(&previous.wram) == Ok(0xfffe)
        && source::ENEMY_LOAD_PROGRESS.read(&current.wram) == Ok(0xffff)
    {
        Ok(Readiness::EnemyActors)
    } else {
        fade_work(previous, current)
    }
}

#[cfg(test)]
fn fade_work(previous: &FrameRecord, current: &FrameRecord) -> Result<Readiness, Outcome> {
    Ok(if word(&current.wram, source::GAME_STATE)? == FADING_IN {
        Readiness::Ready
    } else {
        music_work(previous, current)
    })
}

#[cfg(test)]
fn music_work(previous: &FrameRecord, current: &FrameRecord) -> Readiness {
    if is_music_waiting(current) && !is_music_waiting(previous) {
        Readiness::FinalMusicWait
    } else {
        Readiness::NotYet
    }
}

#[cfg(test)]
const fn has_started_objects(record: &FrameRecord) -> bool {
    matches!(record.cut, Cut::VblankWithoutNmi) && record.cpu.k == 0x82 && record.cpu.pc == 0x8327
}

#[cfg(test)]
fn has_published_beam(previous: &FrameRecord, current: &FrameRecord) -> bool {
    super::is_finished(current)
        && source::VRAM_QUEUE_TAIL.read(&previous.wram) == Ok(7)
        && matches!(source::VRAM_WRITE_QUEUE.read(&previous.wram), Ok(queue)
            if queue.get(..2) == Some(&0x100_u16.to_le_bytes())
                && queue.get(5..7) == Some(&0x6300_u16.to_le_bytes()))
}

#[cfg(test)]
fn has_initialized_effects(record: &FrameRecord) -> bool {
    let stack_base = usize::from(record.cpu.s);
    let return_address = |offset: usize, address: u16| {
        let start = stack_base.saturating_add(offset);
        record.wram.get(start..start.saturating_add(2)) == Some(&address.to_le_bytes())
    };
    matches!(record.cut, Cut::NmiReturn(nmi) if nmi.interrupted_pc == 0x0080_835a)
        && return_address(3, 0xa131)
        && return_address(7, 0xa0d4)
}

const ENEMY_TILE_SOURCE: source::WramWord = source::WramWord {
    name: "ENEMY_TILE_SOURCE",
    offset: 0x0e7c,
};
const ENEMY_TILE_DESTINATION: source::WramWord = source::WramWord {
    name: "ENEMY_TILE_DESTINATION",
    offset: 0x0e7e,
};

pub(crate) fn enemy_tiles_written(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<usize>, Outcome> {
    if super::is_finished(current) && word(&previous.wram, source::GAME_STATE)? == PREPARING {
        enemy_upload(previous, current)
    } else {
        Ok(None)
    }
}

fn enemy_upload(previous: &FrameRecord, current: &FrameRecord) -> Result<Option<usize>, Outcome> {
    let next = word(&current.wram, ENEMY_TILE_SOURCE)?;
    if (0x7800..=0x9800).contains(&next) && next.is_multiple_of(0x800) {
        uploaded_words(previous, current, next)
    } else {
        Ok(None)
    }
}

fn uploaded_words(
    previous: &FrameRecord,
    current: &FrameRecord,
    next: u16,
) -> Result<Option<usize>, Outcome> {
    let prior = if next == 0x7800 {
        0
    } else {
        next.saturating_sub(0x800)
    };
    let words = next.saturating_sub(0x7000) / 2;
    let to = word(&current.wram, ENEMY_TILE_DESTINATION)?;
    Ok(
        if to == 0x6c00_u16.saturating_add(words)
            && word(&previous.wram, ENEMY_TILE_SOURCE)? == prior
        {
            Some(usize::from(words))
        } else {
            None
        },
    )
}

#[cfg(test)]
fn is_music_waiting(record: &FrameRecord) -> bool {
    const WAIT_FIRST: u32 = 0x0080_8343;
    const WAIT_LAST: u32 = 0x0080_8346;
    const MUSIC_CALLER: u16 = 0xa119;
    const CALLER_OFFSET: usize = 9;
    let address = usize::from(record.cpu.s).saturating_add(CALLER_OFFSET);
    matches!(
        record.cut,
        Cut::NmiReturn(oracle_record::Nmi {
            interrupted_pc: WAIT_FIRST..=WAIT_LAST,
            ..
        })
    ) && super::is_finished(record)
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

pub(crate) const fn counted(state: played::arrival::State) -> CountObservation {
    if state.is_preparing() {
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
    let base_events = [
        part("arrival.stage", stage.to_owned()),
        part("arrival.brightness", brightness_text(arrival.brightness)),
        part(
            "arrival.status-bar-up",
            match arrival.status_bar {
                StatusBarWait::Up => "Up",
                StatusBarWait::NotBegun | StatusBarWait::Pausing(_) => "NotYet",
            }
            .to_owned(),
        ),
    ];
    let variant_event = if counted == CountObservation::Included {
        Some(Observation::quantity(
            "arrival.fade-count",
            i64::from(arrival.count.get()),
        ))
    } else {
        None
    };
    base_events.into_iter().chain(variant_event).collect()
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
