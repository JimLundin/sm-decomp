use flow::modes::OpeningMusicState;

use crate::production::room_loading;
use crate::production::world::MovementWorld;
use data::level::{Block, cell};
use hud::{
    CancelButton, Controls, ItemControlInputs, MovedBy, SelectButton, Selection, StockAtStart,
};
use player::appearance::Figure;
use player::intro_turns::{ControlTurn, IntroTurnsState};
use player::pose::{Body, Pose};
use rooms::intro_rooms::RoomCue;
pub use rooms::intro_rooms::state::RoomStart;
use rooms::intro_rooms::state::{CollisionGrid, IntroActor};
use rooms::loader::{FlashbackLoad, FlashbackRooms, LoaderContent};
use scenes::playback::ScenePhase;
use serde::{Deserialize, Serialize};
use tilemap::SlopeShapes;
use types::item_controls::{ItemControlOutcome, ItemControls};
use types::supplies::{self, Selectable};
use types::{Buttons, Parity};

pub const RULE: &str = "world-intro-rooms/ShowIntroRoom";

fn movement_cell(
    loaded: &types::room_cell::RoomCell,
    slopes: &SlopeShapes,
) -> Result<types::room_cell::RoomCell, Fault> {
    let mark = cell::packed_mark(&loaded.mark, None).ok_or(Fault::Layout)?;
    let block = Block::new(cell::word(loaded.kind, loaded.look), mark);
    let slope =
        crate::content::loader::resolved_slope(block.kind, slopes).map_err(unloadable_slope)?;
    cell::room_cell(block, slope.map(types::room_cell::Mark::Slope)).ok_or(Fault::Layout)
}

const fn unloadable_slope(fault: crate::content::loader::ContentFault) -> Fault {
    Fault::Samus(super::Fault::Load(room_loading::LoadFault::Content(fault)))
}

const fn bodiless(missing: player::intro_turns::MissingBody) -> Fault {
    Fault::Samus(super::Fault::Player(player::Unplayed::Body(missing.pose)))
}

const fn unclipped(
    player::appearance::MissingClip(figure): player::appearance::MissingClip,
) -> Fault {
    Fault::Samus(super::Fault::Player(player::Unplayed::Clip(figure)))
}

fn world(opened: CollisionGrid, slopes: &SlopeShapes) -> Result<MovementWorld, Fault> {
    let width = u8::try_from(opened.size.columns).map_err(|_| Fault::Layout)?;
    let cells = opened
        .cells
        .into_iter()
        .map(|loaded| movement_cell(&loaded, slopes))
        .collect::<Result<Vec<types::room_cell::RoomCell>, Fault>>()?;
    let room_cells = tilemap::RoomCells::new(width, cells).ok_or(Fault::Layout)?;
    let content_of = tilemap::RoomContent::default();
    MovementWorld::new(room_cells, content_of, Vec::new()).map_err(|_| Fault::Layout)
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub opened: FlashbackRooms,
    slopes: SlopeShapes,
}

impl Content {
    #[must_use]
    pub fn new(loader: &LoaderContent) -> Self {
        Self {
            opened: loader.flashbacks.clone(),
            slopes: loader.slope_shapes.clone(),
        }
    }

    fn open(&self, start: RoomStart, actor: &mut IntroActor) -> Result<MovementWorld, Fault> {
        let opened = FlashbackLoad::new(start)
            .turn(&self.opened, actor)
            .ok_or(Fault::Order)?;
        world(opened, &self.slopes)
    }
}

const STANDING_LEFT: Pose = Pose {
    body: Body::Upright,
    action: player::pose::Action::Still,
    facing: types::Facing::Left,
    aim: player::pose::Aim::Forward,
    gun: player::pose::Gun::Stowed,
    legs: player::pose::Legs::Together,
};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    pub samus: player::State,
    pub health: player::health::State,
    pub shots: Box<projectiles::State>,
    pub carry: crate::production::played::intro_rooms::ActorCarry,
    pub turns: player::intro_turns::IntroTurnsState,
}

const fn room_actor(
    centre: types::Position,
    turns: &IntroTurnsState,
    carry: &ActorCarry,
) -> IntroActor {
    IntroActor {
        centre,
        previous: turns.previous_centre,
        selection: carry.selection.item(),
        pad: rooms::intro_rooms::state::DemoPad {
            held: carry.demo.held,
            pressed: carry.demo.pressed,
        },
    }
}

struct ActorParts<'a> {
    samus: &'a mut player::State,
    health: &'a mut player::health::State,
    carry: &'a mut ActorCarry,
    turns: &'a mut IntroTurnsState,
}

fn recorded_item_controls(
    carry: &ActorCarry,
    samus: &player::State,
    decision: ItemControls,
    stock: StockAtStart,
) -> ItemControlOutcome {
    carry
        .selection
        .run_item_controls(
            decision,
            ItemControlInputs {
                controls: Controls {
                    select: SelectButton::NotPressed,
                    cancel: CancelButton::NotPressed,
                    facing: samus.movement.pose.facing,
                },
                moved_by: MovedBy::Demo,
                stock,
            },
        )
        .outcome
}

impl ActorParts<'_> {
    fn record_demo_turn(&mut self, report: &player::PlayerReport, pad: DemoPad) {
        self.turns.resolve_choice(
            report
                .outcome
                .as_ref()
                .and_then(|outcome| outcome.recorded_choice),
        );
        self.samus.played(
            report.samus,
            report,
            player::movement::JumpButton::of(pad.held),
        );
        self.carry.hold_demo(pad);
    }
    const fn room_actor(&self) -> IntroActor {
        room_actor(self.samus.movement.position, self.turns, self.carry)
    }

    const fn enter_room(&mut self, placed: &IntroActor, standing: Pose, selection: Selection) {
        self.samus.movement.place_at(placed.centre);
        self.turns.start_room(standing, placed.previous);
        self.carry.enter_room(ActorCarry {
            selection,
            demo: DemoPad {
                held: placed.pad.held,
                pressed: placed.pad.pressed,
            },
        });
    }

    fn enter_turn(
        &mut self,
        phase: ScenePhase,
        content: &super::MovementContent,
    ) -> Result<ControlTurn, Fault> {
        let pose = self.samus.movement.pose;
        self.turns
            .enter_turn(phase.entry_lock(), pose, content.radius(pose))
            .map_err(bodiless)
    }

    fn recorded_item_controls(
        &self,
        decision: ItemControls,
        stock: StockAtStart,
    ) -> ItemControlOutcome {
        recorded_item_controls(self.carry, self.samus, decision, stock)
    }

    fn stand_left(&mut self, appearance: &super::AppearanceContent) -> Result<Pose, Fault> {
        let placed = Figure {
            pose: STANDING_LEFT,
            sprite: player::pose::Sprite::Plain,
        };
        let figure = self
            .samus
            .appearance
            .place_standing(
                Some(player::appearance::StandingPlacement {
                    figure: placed,
                    remembered: self.turns.poses.last,
                    start_slowdown: player::appearance::ClipSlowdown::NONE,
                }),
                self.samus.figure,
                &appearance.content(),
            )
            .map_err(unclipped)?;
        self.samus.movement.stand_facing_left();
        self.samus.show(figure);
        Ok(figure.pose)
    }
}

impl Actor {
    const fn parts(&mut self) -> ActorParts<'_> {
        ActorParts {
            samus: &mut self.samus,
            health: &mut self.health,
            carry: &mut self.carry,
            turns: &mut self.turns,
        }
    }

    pub(super) fn enter_turn(
        &mut self,
        phase: ScenePhase,
        content: &super::MovementContent,
    ) -> Result<ControlTurn, Fault> {
        self.parts().enter_turn(phase, content)
    }

    pub(super) fn recorded_item_controls(
        &self,
        decision: ItemControls,
        stock: StockAtStart,
    ) -> ItemControlOutcome {
        recorded_item_controls(&self.carry, &self.samus, decision, stock)
    }

    pub(super) fn stand_left(
        &mut self,
        appearance: &super::AppearanceContent,
    ) -> Result<Pose, Fault> {
        self.parts().stand_left(appearance)
    }

    pub fn created(creation: &player::intro_entry::Creation) -> Result<Self, Fault> {
        use player::intro_entry::Creation;
        let health = super::start::new_file_health(creation.energy).map_err(Fault::Samus)?;
        let samus = super::start::fresh(Creation::CENTRE, Creation::FACING, health.energy.whole);
        let made = samus.movement.pose;
        Ok(Self {
            samus,
            health,
            shots: Box::new(projectiles::State::newly_created()),
            carry: ActorCarry {
                selection: Selection::of_item(Creation::SELECTION),
                demo: DemoPad::default(),
            },
            turns: IntroTurnsState::created(Creation::CENTRE, made, Creation::RADIUS),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActorCarry {
    pub selection: Selection,
    pub demo: DemoPad,
}

impl ActorCarry {
    const fn enter_room(&mut self, entered: Self) {
        *self = entered;
    }

    pub const fn select(&mut self, selection: Selection) {
        self.selection = selection;
    }

    pub(in crate::production) const fn hold_demo(&mut self, demo: DemoPad) {
        self.demo = demo;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DemoPad {
    pub held: Buttons,
    pub pressed: Buttons,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadFrame {
    pub pad: DemoPad,
    pub parity: Parity,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub actor: Actor,
    room: Room,
}

#[derive(Default, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(from = "SavedRoom")]
struct Room {
    grid: Option<CollisionGrid>,
    phase: Option<Phase>,
    movement_world_cache: Option<MovementWorld>,
}

#[derive(Deserialize)]
struct SavedRoom {
    grid: Option<CollisionGrid>,
    phase: Option<Phase>,
}

#[derive(Serialize)]
struct SavingRoom<'room> {
    grid: &'room Option<CollisionGrid>,
    phase: &'room Option<Phase>,
}

impl From<SavedRoom> for Room {
    fn from(SavedRoom { grid, phase }: SavedRoom) -> Self {
        Self {
            grid,
            phase,
            movement_world_cache: None,
        }
    }
}

impl Serialize for Room {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SavingRoom {
            grid: &self.grid,
            phase: &self.phase,
        }
        .serialize(serializer)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Pending(RoomStart),
    Played(RoomStart),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Layout,
    Order,
    OutsideRoom,
    ActiveEncounter,
    Samus(super::Fault),
}

impl State {
    pub(crate) fn hold_actor(&mut self, actor: Actor) {
        self.actor = actor;
    }

    #[must_use]
    pub const fn new(actor: Actor, grid: Option<CollisionGrid>) -> Self {
        Self {
            actor,
            room: Room {
                grid,
                phase: None,
                movement_world_cache: None,
            },
        }
    }

    #[must_use]
    pub const fn active(&self) -> Option<RoomStart> {
        self.room.active()
    }

    #[must_use]
    pub const fn phase(&self) -> Option<Phase> {
        self.room.phase
    }

    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.room.is_pending()
    }

    const fn turning(&mut self) -> RoomTurn<'_> {
        RoomTurn {
            actor: self.actor.parts(),
            room: &mut self.room,
        }
    }

    pub(crate) fn restore_movement(&mut self, content: &Content) -> Result<(), Fault> {
        self.turning().restore_movement(content)
    }

    pub fn start(
        &mut self,
        start: RoomStart,
        content: &Content,
        appearance: &super::AppearanceContent,
    ) -> Result<(), Fault> {
        self.turning().start(start, content, appearance)
    }

    pub fn first_turn(
        &mut self,
        input: Opportunity,
        parity: Parity,
        environment: RoomMotion<'_>,
    ) -> Result<FirstTurn, Fault> {
        self.turning().first_turn(input, parity, environment)
    }

    pub(super) fn actor_turn(
        &mut self,
        frame: PadFrame,
        motion: RoomMotion<'_>,
        item_controls: ItemControlOutcome,
    ) -> Result<FirstTurn, Fault> {
        self.turning().actor_turn(frame, motion, item_controls)
    }
}

struct RoomTurn<'a> {
    actor: ActorParts<'a>,
    room: &'a mut Room,
}

impl RoomTurn<'_> {
    fn admits(&self, start: RoomStart) -> Result<(), Fault> {
        if self.room.is_pending() || self.room.active() == Some(start) {
            Err(Fault::Order)
        } else {
            Ok(())
        }
    }

    fn ensure_movement_world(&mut self, content: &Content) -> Result<(), Fault> {
        if self.room.movement_world_cache.is_none() {
            self.restore_movement(content)?;
        }
        Ok(())
    }

    fn restore_movement(&mut self, content: &Content) -> Result<(), Fault> {
        self.room.restore_movement(self.actor.room_actor(), content)
    }

    fn start(
        &mut self,
        start: RoomStart,
        content: &Content,
        appearance: &super::AppearanceContent,
    ) -> Result<(), Fault> {
        self.admits(start)?;

        let actor = &mut self.actor;
        let mut placed = actor.room_actor();
        let movement_world_cache = content.open(start, &mut placed)?;
        let selection = Selection::of_item(placed.selection);
        let standing = actor.stand_left(appearance)?;
        actor.enter_room(&placed, standing, selection);
        if let Some(grid) = &mut self.room.grid {
            rooms::intro_rooms::show_intro_room(
                grid,
                RoomCue::Opens {
                    start,
                    content: content.opened.of(start),
                },
            );
        }
        self.room.opened(movement_world_cache, start);
        Ok(())
    }

    fn continues(&mut self) {
        if let Some(grid) = &mut self.room.grid {
            rooms::intro_rooms::show_intro_room(grid, RoomCue::Continues);
        }
    }

    fn first_turn(
        &mut self,
        input: Opportunity,
        parity: Parity,
        environment: RoomMotion<'_>,
    ) -> Result<FirstTurn, Fault> {
        let Some(Phase::Pending(_)) = self.room.phase else {
            return Err(Fault::Order);
        };
        let control = self
            .actor
            .enter_turn(input.phase, environment.motion.movement)?;
        let controls = self
            .actor
            .recorded_item_controls(control.item_controls, input.stock_at_start);
        self.actor_turn(
            PadFrame {
                pad: input.pad,
                parity,
            },
            environment,
            controls,
        )
    }

    fn actor_turn(
        &mut self,
        PadFrame { pad, parity }: PadFrame,
        RoomMotion { content, motion }: RoomMotion<'_>,
        item_controls: ItemControlOutcome,
    ) -> Result<FirstTurn, Fault> {
        let active = self.room.active().ok_or(Fault::Order)?;
        self.ensure_movement_world(content)?;
        let actor = &mut self.actor;
        let world = self
            .room
            .movement_world_cache
            .as_ref()
            .ok_or(Fault::Order)?
            .room();
        demo_selection(actor.carry)?;
        let samus = actor
            .samus
            .frame(
                player::FrameTurn {
                    inputs: &motion.player_frame(
                        PadFrame { pad, parity },
                        item_controls,
                        actor.health.energy.whole,
                    ),
                    sound: player::appearance::BoostSound::Observed(motion.sounds_waiting),
                },
                &world,
                motion.player_content(),
            )
            .map_err(|unplayed| outside_room(super::Fault::Player(unplayed)))?;
        actor.record_demo_turn(&samus, pad);
        self.room.played(active);
        Ok(FirstTurn {
            movement: samus.outcome,
            colours: samus.colours,
            sounds: samus.sound_offers.offers().collect(),
        })
    }
}

pub struct RoomMotion<'a> {
    pub content: &'a Content,
    pub motion: Motion<'a>,
}

#[derive(Clone, Copy)]
pub struct Motion<'a> {
    pub movement: &'a super::MovementContent,
    pub appearance: &'a super::AppearanceContent,
    pub movement_rules: &'a player::movement::MovementRules,
    pub appearance_rules: &'a player::appearance::AppearanceRules,
    pub items: types::Set<types::Item>,
    pub sounds_waiting: sound::SoundsWaiting,
    pub charge: player::appearance::Charge,
    pub hurt: player::appearance::PulseObservations,
}

impl Motion<'_> {
    const fn player_content(&self) -> player::PlayerContent<'_, super::MovementContent> {
        player::PlayerContent {
            movement: self.movement,
            appearance: self.appearance.content(),
            movement_rules: self.movement_rules,
            appearance_rules: self.appearance_rules,
        }
    }

    fn player_frame(
        &self,
        PadFrame { pad, parity }: PadFrame,
        item_controls: ItemControlOutcome,
        energy: types::WholeEnergy,
    ) -> player::PlayerFrame {
        let mut activities = types::Set::default();
        activities.insert(player::appearance::Activity::Cinematic);
        player::PlayerFrame {
            held: pad.held,
            pressed: pad.pressed,
            parity,
            activities,
            items: self.items.into(),
            liquid: player::appearance::Liquid::NONE,
            charge: self.charge,
            hurt: self.hurt,
            item_controls,
            view_left: core::num::Wrapping(0),
            getaway_slowdown: player::movement::GetawaySlowdown::NONE,
            getaway_carry: types::ZERO,
            hit: None,
            energy,
        }
    }
}

const fn demo_selection(carry: &ActorCarry) -> Result<(), Fault> {
    let (None | Some(Selectable::Ammo(supplies::Ammo::Missiles))) = carry.selection.item() else {
        return Err(Fault::ActiveEncounter);
    };
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstTurn {
    pub movement: Option<player::movement::Outcome>,
    pub colours: Option<render::RowColours>,
    pub sounds: Vec<sound::EffectOffer>,
}

const fn outside_room(fault: super::Fault) -> Fault {
    if matches!(
        fault,
        super::Fault::Player(player::Unplayed::Refused(player::movement::Refused {
            reason: tilemap::MotionRefusal::Outside,
            ..
        }))
    ) {
        Fault::OutsideRoom
    } else {
        Fault::Samus(fault)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Scoped {
    room: Room,
    health: player::health::State,
    pub carry: ActorCarry,
    pub turns: IntroTurnsState,
    last_draw_jump: player::movement::JumpButton,
    #[serde(default)]
    drawn_controls: player::controls::DrawnControls,
    travelled: player::movement::TravelledDistances,
    pub finished_frames: u16,
}

impl Room {
    fn opened(&mut self, movement_world_cache: MovementWorld, start: RoomStart) {
        self.movement_world_cache = Some(movement_world_cache);
        self.phase = Some(Phase::Pending(start));
    }

    const fn played(&mut self, active: RoomStart) {
        self.phase = Some(Phase::Played(active));
    }

    const fn is_pending(&self) -> bool {
        matches!(self.phase, Some(Phase::Pending(_)))
    }

    const fn active(&self) -> Option<RoomStart> {
        match self.phase {
            Some(Phase::Pending(room) | Phase::Played(room)) => Some(room),
            None => None,
        }
    }

    fn restore_movement(&mut self, mut actor: IntroActor, content: &Content) -> Result<(), Fault> {
        self.movement_world_cache = self
            .active()
            .map(|room| content.open(room, &mut actor))
            .transpose()?;
        Ok(())
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ScopedContent {
    pub rooms: Content,
    pub movement: super::MovementContent,
    pub appearance: super::AppearanceContent,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ScopedRules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opportunity {
    pub start: Option<RoomStart>,
    pub cut: scenes::cut::CutEnd,
    pub pad: DemoPad,
    pub phase: ScenePhase,
    pub stock_at_start: StockAtStart,
    pub items: types::Set<types::Item>,
    pub sounds_waiting: sound::SoundsWaiting,
    pub charge: player::appearance::Charge,
    pub hurt: player::appearance::PulseObservations,
}

impl Scoped {
    #[must_use]
    pub fn seed(
        actor: Actor,
        grid: CollisionGrid,
        finished_frames: u16,
    ) -> crate::State<OpeningMusicState> {
        let Actor {
            samus,
            health,
            shots,
            carry,
            turns,
        } = actor;
        crate::State {
            movement: Some(samus.movement),
            appearance: Some(samus.appearance),
            figure: Some(samus.figure),
            projectiles: Some(shots),
            mode: Some(crate::ModeState::Intro(crate::IntroState::Rooms(Box::new(
                Self {
                    room: Room {
                        grid: Some(grid),
                        ..Room::default()
                    },
                    health,
                    carry,
                    turns,
                    last_draw_jump: samus.last_draw_jump,
                    drawn_controls: samus.drawn_controls,
                    travelled: samus.travelled,
                    finished_frames,
                },
            )))),
            ..crate::State::default()
        }
    }

    #[must_use]
    pub const fn grid(&self) -> Option<&CollisionGrid> {
        self.room.grid.as_ref()
    }

    #[must_use]
    pub const fn energy(&self) -> types::WholeEnergy {
        self.health.energy.whole
    }

    pub(crate) fn restore_movement(
        &mut self,
        movement: &player::movement::Samus,
        content: &Content,
    ) -> Result<(), Fault> {
        self.room.restore_movement(
            room_actor(movement.position, &self.turns, &self.carry),
            content,
        )
    }

    const fn scoped_samus(&self, samus: SamusParts) -> player::State {
        player::State {
            movement: samus.movement,
            appearance: samus.appearance,
            figure: samus.figure,
            last_draw_jump: self.last_draw_jump,
            drawn_controls: self.drawn_controls,
            travelled: self.travelled,
        }
    }

    pub(crate) fn advance(
        &mut self,
        samus: SamusParts,
        input: Opportunity,
        environment: RoomMotion<'_>,
    ) -> Result<ScopedTurn, Fault> {
        let mut player = self.scoped_samus(samus);
        let parity = super::frame::parity(self.finished_frames);
        let mut room = RoomTurn {
            actor: ActorParts {
                samus: &mut player,
                health: &mut self.health,
                carry: &mut self.carry,
                turns: &mut self.turns,
            },
            room: &mut self.room,
        };
        room.begin(input, &environment)?;
        let turn = if input.cut.is_unfinished() {
            None
        } else {
            let turn = room.first_turn(input, parity, environment)?;
            self.finished_frames = types::bounded::add_words(self.finished_frames, 1)
                .value
                .get();
            Some(turn)
        };
        self.last_draw_jump = player.last_draw_jump;
        self.drawn_controls = player.drawn_controls;
        self.travelled = player.travelled;
        Ok(ScopedTurn {
            turn,
            samus: SamusParts {
                movement: player.movement,
                appearance: player.appearance,
                figure: player.figure,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SamusParts {
    pub movement: player::movement::Samus,
    pub appearance: player::appearance::Appearance,
    pub figure: Figure,
}

pub(crate) struct ScopedTurn {
    pub turn: Option<FirstTurn>,
    pub samus: SamusParts,
}

impl RoomTurn<'_> {
    fn begin(&mut self, input: Opportunity, environment: &RoomMotion<'_>) -> Result<(), Fault> {
        match input.start {
            Some(start) => self.start(start, environment.content, environment.motion.appearance),
            None => {
                self.continues();
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
