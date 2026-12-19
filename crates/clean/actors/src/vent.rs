pub mod puff;
mod reach;

use core::num;
use core::num::Wrapping;

use types::bounded::Bounded;
use types::bounded_quantity;
use types::ceres_shaft::ShaftView;
use types::{Hit, Pair, PushFrames, Px, Side, part_below};

use crate::clock::{ActorClock, Participation};
use crate::population::contact::Her;
use crate::population::rules::Rules;
use crate::vent::puff::{Puff, PuffFigure, VentFacing};
use crate::vent::reach::Reach;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VentMount {
    Facing(VentFacing),
    ShaftLeft,
    ShaftRight,
}

const FIRST_PUFF_WAITS: u8 = 32;
const LONGEST_FIRST_PUFF_WAIT: u16 = 32;
const WINDOW_LEFT: Px = Wrapping(8);
const WINDOW_RIGHT: Px = Wrapping(264);
const WINDOW_TOP: Px = Wrapping(8);
const WINDOW_BOTTOM: Px = Wrapping(248);
const PUSH_FRAMES: u8 = 5;
const PUSH: PushFrames = match PushFrames::new(PUSH_FRAMES) {
    Some(push) => push,
    None => panic!("the puff's push is within the longest push"),
};

bounded_quantity! {
    pub struct FirstPuffWait(Bounded<u8, 1, LONGEST_FIRST_PUFF_WAIT>) as u8;
}

impl FirstPuffWait {
    #[must_use]
    pub const fn runs(self) -> u8 {
        self.get()
    }

    const fn drawn(random: u16) -> Self {
        let [low, _] = random.to_le_bytes();
        match Self::new(low.wrapping_rem(FIRST_PUFF_WAITS).saturating_add(1)) {
            Some(wait) => wait,
            None => Self(Bounded::HIGHEST),
        }
    }

    const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VentPhase {
    AwaitingFirstPuff(FirstPuffWait),
    Placed(FirstPuffWait),
    Puffing(Puff),
    Resting(num::NonZeroU8),
}

impl VentPhase {
    const fn stepped(self, rest: num::NonZeroU8) -> Self {
        match self {
            Self::Placed(wait) => Self::AwaitingFirstPuff(wait),
            Self::AwaitingFirstPuff(wait) => match wait.less_one() {
                Some(wait) => Self::AwaitingFirstPuff(wait),
                None => Self::Puffing(Puff::COMES),
            },
            Self::Puffing(puff) => match puff.ran() {
                Some(puff) => Self::Puffing(puff),
                None => Self::Resting(rest),
            },
            Self::Resting(runs) => match num::NonZeroU8::new(runs.get().saturating_sub(1)) {
                Some(runs) => Self::Resting(runs),
                None => Self::Puffing(Puff::COMES),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Vent {
    pub facing: VentFacing,
    pub position: Pair<Px>,
    pub phase: VentPhase,
}

impl Vent {
    #[must_use]
    pub const fn place(facing: VentFacing, position: Pair<Px>, random: u16) -> Self {
        Self {
            facing,
            position,
            phase: VentPhase::Placed(FirstPuffWait::drawn(random)),
        }
    }

    #[must_use]
    pub const fn shown_puff_figure(&self) -> Option<PuffFigure> {
        match self.phase {
            VentPhase::Puffing(puff) => Some(puff.figure()),
            VentPhase::AwaitingFirstPuff(_) | VentPhase::Placed(_) | VentPhase::Resting(_) => None,
        }
    }

    #[must_use]
    pub const fn shown(&self) -> bool {
        self.shown_puff_figure().is_some()
    }

    fn in_view(self, camera: Pair<Px>) -> bool {
        let Pair { x, y } = self.position;
        !part_below((x + WINDOW_LEFT).0, camera.x.0)
            && !part_below((camera.x + WINDOW_RIGHT).0, x.0)
            && !part_below((y + WINDOW_TOP).0, camera.y.0)
            && !part_below((camera.y + WINDOW_BOTTOM).0, y.0)
    }

    fn reach(self) -> Option<Reach> {
        match self.phase {
            VentPhase::Placed(_) => Some(Reach::of_placed(self.position)),
            VentPhase::Puffing(puff) => Reach::of_puff(puff.figure(), self.facing, self.position),
            VentPhase::AwaitingFirstPuff(_) | VentPhase::Resting(_) => None,
        }
    }

    fn hit(self, her: &Her) -> Option<Hit> {
        if !her.unprotected() || !self.reach()?.touches(her) {
            return None;
        }
        let right = !part_below(her.position.x.0, self.position.x.0);
        Some(Hit {
            side: if right { Side::Right } else { Side::Left },
            push: PUSH,
        })
    }

    pub(crate) fn run(
        &mut self,
        camera: Pair<Px>,
        her: Option<&Her>,
        rules: &Rules,
    ) -> Option<Hit> {
        if !self.in_view(camera) {
            return None;
        }
        self.run_in_view(her, rules)
    }

    fn run_in_view(&mut self, her: Option<&Her>, rules: &Rules) -> Option<Hit> {
        let hit = her.and_then(|her| self.hit(her));
        self.phase = self.phase.stepped(rules.steam_rest);
        hit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountedVentParticipation {
    Ran { touch: Option<Hit> },
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VentTurn {
    Unmounted { touch: Option<Hit> },
    Mounted(MountedVentParticipation),
}

impl MountedVentParticipation {
    #[must_use]
    pub const fn participation(self) -> Participation {
        match self {
            Self::Ran { .. } => Participation::Ran,
            Self::Skipped => Participation::Skipped,
        }
    }
}

impl VentTurn {
    #[must_use]
    pub const fn mounted(self) -> Option<MountedVentParticipation> {
        match self {
            Self::Mounted(result) => Some(result),
            Self::Unmounted { .. } => None,
        }
    }

    #[must_use]
    pub const fn touch(self) -> Option<Hit> {
        match self {
            Self::Unmounted { touch } | Self::Mounted(MountedVentParticipation::Ran { touch }) => {
                touch
            }
            Self::Mounted(MountedVentParticipation::Skipped) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VentDrawOffset(pub Pair<i32>);

impl VentDrawOffset {
    pub const ZERO: Self = Self(Pair { x: 0, y: 0 });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MountedVent {
    pub clock: ActorClock,
    pub vent: Vent,
    pub offset: VentDrawOffset,
}

impl MountedVent {
    #[must_use]
    pub const fn new(vent: Vent) -> Self {
        Self {
            clock: ActorClock::PLACED,
            vent,
            offset: VentDrawOffset::ZERO,
        }
    }

    pub fn run(
        &mut self,
        (camera, view): (Pair<Px>, ShaftView),
        her: Option<&Her>,
        rules: &Rules,
    ) -> MountedVentParticipation {
        if !self.vent.in_view(camera) {
            return MountedVentParticipation::Skipped;
        }
        self.clock.advance(Participation::Ran);
        self.offset = projected_vent_offset(self.vent.position, view);
        MountedVentParticipation::Ran {
            touch: self.vent.run_in_view(her, rules),
        }
    }
}

fn projected_vent_offset(anchor: Pair<Px>, view: ShaftView) -> VentDrawOffset {
    const AFFINE_UNIT: i32 = 256;
    let right = i32::from(anchor.x.0).wrapping_sub(i32::from(view.pivot.x.0));
    let up = i32::from(view.pivot.y.0).wrapping_sub(i32::from(anchor.y.0));
    let [diagonal, cross, ..] = view.matrix.map(i32::from);
    let scaled = |coefficient: i32, distance: i32| {
        coefficient.wrapping_mul(distance).div_euclid(AFFINE_UNIT)
    };
    VentDrawOffset(Pair {
        x: scaled(diagonal, right)
            .wrapping_add(scaled(cross, up))
            .wrapping_sub(right),
        y: up
            .wrapping_sub(scaled(cross.wrapping_neg(), right))
            .wrapping_sub(scaled(diagonal, up)),
    })
}

pub fn run_vents(
    vents: &mut [Vent],
    camera: Pair<Px>,
    her: Option<&Her>,
    rules: &Rules,
) -> Option<Hit> {
    vents.iter_mut().fold(None, |hit, vent| {
        let touch = vent.run(camera, her, rules);
        hit.or(touch)
    })
}
