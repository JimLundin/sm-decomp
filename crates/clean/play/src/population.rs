use sound::PopulationSoundOffers;
use types::{Hit, Hitbox, Position, WholeEnergy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulationOpportunity {
    BeforePlayer,
    BeforeExport,
    AfterExport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactGeometry {
    Available,
    Withheld,
}

impl From<bool> for ContactGeometry {
    fn from(available: bool) -> Self {
        if available {
            Self::Available
        } else {
            Self::Withheld
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerPresence {
    Ordinary(ContactGeometry),
    Passage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopulationView {
    pub start: Position,
    pub presence: PlayerPresence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopulationOffer {
    pub opportunity: PopulationOpportunity,
    pub view: PopulationView,
}

impl PopulationOffer {
    #[must_use]
    pub const fn contact_geometry(&self) -> ContactGeometry {
        match self.view.presence {
            PlayerPresence::Ordinary(geometry) => geometry,
            PlayerPresence::Passage => ContactGeometry::Withheld,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopulationHit {
    pub hit: Hit,
    pub worth: WholeEnergy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameStartBlocking(pub Vec<Hitbox>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationEncounter {
    pub hit: Option<PopulationHit>,
    pub blocking: FrameStartBlocking,
}

impl PopulationEncounter {
    pub const QUIET: Self = Self {
        hit: None,
        blocking: FrameStartBlocking(Vec::new()),
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerCandidate<C, D> {
    pub candidate: C,
    pub deferred: D,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationReceipt<C, D> {
    pub owner: OwnerCandidate<C, D>,
    pub encounter: PopulationEncounter,
    pub sounds: PopulationSoundOffers,
}

pub trait PopulationTurn {
    type Inputs;
    type Candidate;
    type Deferred;
    type Refusal;

    fn turn(
        self,
        offer: PopulationOffer,
        inputs: &mut Self::Inputs,
    ) -> Result<PopulationReceipt<Self::Candidate, Self::Deferred>, Self::Refusal>;
}
