use super::samus::{self, TurnContent};

use crate::production::room_loading;
use crate::production::world::MovementWorld;
use data::level::{Block, cell};
use hud::{CancelButton, Controls, MovedBy, SelectButton, Selection, StockAtStart};
use player::appearance::Figure;
use player::intro_turns::{ControlTurn, IntroTurnsState, PoseBodies};
use player::pose::Pose;
use rooms::intro_rooms::RoomCue;
pub use rooms::intro_rooms::state::RoomStart as Start;
use rooms::intro_rooms::state::{CollisionGrid, IntroActor};
use rooms::loader::{FlashbackLoad, FlashbackRooms, LoaderContent};
use serde::{Deserialize, Serialize};
use tilemap::SlopeShapes;
use types::item_controls::{ItemControlOutcome, ItemControls};
use types::playback::ScenePhase;
use types::supplies::{self, Selectable};
use types::{Buttons, Parity};

pub const RULE: &str = "world-intro-rooms/ShowIntroRoom";

fn world(opened: CollisionGrid, slopes: &SlopeShapes) -> Result<MovementWorld, Fault> {
    let width = u8::try_from(opened.size.columns).map_err(|_| Fault::Layout)?;
    let cells = opened
        .cells
        .into_iter()
        .map(|loaded| {
            let mark = cell::packed_mark(&loaded.mark, None).ok_or(Fault::Layout)?;
            let block = Block::new(cell::word(loaded.kind, loaded.look), mark);
            let slope =
                crate::content::loader::resolved_slope(block.kind, slopes).map_err(|fault| {
                    Fault::Samus(super::Fault::Load(room_loading::LoadFault::Content(fault)))
                })?;
            cell::room_cell(block, slope.map(types::room_cell::Mark::Slope)).ok_or(Fault::Layout)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let cells = tilemap::RoomCells::new(width, cells).ok_or(Fault::Layout)?;
    let content_of = crate::content::loader::exits([]);
    MovementWorld::new(cells, content_of, Vec::new()).map_err(|_| Fault::Layout)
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

    fn open(&self, start: Start, actor: &mut IntroActor) -> Result<MovementWorld, Fault> {
        let opened = FlashbackLoad::new(start)
            .turn(&self.opened, actor)
            .ok_or(Fault::Order)?;
        world(opened, &self.slopes)
    }
}

const STANDING_LEFT: Pose = Pose {
    body: types::Body::Upright,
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

impl Actor {
    const fn room_actor(&self) -> IntroActor {
        IntroActor {
            centre: self.samus.movement.position,
            previous: self.turns.previous_centre,
            selection: self.carry.selection.item(),
            pad: rooms::intro_rooms::state::DemoPad {
                held: self.carry.demo.held,
                pressed: self.carry.demo.pressed,
            },
        }
    }

    pub(super) fn enter_turn(
        &mut self,
        phase: ScenePhase,
        content: &super::MovementContent,
    ) -> Result<ControlTurn, Fault> {
        self.turns
            .enter_turn(phase, self.samus.movement.pose, content)
            .map_err(|missing| Fault::Samus(super::Fault::Body(missing.pose)))
    }

    pub(super) fn recorded_item_controls(
        &mut self,
        decision: ItemControls,
        stock: StockAtStart,
    ) -> ItemControlOutcome {
        self.carry
            .selection
            .run_item_controls(
                decision,
                (
                    Controls {
                        select: SelectButton::NotPressed,
                        cancel: CancelButton::NotPressed,
                        facing: self.samus.movement.pose.facing,
                    },
                    MovedBy::Demo,
                ),
                stock,
            )
            .0
    }

    pub(super) fn stand_left(
        &mut self,
        appearance: &super::AppearanceContent,
    ) -> Result<Pose, Fault> {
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
                appearance,
            )
            .map_err(|player::appearance::MissingClip(figure)| {
                Fault::Samus(super::Fault::Clip(figure))
            })?;
        self.samus.movement.stand_still_facing_left();
        self.samus.figure = figure;
        Ok(figure.pose)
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

impl PoseBodies for super::MovementContent {
    fn radius(&self, pose: Pose) -> Option<types::Radius> {
        Self::radius(self, pose)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActorCarry {
    pub selection: Selection,
    pub demo: DemoPad,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DemoPad {
    pub held: Buttons,
    pub pressed: Buttons,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub actor: Actor,
    pub grid: Option<CollisionGrid>,
    phase: Option<Phase>,
    #[serde(skip)]
    movement_world_cache: Option<MovementWorld>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Pending(Start),
    Played(Start),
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
    #[must_use]
    pub const fn new(actor: Actor, grid: Option<CollisionGrid>) -> Self {
        Self {
            actor,
            grid,
            phase: None,
            movement_world_cache: None,
        }
    }

    #[must_use]
    pub const fn active(&self) -> Option<Start> {
        match self.phase {
            Some(Phase::Pending(room) | Phase::Played(room)) => Some(room),
            None => None,
        }
    }

    #[must_use]
    pub const fn pending(&self) -> bool {
        matches!(self.phase, Some(Phase::Pending(_)))
    }

    pub(crate) fn restore_movement(&mut self, content: &Content) -> Result<(), Fault> {
        self.movement_world_cache = self
            .active()
            .map(|room| content.open(room, &mut self.actor.room_actor()))
            .transpose()?;
        Ok(())
    }

    pub fn start(
        &mut self,
        start: Start,
        content: &Content,
        appearance: &super::AppearanceContent,
    ) -> Result<(), Fault> {
        if self.pending() || self.active() == Some(start) {
            return Err(Fault::Order);
        }

        let actor = &mut self.actor;
        let mut placed = actor.room_actor();
        let movement_world_cache = content.open(start, &mut placed)?;
        let selection = Selection::of_item(placed.selection);
        let standing = actor.stand_left(appearance)?;
        actor.samus.movement.position = placed.centre;
        actor.turns.start_room(standing, placed.previous);
        actor.carry.selection = selection;
        actor.carry.demo = DemoPad {
            held: placed.pad.held,
            pressed: placed.pad.pressed,
        };
        if let Some(grid) = &mut self.grid {
            rooms::intro_rooms::show_intro_room(
                grid,
                RoomCue::Opens {
                    start,
                    content: content.opened.of(start),
                },
            );
        }
        self.movement_world_cache = Some(movement_world_cache);
        self.phase = Some(Phase::Pending(start));
        Ok(())
    }

    fn continues(&mut self) {
        if let Some(grid) = &mut self.grid {
            rooms::intro_rooms::show_intro_room(grid, RoomCue::Continues);
        }
    }

    pub fn first_turn(
        &mut self,
        input: Opportunity,
        parity: Parity,
        environment: RoomMotion<'_>,
    ) -> Result<FirstTurn, Fault> {
        if !self.pending() {
            return Err(Fault::Order);
        }
        let control = self
            .actor
            .enter_turn(input.phase, environment.motion.movement)?;
        let controls = self
            .actor
            .recorded_item_controls(control.item_controls, input.stock_at_start);
        self.actor_turn((input.pad, parity), environment, controls)
    }

    pub(super) fn actor_turn(
        &mut self,
        (pad, parity): (DemoPad, Parity),
        RoomMotion { content, motion }: RoomMotion<'_>,
        item_controls: ItemControlOutcome,
    ) -> Result<FirstTurn, Fault> {
        let active = self.active().ok_or(Fault::Order)?;
        if self.movement_world_cache.is_none() {
            self.restore_movement(content)?;
        }
        let actor = &mut self.actor;
        let world = self
            .movement_world_cache
            .as_ref()
            .ok_or(Fault::Order)?
            .room();
        let mut activities = types::Set::default();
        activities[player::appearance::Activity::Cinematic] = true;
        let energy = actor.health.energy.whole;
        if !matches!(
            actor.carry.selection.item(),
            None | Some(Selectable::Ammo(supplies::Ammo::Missiles))
        ) {
            return Err(Fault::ActiveEncounter);
        }
        let her = actor
            .samus
            .frame(
                &player::PlayerFrame {
                    held: pad.held,
                    pressed: pad.pressed,
                    parity,
                    activities,
                    items: motion.items,
                    liquid: player::appearance::Liquid::NONE,
                    sounds_waiting: motion.sounds_waiting,
                    charge: motion.charge,
                    hurt: motion.hurt,
                    item_controls,
                    view_left: core::num::Wrapping(0),
                    getaway_slowdown: player::movement::GetawaySlowdown::NONE,
                    getaway_carry: types::ZERO,
                    hit: None,
                    energy,
                },
                &world,
                TurnContent {
                    movement: motion.movement,
                    appearance: motion.appearance,
                    movement_rules: motion.movement_rules,
                    appearance_rules: motion.appearance_rules,
                },
            )
            .map_err(|unplayed| outside_room(samus::unplayed(unplayed)))?;
        actor.turns.resolve_choice(
            her.outcome
                .as_ref()
                .and_then(|outcome| outcome.recorded_choice),
        );
        actor
            .samus
            .played(her.samus, &her, player::movement::JumpButton::of(pad.held));
        actor.carry.demo = pad;
        self.phase = Some(Phase::Played(active));
        Ok(FirstTurn {
            movement: her.outcome,
            colours: her.colours,
            sounds: her.sounds,
        })
    }
}

pub struct RoomMotion<'a> {
    pub content: &'a Content,
    pub motion: &'a Motion<'a>,
}

pub struct Motion<'a> {
    pub movement: &'a super::MovementContent,
    pub appearance: &'a super::AppearanceContent,
    pub movement_rules: &'a player::movement::MovementRules,
    pub appearance_rules: &'a player::appearance::AppearanceRules,
    pub items: types::Set<types::Item>,
    pub sounds_waiting: player::appearance::SoundsWaiting,
    pub charge: player::appearance::Charge,
    pub hurt: player::appearance::PulseObservations,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstTurn {
    pub movement: Option<player::movement::Outcome>,
    pub colours: Option<render::RowColours>,
    pub sounds: Vec<player::appearance::SoundOffer>,
}

const fn outside_room(fault: super::Fault) -> Fault {
    let outside = matches!(
        fault,
        super::Fault::Refused(player::movement::Refused {
            reason: tilemap::MotionRefusal::Outside,
            ..
        })
    );
    if outside {
        Fault::OutsideRoom
    } else {
        Fault::Samus(fault)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Scoped {
    pub rooms: State,
    pub finished_frames: u16,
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
    pub start: Option<Start>,
    pub cut: scenes::cut::CutEnd,
    pub pad: DemoPad,
    pub phase: ScenePhase,
    pub stock_at_start: StockAtStart,
    pub items: types::Set<types::Item>,
    pub sounds_waiting: player::appearance::SoundsWaiting,
    pub charge: player::appearance::Charge,
    pub hurt: player::appearance::PulseObservations,
}

impl Scoped {
    pub(crate) fn advance(
        &mut self,
        input: Opportunity,
        content: &ScopedContent,
        rules: &ScopedRules,
    ) -> Result<Option<FirstTurn>, Fault> {
        if let Some(start) = input.start {
            self.rooms
                .start(start, &content.rooms, &content.appearance)?;
        } else {
            self.rooms.continues();
        }
        if input.cut.is_unfinished() {
            return Ok(None);
        }
        let turn = self.rooms.first_turn(
            input,
            super::frame::parity(self.finished_frames),
            RoomMotion {
                content: &content.rooms,
                motion: &Motion {
                    movement: &content.movement,
                    appearance: &content.appearance,
                    movement_rules: &rules.movement,
                    appearance_rules: &rules.appearance,
                    items: input.items,
                    sounds_waiting: input.sounds_waiting,
                    charge: input.charge,
                    hurt: input.hurt,
                },
            },
        )?;
        self.finished_frames =
            super::frame::finished(self.finished_frames, rooms::doors::Finishing::Finished);
        Ok(Some(turn))
    }
}

#[cfg(test)]
mod tests;
