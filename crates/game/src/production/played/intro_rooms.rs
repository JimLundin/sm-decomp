use super::samus::{self, TurnContent};
use crate::production::room_loading;
use crate::production::world::{MovementWorld, Refusal};
use data::assets::intro::{IntroRoom, RoomCells};
use data::level::slope::Slopes;
use hud::{Ammo, SelectableItem, Selection};
use player::appearance::Figure;
use player::intro_turns::{IntroTurnsState, PoseBodies, control_turn};
use player::pose::Pose;
use rooms::intro_rooms::RoomCue;
pub use rooms::intro_rooms::state::RoomStart as Start;
use rooms::intro_rooms::state::{CollisionGrid, IntroActor};
use serde::{Deserialize, Serialize};
use types::item_controls::{ItemControlAnswer, ItemControlOutcome, ItemControls};
use types::playback::{ScenePhase, TimelinePlace};
use types::room_cell::RoomCell;
use types::supplies::{self, Selectable};
use types::{Buttons, Parity};

pub const RULE: &str = "world-intro-rooms/ShowIntroRoom";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Room {
    opened: CollisionGrid,
    world: MovementWorld,
}

impl Room {
    fn new(content: IntroRoom, slopes: &Slopes) -> Result<Self, Fault> {
        let opened = content.content().ok_or(Fault::Layout)?;
        let width = u8::try_from(content.size.columns).map_err(|_| Fault::Layout)?;
        let slopes = crate::content::loader::slope_shapes(slopes).map_err(|fault| {
            Fault::Samus(super::Fault::Load(room_loading::LoadFault::Content(fault)))
        })?;
        let cells = content
            .cells
            .into_iter()
            .map(|block| {
                let slope = crate::content::loader::resolved_slope(block.kind, &slopes).map_err(
                    |fault| {
                        Fault::Samus(super::Fault::Load(room_loading::LoadFault::Content(fault)))
                    },
                )?;
                data::level::cell::room_cell(block, slope.map(types::room_cell::Mark::Slope))
                    .ok_or(Fault::Layout)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let cells = tilemap::RoomCells::new(width, cells).ok_or(Fault::Layout)?;
        let content_of = crate::content::loader::exits([]);
        let world = MovementWorld::new(cells, content_of, Vec::new()).map_err(|_| Fault::Layout)?;
        Ok(Self { opened, world })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    fight: Room,
    discovery: Room,
}

impl Content {
    pub fn new(cells: RoomCells, slopes: &Slopes) -> Result<Self, Fault> {
        Ok(Self {
            fight: Room::new(cells.fight, slopes)?,
            discovery: Room::new(cells.discovery, slopes)?,
        })
    }

    const fn room(&self, start: Start) -> &Room {
        match start {
            Start::Fight => &self.fight,
            Start::Discovery => &self.discovery,
        }
    }

    #[must_use]
    pub const fn dimensions(&self, start: Start) -> [u16; 2] {
        let size = self.room(start).opened.size;
        [size.columns, size.rows]
    }

    #[must_use]
    pub fn populated(&self, start: Start) -> &[RoomCell] {
        &self.room(start).opened.cells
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
    pub(super) fn sample_body(
        &mut self,
        phase: ScenePhase,
        content: &super::MovementContent,
    ) -> Result<(), Fault> {
        let pose = self.samus.movement.pose;
        let radius = content
            .radius(pose)
            .ok_or(Fault::Samus(super::Fault::Body(pose)))?;
        self.turns.sample_body(phase, pose, &Checked(radius));
        Ok(())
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
                selection: selection(Creation::SELECTION),
                demo: DemoPad::default(),
            },
            turns: IntroTurnsState::created(Creation::CENTRE, made, Creation::RADIUS),
        })
    }
}

struct Checked(types::Radius);

impl PoseBodies for Checked {
    fn radius(&self, _: Pose) -> types::Radius {
        self.0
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
        let mut placed = IntroActor {
            centre: actor.samus.movement.position,
            previous: actor.turns.previous_centre,
            selection: super::save_snapshot::selected_item(actor.carry.selection),
            pad: rooms::intro_rooms::state::DemoPad {
                held: actor.carry.demo.held,
                pressed: actor.carry.demo.pressed,
            },
        };
        rooms::intro_rooms::place_samus_in_intro_room(&mut placed, start);
        let selection = selection(placed.selection);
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
                    content: &content.room(start).opened,
                },
            );
        }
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
        pad: DemoPad,
        parity: Parity,
        content: &Content,
        motion: &Motion<'_>,
    ) -> Result<FirstTurn, Fault> {
        if !self.pending() {
            return Err(Fault::Order);
        }
        let phase = ScenePhase::Battle(TimelinePlace::at_start());
        self.actor.sample_body(phase, motion.movement)?;
        self.actor_turn(
            pad,
            parity,
            content,
            motion,
            control_turn(phase).item_controls,
        )
    }

    pub(super) fn actor_turn(
        &mut self,
        pad: DemoPad,
        parity: Parity,
        content: &Content,
        motion: &Motion<'_>,
        item_controls: ItemControls,
    ) -> Result<FirstTurn, Fault> {
        let active = self.active().ok_or(Fault::Order)?;
        let actor = &mut self.actor;
        let world = content.room(active).world.within_rows();
        let mut activities = types::Set::default();
        activities[player::appearance::Activity::Cinematic] = true;
        let energy = actor.health.energy.whole;
        let selected = match actor.carry.selection.item() {
            Some(SelectableItem::Ammo(Ammo::Missiles)) => {
                Some(Selectable::Ammo(supplies::Ammo::Missiles))
            }
            None => None,
            Some(_) => return Err(Fault::ActiveEncounter),
        };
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
                    item_controls: match item_controls {
                        ItemControls::Ran => ItemControlOutcome::Ran(ItemControlAnswer {
                            eligible: true,
                            before: selected,
                            after: selected,
                        }),
                        ItemControls::Skipped => ItemControlOutcome::Skipped,
                    },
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
        if her
            .outcome
            .as_ref()
            .is_some_and(|outcome| outcome.recorded_choice.is_some())
        {
            actor.turns.poses.remember(her.samus.pose);
        }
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

const fn selection(item: Option<Selectable>) -> Selection {
    let item = match item {
        None => return Selection::None,
        Some(Selectable::Ammo(ammo)) => SelectableItem::Ammo(match ammo {
            supplies::Ammo::Missiles => Ammo::Missiles,
            supplies::Ammo::SuperMissiles => Ammo::SuperMissiles,
            supplies::Ammo::PowerBombs => Ammo::PowerBombs,
        }),
        Some(Selectable::GrappleBeam) => SelectableItem::GrappleBeam,
        Some(Selectable::XRayScope) => SelectableItem::XRayScope,
    };
    Selection::Item(item)
}

const fn outside_room(fault: super::Fault) -> Fault {
    let outside = matches!(
        fault,
        super::Fault::Refused(player::movement::Refused {
            reason: Refusal::PastTheCells | Refusal::PastTheRow,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedContent {
    pub rooms: Content,
    pub movement: super::MovementContent,
    pub appearance: super::AppearanceContent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedRules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opportunity {
    pub start: Option<Start>,
    pub finished: bool,
    pub pad: DemoPad,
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
        if !input.finished {
            return Ok(None);
        }
        let turn = self.rooms.first_turn(
            input.pad,
            super::frame::parity(self.finished_frames),
            &content.rooms,
            &Motion {
                movement: &content.movement,
                appearance: &content.appearance,
                movement_rules: &rules.movement,
                appearance_rules: &rules.appearance,
                items: input.items,
                sounds_waiting: input.sounds_waiting,
                charge: input.charge,
                hurt: input.hurt,
            },
        )?;
        self.finished_frames =
            super::frame::finished(self.finished_frames, super::frame::finishing(true));
        Ok(Some(turn))
    }
}

#[cfg(test)]
mod tests;
