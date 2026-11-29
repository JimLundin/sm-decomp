//! The gunship's flight to Ceres: dark while its music loads, the rush in, the turn, the flight
//! away, the station's label and the fade out (screens-flight).
//!
//! The flight runs ahead of the new game, with no room: a run starts here at the flight's first
//! frame, from the start below, and reads nothing of room play. It steps once per frame of work
//! that finished; a lag frame is the platform's and changes nothing of it. The frame of work
//! after the flight is done begins the new game, even if that frame has not yet finished.

mod picture;

pub use picture::{Fault as PictureFault, publish};

use super::{arrival, frame};
use screens_flight::{FrameReport, MusicQueue, RandomDraws, Rules, new_game, step};
use types::flight::{FlightStage, Scene, State};

/// How a frame ended: its work finished, with audio's reply as it began, or the frame lagged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    /// The frame's work finished; whether a track waited in audio's queue as it began.
    Finished(MusicQueue),
    /// The frame lagged: its work goes on into the next.
    Lagged,
}

/// A flight or the new game's dark preparation, with the frame owner's carried State.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Journey {
    /// The active scene's State.
    pub stage: Stage,
    /// The game's counters and random sequence.
    pub frame: frame::State,
    setup_already_drew: bool,
}

/// The scene that owns the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The flight through its last frame.
    Flight(State),
    /// The new game is preparing its start.
    Arrival(arrival::State),
}

/// Why a frame was not played. State is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The flight handed on. The room owner steps all later frames.
    RoomBegun,
    /// The flight handed on before it was done.
    HandedOn,
}

impl Journey {
    /// Begin the flight (`FlightBegins`) with the intro's clock, once the intro is done.
    #[must_use]
    pub fn after_intro(intro: &super::intro::State, frame: frame::State) -> Option<Self> {
        if intro.intro.stage != types::intro::IntroStage::Done {
            return None;
        }
        Some(Self::start(frame))
    }

    /// Begin the flight with the frame owner's State as the scene starts.
    #[must_use]
    pub fn start(frame: frame::State) -> Self {
        Self {
            stage: Stage::Flight(State::begins()),
            frame,
            setup_already_drew: false,
        }
    }

    /// Resume the unfinished setup whose opening draw is already in the frame State.
    #[must_use]
    pub fn resume_setup(frame: frame::State) -> Self {
        Self {
            setup_already_drew: true,
            ..Self::start(frame)
        }
    }

    /// Step the flight or its handoff into the dark preparation. The frame of work that
    /// changes scenes runs before the preparation's own frame of work. A finished flight
    /// frame returns its report, including the ordered music requests and their delays for audio.
    ///
    /// # Errors
    /// [`Fault::RoomBegun`] after the handoff to the new-game room owner.
    pub fn step(
        &mut self,
        begun: bool,
        end: FrameEnd,
        scene: &Scene,
        rules: Rules,
    ) -> Result<Option<FrameReport>, Fault> {
        let finishing = frame::finishing(matches!(end, FrameEnd::Finished(_)));
        let (report, drew) = match &mut self.stage {
            Stage::Flight(flight) if flight.stage == FlightStage::Done => {
                self.stage = Stage::Arrival(arrival::State::after_flight(
                    new_game(flight).ok_or(Fault::HandedOn)?,
                ));
                (None, begun)
            }
            Stage::Flight(flight) => {
                let report = played(flight, end, scene, rules);
                let draws = report
                    .as_ref()
                    .is_some_and(|report| report.random_draws == RandomDraws::One);
                // The resumed setup's draw is already in the frame State.
                let drew = draws && !std::mem::take(&mut self.setup_already_drew);
                (report, drew)
            }
            Stage::Arrival(_) => return Err(Fault::RoomBegun),
        };
        let random = if drew {
            frame::draw(self.frame.random)
        } else {
            self.frame.random
        };
        self.frame = self.frame.after(finishing, random);
        Ok(report)
    }
}

/// Play one frame of the flight. A lagged frame changes nothing and reports nothing.
fn played(state: &mut State, frame: FrameEnd, scene: &Scene, rules: Rules) -> Option<FrameReport> {
    let FrameEnd::Finished(music) = frame else {
        return None;
    };
    Some(step(state, scene, music, rules))
}

#[cfg(test)]
mod tests;
