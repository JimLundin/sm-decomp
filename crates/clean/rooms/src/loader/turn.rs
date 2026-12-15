use actors::ceres::{Stage, StationProgress};
use actors::{FamiliesAnswer, Population};
use camera::ViewPosition;
use effects::haze::HazeColour;
use enum_map::Enum;
use render::{Colour, ColourOwner, OwnerSets, Palette, Palettes};
use serde::Deserialize;
use session::progress::Progress;
use shared_random::{RandomNumber, RandomSequence, advance_random, work_start_draw};
use tilemap::{PackedSlopes, Places, RoomContent};
use types::{Area, BossKind, DoorwayId, Pair, Position};

use crate::doors::{DoorCell, RoomLoadCompletion, RoomMusic};
use crate::landing_load::LoadPhase;
use crate::loader::content::{
    HazePlacement, LoaderContent, RoomPlan, TilePatchId, TilesetId, VersionPlan, VersionSetup,
};
use crate::loader::request::{RoomLoad, RoomLoadRefusal, RoomVersion};
use crate::loader::resolve::{Chosen, RoomAndEntrance};
use crate::shaft_entry::door::{RoomSetup, start_room_setup};
use crate::shaft_entry::state::RoomView;
use crate::shaft_entry::view::{affine_off, after_door_setup, split_ended};

#[derive(Debug)]
pub struct PlayRoom<'w> {
    pub blocks: &'w mut tilemap::State,
    pub blocks_content: &'w mut RoomContent,
    pub packed_slopes: &'w mut PackedSlopes,
    pub door_cells: &'w mut Vec<DoorCell>,
    pub music: &'w mut RoomMusic,
    pub view: &'w mut RoomView,
    pub camera: &'w mut camera::Room,
    pub map: &'w mut hud::Room,
    pub area: &'w mut Area,
    pub palettes: &'w mut Palettes,
    pub random: &'w mut RandomSequence,
}

#[derive(Clone, Debug)]
pub struct LoadTurn<'c> {
    pub load: RoomLoad,
    pub content: &'c LoaderContent,
    pub owner_sets: &'c OwnerSets,
    pub run: &'c Progress,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Deserialize)]
pub enum Belonging {
    AnimatedTiles,
    BlockPlaces,
    ColourEffects,
    LineEffects,
    Projectiles,
    Shots,
}

const GO_WITH_THE_REST: [Belonging; 5] = [
    Belonging::AnimatedTiles,
    Belonging::BlockPlaces,
    Belonging::ColourEffects,
    Belonging::Projectiles,
    Belonging::Shots,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomLoadEvent {
    LetGo(Belonging),
    RoomBuilt(RoomVersion),
    StartPlaced {
        her: Position,
        view: ViewPosition,
    },
    Uploads {
        tileset: TilesetId,
        patches: Vec<TilePatchId>,
    },
    SetUp(RoomSetup),
    Haze(HazeColour),
    CapBehindHer(DoorwayId),
    Population(Population),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomLoadOutput {
    pub events: Vec<RoomLoadEvent>,
    pub completion: Option<RoomLoadCompletion>,
}

const HUD_MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;
const CERES_RIDLEY: (Area, BossKind) = (Area::Ceres, BossKind::MainBoss);

impl LoadTurn<'_> {
    pub fn run(
        &self,
        room: &mut PlayRoom<'_>,
        families: impl FnOnce(&Population) -> FamiliesAnswer,
    ) -> Result<RoomLoadOutput, RoomLoadRefusal> {
        let entering = match self.load {
            RoomLoad::Passage { doorway, .. } => RoomAndEntrance::through(doorway, self.content)?,
            RoomLoad::Start {
                request,
                preface: LoadPhase::Ready,
            } => RoomAndEntrance::start(request, self.content)?,
            RoomLoad::Start { .. } => return Ok(RoomLoadOutput::default()),
        };
        let chosen = entering.choose(self.content, self.owner_sets, self.run)?;
        let before_families = self.colours_before_families(room.palettes, &chosen)?;
        let population = Population {
            entries: chosen.plan.population.clone(),
            station: self.station_progress(),
            random: self.drawn_from(*room.random),
        };
        let FamiliesAnswer::Reply(reply) = families(&population) else {
            return Err(RoomLoadRefusal::FamilyUnsupported);
        };
        let suit = self
            .content
            .her
            .suits
            .worn(&self.run.inventory.items_switched_on);
        let families_then_suit = reply
            .colours
            .iter()
            .map(|run| (run.over, run.colours.as_slice()))
            .chain([(ColourOwner::Suit, suit.0.as_slice())]);
        let target = self.with_colours_laid(&before_families.target, families_then_suit)?;

        let haze = self.ceres_haze(chosen.plan);
        let mut events = self.make_ready(room, &entering, chosen);
        events.extend(haze.map(RoomLoadEvent::Haze));
        if let RoomLoad::Passage { doorway, .. } = self.load {
            events.push(RoomLoadEvent::CapBehindHer(doorway));
        }
        *room.palettes = Palettes {
            current: before_families.current,
            target,
        };
        step_random(room.random, reply.draws);
        events.push(RoomLoadEvent::Population(population));
        let completion = match self.load {
            RoomLoad::Passage { doorway, .. } => Some(RoomLoadCompletion {
                doorway,
                placement_music: reply.music,
            }),
            RoomLoad::Start { .. } => None,
        };
        Ok(RoomLoadOutput { events, completion })
    }

    fn drawn_from(&self, mut random: RandomSequence) -> RandomNumber {
        let RoomLoad::Passage { work_starts, .. } = self.load else {
            return random.number;
        };
        for _ in 0..work_starts.get() {
            work_start_draw(&mut random);
        }
        random.number
    }

    fn ridley_beaten(&self) -> bool {
        let (area, boss) = CERES_RIDLEY;
        self.run.defeated[area][boss]
    }

    fn station_progress(&self) -> StationProgress {
        StationProgress {
            stage: self.stage,
            ridley: self.ridley_beaten().into(),
        }
    }

    fn ceres_haze(&self, plan: &VersionPlan) -> Option<HazeColour> {
        match plan.haze {
            HazePlacement::None => None,
            HazePlacement::Ceres if self.ridley_beaten() => Some(HazeColour::Red),
            HazePlacement::Ceres => Some(HazeColour::Blue),
        }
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

    fn make_ready(
        &self,
        room: &mut PlayRoom<'_>,
        entering: &RoomAndEntrance<'_>,
        chosen: Chosen<'_>,
    ) -> Vec<RoomLoadEvent> {
        let mut events = Vec::new();
        if let RoomLoad::Start { .. } = self.load {
            *room.view = split_ended(*room.view);
            events.push(RoomLoadEvent::LetGo(Belonging::LineEffects));
        }
        *room.view = affine_off(*room.view);
        let plan = chosen.plan;
        let built = chosen.built;
        room.blocks.cells = built.cells;
        room.blocks.start_screens(built.size, &plan.screens);
        plan.blocks.clone_into(room.blocks_content);
        plan.slopes.clone_into(room.packed_slopes);
        *room.door_cells = built.door_cells;
        plan.music.clone_into(room.music);
        *room.camera = built.camera;
        events.push(RoomLoadEvent::RoomBuilt(chosen.destination));
        if let Some(place) = entering.place {
            events.push(RoomLoadEvent::StartPlaced {
                her: place.her,
                view: place.view,
            });
        }
        room.map_room(entering.room);
        events.push(RoomLoadEvent::Uploads {
            tileset: plan.tileset,
            patches: plan.patches.clone(),
        });

        room.blocks.places = Places::default();
        events.extend(GO_WITH_THE_REST.map(RoomLoadEvent::LetGo));
        room.blocks.lay_placements(&plan.placements);
        if let Some((_, entered)) = entering.doorway {
            *room.view = after_door_setup(*room.view, entered.rule);
        }
        let setup = match plan.setup {
            VersionSetup::Nothing => None,
            VersionSetup::Shaft { version, door_top } => {
                start_room_setup(version, door_top, &mut room.blocks.cells)
            }
        };
        events.extend(setup.map(RoomLoadEvent::SetUp));
        events
    }
}

fn step_random(random: &mut RandomSequence, times: u16) {
    for _ in 0..times {
        advance_random(random);
    }
}

impl PlayRoom<'_> {
    fn map_room(&mut self, plan: &RoomPlan) {
        *self.map = hud::Room {
            cell: Pair {
                x: plan.map_place.x,
                y: plan.map_place.y.saturating_add(HUD_MAP_ROW_SHIFT),
            },
            blocks: Pair {
                x: u16::from(plan.size.x).saturating_mul(BLOCKS_PER_SCREEN),
                y: u16::from(plan.size.y).saturating_mul(BLOCKS_PER_SCREEN),
            },
        };
        *self.area = plan.area;
    }
}
