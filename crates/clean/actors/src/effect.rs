use core::num;
use std::cmp::Reverse;

use enum_map::Enum;
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipFrame {
    pub figure: FigureId,
    pub duration: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectClip<'a> {
    pub first: ClipFrame,
    pub rest: &'a [ClipFrame],
}

impl EffectClip<'_> {
    fn frame(self, index: usize) -> Option<ClipFrame> {
        let Some(tail_index) = index.checked_sub(1) else {
            return Some(self.first);
        };
        self.rest.get(tail_index).copied()
    }
}

pub type EffectClips<'a> = enum_map::EnumMap<BurstKind, EffectClip<'a>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectPhase {
    Waiting,
    Showing {
        frame: usize,
        remaining: num::NonZeroU16,
    },
}

impl EffectPhase {
    fn advance(self, clip: EffectClip<'_>) -> Option<Self> {
        let Self::Showing { frame, remaining } = self else {
            return Self::starts(clip, 0);
        };
        if let Some(remaining) = num::NonZeroU16::new(remaining.get().saturating_sub(1)) {
            return Some(Self::Showing { frame, remaining });
        }
        Self::starts(clip, frame.checked_add(1)?)
    }

    fn starts(clip: EffectClip<'_>, frame: usize) -> Option<Self> {
        Some(Self::Showing {
            frame,
            remaining: clip.frame(frame)?.duration,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveEffect {
    pub burst: Burst,
    pub phase: EffectPhase,
}

impl ActiveEffect {
    fn advance(mut self, view: PreScrollView, clip: EffectClip<'_>) -> Option<Self> {
        let origin = self.burst.centre.relative_to(view.0);
        if !(0..=LIFETIME_MAX).contains(&origin.x) || !(0..=LIFETIME_MAX).contains(&origin.y) {
            return None;
        }
        self.phase = self.phase.advance(clip)?;
        Some(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectSlots(pub [Option<ActiveEffect>; EFFECT_SLOT_COUNT]);

impl EffectSlots {
    pub fn accept(&mut self, bursts: impl IntoIterator<Item = Burst>) {
        let empty = self.0.iter_mut().rev().filter(|slot| slot.is_none());
        for (slot, burst) in empty.zip(bursts) {
            *slot = Some(ActiveEffect {
                burst,
                phase: EffectPhase::Waiting,
            });
        }
    }

    pub fn advance(&mut self, view: PreScrollView, clips: &EffectClips<'_>) {
        for slot in &mut self.0 {
            *slot = slot.and_then(|effect| effect.advance(view, clips[effect.burst.kind]));
        }
    }

    pub fn pictures<'a>(
        &'a self,
        view: DrawView,
        shake: Displacement,
        clips: &'a EffectClips<'_>,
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
