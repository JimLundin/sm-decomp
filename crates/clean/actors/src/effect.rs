use std::cmp::Reverse;

use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::program::{self, At, Cursor, Flow, Frames, NoRow, Program, Step, StepIndex};

use crate::ceres::picture::{
    Displacement, DrawView, EFFECT_SLOT_COUNT, EffectSlot, FigureId, FigureRequest, PreScrollView,
    RoomPoint, ShaftPictureOrder,
};
use crate::slots::{Family, Placement, Slots, TurnOrder, Turned};

const LIFETIME_MAX: i16 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BurstKind {
    Smoke,
    SmallExplosion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Burst {
    pub kind: BurstKind,
    pub centre: RoomPoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectFigures {}

impl program::Family for EffectFigures {
    type Shows = FigureId;
    type Hold = Frames;
    type Signal = NoRow;
    type Spawn = NoRow;
    type Own = NoRow;
}

struct ContentHolds;

impl program::Owner<EffectFigures> for ContentHolds {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, _own: &NoRow) -> Flow {
        Flow::End
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectClip(Program<EffectFigures>);

impl EffectClip {
    #[must_use]
    pub fn showing(
        first: (FigureId, Frames),
        rest: impl IntoIterator<Item = (FigureId, Frames)>,
    ) -> Self {
        let shows = core::iter::once(first)
            .chain(rest)
            .map(|(shows, hold)| Step::Show { shows, hold });
        Self(Program(shows.chain([Step::End]).collect()))
    }

    fn admits(&self, cursor: Cursor) -> bool {
        match cursor.at {
            At::Before(_) => cursor == WAITING,
            At::On(step) => {
                cursor.counter.is_none()
                    && matches!(
                        self.0.0.get(step.0),
                        Some(Step::Show { hold, .. }) if cursor.hold <= *hold
                    )
            }
        }
    }

    fn after_turn(&self, cursor: Cursor) -> Option<Cursor> {
        program::run(cursor, &self.0, &mut ContentHolds).after
    }

    fn figure(&self, cursor: Cursor) -> Option<FigureId> {
        self.0.showing(cursor).copied()
    }
}

pub type EffectClips = enum_map::EnumMap<BurstKind, EffectClip>;

const FIRST_SHOW: StepIndex = StepIndex(0);

pub const WAITING: Cursor = Cursor {
    at: At::Before(FIRST_SHOW),
    hold: Frames::ONE,
    counter: None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveEffect {
    pub burst: Burst,
    pub cursor: Cursor,
}

impl ActiveEffect {
    fn advance(mut self, view: PreScrollView, clip: &EffectClip) -> Option<Self> {
        let origin = self.burst.centre.relative_to(view.0);
        if !(0..=LIFETIME_MAX).contains(&origin.x) || !(0..=LIFETIME_MAX).contains(&origin.y) {
            return None;
        }
        self.cursor = clip.after_turn(self.cursor)?;
        Some(self)
    }
}

/// The shaft's stationary bursts: highest-free placement and descending turns.
const SHAFT_BURSTS: Family = Family {
    placement: Placement::HighestFree,
    turns: TurnOrder::Descending,
};

pub type EffectPlaces = [Option<ActiveEffect>; EFFECT_SLOT_COUNT];

/// The shaft row of actor slots. It retains exactly its 18 places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "EffectPlaces", into = "EffectPlaces")]
pub struct EffectSlots(Slots<ActiveEffect, EFFECT_SLOT_COUNT>);

impl Default for EffectSlots {
    fn default() -> Self {
        Self(Slots::new(SHAFT_BURSTS))
    }
}

impl From<EffectPlaces> for EffectSlots {
    fn from(places: EffectPlaces) -> Self {
        Self(Slots::restored(SHAFT_BURSTS, places))
    }
}

impl From<EffectSlots> for EffectPlaces {
    fn from(slots: EffectSlots) -> Self {
        *slots.places()
    }
}

impl EffectSlots {
    #[must_use]
    pub const fn places(&self) -> &EffectPlaces {
        self.0.places()
    }

    #[must_use]
    pub fn admitted_by(&self, clips: &EffectClips) -> bool {
        self.0
            .occupied()
            .all(|(_, effect)| clips[effect.burst.kind].admits(effect.cursor))
    }

    pub fn accept(&mut self, bursts: impl IntoIterator<Item = Burst>) {
        self.0.place(bursts.into_iter().map(|burst| ActiveEffect {
            burst,
            cursor: WAITING,
        }));
    }

    pub fn advance(&mut self, view: PreScrollView, clips: &EffectClips) {
        self.0
            .take_turns(|_, effect| Turned::alone(effect.advance(view, &clips[effect.burst.kind])));
    }

    pub fn pictures<'a>(
        &'a self,
        view: DrawView,
        shake: Displacement,
        clips: &'a EffectClips,
    ) -> impl Iterator<Item = FigureRequest> + 'a {
        self.0.occupied().rev().filter_map(move |(slot, effect)| {
            effect.picture(EffectSlot(slot.index()), (view, shake), clips)
        })
    }
}

impl ActiveEffect {
    fn picture(
        self,
        slot: EffectSlot,
        (view, shake): (DrawView, Displacement),
        clips: &EffectClips,
    ) -> Option<FigureRequest> {
        let figure = clips[self.burst.kind].figure(self.cursor)?;
        let origin = self.burst.centre.relative_to(view.0).shifted(shake);
        if !origin.in_picture_window() {
            return None;
        }
        Some(FigureRequest {
            figure,
            origin,
            order: ShaftPictureOrder::Effect(Reverse(slot)),
        })
    }
}
