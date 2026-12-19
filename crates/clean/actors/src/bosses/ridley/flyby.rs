use core::num;

use crate::bosses::ridley::getaway::progress::{
    FlybyBabyBeat, FlybyBeats, FlybyProgress, FlybyTurn, FlybyWingBeat, GetawayState, OutOfTheWay,
};
use crate::population::inputs::GameFrames;
use enum_map::{Enum, EnumMap};
use render::Colour;
use types::bounded_quantity;
use types::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize};
use types::{Pair, Picture};

use crate::bosses::ridley::angle::{QUARTER_TURN, WHOLE_TURN, sine};
use crate::population::stage::Stage;

const MAX_ZOOM: u16 = 2048;
const SCALE: u16 = 256;
const COEFFICIENT_SCALE: i32 = 256;
const SHADES: usize = 9;
const COLOURS_PER_SHADE: usize = 15;
const INITIAL_SCROLL: Pair<i16> = Pair { x: -128, y: 32 };
const TURN_STEP: u16 = 48;
const PIVOT: Pair<i16> = Pair { x: 64, y: 64 };
const BABY_PERIOD: u16 = 4;
const WING_PERIOD: u16 = 8;
const BEFORE_PASS: usize = 104;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct QuakeRequest {
    pub kind: QuakeKind,
    pub duration: QuakeDuration,
}

const PASS_QUAKE: QuakeRequest = QuakeRequest {
    kind: QuakeKind {
        reach: QuakeReach::Back,
        direction: QuakeDirection::Diagonal,
        size: QuakeSize::LARGE,
    },
    duration: QuakeDuration(64),
};

bounded_quantity! {
    pub struct FlybyZoom(Bounded<u16, 0, MAX_ZOOM>) as u16;
}

impl FlybyZoom {
    #[must_use]
    pub const fn units(self) -> u16 {
        self.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FlybyFrame {
    pub shift: Pair<i16>,
    pub zoom: FlybyZoom,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FlybyPath {
    pub first: FlybyFrame,
    pub rest: Vec<FlybyFrame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize)]
pub enum FlybyBabyLook {
    First,
    Middle,
    Third,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FlybyContent {
    pub path: FlybyPath,
    pub body_shades: [[Colour; COLOURS_PER_SHADE]; SHADES],
    pub baby_looks: EnumMap<FlybyBabyLook, Picture>,
    pub wing_looks: EnumMap<FlybyWingBeat, Picture>,
}

impl FlybyContent {
    #[must_use]
    pub fn baby_picture(&self, beat: FlybyBabyBeat) -> Picture {
        let look = match beat {
            FlybyBabyBeat::First => FlybyBabyLook::First,
            FlybyBabyBeat::ToThird | FlybyBabyBeat::ToFirst => FlybyBabyLook::Middle,
            FlybyBabyBeat::Third => FlybyBabyLook::Third,
        };
        self.baby_looks[look]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlybyTransform {
    pub scroll: Pair<i16>,
    pub pivot: Pair<i16>,
    pub matrix: [i32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetawayView {
    Flyby {
        transform: FlybyTransform,
        zoom: FlybyZoom,
        body_colours: [Colour; COLOURS_PER_SHADE],
        baby_look: Option<Picture>,
        wing_look: Option<Picture>,
    },
    Room,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlybyColourUpdate {
    Keep,
    Publish,
}

impl From<bool> for FlybyColourUpdate {
    fn from(publish: bool) -> Self {
        if publish { Self::Publish } else { Self::Keep }
    }
}

impl GetawayView {
    #[must_use]
    pub const fn colour_update(self) -> FlybyColourUpdate {
        match self {
            Self::Room => FlybyColourUpdate::Keep,
            Self::Flyby { .. } => FlybyColourUpdate::Publish,
        }
    }

    #[must_use]
    pub const fn transform(self) -> FlybyTransform {
        const ZERO: Pair<i16> = Pair { x: 0, y: 0 };
        match self {
            Self::Flyby { transform, .. } => transform,
            Self::Room => FlybyTransform {
                scroll: ZERO,
                pivot: ZERO,
                matrix: [0, 0, 0, 0],
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawaySound;

impl GetawaySound {
    pub const EFFECTS_CHANNEL: u8 = 2;
    pub const QUEUE_LIMIT: u8 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayEffects {
    pub stage: Option<Stage>,
    pub sound: Option<GetawaySound>,
    pub push: Option<OutOfTheWay>,
    pub quake: Option<QuakeRequest>,
    pub view: GetawayView,
}

pub(super) fn step(
    state: GetawayState,
    finished: GameFrames,
    content: &FlybyContent,
) -> Option<(GetawayState, GetawayEffects)> {
    let (shown, scroll, turn, beats, frame) = match state {
        GetawayState::GetawayReady(beats) => (
            0,
            INITIAL_SCROLL,
            FlybyTurn(1),
            beats,
            Some(&content.path.first),
        ),
        GetawayState::FlyingPast(progress) => (
            progress.shown.get(),
            progress.scroll,
            progress.turn,
            progress.beats,
            content.path.rest.get(progress.shown.get() - 1),
        ),
        GetawayState::WarningReady => return None,
    };
    let first = shown == 0;
    let passing = shown == BEFORE_PASS;
    let (next_state, view) = fitted_frame(frame, shown, (scroll, turn, beats), (finished, content));
    let (getaway_stage, sound) = if first {
        (Some(Stage::Getaway), Some(GetawaySound))
    } else {
        (None, None)
    };
    let (push, quake) = if passing {
        (Some(OutOfTheWay), Some(PASS_QUAKE))
    } else {
        (None, None)
    };
    Some((
        next_state,
        GetawayEffects {
            stage: getaway_stage,
            sound,
            push,
            quake,
            view,
        },
    ))
}

fn fitted_frame(
    frame: Option<&FlybyFrame>,
    shown: usize,
    (scroll, turn, beats): (Pair<i16>, FlybyTurn, FlybyBeats),
    (finished, content): (GameFrames, &FlybyContent),
) -> (GetawayState, GetawayView) {
    let Some(frame) = frame else {
        return (GetawayState::WarningReady, GetawayView::Room);
    };
    let progress = FlybyProgress {
        shown: num::NonZeroUsize::MIN.saturating_add(shown),
        scroll: Pair {
            x: scroll.x.wrapping_add(frame.shift.x),
            y: scroll.y.wrapping_add(frame.shift.y),
        },
        turn: FlybyTurn(turn.0.wrapping_add(TURN_STEP)),
        beats,
    };
    picture(progress, frame.zoom, finished, content)
}

fn picture(
    mut progress: FlybyProgress,
    zoom: FlybyZoom,
    GameFrames(finished): GameFrames,
    content: &FlybyContent,
) -> (GetawayState, GetawayView) {
    let baby_look = if finished.is_multiple_of(BABY_PERIOD) {
        progress.beats.baby = next_baby(progress.beats.baby);
        Some(content.baby_picture(progress.beats.baby))
    } else {
        None
    };
    let wing_look = if finished.is_multiple_of(WING_PERIOD) {
        progress.beats.wings = next_wings(progress.beats.wings);
        Some(content.wing_looks[progress.beats.wings])
    } else {
        None
    };
    let shade = usize::from(zoom.units() / SCALE);
    let view = GetawayView::Flyby {
        transform: FlybyTransform {
            scroll: progress.scroll,
            pivot: PIVOT,
            matrix: matrix(progress.turn, zoom),
        },
        zoom,
        body_colours: content
            .body_shades
            .get(shade)
            .copied()
            .unwrap_or(content.body_shades[0]),
        baby_look,
        wing_look,
    };
    (GetawayState::FlyingPast(progress), view)
}

const fn next_baby(beat: FlybyBabyBeat) -> FlybyBabyBeat {
    match beat {
        FlybyBabyBeat::First => FlybyBabyBeat::ToThird,
        FlybyBabyBeat::ToThird => FlybyBabyBeat::Third,
        FlybyBabyBeat::Third => FlybyBabyBeat::ToFirst,
        FlybyBabyBeat::ToFirst => FlybyBabyBeat::First,
    }
}

const fn next_wings(beat: FlybyWingBeat) -> FlybyWingBeat {
    match beat {
        FlybyWingBeat::First => FlybyWingBeat::Second,
        FlybyWingBeat::Second => FlybyWingBeat::First,
    }
}

fn matrix(turn: FlybyTurn, zoom: FlybyZoom) -> [i32; 4] {
    let angle = turn.0 / WHOLE_TURN;
    let scaled = |angle| sine(angle).saturating_mul(i32::from(zoom.units())) / COEFFICIENT_SCALE;
    let s = scaled(angle);
    let c = scaled(angle.wrapping_add(QUARTER_TURN));
    [c, s, s.saturating_neg(), c]
}
