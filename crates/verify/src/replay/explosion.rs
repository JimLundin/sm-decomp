mod drawing;
mod projections;
pub(crate) mod scoped;

use super::data_failure;
use super::music_request::QueueEntry;
use super::result::Outcome;
use game::production::played::explosion::{Cut, State};
use game::state::video::Oam;
use oracle_record::FrameRecord;

pub(crate) use drawing::actual;
pub(crate) use projections::Observed;

const STAGE: usize = 0x1f51;
const FINISHED: usize = 0x05b6;
const FLOW: usize = 0x0998;
const DESTINATION: usize = 0xd914;
const PENDING: u16 = 0xc11b;

struct PositionWords {
    x: u16,
    x_fraction: u16,
    y: u16,
    y_fraction: u16,
}

impl PositionWords {
    fn played(position: types::Position) -> Self {
        let types::FixedWords {
            pixel: x,
            sub: x_fraction,
        } = types::Parts::words(position.x);
        let types::FixedWords {
            pixel: y,
            sub: y_fraction,
        } = types::Parts::words(position.y);
        Self {
            x,
            x_fraction,
            y,
            y_fraction,
        }
    }

    const fn words(self) -> [u16; 4] {
        [self.x, self.x_fraction, self.y, self.y_fraction]
    }
}

const DARK_FRAMES: u16 = 9;
const EFFECT_IDS: usize = 0x1e7d;
const LIGHT_PLACE: usize = 0x1e8b;
const NAVIGATION_LIGHT: u16 = 0xe1b8;
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum Stage {
    Pending,
    WaitingForMusic,
    Revealing,
    Station,
    Departing,
    Holding,
    Dimming,
    Complete,
}

impl Stage {
    const fn carried(stage: scenes::explosion::state::ExplosionStage) -> Self {
        use scenes::explosion::state::ExplosionStage;
        match stage {
            ExplosionStage::Pending(_) => Self::Pending,
            ExplosionStage::WaitingForMusic => Self::WaitingForMusic,
            ExplosionStage::Revealing => Self::Revealing,
            ExplosionStage::Station => Self::Station,
            ExplosionStage::Departing => Self::Departing,
            ExplosionStage::Holding(_) => Self::Holding,
            ExplosionStage::Dimming => Self::Dimming,
            ExplosionStage::Complete => Self::Complete,
        }
    }
}

#[derive(serde::Serialize)]
enum Request {
    InstallArt,
    ReplaceSpacePalette,
    Music(sound::MusicSelection, u16),
    Flash { x: u16, y: u16 },
    UpperMap,
    LowerMap,
    BeginFlight,
    StopColours,
    StartColours,
}

impl Request {
    fn music(QueueEntry { command, passes }: QueueEntry) -> Result<Self, Outcome> {
        Ok(Self::Music(command.selection()?, passes))
    }
}

fn dark_left(now: &FrameRecord, requested: u16) -> Result<u16, Outcome> {
    Ok(DARK_FRAMES.saturating_sub(word(now, FINISHED)?.wrapping_sub(requested)))
}

fn colour_requests(prior: &FrameRecord, now: &FrameRecord) -> Result<Vec<Request>, Outcome> {
    let other_effects = (0..16)
        .step_by(2)
        .map(|slot| EFFECT_IDS.saturating_add(slot))
        .filter(|&at| at != LIGHT_PLACE)
        .map(|at| word(now, at))
        .collect::<Result<Vec<u16>, Outcome>>()?;
    let stopped = if other_effects.iter().all(|&effect| effect == 0) {
        Some(Request::StopColours)
    } else {
        None
    };
    let started = if word(prior, LIGHT_PLACE)? == 0 && word(now, LIGHT_PLACE)? == NAVIGATION_LIGHT {
        Some(Request::StartColours)
    } else {
        None
    };
    Ok(stopped.into_iter().chain(started).collect())
}

pub(crate) fn byte(record: &FrameRecord, at: usize) -> Result<u8, Outcome> {
    record
        .wram
        .get(at)
        .copied()
        .ok_or_else(|| data_failure(Some(record.index), "station record byte"))
}
pub(crate) fn word(record: &FrameRecord, at: usize) -> Result<u16, Outcome> {
    Ok(u16::from_le_bytes([
        byte(record, at)?,
        byte(record, at.saturating_add(1))?,
    ]))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    Pending,
    Elsewhere,
}

pub(crate) fn opening(seed: &FrameRecord) -> Result<Opening, Outcome> {
    Ok(
        if word(seed, FLOW)? == 0x22
            && opening_pointer(seed)? == Opening::Pending
            && word(seed, DESTINATION)? == 0x22
            && byte(seed, 0x51)? & 0x80 != 0
        {
            Opening::Pending
        } else {
            Opening::Elsewhere
        },
    )
}

pub(crate) fn opening_pointer(record: &FrameRecord) -> Result<Opening, Outcome> {
    Ok(match word(record, STAGE)? {
        PENDING => Opening::Pending,
        _ => Opening::Elsewhere,
    })
}

fn seed_oam(seed: &FrameRecord) -> Result<Oam, Outcome> {
    let (low, high_bytes) = seed
        .oam
        .split_at_checked(512)
        .ok_or_else(|| data_failure(Some(seed.index), "station seed sprite entries"))?;
    let high = high_bytes
        .try_into()
        .map_err(|_| data_failure(Some(seed.index), "station high sprite entries"))?;
    Ok(Oam {
        low: super::sprites::oam_low(low)
            .ok_or_else(|| data_failure(Some(seed.index), "station seed sprite entries"))?,
        high,
    })
}

pub(crate) fn seed_state(
    seed: &FrameRecord,
    content: &data::assets::explosion::Station,
) -> Result<State, Outcome> {
    let oam = seed_oam(seed)?;
    let health = super::health_tail::decode(&seed.wram, Some(seed.index))?;
    let destination = super::zebes::destination(word(seed, DESTINATION)?)
        .ok_or_else(|| data_failure(Some(seed.index), "station entry destination"))?;
    Ok(State {
        model: scenes::explosion::StationState {
            scene: scenes::explosion::state::ExplosionState::begun(),
            carried: scenes::explosion::HandOn {
                health,
                subtitles: if word(seed, 0x09e2)? != 0 {
                    scenes::zebes::content::SubtitleChoice::WithJapanese
                } else {
                    scenes::zebes::content::SubtitleChoice::EnglishOnly
                },
                palette: Box::new(super::colour_effects::seed_palette(
                    seed,
                    "station seed palette",
                )?),
                sprites: game::exact::sprites::table::admit(render::budget::Rules::REFERENCE, &oam)
                    .map_err(|_| data_failure(Some(seed.index), "station sprite admission"))?,
                destination,
            },
            places: super::colour_effects::station_places(
                &seed.wram,
                content.scene.navigation_light,
            )?,
        },
    })
}

pub(crate) fn timing(previous: &FrameRecord, record: &FrameRecord) -> Result<Cut, Outcome> {
    if super::played::platform::is_finished(record) {
        let music = super::music_request::reply(&record.wram)?;
        let frames = u8::try_from(word(record, FINISHED)?.wrapping_sub(word(previous, FINISHED)?))
            .map_err(|_| data_failure(Some(record.index), "station finished frames"))?;
        Ok(Cut::Finished { music, frames })
    } else {
        Ok(Cut::Unfinished)
    }
}
