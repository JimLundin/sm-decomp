use core::num;

use crate::bosses::ridley::getaway::progress::{
    FlybyBabyBeat, FlybyProgress, FlybyTurn, FlybyWingBeat, GetawayState, OutOfTheWay,
};
use crate::population::inputs::GameFrames;
use enum_map::{Enum, EnumMap};
use render::Colour;
use sound::{CueId, EffectOffer};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum FlybyColourUpdate {
    Keep,
    Publish,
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
pub struct GetawayEffects {
    pub stage: Option<Stage>,
    pub sound: Option<EffectOffer>,
    pub push: Option<OutOfTheWay>,
    pub quake: Option<QuakeRequest>,
    pub view: GetawayView,
}

pub(super) struct FlybyStep {
    pub(super) next: GetawayState,
    pub(super) effects: GetawayEffects,
}

pub(super) fn step(
    state: GetawayState,
    finished: GameFrames,
    content: &FlybyContent,
) -> Option<FlybyStep> {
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
    let quiet = GetawayEffects {
        stage: None,
        sound: None,
        push: None,
        quake: None,
        view: GetawayView::Room,
    };
    let effects = match shown {
        0 => GetawayEffects {
            stage: Some(Stage::Getaway),
            sound: Some(EffectOffer::usual(CueId::RidleyGetaway)),
            ..quiet
        },
        BEFORE_PASS => GetawayEffects {
            push: Some(OutOfTheWay),
            quake: Some(PASS_QUAKE),
            ..quiet
        },
        _ => quiet,
    };
    let Some(current_frame) = frame else {
        return Some(FlybyStep {
            next: GetawayState::WarningReady,
            effects,
        });
    };
    let mut progress = FlybyProgress {
        shown: num::NonZeroUsize::MIN.saturating_add(shown),
        scroll: Pair {
            x: scroll.x.wrapping_add(current_frame.shift.x),
            y: scroll.y.wrapping_add(current_frame.shift.y),
        },
        turn: FlybyTurn(turn.0.wrapping_add(TURN_STEP)),
        beats,
    };
    let view = picture(&mut progress, current_frame.zoom, finished, content);
    Some(FlybyStep {
        next: GetawayState::FlyingPast(progress),
        effects: GetawayEffects { view, ..effects },
    })
}

fn picture(
    progress: &mut FlybyProgress,
    zoom: FlybyZoom,
    GameFrames(finished): GameFrames,
    content: &FlybyContent,
) -> GetawayView {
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
    let [first_shade, ..] = &content.body_shades;
    GetawayView::Flyby {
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
            .unwrap_or(*first_shade),
        baby_look,
        wing_look,
    }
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
    let scaled = |phase| sine(phase).saturating_mul(i32::from(zoom.units())) / COEFFICIENT_SCALE;
    let s = scaled(angle);
    let c = scaled(angle.wrapping_add(QUARTER_TURN));
    [c, s, s.saturating_neg(), c]
}
