use crate::fading::fades;
use crate::music::AFTER_ITS_SET;
use core::num::Wrapping;

use crate::flight::state::{
    DriftingSprite, FlightSprites, FlightStage, Keystroke, LabelProgram, Scene, SceneSetup,
    SpritePlacement, StarRush, State, TypedLetter, VortexSprite, place_at,
};
use render::Colour;
use render::light::{Progress, ScreenLight};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use sound::{MusicAdmission, MusicReply, MusicRequest, MusicSet, MusicTrack};
use types::program::{self, Cursor};
use types::{Fixed, Pair, Parts};

use crate::fade_rhythm::Rules;
use crate::flight::sprites::vortex_turn;
use types::program::clip;

pub(crate) struct StageEvents {
    pub typed: Option<TypedLetter>,
    pub music: Vec<MusicRequest>,
    pub music_sample: Option<MusicReply>,
}

impl StageEvents {
    const NONE: Self = Self {
        typed: None,
        music: Vec::new(),
        music_sample: None,
    };

    const fn typing(typed: Option<TypedLetter>) -> Self {
        Self {
            typed,
            music: Vec::new(),
            music_sample: None,
        }
    }
}

const FLIGHT_IS_MADE_READY: [MusicRequest; 2] = MusicRequest::set_then_track(
    MusicSet::CERES,
    MusicTrack::STATION_THEME,
    AFTER_ITS_SET,
    MusicAdmission::KeepAtSeven,
);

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

const PLANE_AT_REST: PlanePose =
    PlanePose::at(PlaneAngle::SQUARE, PlaneZoom::AT_SIZE, Pair { x: 0, y: 0 });

pub(crate) fn advance(
    state: &mut State,
    scene: &Scene,
    music: &MusicReply,
    rules: Rules,
) -> StageEvents {
    match state.stage {
        FlightStage::FlyingAway => StageEvents::typing(fly_away(state, scene, rules)),
        FlightStage::Label(progress) => {
            StageEvents::typing(type_label(state, progress, &scene.label, rules))
        }
        FlightStage::Starting => make_ready(state, &scene.setup),
        FlightStage::WaitingForMusic => appear(state, music),
        FlightStage::RushingIn => {
            rush_in(state, scene);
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
    state.pose = PlanePose::at(setup.angle, setup.zoom, setup.plane);
    state.sprites = FlightSprites {
        rushing_stars: Some(StarRush {
            place: place_at(setup.stars),
            speed: setup.speed,
        }),
        ..FlightSprites::default()
    };
    state.flash = Colour::BLACK;
    state.brightness = ScreenLight::BLACK;
    StageEvents {
        typed: None,
        music: FLIGHT_IS_MADE_READY.to_vec(),
        music_sample: None,
    }
}

fn appear(state: &mut State, music: &MusicReply) -> StageEvents {
    if !music.waiting.is_waiting() {
        state.stage = FlightStage::RushingIn;
        state.brightness = ScreenLight::FULL;
    }
    StageEvents {
        music_sample: Some(music.clone()),
        ..StageEvents::NONE
    }
}

fn rush_in(state: &mut State, scene: &Scene) {
    if state.pose.zoom.get() >= TURN_ZOOM {
        state.pose.zoom = state.pose.zoom.shifted(RUSH_ZOOM_STEP);
    } else {
        turn_away(state, scene);
    }
}

fn turn_away(state: &mut State, scene: &Scene) {
    let turn = &scene.turn;
    let scroll = state.pose.scroll;
    state.stage = FlightStage::FlyingAway;
    state.pose = PlanePose::at(turn.angle, state.pose.zoom, turn.plane);
    state.pose.scroll.x = state.pose.scroll.x.with_sub(scroll.x.sub());
    state.pose.scroll.y = state.pose.scroll.y.with_sub(scroll.y.sub());
    state.flash = FLASH_WHITE;
    state.sprites = FlightSprites {
        rushing_stars: None,
        drifting: turn.sprites.map(|_, placement| placement.map(placed)),
        vortex: turn.vortex.map(|placement| VortexSprite {
            motion: placed(placement),
            cursor: vortex_turn(clip::START, &scene.vortex),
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
    state.pose.scroll.x -= PLANE_DRIFT_LEFT;
    let zoom = state.pose.zoom;
    let Some(band) = AWAY_BANDS.iter().find(|band| zoom.get() < band.below) else {
        return station_comes_into_view(state, &scene.label, rules);
    };
    state.pose.zoom = zoom.shifted(band.step);
    None
}

fn faded(flash: Colour) -> Colour {
    Colour::from_channels(flash.channels().map(|level| level.saturating_sub(1)))
}

fn station_comes_into_view(
    state: &mut State,
    label: &LabelProgram,
    rules: Rules,
) -> Option<TypedLetter> {
    state.pose = PLANE_AT_REST;
    type_label(state, clip::START, label, rules)
}

fn type_label(
    state: &mut State,
    cursor: Cursor,
    label: &LabelProgram,
    rules: Rules,
) -> Option<TypedLetter> {
    let ran = clip::run(cursor, label);
    if let Some(after) = ran.after {
        state.stage = FlightStage::Label(after);
    } else {
        state.stage = FlightStage::FadingOut;
        state.fade_count = rules.rhythm;
    }
    ran.handed.iter().find_map(|event| match event {
        program::Event::Show {
            shows: Keystroke::Letter(letter),
            ..
        } => Some(*letter),
        program::Event::Show {
            shows: Keystroke::Pause,
            ..
        }
        | program::Event::Signal(_)
        | program::Event::Spawn(_) => None,
    })
}

fn fade_out(state: &mut State, rules: Rules) {
    if fades(
        &mut state.brightness,
        &mut state.fade_count,
        rules.picture_darkens(),
    ) == Progress::Done
    {
        end(state);
    }
}

fn end(state: &mut State) {
    state.stage = FlightStage::Done;
    state.pose = PlanePose::CLEARED;
    state.sprites = FlightSprites::default();
}
