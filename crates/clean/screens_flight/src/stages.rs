//! The flight's stages, each frame's step from where the scene has got to: made ready in the
//! dark, the picture appearing, the rush in and the turn, the flight away, the station's view and
//! its label, and the fade out to the end.

use core::num::Wrapping;

use types::brightness::{Blanking, Brightness, Level};
use types::flight::{
    Angle, DriftingSprite, FadeFrames, FlightSprites, FlightStage, Keystroke, LabelProgress,
    LabelStep, MusicRequest, ORIGIN, Plane, Scene, SceneSetup, SceneTurn, SpritePlacement,
    StarRush, State, TuneDelay, TypedLetter, VortexLook, VortexSprite, Zoom, place_at,
};
use types::{Colour, Fixed, Pair, Parts};

use crate::rules::Rules;

/// Whether a track waits to play in audio's queue of tracks as the frame's step runs: audio's
/// reply, borrowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicQueue {
    /// A track still waits: the flight waits in the dark.
    TrackWaits,
    /// No track waits.
    Clear,
}

/// What a stage's step hands the others this frame, as events.
pub struct StageEvents {
    /// Spec: `LabelIsTyped`. The letter typed as its step began, if one did.
    pub typed: Option<TypedLetter>,
    /// Spec: `FlightIsMadeReady`. The music requests for audio, in order; empty but on the frame
    /// the flight is made ready.
    pub music: Vec<MusicRequest>,
}

impl StageEvents {
    /// Nothing handed over: no letter typed and no music asked for.
    const NONE: Self = Self {
        typed: None,
        music: Vec::new(),
    };

    /// Only the letter typed, if any.
    const fn typing(typed: Option<TypedLetter>) -> Self {
        Self {
            typed,
            music: Vec::new(),
        }
    }
}

/// Spec: `FlightIsMadeReady`. As it is made ready, the flight asks audio to load its tune after
/// 8 frames, then to play it after 14.
const CERES_FLIGHT_TUNE: [MusicRequest; 2] = [
    MusicRequest::LoadCeresFlightTune(TuneDelay(8)),
    MusicRequest::PlayCeresFlightTune(TuneDelay(14)),
];

/// Spec: `GunshipRushesIn`. The zoom falls by this each frame of the rush.
const RUSH_ZOOM_STEP: i16 = -16;
/// Spec: `GunshipRushesIn`. Once the zoom is under this, the view turns.
const TURN_ZOOM: u16 = 32;

/// Spec: `GunshipFliesAway`. A band of zooms below `below`, in which the zoom grows by `step`
/// each frame.
struct ZoomBand {
    /// The band holds zooms under this.
    below: u16,
    /// How much the zoom grows each frame within it.
    step: i16,
}

/// Spec: `GunshipFliesAway`. The gunship shrinks slowly at first, then twice as fast; past the
/// last band the station comes into view.
const AWAY_BANDS: [ZoomBand; 2] = [
    ZoomBand {
        below: 3072,
        step: 16,
    },
    ZoomBand {
        below: 8192,
        step: 32,
    },
];
/// Spec: `GunshipFliesAway`. The plane drifts left by an eighth of a pixel each frame.
const PLANE_DRIFT_LEFT: Fixed = Wrapping(8192);

/// Spec: `ViewTurnsAway`. The white flash at the turn.
const FLASH_WHITE: Colour = Colour::from_channels([31, 31, 31]);

/// The plane put back square, at its size and at `(0, 0)` (`StationComesIntoView`).
const PLANE_AT_REST: Plane = Plane {
    angle: Angle::SQUARE,
    zoom: Zoom::AT_SIZE,
    position: ORIGIN,
};

/// The stage's step for this frame, and what it hands the others. Only the flight away (which may
/// bring the station's view) and the label type letters; only the first frame asks for music.
/// Once done, nothing of the flight changes here.
pub fn advance(state: &mut State, scene: &Scene, music: MusicQueue, rules: Rules) -> StageEvents {
    match state.stage {
        FlightStage::FlyingAway => StageEvents::typing(fly_away(state, scene, rules)),
        FlightStage::Label(progress) => {
            StageEvents::typing(type_label(state, progress, &scene.label, rules))
        }
        FlightStage::Starting => make_ready(state, &scene.setup),
        FlightStage::WaitingForMusic => {
            appear(state, music);
            StageEvents::NONE
        }
        FlightStage::RushingIn => {
            rush_in(state, &scene.turn);
            StageEvents::NONE
        }
        FlightStage::FadingOut => {
            fade_out(state, rules);
            StageEvents::NONE
        }
        FlightStage::Done => StageEvents::NONE,
    }
}

/// Spec: `FlightIsMadeReady`. The plane as the scene makes it ready, the rushing stars alone
/// placed, the flash black and the screen dark; the fade's count is left. The flight asks audio
/// to load its tune and then to play it.
fn make_ready(state: &mut State, setup: &SceneSetup) -> StageEvents {
    state.stage = FlightStage::WaitingForMusic;
    state.plane = Plane {
        angle: setup.angle,
        zoom: setup.zoom,
        position: place_at(setup.plane),
    };
    state.sprites = FlightSprites {
        rushing_stars: Some(StarRush {
            place: place_at(setup.stars),
            speed: setup.speed,
        }),
        ..FlightSprites::default()
    };
    state.flash = Colour::BLACK;
    state.brightness = Brightness::DARK;
    StageEvents {
        typed: None,
        music: CERES_FLIGHT_TUNE.to_vec(),
    }
}

/// Spec: `PictureAppears`. While a track waits nothing changes; once none does, the picture
/// comes on at full brightness and the rush begins.
const fn appear(state: &mut State, music: MusicQueue) {
    match music {
        MusicQueue::TrackWaits => {}
        MusicQueue::Clear => {
            state.stage = FlightStage::RushingIn;
            state.brightness = Brightness::FULLY_UP;
        }
    }
}

/// Spec: `GunshipRushesIn`. The zoom falls by 16 while it is at least 32; under 32 the view
/// turns.
fn rush_in(state: &mut State, turn: &SceneTurn) {
    if state.plane.zoom.get() >= TURN_ZOOM {
        state.plane.zoom = state.plane.zoom.shifted(RUSH_ZOOM_STEP);
    } else {
        turn_away(state, turn);
    }
}

/// Spec: `ViewTurnsAway`. The plane takes the turn's angle and whole pixels, keeping its
/// fractions and its zoom; the flash is white; the rushing stars go and the turn's sprites are
/// placed, fractions 0, the vortex in its first look (`VortexAlternates`).
fn turn_away(state: &mut State, turn: &SceneTurn) {
    let position = state.plane.position;
    let whole = place_at(turn.plane);
    state.stage = FlightStage::FlyingAway;
    state.plane.angle = turn.angle;
    state.plane.position = Pair {
        x: whole.x.with_sub(position.x.sub()),
        y: whole.y.with_sub(position.y.sub()),
    };
    state.flash = FLASH_WHITE;
    state.sprites = FlightSprites {
        rushing_stars: None,
        drifting: turn.sprites.map(|_, placement| placement.map(placed)),
        vortex: turn.vortex.map(|placement| VortexSprite {
            motion: placed(placement),
            look: VortexLook::First,
        }),
    };
}

/// A sprite of the turn as it is placed: at its place with fractions 0, with its drift and wrap.
fn placed(placement: SpritePlacement) -> DriftingSprite {
    DriftingSprite {
        place: place_at(placement.place),
        drift: placement.drift,
        wrap: placement.wrap,
    }
}

/// Spec: `FlashFades`, `GunshipFliesAway`. The flash fades a level; the gunship shrinks by its
/// band's step and drifts left; past the last band the station comes into view.
fn fly_away(state: &mut State, scene: &Scene, rules: Rules) -> Option<TypedLetter> {
    state.flash = faded(state.flash);
    let zoom = state.plane.zoom;
    let Some(band) = AWAY_BANDS.iter().find(|band| zoom.get() < band.below) else {
        return station_comes_into_view(state, &scene.label, rules);
    };
    state.plane.zoom = zoom.shifted(band.step);
    state.plane.position.x -= PLANE_DRIFT_LEFT;
    None
}

/// Spec: `FlashFades`. Each colour one level darker, stopping at 0.
fn faded(flash: Colour) -> Colour {
    Colour::from_channels(flash.channels().map(|level| level.saturating_sub(1)))
}

/// Spec: `StationComesIntoView`. The plane put back square and at its size, at `(0, 0)`; the
/// label's first step begins.
fn station_comes_into_view(
    state: &mut State,
    label: &[LabelStep],
    rules: Rules,
) -> Option<TypedLetter> {
    state.plane = PLANE_AT_REST;
    begin_step(state, label, 0, rules)
}

/// Spec: `LabelIsTyped`. The hold counts down; when it runs out, the next step begins.
fn type_label(
    state: &mut State,
    progress: LabelProgress,
    label: &[LabelStep],
    rules: Rules,
) -> Option<TypedLetter> {
    if progress.hold_left > 1 {
        state.stage = FlightStage::Label(LabelProgress {
            hold_left: progress.hold_left.saturating_sub(1),
            ..progress
        });
        return None;
    }
    begin_step(state, label, progress.step.saturating_add(1), rules)
}

/// Spec: `LabelIsTyped`. A step begins: its letter, if any, is typed and its hold starts. With
/// no such step the label is over, and the fade's count starts at the rhythm.
fn begin_step(
    state: &mut State,
    label: &[LabelStep],
    step: usize,
    rules: Rules,
) -> Option<TypedLetter> {
    let Some(next) = label.get(step) else {
        state.stage = FlightStage::FadingOut;
        state.fade_count = rules.rhythm;
        return None;
    };
    state.stage = FlightStage::Label(LabelProgress {
        step,
        hold_left: next.hold.get(),
    });
    match next.keystroke {
        Keystroke::Letter(letter) => Some(letter),
        Keystroke::Pause => None,
    }
}

/// Spec: `PictureDarkens`, then `FlightEnds`.
fn fade_out(state: &mut State, rules: Rules) {
    darken(state, rules);
    if state.brightness == Brightness::DARK {
        end(state);
    }
}

/// Spec: `PictureDarkens`. The count counts down; at 0 it starts again at the rhythm and the
/// picture darkens a level, blanked once it reaches black. A picture already at level 0 is left
/// as it is.
fn darken(state: &mut State, rules: Rules) {
    if let Some(left) = state.fade_count.counted_down() {
        state.fade_count = left;
        return;
    }
    state.fade_count = rules.rhythm;
    let Some(level) = state.brightness.level.darker() else {
        return;
    };
    state.brightness = Brightness {
        level,
        blanking: if level == Level::BLACK {
            Blanking::Blanked
        } else {
            Blanking::Shown
        },
    };
}

/// Spec: `FlightEnds`. The plane and the sprites cleared, the fade's count 0, the flash left:
/// the flight is done.
fn end(state: &mut State) {
    state.stage = FlightStage::Done;
    state.plane = Plane::CLEARED;
    state.sprites = FlightSprites::default();
    state.fade_count = FadeFrames::ZERO;
}
