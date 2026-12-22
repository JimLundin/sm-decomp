use crate::replay::{Sources, data_failure, read_lock, result::Outcome};
use crate::source;
use oracle_record::cache::CutKind;
use oracle_record::{ApuAccessKind, Cut, FrameRecord, Nmi, NmiKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ROW: &str = "any-power-on";
pub const LAST: u64 = 15_196;
const FORMAT: u32 = 2;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wait {
    Overrun,
    VblankWithoutNmi,
    NmiStillRunning,
}

impl Wait {
    const fn observed(record: &FrameRecord) -> Option<Self> {
        match CutKind::of(record.cut) {
            CutKind::Requested => None,
            CutKind::Overrun => Some(Self::Overrun),
            CutKind::VblankWithoutNmi => Some(Self::VblankWithoutNmi),
            CutKind::NmiStillRunning => Some(Self::NmiStillRunning),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    PowerOn,
    Title,
    FileSelect,
    Options,
    Intro,
    FlightToCeres,
    Arrival,
    Passage,
    Station,
    FlightToZebes,
    LandingLoad,
}

impl Phase {
    fn observed(record: &FrameRecord, row: &str, frame: u64) -> Result<Self, Outcome> {
        use game::production::played::front_end::Mode;
        let front_end = match row {
            ROW => Some(Mode::PowerOn),
            "any-fly-to-ceres" => Some(Mode::FlightToCeres),
            name if name.starts_with("any-intro-") => Some(Mode::Intro),
            _ => None,
        };
        if let Some(mode) = front_end {
            let phase = super::screens::expected_mode(&record.wram, mode)?;
            return match phase {
                Mode::PowerOn => Ok(Self::PowerOn),
                Mode::Title => Ok(Self::Title),
                Mode::FileSelect => Ok(Self::FileSelect),
                Mode::Options => Ok(Self::Options),
                Mode::Intro => Ok(Self::Intro),
                Mode::FlightToCeres => Ok(Self::FlightToCeres),
                Mode::Arrival
                | Mode::Rooms
                | Mode::Blackout
                | Mode::Station
                | Mode::FlightToZebes
                | Mode::LandingLoad => Err(data_failure(Some(frame), "recorded lag phase")),
            };
        }
        let phase = match super::word(&record.wram, source::GAME_STATE)? {
            0x1f => Self::Arrival,
            0x0b => Self::Passage,
            0x21 => Self::Station,
            0x22 => Self::FlightToZebes,
            0x06 => Self::LandingLoad,
            _ => return Err(data_failure(Some(frame), "recorded lag phase")),
        };
        Ok(phase)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ObservedWork {
    apu_reads: usize,
    apu_writes: usize,
    pad_reads: u32,
}

impl ObservedWork {
    fn read(record: &FrameRecord) -> Self {
        let apu_writes = record
            .apu_log
            .iter()
            .filter(|access| access.kind == ApuAccessKind::CpuWrite)
            .count();
        Self {
            apu_reads: record.apu_log.len().saturating_sub(apu_writes),
            apu_writes,
            pad_reads: record.joypad_reads,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum RoomLoadRequest {
    Requested,
    NoRequest,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum PagePublication {
    Published,
    NotPublished,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "owner", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum ModelWork {
    FrontEnd {
        turns_finished: u16,
        sound_requests: usize,
    },
    FlightToCeres {
        sprites_drawn: usize,
        music_requests: usize,
    },
    CeresRoom {
        vram_transfers_serviced: usize,
        room_load_request: RoomLoadRequest,
        contents_steps: usize,
        doors_stepped: usize,
        vents_live: usize,
    },
    Blackout {
        vram_transfers_published: usize,
        requests: usize,
    },
    Station {
        page_transfers: usize,
        events: usize,
    },
    FlightToZebes {
        sprites_drawn: usize,
        page_publication: PagePublication,
    },
    LandingLoad,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LagCut {
    frame: u64,
    phase: Phase,
    wait: Wait,
    observed_work: ObservedWork,
    model_work: ModelWork,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    format: u32,
    row: String,
    through: u64,
    extra_completions: Vec<u64>,
    lag: Vec<LagCut>,
}

impl Schedule {
    pub fn parse(text: &str) -> Result<Self, Outcome> {
        let schedule: Self =
            toml::from_str(text).map_err(|_| data_failure(None, "lag schedule schema"))?;
        if schedule.format != FORMAT
            || schedule.row != ROW
            || schedule.through != LAST
            || !ordered_cuts(schedule.lag.iter().map(|cut| cut.frame))
            || !ordered_cuts(schedule.extra_completions.iter().copied())
            || schedule
                .extra_completions
                .iter()
                .any(|&frame| schedule.wait(frame).is_some())
        {
            return Err(data_failure(None, "lag schedule coverage"));
        }
        Ok(schedule)
    }

    pub fn to_toml(&self) -> Result<String, Outcome> {
        toml::to_string(self).map_err(|_| data_failure(None, "lag schedule encoding"))
    }

    #[must_use]
    pub fn counts(&self) -> Counts {
        let mut counts = Counts {
            extra_completions: self.extra_completions.len(),
            ..Counts::default()
        };
        for entry in &self.lag {
            let count = match entry.wait {
                Wait::Overrun => &mut counts.overruns,
                Wait::VblankWithoutNmi => &mut counts.vblanks_without_nmi,
                Wait::NmiStillRunning => &mut counts.nmis_still_running,
            };
            *count = count.saturating_add(1);
        }
        counts
    }

    pub(super) fn extra_completions(&self) -> &[u64] {
        &self.extra_completions
    }

    pub(super) fn cut(&self, frame: u64, observed: Cut) -> Result<Cut, Outcome> {
        let cut = match (observed, self.wait(frame)) {
            (Cut::NmiReturn(nmi), None) => Cut::NmiReturn(Nmi {
                kind: NmiKind::Requested,
                ..nmi
            }),
            (Cut::NmiReturn(nmi), Some(Wait::Overrun)) => Cut::NmiReturn(Nmi {
                kind: NmiKind::Overrun,
                ..nmi
            }),
            (cut @ Cut::VblankWithoutNmi, Some(Wait::VblankWithoutNmi))
            | (cut @ Cut::NmiStillRunning { .. }, Some(Wait::NmiStillRunning)) => cut,
            _ => return Err(data_failure(Some(frame), "lag schedule NMI boundary")),
        };
        Ok(cut)
    }

    #[must_use]
    pub fn wait(&self, frame: u64) -> Option<Wait> {
        self.lag
            .binary_search_by_key(&frame, |entry| entry.frame)
            .ok()
            .and_then(|index| self.lag.get(index))
            .map(|entry| entry.wait)
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub overruns: usize,
    pub vblanks_without_nmi: usize,
    pub nmis_still_running: usize,
    pub extra_completions: usize,
}

fn ordered_cuts(frames: impl IntoIterator<Item = u64>) -> bool {
    let mut previous = 0;
    for frame in frames {
        if frame <= previous || frame > LAST {
            return false;
        }
        previous = frame;
    }
    true
}

pub fn census(sources: &Sources) -> Result<Schedule, Outcome> {
    let lock = read_lock(sources)?;
    let mut work = BTreeMap::new();
    let mut played = super::open_rows(sources, &lock, ROW)?;
    played.collect_lag_work(&mut work);
    let report = super::power_on::play(&mut played, &sources.rom, ROW, 0..=LAST)?;
    if let super::Stop::At(outcome) = report.stop {
        return Err(outcome);
    }
    if report.held != LAST {
        return Err(data_failure(None, "lag census played coverage"));
    }
    let mut rows = super::open_rows(sources, &lock, ROW)?;
    let extra_completions = rows.extra_finished()?;
    let mut previous = rows.record(0)?;
    let mut lag = Vec::new();
    for frame in 1..=LAST {
        let current = rows.successor(frame, &previous)?;
        if let Some(wait) = Wait::observed(&current) {
            let (row, _) = rows.place(frame)?;
            lag.push(LagCut {
                frame,
                phase: Phase::observed(&current, &row, frame)?,
                wait,
                observed_work: ObservedWork::read(&current),
                model_work: work
                    .remove(&frame)
                    .ok_or_else(|| data_failure(Some(frame), "lag census production work"))?,
            });
        }
        previous = current;
    }
    Ok(Schedule {
        format: FORMAT,
        row: ROW.to_owned(),
        through: LAST,
        extra_completions,
        lag,
    })
}

#[cfg(test)]
mod tests;
