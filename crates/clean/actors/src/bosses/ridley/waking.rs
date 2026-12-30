use enum_map::EnumMap;
use render::colour_effects::{BrokenContent, ColourEffect, Ending};
use render::{ActorOwner, Colour, ColourBand, ColourOwner, SeenColours};
use types::bounded::Bounded;
use types::program::StepIndex;

use crate::bosses::ridley::baby::{BabyColours, BabyProgram};
use crate::bosses::ridley::flyby::FlybyContent;
use crate::bosses::ridley::getaway::GetawayContent;
use crate::bosses::ridley::picture_program::{
    PictureProgramKind, RidleyPictureProgram, RidleyPictures,
};

const EYE_COLOURS: usize = 3;
pub(super) const BODY_COLOURS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fade {
    Eye(StepIndex),
    Body(StepIndex),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Fades {
    pub(super) eye: ColourEffect<ColourBand>,
    pub(super) body: ColourEffect<ColourBand>,
}

impl Fades {
    pub fn new(
        owner: ActorOwner,
        eyes: &[[Colour; EYE_COLOURS]],
        bodies: &[[Colour; BODY_COLOURS]],
    ) -> Result<Self, BrokenContent> {
        let target = ColourBand::visible(ColourOwner::Actor(owner));
        let last_eye = eyes.last().ok_or(BrokenContent::NoSamples)?;
        let black = [Colour::BLACK; BODY_COLOURS];
        let eye = eyes.iter().map(|step| [black.as_slice(), step].concat());
        let body = bodies
            .iter()
            .map(|step| [step.as_slice(), last_eye].concat());
        Ok(Self {
            eye: ColourEffect::samples(target, eye, Ending::Stop)?,
            body: ColourEffect::samples(target, body, Ending::Stop)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RidleyContent {
    pub baby_program: BabyProgram,
    pub baby_sets: EnumMap<BabyColours, SeenColours>,
    pub fades: Fades,
    pub getaway: GetawayContent,
    pub flyby: FlybyContent,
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

pub const READY_RUNS: u16 = 4;
pub const ROAR_RUNS: u16 = 252;
