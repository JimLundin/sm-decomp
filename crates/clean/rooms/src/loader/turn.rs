use enum_map::Enum;
use render::Palettes;
use serde::Deserialize;
use session::progress::{Condition, EnteredRoom, Progress, RoomStates};
use tilemap::Places;
use types::program::{self, Flow, Frames, Owner};
use types::{Area, Pair};

use crate::doors::{DoorCell, RoomCall};
use crate::intro_rooms::state::{CollisionGrid, IntroActor};
use crate::intro_rooms::{RoomCue, place_samus_in_intro_room, show_intro_room};
use crate::landing_load::LoadPhase;
use crate::loader::actors::{ActorFamilies, ActorSlot, furthest, leaving};
use crate::loader::colours::{
    BEAM_ROW, COMMON_ROW, FIRST_COLOUR, FLASHING_ROW, RowOf, SUIT_ROW, lay,
};
use crate::loader::content::{LoaderContent, RoomPlan, TilesetId, VersionPlan, VersionSetup};
use crate::loader::request::RoomLoadProgress;
use crate::loader::script::{Awaited, RoomLoadStep, RoomLoading, script};
use crate::loader::state::{ChosenVersion, LoadKind, RoomLoadState};
use crate::shaft_entry::door::{FirstBlockScriptTurn, RoomSetup, start_room_setup};
use crate::shaft_entry::state::RoomView;
use crate::shaft_entry::view::{affine_off, after_door_setup, split_ended};

#[derive(Clone, Debug)]
pub struct PlayRoom {
    pub blocks: tilemap::State,
    pub blocks_content: tilemap::RoomContent,
    pub door_cells: Vec<DoorCell>,
    pub palettes: Palettes,
    pub view: RoomView,
    pub camera: camera::Room,
    pub map: hud::Room,
    pub area: Area,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroRoom {
    pub grid: CollisionGrid,
    pub her: IntroActor,
}

#[derive(Debug)]
pub enum LoadWorld<'w> {
    Play(&'w mut PlayRoom),
    Intro(&'w mut IntroRoom),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadCue {
    Call(RoomCall),
    Preface(LoadPhase),
    Frame,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomLoadEvent {
    LetGo(Belonging),
    RoomBuilt,
    TilesetNamed(TilesetId),
    SetUp(RoomSetup),
    CapBehindHer,
}

const HUD_MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;

impl RoomLoadState {
    pub fn turn(
        &mut self,
        cue: LoadCue,
        world: LoadWorld<'_>,
        content: &LoaderContent,
        run: &Progress,
        families: &mut impl ActorFamilies,
        platform: RoomLoadProgress,
    ) -> Vec<RoomLoadEvent> {
        let Some(cursor) = self.cursor else {
            return Vec::new();
        };
        let script = script(self.kind);
        let mut turn = Turn {
            kind: self.kind,
            version: &mut self.version,
            reached: &mut self.reached,
            cue: Some(cue),
            world,
            content,
            run,
            families,
            platform,
            events: Vec::new(),
        };
        self.cursor = program::run(cursor, &script, &mut turn).after;
        turn.events
    }
}

struct Turn<'t, 'w, F> {
    kind: LoadKind,
    version: &'t mut Option<ChosenVersion>,
    reached: &'t mut RoomLoadProgress,
    cue: Option<LoadCue>,
    world: LoadWorld<'w>,
    content: &'t LoaderContent,
    run: &'t Progress,
    families: &'t mut F,
    platform: RoomLoadProgress,
    events: Vec<RoomLoadEvent>,
}

impl<F: ActorFamilies> Owner<RoomLoading> for Turn<'_, '_, F> {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, step: &RoomLoadStep) -> Flow {
        match *step {
            RoomLoadStep::Await(awaited) => self.wait_for(awaited),
            RoomLoadStep::PlaceActors => self.place_actors(),
            RoomLoadStep::LetGoLines => self.part(Self::let_go_lines),
            RoomLoadStep::LetGoRest => self.part(Self::let_go_rest),
            RoomLoadStep::ChooseVersion => self.part(Self::choose_version),
            RoomLoadStep::ResetView => self.part(Self::reset_view),
            RoomLoadStep::LayOutCells => self.part(Self::lay_out_cells),
            RoomLoadStep::MapRoom => self.part(Self::map_room),
            RoomLoadStep::FetchTiles => self.part(Self::fetch_tiles),
            RoomLoadStep::AskMusic => Flow::Next,
            RoomLoadStep::SetUp => self.part(Self::set_up),
            RoomLoadStep::LayColours => self.part(Self::lay_colours),
            RoomLoadStep::LaySuitColours => self.part(Self::lay_suit_colours),
            RoomLoadStep::PlaceHer => self.part(Self::place_her),
        }
    }
}

const fn answers(cue: LoadCue, awaited: Awaited) -> bool {
    matches!(
        (awaited, cue),
        (Awaited::LeaveRoom, LoadCue::Call(RoomCall::LeaveRoom))
            | (Awaited::BuildRoom, LoadCue::Call(RoomCall::BuildRoom(_)))
            | (Awaited::FetchTiles, LoadCue::Call(RoomCall::FetchTiles))
            | (
                Awaited::FetchContents,
                LoadCue::Call(RoomCall::FetchContents)
            )
            | (Awaited::PrefaceReady, LoadCue::Preface(LoadPhase::Ready))
    )
}

impl<'t, F: ActorFamilies> Turn<'t, '_, F> {
    fn part(&mut self, part: fn(&mut Self)) -> Flow {
        part(self);
        Flow::Next
    }

    fn wait_for(&mut self, awaited: Awaited) -> Flow {
        if self.cue.take_if(|&mut cue| answers(cue, awaited)).is_some() {
            Flow::Next
        } else {
            Flow::Stay
        }
    }

    fn room(&self) -> Option<&'t RoomPlan> {
        let content = self.content;
        let room = match self.kind {
            LoadKind::Passage(doorway) => content.doorways.get(&doorway)?.room,
            LoadKind::Start(request) => request.room,
            LoadKind::Flashback(_) => return None,
        };
        content.rooms.get(&room)
    }

    fn destination(&self) -> Option<(&'t RoomPlan, &'t VersionPlan)> {
        let room = self.room()?;
        let ChosenVersion(version) = (*self.version)?;
        Some((room, room.version(version)?))
    }

    fn let_go(&mut self, belonging: Belonging) {
        self.events.push(RoomLoadEvent::LetGo(belonging));
    }

    fn let_go_lines(&mut self) {
        if let LoadWorld::Play(room) = &mut self.world {
            room.view = split_ended(room.view);
        }
        self.let_go(Belonging::LineEffects);
    }

    fn let_go_rest(&mut self) {
        if let LoadWorld::Play(room) = &mut self.world {
            room.blocks.places = Places::default();
        }
        for belonging in GO_WITH_THE_REST {
            self.let_go(belonging);
        }
    }

    fn choose_version(&mut self) {
        let Some(room) = self.room() else {
            return;
        };
        let conditions: Vec<Condition> = room
            .versions
            .iter()
            .map(|version| version.condition)
            .collect();
        let entered = EnteredRoom {
            area: room.area,
            entered_by: self.kind.doorway(),
        };
        let states = RoomStates {
            conditional: &conditions,
        };
        *self.version = Some(ChosenVersion(states.choose(self.run, entered)));
    }

    const fn reset_view(&mut self) {
        if let LoadWorld::Play(room) = &mut self.world {
            room.view = affine_off(room.view);
        }
    }

    fn lay_out_cells(&mut self) {
        let destination = self.destination();
        let content = self.content;
        match (&mut self.world, self.kind) {
            (LoadWorld::Intro(intro), LoadKind::Flashback(start)) => show_intro_room(
                &mut intro.grid,
                RoomCue::Opens {
                    start,
                    content: content.flashbacks.of(start),
                },
            ),
            (LoadWorld::Play(room), LoadKind::Passage(_) | LoadKind::Start(_)) => {
                if let Some((plan, version)) = destination {
                    lay_out(room, plan, version, content);
                    self.events.push(RoomLoadEvent::RoomBuilt);
                }
            }
            (LoadWorld::Intro(_), LoadKind::Passage(_) | LoadKind::Start(_))
            | (LoadWorld::Play(_), LoadKind::Flashback(_)) => {}
        }
    }

    fn map_room(&mut self) {
        let (Some(plan), LoadWorld::Play(room)) = (self.room(), &mut self.world) else {
            return;
        };
        let size = plan.size;
        room.map = hud::Room {
            cell: Pair {
                x: plan.map_place.x,
                y: plan.map_place.y.saturating_add(HUD_MAP_ROW_SHIFT),
            },
            blocks: Pair {
                x: u16::from(size.across()).saturating_mul(BLOCKS_PER_SCREEN),
                y: u16::from(size.down()).saturating_mul(BLOCKS_PER_SCREEN),
            },
        };
        room.area = plan.area;
    }

    fn fetch_tiles(&mut self) {
        let (Some((_, version)), LoadWorld::Play(room)) = (self.destination(), &mut self.world)
        else {
            return;
        };
        let Some(tileset) = self.content.tilesets.get(&version.tileset) else {
            return;
        };
        for (row, colours) in tileset.rows.iter().enumerate() {
            let row = RowOf::Background(row);
            lay(&mut room.palettes.target, row, FIRST_COLOUR, &colours.0);
        }
        self.events
            .push(RoomLoadEvent::TilesetNamed(version.tileset));
    }

    fn set_up(&mut self) {
        let (Some((_, version)), LoadWorld::Play(room)) = (self.destination(), &mut self.world)
        else {
            return;
        };
        room.blocks
            .start_placements(&version.placements)
            .unwrap_or_default();
        let rule = self
            .kind
            .doorway()
            .and_then(|doorway| self.content.doorways.get(&doorway));
        if let Some(doorway) = rule {
            room.view = after_door_setup(room.view, doorway.rule);
        }
        if let Some(setup) = run_setup(version.setup, room) {
            self.events.push(RoomLoadEvent::SetUp(setup));
        }
        if let LoadKind::Passage(_) = self.kind {
            self.events.push(RoomLoadEvent::CapBehindHer);
        }
    }

    fn lay_colours(&mut self) {
        let LoadWorld::Play(room) = &mut self.world else {
            return;
        };
        let her = &self.content.her;
        let target = &mut room.palettes.target;
        if let Some(beam) = her.beam(&self.run.inventory.beams_switched_on) {
            lay(target, RowOf::Sprite(BEAM_ROW), FIRST_COLOUR, &beam.0);
            let current = &mut room.palettes.current;
            lay(current, RowOf::Sprite(BEAM_ROW), FIRST_COLOUR, &beam.0);
        }
        let target = &mut room.palettes.target;
        lay(
            target,
            RowOf::Sprite(FLASHING_ROW),
            FIRST_COLOUR,
            &her.flashing.0,
        );
        lay(
            target,
            RowOf::Sprite(COMMON_ROW),
            FIRST_COLOUR,
            &her.common.0,
        );
    }

    fn lay_suit_colours(&mut self) {
        let LoadWorld::Play(room) = &mut self.world else {
            return;
        };
        let suit = self
            .content
            .her
            .suits
            .worn(&self.run.inventory.items_switched_on);
        let row = RowOf::Sprite(SUIT_ROW);
        lay(&mut room.palettes.target, row, FIRST_COLOUR, &suit.0);
    }

    fn place_actors(&mut self) -> Flow {
        let (was, now) = (*self.reached, self.platform);
        if let Some(clearing) = leaving(was, now) {
            self.families.leave(clearing);
        }
        if !was.has_graphics() && now.has_graphics() {
            self.lay_species_rows();
        }
        *self.reached = furthest(was, now);
        if *self.reached == RoomLoadProgress::Done {
            self.place_each_actor();
            Flow::Next
        } else {
            Flow::Stay
        }
    }

    fn lay_species_rows(&mut self) {
        let (Some((_, version)), LoadWorld::Play(room)) = (self.destination(), &mut self.world)
        else {
            return;
        };
        for listed in &version.species {
            if let Some(colours) = self.content.species.get(&listed.species) {
                let row = RowOf::Sprite(listed.row);
                lay(&mut room.palettes.target, row, FIRST_COLOUR, &colours.0);
            }
        }
    }

    fn place_each_actor(&mut self) {
        let (Some((_, version)), LoadWorld::Play(room)) = (self.destination(), &mut self.world)
        else {
            return;
        };
        for (slot, actor) in version.actors.iter().enumerate() {
            let own = self.families.place(actor, ActorSlot(slot));
            let listed = version
                .species
                .iter()
                .find(|listed| listed.species == actor.species);
            if let (Some(own), Some(listed)) = (own, listed) {
                let row = RowOf::Sprite(listed.row);
                lay(&mut room.palettes.target, row, own.from, &own.colours);
            }
        }
    }

    fn place_her(&mut self) {
        if let (LoadWorld::Intro(intro), LoadKind::Flashback(start)) = (&mut self.world, self.kind)
        {
            place_samus_in_intro_room(&mut intro.her, start);
        }
    }
}

fn lay_out(room: &mut PlayRoom, plan: &RoomPlan, version: &VersionPlan, content: &LoaderContent) {
    let mut cells = version.cells.clone();
    for terrain in &version.terrain {
        if let Some(cell) = cells.get_mut(terrain.at) {
            content
                .slope_shapes
                .place(cell, terrain.shape, terrain.flip, terrain.flag)
                .unwrap_or_default();
        }
    }
    room.blocks.cells = cells;
    room.blocks.start_screens(&version.screens);
    room.blocks_content = version.blocks.clone();
    let dark_beyond = |exit| {
        content
            .doorways
            .get(&exit)
            .map(|doorway| doorway.items_dark)
            .ok_or(exit)
    };
    room.door_cells = DoorCell::of_room(&room.blocks.cells, &room.blocks_content, dark_beyond)
        .unwrap_or_default();
    let size = Pair {
        x: usize::from(plan.size.across()),
        y: usize::from(plan.size.down()),
    };
    let screens = room.blocks.screens.kinds.to_vec();
    if let Ok(camera) = camera::Room::new(screens, size, plan.heights) {
        room.camera = camera;
    }
}

fn run_setup(setup: VersionSetup, room: &mut PlayRoom) -> Option<RoomSetup> {
    match setup {
        VersionSetup::Nothing => None,
        VersionSetup::Shaft { version, door_top } => start_room_setup(
            version,
            door_top,
            &mut room.blocks.cells,
            FirstBlockScriptTurn::Later,
        ),
    }
}
