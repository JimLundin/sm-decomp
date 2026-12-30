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
    pub run: &'c Progress,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LoadCarry {
    pub palettes: Palettes,
    pub random: RandomSequence,
}

#[derive(Debug)]
pub struct ResolvedRoom<P> {
    pub parts: RoomParts,
    pub placed: P,
}

#[derive(Debug)]
pub struct RoomParts {
    pub room: RoomPlan,
    pub plan: VersionPlan,
    pub geometry: BuiltRoom,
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

impl LoadTurn<'_> {
    pub fn resolve<P>(
        &self,
        carry: &LoadCarry,
        haze_colour: HazeColour,
        families: impl FnOnce(&Population) -> Option<PopulationAnswer<P>>,
    ) -> Result<Option<ResolvedRoom<P>>, RoomLoadRefusal> {
        let Some(entering) = entering(self.load, self.content)? else {
            return Ok(None);
        };
        let chosen = entering.choose(self.content, self.run)?;
        let prepared = self.colours_before_families(&carry.palettes, &chosen)?;
        let mut random = carry.random;
        let population = self.population(&chosen.plan, random);
        let answer = families(&population).ok_or(RoomLoadRefusal::FamilyUnsupported)?;
        let palettes = self.colours_after_families(prepared, &chosen.plan, &answer.reply)?;
        let arrival = RoomArrival {
            destination: chosen.destination,
            place: entering.place,
            tileset: chosen.plan.tileset,
            patches: chosen.plan.patches.clone(),
            haze: haze(chosen.plan.haze, haze_colour),
            population,
            completion: self.completion(&mut random, answer.reply),
            palettes,
            random,
        };
        Ok(Some(ResolvedRoom {
            parts: RoomParts {
                room: chosen.room,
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
        chosen: &Chosen,
    ) -> Result<Palettes, RoomLoadRefusal> {
        let sets = &chosen.plan.owner_sets;
        let samus = &self.content.samus;
        let tiles = chosen.tiles.set_after_set();
        let SeenColours(beam) = &chosen.colours.beam;
        let SeenColours(flashing) = &samus.flashing;
        let SeenColours(common) = &samus.common;
        let mut current = palettes.current.clone();
        lay_colours(sets, &mut current, ColourOwner::Beam, beam)?;
        let mut target = palettes.target.clone();
        lay_colours(sets, &mut target, ColourOwner::Tiles, &tiles)?;
        lay_colours(sets, &mut target, ColourOwner::Beam, beam)?;
        lay_colours(sets, &mut target, ColourOwner::Flashing, flashing)?;
        lay_colours(sets, &mut target, ColourOwner::Common, common)?;
        for row in &chosen.colours.species {
            let SeenColours(colours) = &row.colours;
            lay_colours(sets, &mut target, row.owner, colours)?;
        }
        Ok(Palettes { current, target })
    }

    fn colours_after_families(
        &self,
        prepared: Palettes,
        plan: &VersionPlan,
        reply: &PopulationReply,
    ) -> Result<Palettes, RoomLoadRefusal> {
        let Palettes {
            current,
            mut target,
        } = prepared;
        let sets = &plan.owner_sets;
        let suit = Suit::of(&self.run.inventory.items_switched_on);
        let SeenColours(suit_colours) = &self.content.samus.suits[suit];
        for run in &reply.colours {
            lay_colours(sets, &mut target, run.over, &run.colours)?;
        }
        lay_colours(sets, &mut target, ColourOwner::Suit, suit_colours)?;
        Ok(Palettes { current, target })
    }
}

fn lay_colours(
    sets: &OwnerSets,
    palette: &mut Palette,
    owner: ColourOwner,
    colours: &[Colour],
) -> Result<(), RoomLoadRefusal> {
    palette
        .lay(sets, owner, colours)
        .map_err(RoomLoadRefusal::UnknownColourOwner)
}

fn entering(load: RoomLoad, content: &LoaderContent) -> Result<Option<Entering>, RoomLoadRefusal> {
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
