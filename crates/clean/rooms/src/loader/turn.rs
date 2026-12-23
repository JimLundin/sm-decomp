use actors::{Population, PopulationReply};
use effects::haze::HazeColour;
use render::{Colour, ColourOwner, OwnerSets, Palette, Palettes};
use session::progress::Progress;
use shared_random::{RandomNumber, RandomSequence, advance_random_by};
use types::suit::Suit;

use crate::doors::{DoorRule, RoomLoadCompletion};
use crate::landing_load::LoadPhase;
use crate::loader::content::{
    HazePlacement, RoomPlan, StartPlacePlan, TilePatchId, TilesetId, VersionPlan,
};
use crate::loader::geometry::{BuiltRoom, LoaderContent};
use crate::loader::request::{RoomLoad, RoomLoadRefusal, RoomVersion};
use crate::loader::resolve::{Chosen, RoomAndEntrance};

#[derive(Clone, Debug)]
pub struct LoadTurn<'c> {
    pub load: RoomLoad,
    pub content: &'c LoaderContent,
    pub owner_sets: &'c OwnerSets,
    pub run: &'c Progress,
}

#[derive(Debug)]
pub struct RoomParts<'c> {
    pub room: &'c RoomPlan,
    pub plan: &'c VersionPlan,
    pub geometry: &'c BuiltRoom,
    pub door: Option<DoorRule>,
    pub arrival: RoomArrival,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomArrival {
    pub destination: RoomVersion,
    pub place: Option<StartPlacePlan>,
    pub tileset: TilesetId,
    pub patches: Vec<TilePatchId>,
    pub haze: Option<HazeColour>,
    pub population: Population,
    pub completion: Option<RoomLoadCompletion>,
    pub palettes: Palettes,
    pub random: RandomSequence,
}

impl<'c> LoadTurn<'c> {
    pub fn resolve<P>(
        &self,
        (palettes, mut random): (&Palettes, RandomSequence),
        haze_colour: HazeColour,
        families: impl FnOnce(&Population) -> Option<(P, PopulationReply)>,
    ) -> Result<Option<(RoomParts<'c>, P)>, RoomLoadRefusal> {
        let entering = match self.load {
            RoomLoad::Passage { doorway, .. } => RoomAndEntrance::through(doorway, self.content)?,
            RoomLoad::Start {
                request,
                preface: LoadPhase::Ready,
            } => RoomAndEntrance::start(request, self.content)?,
            RoomLoad::Start { .. } => return Ok(None),
        };
        let chosen = entering.choose(self.content, self.owner_sets, self.run)?;
        let before_families = self.colours_before_families(palettes, &chosen)?;
        let population = Population {
            entries: chosen.plan.population.clone(),
            random: self.drawn_from(random),
        };
        let (placed, reply) = families(&population).ok_or(RoomLoadRefusal::FamilyUnsupported)?;
        let target = self.colours_after_families(&before_families.target, &reply)?;

        let completion = match self.load {
            RoomLoad::Passage { doorway, .. } => Some(RoomLoadCompletion {
                doorway,
                placement_music: reply.music,
                pending_draws: reply.draws,
            }),
            RoomLoad::Start { .. } => {
                advance_random_by(&mut random, reply.draws);
                None
            }
        };
        let arrival = RoomArrival {
            destination: chosen.destination,
            place: entering.place.copied(),
            tileset: chosen.plan.tileset,
            patches: chosen.plan.patches.clone(),
            haze: match chosen.plan.haze {
                HazePlacement::Ceres => Some(haze_colour),
                HazePlacement::None => None,
            },
            population,
            completion,
            palettes: Palettes {
                current: before_families.current,
                target,
            },
            random,
        };
        Ok(Some((
            RoomParts {
                room: entering.room,
                plan: chosen.plan,
                geometry: chosen.built,
                door: entering.doorway.map(|door| door.rule),
                arrival,
            },
            placed,
        )))
    }

    fn drawn_from(&self, mut random: RandomSequence) -> RandomNumber {
        let RoomLoad::Passage { work_starts, .. } = self.load else {
            return random.number;
        };
        advance_random_by(&mut random, work_starts.get());
        random.number
    }

    fn colours_before_families(
        &self,
        palettes: &Palettes,
        chosen: &Chosen<'_>,
    ) -> Result<Palettes, RoomLoadRefusal> {
        let her = &self.content.her;
        let tiles = chosen.tileset.colours.set_after_set();
        let render::SeenColours(beam) = chosen.colours.beam;
        let mut current = palettes.current.clone();
        self.lay_colours(&mut current, ColourOwner::Beam, beam)?;
        let mut target = palettes.target.clone();
        self.lay_colours(&mut target, ColourOwner::Tiles, &tiles)?;
        self.lay_colours(&mut target, ColourOwner::Beam, beam)?;
        self.lay_colours(&mut target, ColourOwner::Flashing, &her.flashing.0)?;
        self.lay_colours(&mut target, ColourOwner::Common, &her.common.0)?;
        for row in &chosen.colours.species {
            self.lay_colours(&mut target, row.owner, &row.colours.0)?;
        }
        Ok(Palettes { current, target })
    }

    fn colours_after_families(
        &self,
        before: &Palette,
        reply: &PopulationReply,
    ) -> Result<Palette, RoomLoadRefusal> {
        let suit = Suit::of(&self.run.inventory.items_switched_on);
        let suit_colours = &self.content.her.suits[suit];
        let mut target = before.clone();
        for run in &reply.colours {
            self.lay_colours(&mut target, run.over, &run.colours)?;
        }
        self.lay_colours(&mut target, ColourOwner::Suit, &suit_colours.0)?;
        Ok(target)
    }

    fn lay_colours(
        &self,
        palette: &mut Palette,
        owner: ColourOwner,
        colours: &[Colour],
    ) -> Result<(), RoomLoadRefusal> {
        palette
            .lay(self.owner_sets, owner, colours)
            .map_err(RoomLoadRefusal::UnknownColourOwner)
    }
}
