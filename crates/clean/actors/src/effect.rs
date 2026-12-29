use std::cmp::Reverse;

use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::program::clip::{self, Clip};
use types::program::{Cursor, Frames, Program, Step};

use crate::shaft::picture::{
    Displacement, DrawView, EFFECT_SLOT_COUNT, EffectSlot, FigureId, FigureRequest, PreScrollView,
    RoomPoint, ShaftPictureOrder,
};
use crate::slots::{self, Placement, Slot, Slots, TurnOrder, Turned};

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
pub struct EffectShow {
    pub figure: FigureId,
    pub hold: Frames,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectClip(Program<Clip<FigureId>>);

impl EffectClip {
    #[must_use]
    pub fn showing(first: EffectShow, rest: &[EffectShow]) -> Self {
        let shows = core::iter::once(first)
            .chain(rest.iter().copied())
            .map(|EffectShow { figure, hold }| clip::show(figure, hold));
        Self(Program(shows.chain([Step::End]).collect()))
    }

    fn after_turn(&self, cursor: Cursor) -> Option<Cursor> {
        clip::run(cursor, &self.0).after
    }

    fn figure(&self, cursor: Cursor) -> Option<FigureId> {
        self.0.showing(cursor).copied()
    }

    fn can_admit(&self, cursor: Cursor) -> bool {
        clip::can_admit(cursor, &self.0)
    }
}

pub type EffectClips = enum_map::EnumMap<BurstKind, EffectClip>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveEffect {
    pub burst: Burst,
    pub cursor: Cursor,
}

#[derive(Clone, Copy)]
struct SeenFrom {
    view: DrawView,
    shake: Displacement,
}

impl ActiveEffect {
    fn picture(
        &self,
        slot: slots::Slot,
        seen: SeenFrom,
        clips: &EffectClips,
    ) -> Option<FigureRequest> {
        let origin = seen.view.on_screen(self.burst.centre) + seen.shake;
        let figure = clips[self.burst.kind].figure(self.cursor)?;
        Some(FigureRequest {
            figure,
            origin,
            order: ShaftPictureOrder::Effect(Reverse(EffectSlot::new(slot.index())?)),
        })
    }

    fn advance(self, view: PreScrollView, clip: &EffectClip) -> Option<Self> {
        let origin = view.on_screen(self.burst.centre);
        if !(0..=LIFETIME_MAX).contains(&origin.x) || !(0..=LIFETIME_MAX).contains(&origin.y) {
            None
        } else {
            let cursor = clip.after_turn(self.cursor)?;
            Some(Self {
                burst: self.burst,
                cursor,
            })
        }
    }
}

const SHAFT_BURSTS: slots::Family = slots::Family {
    placement: Placement::HighestFree,
    turns: TurnOrder::Descending,
};

pub type EffectPlaces = [Option<ActiveEffect>; EFFECT_SLOT_COUNT];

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
        let &places = slots.places();
        places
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
            .into_iter()
            .all(|(_, effect)| clips[effect.burst.kind].can_admit(effect.cursor))
    }

    pub fn accept(&mut self, bursts: &[Burst]) {
        self.0.place(
            bursts
                .iter()
                .map(|&burst| ActiveEffect {
                    burst,
                    cursor: clip::START,
                })
                .collect(),
        );
    }

    pub fn advance(&mut self, view: PreScrollView, clips: &EffectClips) {
        for slot in self.0.turn_order() {
            self.advance_slot(slot, view, clips);
        }
    }

    fn advance_slot(&mut self, slot: Slot, view: PreScrollView, clips: &EffectClips) {
        if let Some(effect) = self.0.take(slot) {
            let clip = &clips[effect.burst.kind];
            self.0
                .settle(slot, Turned::alone(effect.advance(view, clip)));
        }
    }

    #[must_use]
    pub fn pictures(
        &self,
        view: DrawView,
        shake: Displacement,
        clips: &EffectClips,
    ) -> Vec<FigureRequest> {
        let seen = SeenFrom { view, shake };
        self.0
            .occupied()
            .into_iter()
            .rev()
            .filter_map(|(at, effect)| effect.picture(at, seen, clips))
            .filter(|request| request.origin.is_in_picture())
            .collect()
    }
}
