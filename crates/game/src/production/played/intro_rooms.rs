//! Install collision and Samus's entry state before the intro's first room turn.

use super::samus::{self, Between, TurnContent, TurnInputs};
use crate::production::health_tail::HealthPin;
use crate::production::room_loading;
use crate::production::world::MovementWorld;
use crate::state::owned::PowerPin;
use canonical::Canonical;
use canonical::model::{Model, Pinned};
use core::cell::Cell as Flag;
use data::assets::intro::{IntroRoom, RoomCells};
use data::level::slope::Slopes;
use interface_hud::{Ammo, SelectableItem, Selection};
use samus_appearance::Figure;
use types::intro_rooms::{self, CollisionGrid, IntroActor, IntroRoomContent, RoomStart};
use types::save_files::SelectedWeapon;
use types::{Buttons, Pair, Parity, Pose, Position, Px, World};
use world_intro_rooms::RoomCue;

/// The room installer's fixed catalogue rule.
pub const RULE: &str = "world-intro-rooms/ShowIntroRoom";

/// The intro's causal request to open a flashback room.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Samus's fight on Zebes.
    Fight,
    /// Samus finding the baby.
    Discovery,
}

impl Start {
    const fn room_start(self) -> RoomStart {
        match self {
            Self::Fight => RoomStart::Fight,
            Self::Discovery => RoomStart::Discovery,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Room {
    content: IntroRoom,
    opened: IntroRoomContent,
    world: MovementWorld,
}

impl Room {
    fn new(content: IntroRoom, slopes: &Slopes) -> Result<Self, Fault> {
        let opened = content.content().ok_or(Fault::Layout)?;
        let width = u8::try_from(content.size.columns).map_err(|_| Fault::Layout)?;
        // The intro's cells keep their own type until world-intro-rooms' next round (#1038):
        // each converts to the room cell, a reacting cell's mark having no importer here.
        let cells = content
            .cells
            .iter()
            .map(|block| data::level::cell::room_cell(*block, None))
            .collect::<Option<Vec<_>>>()
            .ok_or(Fault::Layout)?;
        let cells = world_blocks::RoomCells::new(width, cells).ok_or(Fault::Layout)?;
        let content_of = room_loading::content([], slopes)
            .map_err(|fault| Fault::Samus(super::Fault::Load(fault)))?;
        let world = MovementWorld::new(cells, content_of, Vec::new()).map_err(|_| Fault::Layout)?;
        Ok(Self {
            content,
            opened,
            world,
        })
    }
}

/// Checked cartridge content for both starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    fight: Room,
    discovery: Room,
}

impl Content {
    /// Convert the imported blocks using the ordinary room's collision types.
    ///
    /// # Errors
    /// Missing cells or invalid collision content.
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

    /// The room's grid size, including the area beyond its loaded cells.
    #[must_use]
    pub const fn dimensions(&self, start: Start) -> [u16; 2] {
        let size = self.room(start).content.size;
        [size.columns, size.rows]
    }

    /// Source cells installed from the top left of the room.
    #[must_use]
    pub fn populated(&self, start: Start) -> &[data::level::Block] {
        &self.room(start).content.cells
    }
}

/// The saved representation of the room's collision grid.
pub struct GridPin;

impl Pinned for GridPin {
    type State = CollisionGrid;
    const NAME: &'static str = "intro-room-grid";
    const SHAPE: u64 = 0x33cb_5c44_fee6_49b6;
}

const STANDING_LEFT: Pose = Pose {
    body: types::Body::Upright,
    action: types::Action::Still,
    facing: types::Facing::Left,
    aim: types::Aim::Forward,
    gun: types::Gun::Stowed,
    legs: types::Legs::Together,
};

/// The existing actor owners and the platform mirrors read at room entry.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    /// Movement, figure and appearance.
    pub samus: samus::State,
    /// Health and protection.
    pub health: Model<HealthPin>,
    /// The existing shot slots.
    pub shots: Model<PowerPin>,
    /// Selection, previous pose and centre, and the demo pad.
    pub carry: Model<CarryPin>,
}

impl Actor {
    pub(super) fn sample_body(&mut self, content: &super::MovementContent) -> Result<(), Fault> {
        let pose = self.samus.movement.0.pose;
        self.carry.0.radius = content
            .radius(pose)
            .ok_or(Fault::Samus(super::Fault::Body(pose)))?;
        Ok(())
    }

    /// A placement standing her still facing left: her clip as samus-appearance's
    /// `PlacedStandingLeft` gives it, against her last remembered pose.
    ///
    /// Residual: the pose history's shift is samus-intro-turns' (#1003) and the movement
    /// writes samus-movement's (#1062).
    pub(super) fn stand_left(
        &mut self,
        appearance: &super::AppearanceContent,
    ) -> Result<(), Fault> {
        let placed = Figure {
            pose: STANDING_LEFT,
            sprite: types::Sprite::Plain,
        };
        let figure = self
            .samus
            .appearance
            .0
            .place_standing(
                Some(samus_appearance::StandingPlacement {
                    figure: placed,
                    remembered: self.carry.0.prior_pose,
                    start_slowdown: samus_appearance::Slowdown::NONE,
                }),
                self.samus.figure.0,
                appearance,
            )
            .map_err(|samus_appearance::MissingClip(figure)| {
                Fault::Samus(super::Fault::Clip(figure))
            })?;
        self.carry.0.older_pose = self.carry.0.prior_pose;
        self.carry.0.prior_pose = figure.pose;
        let body = &mut self.samus.movement.0;
        body.pose = figure.pose;
        body.choices.before = Some(body.choices.latest);
        body.choices.latest = figure.pose;
        self.samus.figure = Model(figure);
        Ok(())
    }

    /// Her owners' fresh States, made from the creation samus-intro-entry reports.
    ///
    /// Her shots are weapons-projectiles' State as she is made, and her appearance
    /// samus-appearance's initialization with her energy.
    ///
    /// Residual (#1064): samus-intro-turns states no entry for a newly created Samus yet, so the
    /// carry takes the creation's centre, selection and radii, and the
    /// standing pose she is made in for both its pose mirrors.
    ///
    /// # Errors
    /// The creation's energy or selection cannot enter play.
    pub fn created(creation: &samus_intro_entry::Creation) -> Result<Self, Fault> {
        use samus_intro_entry::Creation;
        let health = super::start::new_file_health(creation.energy).map_err(Fault::Samus)?;
        let samus = super::start::fresh(Creation::CENTRE, Creation::FACING, health.energy.whole);
        let standing = samus.movement.0.pose;
        Ok(Self {
            samus,
            health: Model(health),
            shots: Model(Box::new(weapons_projectiles::State::newly_created())),
            carry: Model(ActorCarry {
                selection: selection(Creation::SELECTION).ok_or(Fault::Selection)?,
                previous: Creation::CENTRE,
                prior_pose: standing,
                older_pose: standing,
                radius: Creation::RADIUS,
                demo: DemoPad::default(),
            }),
        })
    }
}

/// The saved representation of the actor's platform carry.
pub struct CarryPin;

impl Pinned for CarryPin {
    type State = ActorCarry;
    const NAME: &'static str = "intro-room-actor-carry";
    const SHAPE: u64 = 0x661c_3be4_0622_c189;
}

/// Actor facts carried across the room join.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActorCarry {
    /// Selected item.
    pub selection: Selection,
    /// The platform's previous centre.
    pub previous: Position,
    /// The platform's prior pose mirror.
    pub prior_pose: Pose,
    /// The platform's older pose mirror.
    pub older_pose: Pose,
    /// The platform's cached radii, updated on her first turn.
    pub radius: Pair<Px>,
    /// Held and new demo buttons.
    pub demo: DemoPad,
}

/// Held and newly pressed demo actions from the demo owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DemoPad {
    /// Held actions.
    pub held: Buttons,
    /// New presses.
    pub pressed: Buttons,
}

/// The intro's installed room and the independently owned state it carries to its turn.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// State from the opening or from the previous room.
    pub actor: Actor,
    /// If provided by the platform, the complete backed grid.
    pub grid: Option<Model<GridPin>>,
    phase: Option<Phase>,
}

#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Pending(Start),
    Played(Start),
}

/// A handoff that cannot be played by the admitted production owners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Room content failed to form its populated rectangle.
    Layout,
    /// The start cannot run while a turn is pending, or the first turn is already complete.
    Order,
    /// A first turn reached a cell outside the populated rectangle.
    OutsideRoom,
    /// This turn requires demo or encounter work beyond the quiet first turn.
    ActiveEncounter,
    /// The placement selected an item the HUD can't select.
    Selection,
    /// The ordinary movement or appearance turn refused the inputs or content.
    Samus(super::Fault),
}

impl State {
    /// Carry the actor owners into the intro's room scheduler.
    #[must_use]
    pub const fn new(actor: Actor, grid: Option<Model<GridPin>>) -> Self {
        Self {
            actor,
            grid,
            phase: None,
        }
    }

    /// The room already installed, including while its first turn is pending.
    #[must_use]
    pub const fn active(&self) -> Option<Start> {
        match self.phase {
            Some(Phase::Pending(room) | Phase::Played(room)) => Some(room),
            None => None,
        }
    }

    /// Whether the room is installed and has yet to take its first turn.
    #[must_use]
    pub const fn pending(&self) -> bool {
        matches!(self.phase, Some(Phase::Pending(_)))
    }

    /// Install the requested room before the demo and movement run.
    ///
    /// # Errors
    /// An unconsumed start or a missing standing clip.
    pub fn start(
        &mut self,
        start: Start,
        content: &Content,
        appearance: &super::AppearanceContent,
    ) -> Result<(), Fault> {
        if self.pending() || self.active() == Some(start) {
            return Err(Fault::Order);
        }

        let room_start = start.room_start();
        let actor = &mut self.actor;
        let mut placed = IntroActor {
            centre: actor.samus.movement.0.position,
            previous: actor.carry.0.previous,
            selection: super::save_snapshot::selected_weapon(actor.carry.0.selection),
            pad: intro_rooms::DemoPad {
                held: actor.carry.0.demo.held,
                pressed: actor.carry.0.demo.pressed,
            },
        };
        world_intro_rooms::place_samus_in_intro_room(&mut placed, room_start);
        let selection = selection(placed.selection).ok_or(Fault::Selection)?;
        actor.stand_left(appearance)?;
        actor.samus.movement.0.position = placed.centre;
        actor.carry.0.previous = placed.previous;
        actor.carry.0.selection = selection;
        actor.carry.0.demo = DemoPad {
            held: placed.pad.held,
            pressed: placed.pad.pressed,
        };
        if let Some(grid) = &mut self.grid {
            world_intro_rooms::show_intro_room(
                &mut grid.0,
                RoomCue::Opens {
                    start: room_start,
                    content: &content.room(start).opened,
                },
            );
        }
        self.phase = Some(Phase::Pending(start));
        Ok(())
    }

    /// Keep the room as it is on a room turn or a cut without a start.
    fn continues(&mut self) {
        if let Some(grid) = &mut self.grid {
            world_intro_rooms::show_intro_room(&mut grid.0, RoomCue::Continues);
        }
    }

    /// Play the single admitted quiet turn after setup. The caller supplies the live frame
    /// parity and demo pad and orders this before encounter contact.
    ///
    /// # Errors
    /// Setup is missing or already consumed, the demo or shots are active, or the ordinary
    /// turn cannot be played in the populated room.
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
        if pad != DemoPad::default()
            || self.actor.shots.0.count.0 != 0
            || self.actor.shots.0.cooldown.0 != 0
            || self
                .actor
                .shots
                .0
                .slots
                .values()
                .any(|slot| slot.body().is_some())
        {
            return Err(Fault::ActiveEncounter);
        }
        self.actor.sample_body(motion.movement)?;
        self.actor_turn(pad, parity, content, motion, true)
    }

    /// Step motion and appearance after the demo has issued its controls.
    ///
    /// # Errors
    /// The room is absent, the selection is unsupported, or motion fails.
    pub(super) fn actor_turn(
        &mut self,
        pad: DemoPad,
        parity: Parity,
        content: &Content,
        motion: &Motion<'_>,
        controlled: bool,
    ) -> Result<FirstTurn, Fault> {
        let active = self.active().ok_or(Fault::Order)?;
        let actor = &mut self.actor;
        let world = Populated {
            world: content.room(active).world.asking(),
            outside: Flag::new(false),
        };
        let mut activities = types::Set::default();
        activities[samus_appearance::Activity::Cinematic] = true;
        let energy = actor.health.0.energy.whole;
        let selected = match actor.carry.0.selection.item() {
            Some(SelectableItem::Ammo(Ammo::Missiles)) => samus_appearance::SelectedItem::Missiles,
            None => samus_appearance::SelectedItem::None,
            Some(_) => return Err(Fault::ActiveEncounter),
        };
        let (her, ()) = actor
            .samus
            .turn(
                TurnInputs {
                    held: pad.held,
                    pressed: pad.pressed,
                    parity,
                    activities,
                    items: motion.items,
                    liquid: samus_appearance::Liquid::NONE,
                    sounds_waiting: motion.sounds_waiting,
                    charge: motion.charge,
                    hurt: motion.hurt,
                    item_controls: if controlled {
                        samus_appearance::ItemControls::Ran(samus_appearance::ItemControlAnswer {
                            before: selected,
                            after: selected,
                            eligibility: samus_appearance::ControlEligibility::Eligible,
                        })
                    } else {
                        samus_appearance::ItemControls::Skipped
                    },
                    view_left: core::num::Wrapping(0),
                    getaway_slowdown: samus_movement::Slowdown::NONE,
                    getaway_carry: types::ZERO,
                },
                &world,
                TurnContent {
                    movement: motion.movement,
                    appearance: motion.appearance,
                    movement_rules: motion.movement_rules,
                    appearance_rules: motion.appearance_rules,
                },
                |_| {
                    Ok(Between {
                        played: (),
                        hit: None,
                        energy,
                    })
                },
            )
            .map_err(Fault::Samus)?;
        if world.outside.get() {
            return Err(Fault::OutsideRoom);
        }
        if let Some(unanswered) = world.world.unanswered() {
            return Err(Fault::Samus(super::Fault::Unanswered(unanswered)));
        }
        if her
            .outcome
            .as_ref()
            .is_some_and(|outcome| outcome.recorded_choice.is_some())
        {
            actor.carry.0.older_pose = actor.carry.0.prior_pose;
            actor.carry.0.prior_pose = her.samus.pose;
        }
        actor
            .samus
            .played(her.samus, &her, samus::jump_button(pad.held));
        actor.carry.0.demo = pad;
        self.phase = Some(Phase::Played(active));
        Ok(FirstTurn {
            movement: her.outcome,
            colours: her.colours,
            sounds: her.sounds,
        })
    }
}

/// Imported Samus content, tuning and external inputs at the join.
pub struct Motion<'a> {
    /// Pose bodies and cannon headings.
    pub movement: &'a super::MovementContent,
    /// Clips by figure and run pace.
    pub appearance: &'a super::AppearanceContent,
    /// Movement tuning.
    pub movement_rules: &'a samus_movement::Rules,
    /// Appearance tuning.
    pub appearance_rules: &'a samus_appearance::Rules,
    /// Equipped items from the intro loan.
    pub items: types::Set<types::Item>,
    /// Current sound occupancy read by appearance.
    pub sounds_waiting: samus_appearance::SoundsWaiting,
    /// Current charge read by appearance.
    pub charge: samus_appearance::Charge,
    /// The suit selection and grapple activity her hurt colours read, as observed.
    pub hurt: samus_appearance::PulseObservations,
}

/// Outputs from the ordinary movement and appearance owners.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstTurn {
    /// What her movement produced for readers after it.
    pub movement: Option<samus_movement::Outcome>,
    /// The row her appearance asks the palette owner to set.
    pub colours: Option<types::RowColours>,
    /// The sound opportunities her appearance produced.
    pub sounds: Vec<samus_appearance::SoundOffer>,
}

/// The HUD's selection of the item the placement selects, if the HUD can select it.
const fn selection(weapon: SelectedWeapon) -> Option<Selection> {
    let item = match weapon {
        SelectedWeapon::Nothing => return Some(Selection::None),
        SelectedWeapon::Missiles => SelectableItem::Ammo(Ammo::Missiles),
        SelectedWeapon::SuperMissiles => SelectableItem::Ammo(Ammo::SuperMissiles),
        SelectedWeapon::PowerBombs => SelectableItem::Ammo(Ammo::PowerBombs),
        SelectedWeapon::GrappleBeam => SelectableItem::GrappleBeam,
        SelectedWeapon::XRayScope => SelectableItem::XRayScope,
        SelectedWeapon::Unrecognized(_) => return None,
    };
    Some(Selection::Item(item))
}

/// Record any query that would need the unpopulated part of the room.
struct Populated<'a> {
    world: crate::production::world::Asking<'a>,
    outside: Flag<bool>,
}

impl Populated<'_> {
    fn visit(&self, at: types::Cell) {
        if !self.world.contains(at) {
            self.outside.set(true);
        }
    }
}

impl World for Populated<'_> {
    fn block(&self, at: types::Cell) -> types::Block {
        self.visit(at);
        self.world.block(at)
    }

    fn lets_through(&self, at: types::Cell, way: types::Way) -> bool {
        self.visit(at);
        self.world.lets_through(at, way)
    }

    fn solid_enemies(&self) -> &[types::Hitbox] {
        self.world.solid_enemies()
    }
}

/// A room join with the live finished-work count carried across both cuts.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Scoped {
    /// The room and her actor owners.
    pub rooms: State,
    /// Finished-work count from the frame owner.
    pub finished_frames: u16,
}

/// Imported immutable content for a scoped pair of room cuts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedContent {
    /// Playable room geometry.
    pub rooms: Content,
    /// Imported movement bodies and cannon headings.
    pub movement: super::MovementContent,
    /// Imported appearance clips and paces.
    pub appearance: super::AppearanceContent,
}

/// Tuning used during the room's ordinary actor turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedRules {
    /// Movement rules.
    pub movement: samus_movement::Rules,
    /// Appearance rules.
    pub appearance: samus_appearance::Rules,
}

/// Scoped inputs from the intro, demo, audio and frame owners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opportunity {
    /// Start requested during this interval, if one occurs.
    pub start: Option<Start>,
    /// Whether the frame's work finished before this cut.
    pub finished: bool,
    /// Causally admitted demo input.
    pub pad: DemoPad,
    /// Equipped items.
    pub items: types::Set<types::Item>,
    /// Sound queue occupancy.
    pub sounds_waiting: samus_appearance::SoundsWaiting,
    /// Current weapon charge.
    pub charge: samus_appearance::Charge,
    /// The suit selection and grapple activity her hurt colours read, as observed.
    pub hurt: samus_appearance::PulseObservations,
}

pub(crate) fn validate_pins() -> Result<(), canonical::model::Unpinned> {
    use crate::state::owned::{AppearancePin, MovementPin};
    use canonical::model::pin_holds;
    pin_holds::<CarryPin>()
        .and_then(|()| pin_holds::<GridPin>())
        .and_then(|()| pin_holds::<HealthPin>())
        .and_then(|()| pin_holds::<PowerPin>())
        .and_then(|()| pin_holds::<MovementPin>())
        .and_then(|()| pin_holds::<AppearancePin>())
        .and_then(|()| pin_holds::<samus::FigurePin>())
        .and_then(|()| pin_holds::<samus::JumpButtonPin>())
        .and_then(|()| pin_holds::<samus::TravelPin>())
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
