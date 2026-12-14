use std::cmp::Reverse;

use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::program::{self, At, Cursor, Flow, Frames, NoRow, Program, Step, StepIndex};

use crate::ceres::picture::{
    Displacement, DrawView, EFFECT_SLOT_COUNT, EffectSlot, FigureId, FigureRequest, PreScrollView,
    RoomPoint, ShaftPictureOrder,
};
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

/// The program family of an effect clip: each show is a figure held for whole turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectFigures {}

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

/// A burst's content: one or more figure shows, each with its hold, followed by End.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectClip(Program<EffectFigures>);

impl EffectClip {
    /// The clip showing `first` and then each of `rest`, ending after the final figure.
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

    /// Mounts a program only when it has the clip's shape.
    #[must_use]
    pub fn new(program: Program<EffectFigures>) -> Option<Self> {
        let (end, shows) = program.0.split_last()?;
        let shaped = matches!(end, Step::End)
            && !shows.is_empty()
            && shows.iter().all(|step| matches!(step, Step::Show { .. }));
        shaped.then_some(Self(program))
    }

    #[must_use]
    pub const fn program(&self) -> &Program<EffectFigures> {
        &self.0
    }

    /// Whether a restored cursor is one this clip's play can reach: waiting before the first
    /// show with a hold of one, or on a show with at most its content hold, with no repeat count.
    #[must_use]
    pub fn admits(&self, cursor: Cursor) -> bool {
        if cursor.counter.is_some() {
            return false;
        }
        match cursor.at {
            At::Before(step) => step == FIRST_SHOW && cursor.hold == Frames::ONE,
            At::On(step) => match self.0.0.get(step.0) {
                Some(Step::Show { hold, .. }) => cursor.hold <= *hold,
                Some(
                    Step::Goto(_)
                    | Step::Repeat { .. }
                    | Step::Signal(_)
                    | Step::Spawn(_)
                    | Step::Family(_)
                    | Step::End,
                )
                | None => false,
            },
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

/// The cursor of a burst that has arrived but shows no figure yet.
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

/// A restored pool refused because an occupied slot's cursor is not one its mounted clip admits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InadmissibleEffect {
    pub slot: EffectSlot,
}

impl core::fmt::Display for InadmissibleEffect {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "effect {:?} has a cursor its clip does not admit",
            self.slot
        )
    }
}

impl core::error::Error for InadmissibleEffect {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectSlots(pub [Option<ActiveEffect>; EFFECT_SLOT_COUNT]);

impl EffectSlots {
    /// Admits a saved pool against its mounted clips, or names the first slot refused.
    pub fn restore(saved: Self, clips: &EffectClips) -> Result<Self, InadmissibleEffect> {
        let refused = saved.0.iter().enumerate().find_map(|(index, slot)| {
            let effect = (*slot)?;
            let admitted = clips[effect.burst.kind].admits(effect.cursor);
            (!admitted).then(|| EffectSlot::new(index)).flatten()
        });
        refused.map_or(Ok(saved), |slot| Err(InadmissibleEffect { slot }))
    }

    pub fn accept(&mut self, bursts: impl IntoIterator<Item = Burst>) {
        let empty = self.0.iter_mut().rev().filter(|slot| slot.is_none());
        for (slot, burst) in empty.zip(bursts) {
            *slot = Some(ActiveEffect {
                burst,
                cursor: WAITING,
            });
        }
    }

    pub fn advance(&mut self, view: PreScrollView, clips: &EffectClips) {
        for slot in &mut self.0 {
            *slot = slot.and_then(|effect| effect.advance(view, &clips[effect.burst.kind]));
        }
    }

    pub fn pictures<'a>(
        &'a self,
        view: DrawView,
        shake: Displacement,
        clips: &'a EffectClips,
    ) -> impl Iterator<Item = FigureRequest> + 'a {
        self.0
            .iter()
            .enumerate()
            .rev()
            .filter_map(move |(slot, effect)| {
                (*effect)?.picture(EffectSlot(slot), (view, shake), clips)
            })
    }
}

impl ActiveEffect {
    fn picture(
        self,
        slot: EffectSlot,
        (view, shake): (DrawView, Displacement),
        clips: &EffectClips<'_>,
    ) -> Option<FigureRequest> {
        let EffectPhase::Showing { frame, .. } = self.phase else {
            return None;
        };
        let origin = self.burst.centre.relative_to(view.0).shifted(shake);
        if !origin.in_picture_window() {
            return None;
        }
        Some(FigureRequest {
            figure: clips[self.burst.kind].frame(frame)?.figure,
            origin,
            order: ShaftPictureOrder::Effect(Reverse(slot)),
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
