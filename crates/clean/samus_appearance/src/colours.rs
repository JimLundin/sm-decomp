use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::{Action, Body, Item, LandedFrom, Set, Turn};

use crate::inputs::{Figure, GrappleActivity, Inputs, Suit};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct HurtCount(u8);

impl TryFrom<u8> for HurtCount {
    type Error = &'static str;
    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("the hurt count must be from 0 to 59")
    }
}

impl From<HurtCount> for u8 {
    fn from(count: HurtCount) -> Self {
        count.frames()
    }
}

impl HurtCount {
    pub const NONE: Self = Self(0);
    pub const STRUCK: Self = Self(1);
    pub const MOST: u8 = 59;

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= Self::MOST {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn pulsing(self) -> bool {
        self.0 > Self::NONE.0
    }

    #[must_use]
    pub fn next(self) -> Self {
        Self::new(self.0.saturating_add(1)).unwrap_or(Self::NONE)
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

pub const ORDINARY_READY: ColourSequences = ColourSequences {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrewAttackPremise {
    Either,
    SwitchedOff,
}

impl ScrewAttackPremise {
    const fn holds(self, screw_attack_on: bool) -> bool {
        match self {
            Self::Either => true,
            Self::SwitchedOff => !screw_attack_on,
        }
    }
}

const ADMITTED_BODY: Body = Body::Upright;

const ADMITTED_DRY_MOVEMENTS: &[(Action, ScrewAttackPremise)] = &[
    (Action::Running, ScrewAttackPremise::Either),
    (Action::Still, ScrewAttackPremise::Either),
    (Action::Moonwalking, ScrewAttackPremise::Either),
    (Action::Jumping, ScrewAttackPremise::Either),
    (Action::Turning(Turn::Jump), ScrewAttackPremise::Either),
    (
        Action::Landing(LandedFrom::Jump),
        ScrewAttackPremise::Either,
    ),
    (Action::Spinning, ScrewAttackPremise::SwitchedOff),
];

fn admits_dry_movement(figure: Figure, screw_attack_on: bool) -> bool {
    figure.pose.body == ADMITTED_BODY
        && ADMITTED_DRY_MOVEMENTS.iter().any(|&(action, premise)| {
            action == figure.pose.action && premise.holds(screw_attack_on)
        })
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
            Self::Unreadable => Err(Unrecognized),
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
    pub pulse: PulseObservations,
    pub room_colours: Reading<RoomColours>,
    pub levels: Reading<Set<LiquidLevel>>,
    pub effects: Reading<Set<ColourEffect>>,
}

impl PaletteObservations {
    fn admit_ordinary_reset(
        &self,
        figure: Figure,
        screw_attack_on: bool,
        hurt: HurtCount,
    ) -> Result<bool, Unrecognized> {
        let suit = self.pulse.suit.read()?;
        let grapple = self.pulse.grapple.read()?;
        let room_colours = self.room_colours.read()?;
        let levels = self.levels.read()?;
        let effects = self.effects.read()?;
        Ok(admits_dry_movement(figure, screw_attack_on)
            && !hurt.pulsing()
            && suit == Suit::Power
            && room_colours == RoomColours::Standard
            && levels.values().all(|present| !present)
            && grapple == GrappleActivity::Dormant
            && effects.values().all(|active| !active))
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
pub struct Unrecognized;

pub type DryColourOutcome = Result<DryColourReset, Unrecognized>;

#[must_use]
pub fn ordinary_dry_colours(
    sequences: ColourSequences,
    opportunity: PaletteOpportunity,
    inputs: &Inputs,
    hurt: HurtCount,
) -> (ColourSequences, Option<DryColourOutcome>) {
    let screw_attack_on = inputs.items[Item::ScrewAttack];
    let PaletteOpportunity::Observed(observed) = opportunity else {
        return (sequences, None);
    };
    match observed.admit_ordinary_reset(inputs.figure_after, screw_attack_on, hurt) {
        Ok(true) => (ORDINARY_READY, Some(Ok(DryColourReset::Applied))),
        Ok(false) => (sequences, Some(Ok(DryColourReset::Refused))),
        Err(unrecognized) => (sequences, Some(Err(unrecognized))),
    }
}
