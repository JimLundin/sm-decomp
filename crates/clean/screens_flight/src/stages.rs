use core::num::Wrapping;

use types::brightness::{Blanking, Brightness, Level};
use types::flight::{
    Angle, DriftingSprite, FadeFrames, FlightSprites, FlightStage, Keystroke, LabelProgress,
    LabelStep, MusicRequest, ORIGIN, Plane, Scene, SceneSetup, SceneTurn, SpritePlacement,
    StarRush, State, TuneDelay, TypedLetter, VortexLook, VortexSprite, Zoom, place_at,
};
use types::{Colour, Fixed, Pair, Parts};

use crate::rules::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicQueue {
    TrackWaits,
    Clear,
}

pub struct StageEvents {
    pub typed: Option<TypedLetter>,
    pub music: Vec<MusicRequest>,
}

impl StageEvents {
    const NONE: Self = Self {
        typed: None,
        music: Vec::new(),
    };

    const fn typing(typed: Option<TypedLetter>) -> Self {
        Self {
            typed,
            music: Vec::new(),
        }
    }
}

const CERES_FLIGHT_TUNE: [MusicRequest; 2] = [
    MusicRequest::LoadCeresFlightTune(TuneDelay(8)),
    MusicRequest::PlayCeresFlightTune(TuneDelay(14)),
];

const RUSH_ZOOM_STEP: i16 = -16;
const TURN_ZOOM: u16 = 32;

struct ZoomBand {
    below: u16,
    step: i16,
}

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
const PLANE_DRIFT_LEFT: Fixed = Wrapping(8192);

const FLASH_WHITE: Colour = Colour::from_channels([31, 31, 31]);

const PLANE_AT_REST: Plane = Plane {
    angle: Angle::SQUARE,
    zoom: Zoom::AT_SIZE,
    position: ORIGIN,
};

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

const fn appear(state: &mut State, music: MusicQueue) {
    match music {
        MusicQueue::TrackWaits => {}
        MusicQueue::Clear => {
            state.stage = FlightStage::RushingIn;
            state.brightness = Brightness::FULLY_UP;
        }
    }
}

fn rush_in(state: &mut State, turn: &SceneTurn) {
    if state.plane.zoom.get() >= TURN_ZOOM {
        state.plane.zoom = state.plane.zoom.shifted(RUSH_ZOOM_STEP);
    } else {
        turn_away(state, turn);
    }
}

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

fn placed(placement: SpritePlacement) -> DriftingSprite {
    DriftingSprite {
        place: place_at(placement.place),
        drift: placement.drift,
        wrap: placement.wrap,
    }
}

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

fn faded(flash: Colour) -> Colour {
    Colour::from_channels(flash.channels().map(|level| level.saturating_sub(1)))
}

fn station_comes_into_view(
    state: &mut State,
    label: &[LabelStep],
    rules: Rules,
) -> Option<TypedLetter> {
    state.plane = PLANE_AT_REST;
    begin_step(state, label, 0, rules)
}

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

fn fade_out(state: &mut State, rules: Rules) {
    darken(state, rules);
    if state.brightness == Brightness::DARK {
        end(state);
    }
}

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

fn end(state: &mut State) {
    state.stage = FlightStage::Done;
    state.plane = Plane::CLEARED;
    state.sprites = FlightSprites::default();
    state.fade_count = FadeFrames::ZERO;
}
