//! One frame of the flight, in the order that matters, and what it hands the others.

use types::Colour;
use types::arrival::ArrivalState;
use types::brightness::Brightness;
use types::flight::{
    FlightStage, MusicRequest, Scene, State, TypedLetter, WholePlace, whole_pixels,
};
use types::sprite_budget::Draw;

use crate::drawing::{DrawnSprite, budget_draws, drawn};
use crate::plane::{PlaneTransform, transform};
use crate::rules::Rules;
use crate::sprites::{alternate, drift, rush};
use crate::stages::{MusicQueue, StageEvents, advance};

/// How many times a frame draws the game's random number, for game-random to carry out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraws {
    /// No draw.
    Zero,
    /// One draw.
    One,
}

/// What the flight hands the others this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    /// Spec: `PlaneTransforms`. The plane's transformation, to the renderer's plane.
    pub transform: PlaneTransform,
    /// Spec: `PlaneTransforms`. The scroll: the whole pixels of the plane's position.
    pub scroll: WholePlace,
    /// The flash as it stands, to the renderer's colour blend.
    pub flash: Colour,
    /// Spec: `SpritesDrawFrontToBack`. The sprites drawn, front first, each with its pieces
    /// placed, to the sprite drawing.
    pub sprites: Vec<DrawnSprite>,
    /// Spec: `SpritesDrawFrontToBack`. One capped draw per sprite drawn with pieces, in order,
    /// to the budget of pieces.
    pub budget: Vec<Draw>,
    /// Spec: `EachFrameDrawsOnce`. The draws of the game's random number this frame.
    pub random_draws: RandomDraws,
    /// Spec: `LabelIsTyped`. The letter typed as its step began this frame, to the tile writing.
    pub typed: Option<TypedLetter>,
    /// The screen's brightness, to the renderer.
    pub brightness: Brightness,
    /// Spec: `FlightIsMadeReady`. The music requests this frame, in order, to audio: load and
    /// play the Ceres flight tune on the frame the flight is made ready, none on any other.
    pub music: Vec<MusicRequest>,
    /// Spec: `FlightEnds`. Whether the flight is done: the next frame starts the new game.
    pub done: bool,
}

/// Runs one frame of the flight, its steps in the order that matters.
///
/// The random number is drawn as the frame's work begins, and the vortex takes its other look
/// (so one the turn places this frame shows its first). Then the stage's step; then the stars'
/// rush if the stage is then `RushingIn` (so they rush on the frame the picture appears, and are
/// gone before they would rush on the turn's); then every placed sprite's drift (so the turn's
/// sprites drift on the frame they are placed); then the transformation, the scroll and the
/// sprites drawn from what the frame left.
pub fn step(state: &mut State, scene: &Scene, music: MusicQueue, rules: Rules) -> FrameReport {
    let random_draws = random_draws(state.stage);
    alternate(&mut state.sprites);
    let StageEvents {
        typed,
        music: requests,
    } = advance(state, scene, music, rules);
    if state.stage == FlightStage::RushingIn {
        rush(&mut state.sprites, &mut state.plane);
    }
    drift(&mut state.sprites);
    let sprites = drawn(&state.sprites, &scene.looks);
    FrameReport {
        transform: transform(&state.plane),
        scroll: whole_pixels(state.plane.position),
        flash: state.flash,
        budget: budget_draws(&sprites),
        sprites,
        random_draws,
        typed,
        brightness: state.brightness,
        music: requests,
        done: state.stage == FlightStage::Done,
    }
}

/// Spec: `EachFrameDrawsOnce`. Every frame of the flight draws the random number once, from its
/// first to its last; once it is done the frame's draw is the new game's.
fn random_draws(stage: FlightStage) -> RandomDraws {
    if stage == FlightStage::Done {
        RandomDraws::Zero
    } else {
        RandomDraws::One
    }
}

/// Spec: `FlightEnds`. Once the flight is done, the State the new game begins with.
///
/// The flight's next frame of work is the new game's: the arrival begins with the screen's
/// brightness as the flight left it, and the flight is not played again. While it plays, there
/// is no new game yet.
#[must_use]
pub fn new_game(state: &State) -> Option<ArrivalState> {
    (state.stage == FlightStage::Done).then(|| ArrivalState::new_game(state.brightness))
}
