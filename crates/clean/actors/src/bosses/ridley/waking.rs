use enum_map::EnumMap;
use render::{Colour, SeenColours};
use types::bounded::Bounded;

use crate::bosses::ridley::baby::{BabyColours, BabyProgram};
use crate::bosses::ridley::flyby::FlybyContent;
use crate::bosses::ridley::getaway::GetawayContent;
use crate::bosses::ridley::picture_program::{
    PictureProgramKind, RidleyPictureProgram, RidleyPictures,
};
use crate::refusal::ContentRefused;

const EYE_COLOURS: usize = 3;
const BODY_COLOURS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct EyeColours(pub [Colour; EYE_COLOURS]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BodyColours(pub [Colour; BODY_COLOURS]);

impl BodyColours {
    pub const BLACK: Self = Self([Colour::BLACK; BODY_COLOURS]);
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FadeSets<T> {
    first: T,
    rest: Vec<T>,
}

impl<T: Copy> FadeSets<T> {
    #[must_use]
    pub fn new(sets: Vec<T>) -> Option<Self> {
        let mut colour_sets = sets.into_iter();
        let first = colour_sets.next()?;
        Some(Self {
            first,
            rest: colour_sets.collect(),
        })
    }

    #[must_use]
    pub const fn count(&self) -> usize {
        self.rest.len().saturating_add(1)
    }

    #[must_use]
    pub fn get(&self, place: u16) -> Option<T> {
        let Some(after_first) = place.checked_sub(1) else {
            return Some(self.first);
        };
        self.rest.get(usize::from(after_first)).copied()
    }

    #[must_use]
    pub fn last(&self) -> T {
        let &Self { first, .. } = self;
        self.rest.last().copied().unwrap_or(first)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RidleyContent {
    pub baby_program: BabyProgram,
    pub baby_sets: EnumMap<BabyColours, SeenColours>,
    pub eye_steps: FadeSets<EyeColours>,
    pub body_sets: FadeSets<BodyColours>,
    pub getaway: GetawayContent,
    pub flyby: FlybyContent,
    #[serde(flatten)]
    pub pictures: RidleyPictures,
}

impl RidleyContent {
    #[must_use]
    pub const fn picture_program(&self, program: PictureProgramKind) -> &RidleyPictureProgram {
        self.pictures.program(program)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct RemainingTurns<const LONGEST: u16>(Bounded<u8, 0, LONGEST>);

impl<const LONGEST: u16> TryFrom<u8> for RemainingTurns<LONGEST> {
    type Error = ContentRefused;

    fn try_from(runs: u8) -> Result<Self, Self::Error> {
        Self::new(runs).ok_or(ContentRefused::RemainingTurns)
    }
}

impl<const LONGEST: u16> RemainingTurns<LONGEST> {
    pub const FULL: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn new(runs: u8) -> Option<Self> {
        match Bounded::<u8, 0, LONGEST>::new(runs) {
            Some(count) => Some(Self(count)),
            None => None,
        }
    }

    #[must_use]
    pub const fn runs(self) -> u8 {
        self.0.get()
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        match self.0.predecessor() {
            Some(runs) => Some(Self(runs)),
            None => None,
        }
    }
}

const READY_RUNS: u16 = 4;
const ROAR_RUNS: u16 = 252;

pub type ReadyWait = RemainingTurns<READY_RUNS>;
pub type RoarWait = RemainingTurns<ROAR_RUNS>;
