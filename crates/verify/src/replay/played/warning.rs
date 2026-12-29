use super::station::ObservedStage;
use super::{Frame, Room, played};
use crate::replay::compare::{Observation, ObservationLanes};
use crate::replay::ridley_warning_native as native;
use crate::replay::{data_failure, result::Outcome};
use actors::bosses::ridley::outcome::{CeresDefeat, RidleyOutcome};
use actors::warning::state::{WarningPhase, WarningTypingProgress};
use game::exact::encode::tiles;
use std::ops::Range;
use types::program::{At, Cursor, clip};

mod clock;

#[derive(Default)]
pub(super) struct ClockObservations {
    pub(super) expected: Vec<Observation>,
    pub(super) actual: Vec<Observation>,
}
mod sign;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WarningPlane {
    Admitted,
    Unadmitted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    footprint: Footprint,
    plane: WarningPlane,
    last_sign: Vec<Observation>,
    last_clock: Vec<Observation>,
}

impl Picture {
    pub(super) fn at_entry(
        origin: &super::Start<'_>,
        source: &crate::replay::ordinary::Content,
        video: &mut played::room_video::RoomVideo,
    ) -> Result<Self, Outcome> {
        let plane = match origin {
            super::Start::Room(seed) if native::is_warning_room(seed) => {
                video.video.memory.vram = super::warning_vram(seed)?;
                WarningPlane::Admitted
            }
            super::Start::Room(_)
            | super::Start::Fight(_)
            | super::Start::Preparing(..)
            | super::Start::Live(..) => WarningPlane::Unadmitted,
        };
        Self::new(source, plane)
    }

    pub(super) fn new(
        source: &crate::replay::ordinary::Content,
        plane: WarningPlane,
    ) -> Result<Self, Outcome> {
        let footprint = Footprint::new(source.rom.lorom())
            .ok_or_else(|| data_failure(None, "Ceres warning footprint"))?;
        Ok(Self {
            footprint,
            plane,
            last_sign: Vec::new(),
            last_clock: Vec::new(),
        })
    }

    pub(super) fn checked(
        &mut self,
        frame: &Frame<'_>,
        room: &Room<'_>,
        outputs: &played::Outputs,
    ) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
        let &Frame {
            previous,
            current,
            cut,
            ..
        } = frame;
        let bad = || data_failure(Some(cut), "Ceres warning picture");
        let state = room.state.station.actors.warning().ok_or_else(bad)?;
        let before = native::state(previous)?;
        let expected = native::state(current)?;
        self.footprint.check_writes(
            cut,
            PhaseChange {
                previous: before.phase,
                current: expected.phase,
            },
            outputs.station.warning.as_ref(),
        )?;
        let defeat = match (before.ridley, expected.ridley) {
            (RidleyOutcome::Undefeated, RidleyOutcome::Defeated) => Some(CeresDefeat::MainBoss),
            _ => None,
        };
        let fields = [
            outcome("phase", &expected.phase)?,
            named("glow", i64::from(expected.glow)),
            outcome("stage", &ObservedStage::read(expected.station))?,
            outcome("main-boss", &expected.ridley)?,
            outcome("defeat-offer", &defeat)?,
            outcome("music", &native::music(previous, current)?)?,
            named("stroke", i64::from(native::strokes(previous, current)?)),
        ];
        let activity = self.warning_activity(room, state, outputs.station.warning.as_ref())?;
        let sign = sign::compare(self, expected.phase, current, &room.video.video)?;
        self.last_sign.clone_from(&sign.actual);
        Ok(ObservationLanes {
            expected: fields.into_iter().chain(sign.expected).collect(),
            actual: activity.into_iter().chain(sign.actual).collect(),
        })
    }

    pub(super) fn held(
        &self,
        program: &actors::door::DoorProgram,
        room: &Room<'_>,
    ) -> Result<Vec<Observation>, Outcome> {
        let state = room
            .state
            .station
            .actors
            .warning_for_turn()
            .ok_or_else(|| data_failure(None, "held warning state"))?;
        let mut fields = self.warning_activity(room, state, None)?;
        fields.extend(super::ceres_doors::actual(&room.state.station, program)?);
        fields.extend(super::quake::actual(room.state, None)?);
        fields.extend(super::frame::actual(room.clock));
        fields.extend(super::hud::countdown(room.state.hud.countdown)?);
        fields.push(super::hud::expiry_actual(hud::CountdownExpiry::NoExpiry)?);
        fields.extend(self.last_sign.iter().cloned());
        fields.extend(self.last_clock.iter().cloned());
        Ok(fields)
    }

    fn warning_activity(
        &self,
        room: &Room<'_>,
        state: actors::warning::state::WarningState,
        warning: Option<&played::warning::Output>,
    ) -> Result<Vec<Observation>, Outcome> {
        let current = self.footprint.model_phase(state.phase)?;
        let defeat = warning
            .and_then(|output| output.activation)
            .map(|activation| activation.defeat);
        let music = warning
            .and_then(|output| output.music.as_ref())
            .map(|request| request.delay.get());
        let stroke = match warning.and_then(|output| output.stroke) {
            Some(_) => 1,
            None => 0,
        };
        Ok(Vec::from([
            outcome("phase", &current)?,
            named("glow", i64::from(state.glow.get())),
            outcome("stage", &ObservedStage::Known(room.state.station.stage))?,
            outcome(
                "main-boss",
                &CeresDefeat::MainBoss.outcome(&room.progress.defeated),
            )?,
            outcome("defeat-offer", &defeat)?,
            outcome("music", &music)?,
            named("stroke", stroke),
        ]))
    }

    pub(crate) fn clock(
        &mut self,
        frame: &Frame<'_>,
        room_video: &played::room_video::RoomVideo,
    ) -> Result<ClockObservations, Outcome> {
        let record = frame.current;
        match crate::replay::hud::countdown_origin(&record.wram)? {
            hud::Countdown::Begun(countdown) => self.begun_clock(frame, room_video, countdown),
            hud::Countdown::Dormant => {
                self.last_clock.clear();
                Ok(ClockObservations::default())
            }
        }
    }

    fn begun_clock(
        &mut self,
        frame: &Frame<'_>,
        room_video: &played::room_video::RoomVideo,
        countdown: hud::BegunCountdown,
    ) -> Result<ClockObservations, Outcome> {
        let observations = clock::fields(
            frame.current,
            room_video,
            countdown,
            frame.passing.timing.publishes,
        )?;
        self.last_clock.clone_from(&observations.actual);
        Ok(observations)
    }
}

fn progress_failure() -> Outcome {
    data_failure(None, "Ceres warning progress")
}

fn art_loaded(turn: u16) -> usize {
    let first_shared_transfer = 7;
    if turn >= first_shared_transfer {
        usize::from(turn).saturating_add(1)
    } else {
        usize::from(turn)
    }
}

fn letter_start(letter: data::assets::ridley_warning::Letter) -> Option<usize> {
    let _ = letter.glyph?;
    Some(tiles::warning_text_span(letter.place, 1)?.start)
}

struct PhaseChange {
    previous: native::Phase,
    current: native::Phase,
}

impl Footprint {
    fn model_phase(&self, phase: WarningPhase) -> Result<native::Phase, Outcome> {
        match phase {
            WarningPhase::WarningReady => Ok(native::Phase::Ready),
            WarningPhase::SettingArt(progress) => Ok(native::Phase::Art(
                u16::try_from(progress.get()).map_err(|_| progress_failure())?,
            )),
            WarningPhase::Heading(left) => Ok(native::Phase::Heading(u16::from(left.get()))),
            WarningPhase::Typing(WarningTypingProgress::Running(cursor)) => {
                self.typing(cursor).ok_or_else(progress_failure)
            }
            WarningPhase::EscapeReady => Ok(native::Phase::EscapeReady),
            WarningPhase::Escape => Ok(native::Phase::Escape),
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(_))
            | WarningPhase::SubtitleWait { .. } => Err(progress_failure()),
        }
    }

    fn typing(&self, cursor: Cursor) -> Option<native::Phase> {
        let count = match cursor {
            Cursor {
                at: At::On(index), ..
            } => index.0.checked_add(1),
            clip::START => Some(0),
            Cursor {
                at: At::Before(_), ..
            } => None,
        }?;
        let printed = self
            .english
            .get(..count)?
            .iter()
            .filter(|cell| matches!(cell, native::TextCell::Letter(_)))
            .count();
        Some(native::Phase::Typing {
            consumed: u16::try_from(count).ok()?,
            wait: cursor.hold.get().checked_sub(1)?,
            beat: if printed % 2 == 1 {
                native::StrokeBeat::Audible
            } else {
                native::StrokeBeat::Silent
            },
        })
    }
}

fn outcome<T: serde::Serialize>(field: &str, value: &T) -> Result<Observation, Outcome> {
    Observation::encoded(&format!("ridley.warning.{field}"), value)
}

fn named(field: &str, value: i64) -> Observation {
    Observation::quantity(format!("ridley.warning.{field}"), value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Footprint {
    sheets: Vec<Range<usize>>,
    heading: Range<usize>,
    english: Vec<native::TextCell>,
}

impl Footprint {
    fn new(rom: import::rom::Lorom<'_>) -> Option<Self> {
        Some(Self {
            sheets: native::transfers(rom)?,
            heading: 0x50cb..0x50d4,
            english: native::text_cells(rom)?,
        })
    }

    fn loaded(&self, phase: native::Phase) -> usize {
        match phase {
            native::Phase::Ready => 0,
            native::Phase::Art(turn) => art_loaded(turn),
            native::Phase::Heading(_)
            | native::Phase::Typing { .. }
            | native::Phase::EscapeReady
            | native::Phase::Escape => self.sheets.len(),
        }
    }

    fn text_writes(&self, previous: native::Phase, current: native::Phase) -> Range<usize> {
        use native::{Phase, TextCell};
        match (previous, current) {
            (Phase::Art(_), Phase::Heading(_)) => self.heading.clone(),
            (
                Phase::Typing {
                    consumed: index, ..
                },
                Phase::Typing { consumed, .. },
            ) if consumed > index => match self.english.get(usize::from(index)) {
                Some(&TextCell::Letter(at)) => at..at.saturating_add(1),
                _ => 0..0,
            },
            _ => 0..0,
        }
    }

    fn check_writes(
        &self,
        cut: u64,
        PhaseChange { previous, current }: PhaseChange,
        output: Option<&played::warning::Output>,
    ) -> Result<(), Outcome> {
        let expected = self
            .sheets
            .get(self.loaded(previous)..self.loaded(current))
            .ok_or_else(|| data_failure(Some(cut), "Ceres warning transfers"))?;
        let art: Vec<Option<usize>> = output
            .into_iter()
            .flat_map(|warning| &warning.art)
            .map(|patch| tiles::warning_sheet_span(patch).map(|span| span.start))
            .collect();
        let transferred: Vec<Option<usize>> =
            expected.iter().map(|span| Some(span.start)).collect();
        if art == transferred {
            self.check_text(cut, PhaseChange { previous, current }, output)
        } else {
            Err(Outcome::Difference {
                cut,
                field: "ridley.warning.art".into(),
            })
        }
    }

    fn check_text(
        &self,
        cut: u64,
        PhaseChange { previous, current }: PhaseChange,
        output: Option<&played::warning::Output>,
    ) -> Result<(), Outcome> {
        let text: Vec<Option<usize>> = output
            .into_iter()
            .flat_map(|warning| &warning.text)
            .copied()
            .map(letter_start)
            .collect();
        let written: Vec<Option<usize>> = self.text_writes(previous, current).map(Some).collect();
        if text == written {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "ridley.warning.text".into(),
            })
        }
    }

    fn loaded_art(&self, phase: native::Phase) -> &[Range<usize>] {
        self.sheets.get(..self.loaded(phase)).unwrap_or_default()
    }

    const fn caption_heading(&self, phase: native::Phase) -> Option<&Range<usize>> {
        match phase {
            native::Phase::Ready | native::Phase::Art(_) => None,
            native::Phase::Heading(_)
            | native::Phase::Typing { .. }
            | native::Phase::EscapeReady
            | native::Phase::Escape => Some(&self.heading),
        }
    }

    fn consumed_letters(&self, phase: native::Phase) -> usize {
        match phase {
            native::Phase::Ready | native::Phase::Art(_) | native::Phase::Heading(_) => 0,
            native::Phase::Typing { consumed, .. } => usize::from(consumed),
            native::Phase::EscapeReady | native::Phase::Escape => self.english.len(),
        }
    }

    fn captions(&self, phase: native::Phase, plane: WarningPlane) -> Vec<usize> {
        self.caption_heading(phase)
            .cloned()
            .into_iter()
            .flatten()
            .chain(
                self.english
                    .iter()
                    .take(self.consumed_letters(phase))
                    .filter_map(|cell| match (cell, plane) {
                        (native::TextCell::Blank(_), WarningPlane::Unadmitted) => None,
                        (
                            &native::TextCell::Letter(position)
                            | &native::TextCell::Blank(position),
                            _,
                        ) => Some(position),
                    }),
            )
            .collect()
    }
}

#[cfg(test)]
mod tests;
