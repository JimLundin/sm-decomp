use actors::{Population, PopulationAnswer, PopulationReply};
use effects::haze::HazeColour;
use render::{Colour, ColourOwner, OwnerSets, Palette, Palettes, SeenColours};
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
use crate::loader::resolve::{Chosen, Entering};

#[derive(Clone, Debug)]
pub struct LoadTurn<'c> {
    pub load: RoomLoad,
    pub content: &'c LoaderContent,
    pub owner_sets: &'c OwnerSets,
    pub run: &'c Progress,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LoadCarry {
    pub palettes: Palettes,
    pub random: RandomSequence,
}

#[derive(Debug)]
pub struct ResolvedRoom<'c, P> {
    pub parts: RoomParts<'c>,
    pub placed: P,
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
        carry: &LoadCarry,
        haze_colour: HazeColour,
        families: impl FnOnce(&Population) -> Option<PopulationAnswer<P>>,
    ) -> Result<Option<ResolvedRoom<'c, P>>, RoomLoadRefusal> {
        let Some(entering) = entering(self.load, self.content)? else {
            return Ok(None);
        };
        let chosen = entering.choose(self.content, self.owner_sets, self.run)?;
        let prepared = self.colours_before_families(&carry.palettes, &chosen)?;
        let mut random = carry.random;
        let population = self.population(chosen.plan, random);
        let answer = families(&population).ok_or(RoomLoadRefusal::FamilyUnsupported)?;
        let laid = Palettes {
            current: prepared.current,
            target: self.colours_after_families(prepared.target, &answer.reply)?,
        };
        let arrival = RoomArrival {
            destination: chosen.destination,
            place: entering.place,
            tileset: chosen.plan.tileset,
            patches: chosen.plan.patches.clone(),
            haze: haze(chosen.plan.haze, haze_colour),
            population,
            completion: self.completion(&mut random, answer.reply),
            palettes: laid,
            random,
        };
        Ok(Some(ResolvedRoom {
            parts: RoomParts {
                room: entering.room,
                plan: chosen.plan,
                geometry: chosen.built,
                door: entering.doorway.map(|door| door.rule),
                arrival,
            },
            placed: answer.placement,
        }))
    }

    fn completion(
        &self,
        random: &mut RandomSequence,
        reply: PopulationReply,
    ) -> Option<RoomLoadCompletion> {
        match self.load {
            RoomLoad::Passage { doorway, .. } => Some(RoomLoadCompletion {
                doorway,
                placement_music: reply.music,
                pending_draws: reply.draws,
            }),
            RoomLoad::Start { .. } => {
                advance_random_by(random, reply.draws);
                None
            }
        }
    }

    fn population(&self, plan: &VersionPlan, random: RandomSequence) -> Population {
        Population {
            entries: plan.population.clone(),
            random: self.drawn_from(random),
        }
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
        let tiles = chosen.tiles.set_after_set();
        let SeenColours(beam) = &chosen.colours.beam;
        let SeenColours(flashing) = &her.flashing;
        let SeenColours(common) = &her.common;
        let mut current = palettes.current.clone();
        self.lay_colours(&mut current, ColourOwner::Beam, beam)?;
        let mut target = palettes.target.clone();
        self.lay_colours(&mut target, ColourOwner::Tiles, &tiles)?;
        self.lay_colours(&mut target, ColourOwner::Beam, beam)?;
        self.lay_colours(&mut target, ColourOwner::Flashing, flashing)?;
        self.lay_colours(&mut target, ColourOwner::Common, common)?;
        for row in &chosen.colours.species {
            let SeenColours(colours) = &row.colours;
            self.lay_colours(&mut target, row.owner, colours)?;
        }
        Ok(Palettes { current, target })
    }

    fn colours_after_families(
        &self,
        mut target: Palette,
        reply: &PopulationReply,
    ) -> Result<Palette, RoomLoadRefusal> {
        let suit = Suit::of(&self.run.inventory.items_switched_on);
        let SeenColours(suit_colours) = &self.content.her.suits[suit];
        for run in &reply.colours {
            self.lay_colours(&mut target, run.over, &run.colours)?;
        }
        self.lay_colours(&mut target, ColourOwner::Suit, suit_colours)?;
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

fn entering(
    load: RoomLoad,
    content: &LoaderContent,
) -> Result<Option<Entering<'_>>, RoomLoadRefusal> {
    match load {
        RoomLoad::Passage { doorway, .. } => Entering::through(doorway, content).map(Some),
        RoomLoad::Start {
            request,
            preface: LoadPhase::Ready,
        } => Entering::start(request, content).map(Some),
        RoomLoad::Start { .. } => Ok(None),
    }
}

const fn haze(placement: HazePlacement, colour: HazeColour) -> Option<HazeColour> {
    match placement {
        HazePlacement::Ceres => Some(colour),
        HazePlacement::None => None,
    }
}
