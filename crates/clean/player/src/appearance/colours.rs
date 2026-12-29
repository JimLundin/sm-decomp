use crate::pose::{Action, Body, LandedFrom, Part, PoseSet, Turn};
use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::suit::Suit;
use types::{Item, Set, bounded_quantity};

use crate::appearance::inputs::{Figure, GrappleActivity, Inputs};

const MOST_HURT_COUNT: u16 = 59;

bounded_quantity! {
    pub struct HurtCount(Bounded<u8, 0, MOST_HURT_COUNT>) as u8;
}

impl HurtCount {
    pub const NONE: Self = Self(Bounded::LOWEST);
    pub const STRUCK: Self = Self(Bounded::constant::<1>());
    pub const MOST: u8 = Self(Bounded::HIGHEST).get();

    #[must_use]
    pub const fn frames(self) -> u8 {
        self.get()
    }

    #[must_use]
    pub const fn is_pulsing(self) -> bool {
        self.0.predecessor().is_some()
    }

    #[must_use]
    pub fn next(self) -> Self {
        Self::new(self.get().saturating_add(1)).unwrap_or(Self::NONE)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisorDelay(u8);

impl VisorDelay {
    #[must_use]
    pub const fn new(ticks: u8) -> Self {
        Self(ticks)
    }

    #[must_use]
    pub const fn ticks(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisorStep(u8);

impl VisorStep {
    #[must_use]
    pub const fn new(entry: u8) -> Self {
        Self(entry)
    }

    #[must_use]
    pub const fn entry(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeGlowPosition(u8);

impl ChargeGlowPosition {
    pub const RESET: Self = Self(0);

    #[must_use]
    pub const fn new(picture: u8) -> Self {
        Self(picture)
    }

    #[must_use]
    pub const fn picture(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourSequences {
    pub visor_delay: VisorDelay,
    pub visor_step: VisorStep,
    pub charge_glow_position: ChargeGlowPosition,
}

pub(crate) const ORDINARY_READY: ColourSequences = ColourSequences {
    visor_delay: VisorDelay(1),
    visor_step: VisorStep(3),
    charge_glow_position: ChargeGlowPosition::RESET,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomColours {
    Standard,
    RedBackground,
    OrangeBackground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum LiquidLevel {
    Water,
    Lava,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum ColourEffect {
    StoredGlow,
    WeaponCharging,
    OverrideColours,
    SpecialColours,
    SpeedGlow,
}

const ADMITTED_DRY_MOVEMENTS: PoseSet = PoseSet::doing(
    Part::OneOf(&[Body::Upright]),
    &[
        Action::Running,
        Action::Still,
        Action::Moonwalking,
        Action::Jumping,
        Action::Turning(Turn::Jump),
        Action::Landing(LandedFrom::Jump),
    ],
);

const ORDINARY_SPIN: PoseSet = PoseSet::doing(Part::OneOf(&[Body::Upright]), &[Action::Spinning]);

fn is_reset_pose(figure: Figure, items: &Set<Item>) -> bool {
    ADMITTED_DRY_MOVEMENTS.has_pose(figure.pose)
        || (!items.contains(Item::ScrewAttack) && ORDINARY_SPIN.has_pose(figure.pose))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reading<T> {
    Read(T),
    Unreadable,
}

impl<T> Reading<T> {
    pub fn read(self) -> Result<T, Unrecognized> {
        match self {
            Self::Read(value) => Ok(value),
            Self::Unreadable => Err(Unrecognized::Unreadable),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PulseObservations {
    pub suit: Reading<Suit>,
    pub grapple: Reading<GrappleActivity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteObservations {
    pub completed_suit: Reading<Suit>,
    pub pulse: PulseObservations,
    pub room_colours: Reading<RoomColours>,
    pub levels: Reading<Set<LiquidLevel>>,
    pub effects: Reading<Set<ColourEffect>>,
}

impl PaletteObservations {
    fn admit_ordinary_reset(
        &self,
        figure: Figure,
        items: &Set<Item>,
        hurt: HurtCount,
    ) -> Result<DryColourReset, Unrecognized> {
        let suit = self.completed_suit.read()?;
        let grapple = self.pulse.grapple.read()?;
        let room_colours = self.room_colours.read()?;
        let levels = self.levels.read()?;
        let effects = self.effects.read()?;
        if is_reset_pose(figure, items)
            && !hurt.is_pulsing()
            && suit == Suit::Power
            && room_colours == RoomColours::Standard
            && levels.is_empty()
            && grapple == GrappleActivity::Dormant
            && effects.is_empty()
        {
            Ok(DryColourReset::Applied)
        } else {
            Ok(DryColourReset::Refused)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteOpportunity {
    Absent,
    Observed(PaletteObservations),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DryColourReset {
    Applied,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unrecognized {
    Unreadable,
}

pub(super) struct DryColours {
    pub(super) sequences: ColourSequences,
    pub(super) outcome: Option<Result<DryColourReset, Unrecognized>>,
}

#[must_use]
pub(super) fn ordinary_dry_colours(
    sequences: ColourSequences,
    opportunity: PaletteOpportunity,
    inputs: &Inputs,
    hurt: HurtCount,
) -> DryColours {
    let PaletteOpportunity::Observed(observed) = opportunity else {
        return DryColours {
            sequences,
            outcome: None,
        };
    };
    let reset =
        observed.admit_ordinary_reset(inputs.figure_after, inputs.items.switched_on(), hurt);
    let next_sequences = if reset == Ok(DryColourReset::Applied) {
        ORDINARY_READY
    } else {
        sequences
    };
    DryColours {
        sequences: next_sequences,
        outcome: Some(reset),
    }
}
