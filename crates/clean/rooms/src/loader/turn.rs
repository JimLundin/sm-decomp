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
        let suit = Suit::of(&self.run.inventory.items_switched_on);
        let suit_colours = self.content.her.suits.for_suit(suit);
        let families_then_suit = reply
            .colours
            .iter()
            .map(|run| (run.over, run.colours.as_slice()))
            .chain([(ColourOwner::Suit, suit_colours.0.as_slice())]);
        let target = self.with_colours_laid(&before_families.target, families_then_suit)?;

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
                door: entering.doorway.map(|(_, door)| door.rule),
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
        let beam = (ColourOwner::Beam, chosen.colours.beam.0.as_slice());
        let ahead = [
            (ColourOwner::Tiles, tiles.as_slice()),
            beam,
            (ColourOwner::Flashing, her.flashing.0.as_slice()),
            (ColourOwner::Common, her.common.0.as_slice()),
        ];
        let species = chosen
            .colours
            .species
            .iter()
            .map(|&(owner, colours)| (owner, colours.0.as_slice()));
        Ok(Palettes {
            current: self.with_colours_laid(&palettes.current, [beam])?,
            target: self.with_colours_laid(&palettes.target, ahead.into_iter().chain(species))?,
        })
    }

    fn with_colours_laid<'o>(
        &self,
        palette: &Palette,
        lays: impl IntoIterator<Item = (ColourOwner, &'o [Colour])>,
    ) -> Result<Palette, RoomLoadRefusal> {
        let mut laid = palette.clone();
        for (owner, colours) in lays {
            laid.lay(self.owner_sets, owner, colours)
                .map_err(RoomLoadRefusal::UnknownColourOwner)?;
        }
        Ok(laid)
    }
}
