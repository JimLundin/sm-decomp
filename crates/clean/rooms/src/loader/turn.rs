use actors::{Population, PopulationReply};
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
        let ready = match self.load {
            RoomLoad::Passage { doorway, .. } => {
                Some(RoomAndEntrance::through(doorway, self.content)?)
            }
            RoomLoad::Start {
                request,
                preface: LoadPhase::Ready,
            } => Some(RoomAndEntrance::start(request, self.content)?),
            RoomLoad::Start { .. } => None,
        };
        let Some(entering) = ready else {
            return Ok(None);
        };
        let chosen = entering.choose(self.content, self.owner_sets, self.run)?;
        let Palettes {
            current,
            target: prepared_target,
        } = self.colours_before_families(palettes, &chosen)?;
        let population = Population {
            entries: chosen.plan.population.clone(),
            random: self.drawn_from(random),
        };
        let (placed, reply) = families(&population).ok_or(RoomLoadRefusal::FamilyUnsupported)?;
        let target = self.colours_after_families(prepared_target, &reply)?;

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
            palettes: Palettes { current, target },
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
        let SeenColours(beam) = chosen.colours.beam;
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
