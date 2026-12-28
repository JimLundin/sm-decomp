use core::num;

use crate::bosses::ridley::getaway::progress::{
    FlybyBabyBeat, FlybyBeats, FlybyProgress, FlybyTurn, FlybyWingBeat, GetawayState, OutOfTheWay,
};
use crate::population::inputs::GameFrames;
use enum_map::{Enum, EnumMap};
use render::Colour;
use sound::{CueId, EffectOffer};
use types::bounded::add_words;
use types::bounded_quantity;
use types::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize};
use types::{Pair, Picture};

use crate::population::stage::Stage;
use render::plane::PlaneAngle;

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

struct FlybyPresentation {
    progress: FlybyProgress,
    view: GetawayView,
}

impl FlybyPresentation {
    const fn with_effects(self, effects: GetawayEffects) -> FlybyStep {
        FlybyStep {
            next: GetawayState::FlyingPast(self.progress),
            effects: GetawayEffects {
                view: self.view,
                ..effects
            },
        }
    }
}

pub(super) fn step(
    state: GetawayState,
    finished: GameFrames,
    content: &FlybyContent,
) -> Option<FlybyStep> {
    match state {
        GetawayState::GetawayReady(beats) => Some(content.start(beats, finished)),
        GetawayState::FlyingPast(progress) => Some(content.continue_flight(progress, finished)),
        GetawayState::WarningReady => None,
    }
}

impl GetawayEffects {
    const QUIET_ROOM: Self = Self {
        stage: None,
        sound: None,
        push: None,
        quake: None,
        view: GetawayView::Room,
    };
}

impl FlybyContent {
    fn body_colours(&self, zoom: FlybyZoom) -> [Colour; COLOURS_PER_SHADE] {
        let shade = usize::from(zoom.units() / SCALE);
        let &[first_shade, ..] = &self.body_shades;
        self.body_shades.get(shade).copied().unwrap_or(first_shade)
    }

    fn start(&self, beats: FlybyBeats, finished: GameFrames) -> FlybyStep {
        let frame = self.path.first;
        let effects = GetawayEffects {
            stage: Some(Stage::Getaway),
            sound: Some(EffectOffer::usual(CueId::RidleyGetaway)),
            ..GetawayEffects::QUIET_ROOM
        };
        let progress = FlybyProgress {
            shown: num::NonZeroUsize::MIN,
            scroll: frame.scroll_from(INITIAL_SCROLL),
            turn: FlybyTurn(1 + TURN_STEP),
            beats,
        };
        frame
            .present(progress, finished, self)
            .with_effects(effects)
    }

    fn continue_flight(&self, progress: FlybyProgress, finished: GameFrames) -> FlybyStep {
        let shown = progress.shown.get();
        let effects = if shown == BEFORE_PASS {
            GetawayEffects {
                push: Some(OutOfTheWay),
                quake: Some(PASS_QUAKE),
                ..GetawayEffects::QUIET_ROOM
            }
        } else {
            GetawayEffects::QUIET_ROOM
        };
        match self.path.rest.get(shown - 1) {
            Some(&frame) => {
                let FlybyTurn(turn) = progress.turn;
                let moved = FlybyProgress {
                    shown: progress.shown.saturating_add(1),
                    scroll: frame.scroll_from(progress.scroll),
                    turn: FlybyTurn(add_words(turn, TURN_STEP).value.get()),
                    ..progress
                };
                frame.present(moved, finished, self).with_effects(effects)
            }
            None => FlybyStep {
                next: GetawayState::WarningReady,
                effects,
            },
        }
    }
}

impl FlybyFrame {
    const fn scroll_from(self, scroll: Pair<i16>) -> Pair<i16> {
        Pair {
            x: add_words(scroll.x.cast_unsigned(), self.shift.x.cast_unsigned())
                .value
                .get()
                .cast_signed(),
            y: add_words(scroll.y.cast_unsigned(), self.shift.y.cast_unsigned())
                .value
                .get()
                .cast_signed(),
        }
    }

    fn present(
        self,
        progress: FlybyProgress,
        GameFrames(finished): GameFrames,
        content: &FlybyContent,
    ) -> FlybyPresentation {
        let FlybyBeats { baby, wings } = progress.beats;
        let baby_advance = if finished.is_multiple_of(BABY_PERIOD) {
            Some(next_baby(baby))
        } else {
            None
        };
        let baby_look = baby_advance.map(|beat| content.baby_picture(beat));
        let wing_advance = if finished.is_multiple_of(WING_PERIOD) {
            Some(next_wings(wings))
        } else {
            None
        };
        let wing_look = wing_advance.map(|beat| content.wing_looks[beat]);
        let view = GetawayView::Flyby {
            transform: FlybyTransform {
                scroll: progress.scroll,
                pivot: PIVOT,
                matrix: matrix(progress.turn, self.zoom),
            },
            zoom: self.zoom,
            body_colours: content.body_colours(self.zoom),
            baby_look,
            wing_look,
        };
        let beats = FlybyBeats {
            baby: baby_advance.unwrap_or(baby),
            wings: wing_advance.unwrap_or(wings),
        };
        FlybyPresentation {
            progress: FlybyProgress { beats, ..progress },
            view,
        }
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

fn matrix(FlybyTurn(turn): FlybyTurn, zoom: FlybyZoom) -> [i32; 4] {
    let [_, high] = turn.to_le_bytes();
    let angle = PlaneAngle(high);
    let scaled =
        |ratio| i32::from(ratio).saturating_mul(i32::from(zoom.units())) / COEFFICIENT_SCALE;
    let s = scaled(angle.sine());
    let c = scaled(angle.cosine());
    [c, s, s.saturating_neg(), c]
}
