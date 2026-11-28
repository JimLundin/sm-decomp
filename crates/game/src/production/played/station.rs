//! The Ceres station's actors: the room's list, held frame to frame, and what their turns give.
//!
//! The station's model ([`StationActors`]) runs the doors and asks this loop for every other
//! actor's turn. This loop runs those turns from the actors' own state, then carries out what
//! the frame answers, in its order: the shake, the frame's one hit, the colours, the walls'
//! goal and, after her moves, a flyby's requests. Room loading's progress at a passage's cut
//! gives the actors that leave and arrive.

use super::passage::Passing;
use super::{Content, Fault, Rules, ceres_doors, ridley, shaft, warning};
use crate::production::room_loading::{self, CeresActors};
use boss_ceres_ridley::{
    ActorPosition, ActorsFrame, CeresDoor, CeresRidley, Clearing, FlybyRequests, FrameStart,
    HeadActor, Her, HerPresence, Lights, OverlayTurn, OwnTurns, PadAndCover, PlacedWalls,
    RidleyColours, RidleyRun, RidleyTurn, RoomActor, ShownColours, Stage, StationActors,
    StationProgress, Vent, VentTurn, WarningTurn,
};
use enemy_interactions::actor::{ActorClock, Participation};
use types::ceres_warning::WarningState;
use types::{Hit, Pair, Parts as _};
use world_doors::Palette;

/// The station's actors in her room, carried frame to frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The room's actors in the room's order, its Ceres doors among them as their turns leave
    /// them.
    pub actors: StationActors,
    /// How many of the last room's actors room loading has cleared in the passage so far.
    pub cleared: usize,
    /// The room's steam vents, in the list's order of its vents; the escape shaft holds its own.
    pub vents: Vec<Vent>,
    /// The Ceres shaft's elevator pad and the cover below it.
    pub pad_and_cover: PadAndCover,
    /// The escape overlay, mounted vents and turning view placed by the passage.
    pub escape_shaft: Option<shaft::EscapeShaft>,
    /// Ceres Ridley and the baby, in his room.
    pub ridley: Option<CeresRidley>,
    /// Ridley's turns and his own shake, as the enemy framework counts them (C1).
    pub ridley_clock: ActorClock,
    /// The warning phase and glow while Ridley's room carries them.
    pub warning: Option<WarningState>,
    /// The Ceres station's stage, which his placing sets.
    pub stage: Stage,
}

/// When the room's enemies run: in play they can reach her as the frame starts. During a
/// passage she is unavailable for contact.
#[derive(Clone, Copy)]
pub(super) enum Running<'a> {
    /// A frame of play, with her frame-start position, body and protection.
    Play(Option<&'a Her>),
    /// A passage is under way.
    Passage,
}

/// The frame's one hit, for her reaction and her health.
#[derive(Clone, Copy)]
pub(super) struct Contact {
    /// The side and push duration read by movement.
    pub(super) hit: Hit,
    /// What it takes from her energy.
    pub(super) worth: samus_health::WholeEnergy,
}

impl Contact {
    /// The side and push duration read by movement.
    pub(super) const fn push(self) -> Hit {
        self.hit
    }
}

/// One run of the room's actors: the turns the station's model answered, with what each actor
/// this loop runs gave, and the room's quake as the turns leave it.
pub(super) struct Enemies {
    /// The room's actors as the turns leave them; none if the actors didn't run.
    pub(super) actors: Option<StationActors>,
    /// What the station's model answered.
    pub(super) frame: Option<ActorsFrame>,
    /// Ridley's run; none outside his room.
    pub(super) ridley: Option<RidleyRun>,
    /// His enemy framework clock after his turn has counted; none if he didn't run.
    pub(super) ridley_clock: Option<ActorClock>,
    pub(super) warning: Option<warning::Output>,
    /// The vents after their run, if the room ran its enemies.
    pub(super) vents: Option<Vec<Vent>>,
    /// The frame's one hit.
    pub(super) contact: Option<Contact>,
    /// The hit a steam puff gave, offered to her movement and health.
    pub(super) steam_hit: Option<Hit>,
    /// Each Ceres door's run, in turn order.
    pub(super) doors: Vec<boss_ceres_ridley::Run>,
    /// What the shaft's lights show; none without its overlay.
    pub(super) lights: Option<Lights>,
    pub(super) shaft: Option<shaft::EscapeShaft>,
    pub(super) shaft_actors: Option<OverlayTurn>,
    pub(super) shaft_vent_turns: Vec<enemy_interactions::actor::Participation>,
    /// The boxes of the doors her motion meets this frame, in the room's order.
    pub(super) blocking: Vec<types::Hitbox>,
    /// The room's quake after the turns' shake.
    pub(super) quake: world_quake::State,
}

impl Enemies {
    /// The contact shared by her reaction and health.
    pub(super) const fn contact(&self) -> Option<Contact> {
        self.contact
    }

    /// The quake's request for the actors' shake refreshes Ridley's clock, after his body's
    /// draw has spent it.
    pub(super) fn shake_ridley(&mut self, actors_asked: bool) {
        if let Some(clock) = self.ridley_clock.as_mut().filter(|_| actors_asked) {
            clock.refresh(Participation::Ran);
        }
    }

    /// A flyby turn's requests, which take effect after her moves.
    pub(super) fn flyby(&self) -> Option<FlybyRequests> {
        self.frame.as_ref().and_then(|frame| frame.flyby)
    }

    /// No run of the room's enemies: the quake as it was.
    pub(super) const fn none(quake: world_quake::State) -> Self {
        Self {
            actors: None,
            frame: None,
            ridley: None,
            ridley_clock: None,
            warning: None,
            vents: None,
            contact: None,
            steam_hit: None,
            doors: Vec::new(),
            lights: None,
            shaft: None,
            shaft_actors: None,
            shaft_vent_turns: Vec::new(),
            blocking: Vec::new(),
            quake,
        }
    }
}

/// The room's actors in the room's order: its first enemy at the head (Ridley, or the shaft's
/// overlay), then its doors and vents by their places among its enemies.
pub(super) fn listed(placed: &CeresActors) -> StationActors {
    let head = if placed.ridley.is_some() {
        Some(HeadActor::Ridley)
    } else {
        placed.shaft_overlay.map(|_| HeadActor::Overlay)
    };
    in_room_order(
        head,
        placed
            .slots
            .doors
            .iter()
            .copied()
            .zip(placed.doors.iter().copied()),
        placed.slots.vents.iter().copied(),
    )
}

/// The room's actors in the room's order: `head`, then the doors and vents by their places among
/// the room's enemies.
pub fn in_room_order(
    head: Option<HeadActor>,
    doors: impl Iterator<Item = (usize, CeresDoor)>,
    vents: impl Iterator<Item = usize>,
) -> StationActors {
    let mut rest: Vec<(usize, RoomActor)> = doors
        .map(|(slot, door)| (slot, RoomActor::Door(door)))
        .chain(vents.map(|slot| (slot, RoomActor::Vent)))
        .collect();
    rest.sort_by_key(|&(slot, _)| slot);
    StationActors {
        head,
        rest: rest.into_iter().map(|(_, actor)| actor).collect(),
    }
}

/// How many of `actors` are vents.
fn vents_in(actors: &StationActors) -> usize {
    actors
        .rest
        .iter()
        .filter(|actor| matches!(actor, RoomActor::Vent))
        .count()
}

impl State {
    /// The room's Ceres doors, in the room's order.
    pub fn doors(&self) -> impl Iterator<Item = &CeresDoor> {
        self.actors.rest.iter().filter_map(|actor| match actor {
            RoomActor::Door(door) => Some(door),
            RoomActor::Vent => None,
        })
    }

    /// Whether the room's head is the Ceres shaft's overlay, which shows the lights.
    #[must_use]
    pub fn shaft_overlay(&self) -> bool {
        self.actors.head == Some(HeadActor::Overlay)
    }

    /// `ActorsLeave`: the actors room loading has cleared leave, and the state this loop holds
    /// for them goes with them.
    pub(super) fn leave(&mut self, clearing: Clearing) {
        let vents_before = vents_in(&self.actors);
        let had_head = self.actors.head.is_some();
        let before = self.actors.rest.len().saturating_add(usize::from(had_head));
        self.actors.leave(clearing);
        let after = self
            .actors
            .rest
            .len()
            .saturating_add(usize::from(self.actors.head.is_some()));
        self.cleared = self.cleared.saturating_add(before.saturating_sub(after));
        let gone = vents_before.saturating_sub(vents_in(&self.actors));
        if let Some(shaft) = &mut self.escape_shaft {
            shaft.vents.drain(..gone.min(shaft.vents.len()));
            let clocks = &mut shaft.actor_clocks.vents;
            clocks.drain(..gone.min(clocks.len()));
        } else {
            self.vents.drain(..gone.min(self.vents.len()));
        }
        if had_head && self.actors.head.is_none() {
            self.ridley = None;
            self.warning = None;
            self.escape_shaft = None;
        }
    }

    /// The clearing room loading reports at a passage's cut: the actors before `first_live`
    /// of the last room's have left.
    pub(super) fn cleared_before(&mut self, first_live: usize) {
        self.leave(Clearing::Leave(first_live.saturating_sub(self.cleared)));
    }

    /// The station after a run of its enemies: the list and the actors' own state as their turns
    /// leave them, and the stage.
    pub(super) fn ran(&mut self, enemies: &mut Enemies) {
        if let Some(actors) = enemies.actors.take() {
            self.actors = actors;
        }
        if let Some(frame) = &enemies.frame {
            self.stage = frame.progress.stage;
        }
        if let Some(output) = &enemies.warning {
            self.warning = Some(output.state);
        } else if let Some(run) = enemies.ridley {
            self.ridley = Some(run.ridley);
        }
        if let Some(clock) = enemies.ridley_clock {
            self.ridley_clock = clock;
        }
        if let Some(shaft) = enemies.shaft.take() {
            self.escape_shaft = Some(shaft);
        }
        if let Some(vents) = enemies.vents.take() {
            self.vents = vents;
        }
    }

    /// The station after a passage's frame: what its enemies' run left, then, once room loading
    /// places the next room's actors, the old room's leave and they arrive, with the pad as the
    /// passage left it.
    pub(super) fn passed(
        &mut self,
        enemies: &mut Enemies,
        placed: Option<CeresActors>,
        ridley_beaten: bool,
        pad_and_cover: PadAndCover,
    ) {
        self.ran(enemies);
        if let Some(placed) = placed {
            self.leave(Clearing::Whole);
            let progress = self.actors.arrive(
                listed(&placed),
                placed.ridley.map(|placing| placing.stage),
                StationProgress {
                    stage: self.stage,
                    ridley_beaten,
                },
            );
            self.stage = progress.stage;
            self.cleared = 0;
            self.vents = placed.vents;
            self.ridley = placed.ridley.map(|placing| placing.ridley);
            self.ridley_clock = ActorClock::default();
            self.warning = None;
        }
        self.pad_and_cover = pad_and_cover;
    }
}

impl super::State {
    /// Whether the station's boss counts as beaten, as progress and the stage hold it.
    fn ridley_beaten(&self) -> bool {
        room_loading::Run {
            progress: &self.progress,
            ceres: self.station.stage,
        }
        .ridley_beaten()
    }

    /// The station after a passage's frame, with the actors and the escape shaft `loaded`
    /// places.
    pub(super) fn pass_station(
        &mut self,
        enemies: &mut Enemies,
        loaded: &mut super::passage::Loaded,
        pad_and_cover: PadAndCover,
    ) {
        let ridley_beaten = self.ridley_beaten();
        let placed = loaded.actors.take();
        let placing = placed.is_some();
        self.station
            .passed(enemies, placed, ridley_beaten, pad_and_cover);
        if placing {
            self.station.escape_shaft = loaded.shaft.take();
        }
    }

    /// The shared contact input before movement or the health countdown changes it.
    pub(super) fn enemy_contact(&self, content: &Content) -> Result<Option<Her>, Fault> {
        if self.station.ridley.is_none()
            && self.station.vents.is_empty()
            && self.station.escape_shaft.is_none()
        {
            return Ok(None);
        }
        let samus = &self.samus.movement.0;
        let body = content
            .movement
            .radius(samus.pose)
            .ok_or(Fault::Body(samus.pose))?;
        Ok(Some(Her {
            position: Pair {
                x: samus.position.x.pixel(),
                y: samus.position.y.pixel(),
            },
            body,
            protection: u16::from(self.health.0.protection.get()),
        }))
    }

    pub(super) fn vent_camera(&self) -> Pair<types::Px> {
        let view = self.camera.0.position();
        Pair {
            x: view.x.pixel(),
            y: view.y.pixel(),
        }
    }

    /// One frame of the room's actors' turns (`ActorsTakeTurns`): the station's model runs the
    /// doors and asks for the others' turns, which [`Turns`] runs; then the frame's shake
    /// reaches the room's quake and its colour sets reach `palette` in turn order.
    pub(super) fn enemies(
        &self,
        running: Running<'_>,
        random: &mut types::RandomSequence,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
        palette: &mut Palette,
    ) -> Result<Enemies, Fault> {
        let station = &self.station;
        let mut actors = station.actors.clone();
        let warning_ready = station.ridley.is_some_and(|ridley| {
            matches!(
                ridley.phase,
                boss_ceres_ridley::RidleyPhase::Getaway(
                    types::ceres_getaway::GetawayState::WarningReady
                )
            )
        });
        let start = FrameStart {
            her: Pair {
                x: self.samus.movement.0.position.x.pixel(),
                y: self.samus.movement.0.position.y.pixel(),
            },
            presence: match running {
                Running::Play(_) => HerPresence::InTheRoom,
                Running::Passage => HerPresence::InPassage,
            },
            progress: StationProgress {
                stage: station.stage,
                ridley_beaten: self.ridley_beaten(),
            },
            shake_frames_left: self.quake.0.remaining().0,
            random: random.number.0,
            warning_ready,
        };
        // `BurstDrawsFirst`: the frame's one draw, made once; the overlay's burst reads it and the
        // station's model advances the sequence by it.
        let drawn = next_random(random.number.0);
        let mut turns = Turns {
            state: self,
            running,
            passing,
            random: *random,
            drawn,
            content,
            rules,
            vent_index: vent_indices(&actors),
            ridley: None,
            warning: None,
            shaft: station.escape_shaft.clone(),
            overlay: None,
            lights: None,
            vents: station.vents.clone(),
            mounted: Vec::new(),
            fault: None,
        };
        let before = actors.clone();
        let frame = actors.take_turns(&start, &mut turns, |_| drawn, &rules.ceres);
        if let Some(fault) = turns.fault {
            return Err(fault);
        }
        random.number = types::RandomNumber(frame.random);
        let mut quake = self.quake.0;
        if let Some(under_way) = frame.shake {
            world_quake::start_or_stop(&mut quake, ceres_doors::order(under_way.start)?);
        }
        if let Some(shaft) = &mut turns.shaft {
            shaft.advance_effects(
                turns.overlay.and_then(|turn| turn.burst),
                self.vent_camera(),
                content.shaft_burst_art.as_ref(),
            )?;
        }
        show_colours(&frame, &turns, content, palette)?;
        if let Some(colours) = frame.goal {
            room_loading::door_goal(colours, &content.rooms.actors, &mut palette.goal)
                .map_err(Fault::Load)?;
        }
        let ridley_clock = turns.ridley.map(|_| {
            let mut clock = station.ridley_clock;
            clock.advance(Participation::Ran);
            clock
        });
        Ok(Enemies {
            ridley: turns.ridley,
            ridley_clock,
            warning: turns.warning,
            vents: Some(turns.vents),
            lights: turns.lights,
            shaft: turns.shaft,
            shaft_actors: turns.overlay.filter(|_| station.escape_shaft.is_some()),
            shaft_vent_turns: turns.mounted,
            ..answered(&before, actors, frame, quake)?
        })
    }
}

/// What the frame's answer gives this loop, with the room's quake as its shake leaves it: the
/// doors' runs, the boxes her motion meets and the frame's one hit, each actor named by its place in `before`, the list as the frame started.
fn answered(
    before: &StationActors,
    actors: StationActors,
    frame: ActorsFrame,
    quake: world_quake::State,
) -> Result<Enemies, Fault> {
    let at_start = |at: ActorPosition| {
        at.0.checked_sub(usize::from(before.head.is_some()))
            .and_then(|index| before.rest.get(index))
    };
    let blocking = frame
        .blocking
        .iter()
        .filter_map(|&at| match at_start(at) {
            Some(RoomActor::Door(door)) => Some(door.hitbox()),
            Some(RoomActor::Vent) | None => None,
        })
        .collect();
    let doors = frame
        .turns
        .iter()
        .filter_map(|turn| {
            let door = turn.door?;
            let index = turn.at.0.checked_sub(usize::from(actors.head.is_some()))?;
            match actors.rest.get(index)? {
                RoomActor::Door(after) => Some(boss_ceres_ridley::Run {
                    door: *after,
                    sound: door.sound,
                    shake: turn.shake,
                }),
                RoomActor::Vent => None,
            }
        })
        .collect();
    let contact = frame
        .hit
        .map(|hit| {
            samus_health::WholeEnergy::new(hit.worth)
                .map(|worth| Contact {
                    hit: hit.hit,
                    worth,
                })
                .ok_or(Fault::StationActor)
        })
        .transpose()?;
    let steam_hit = frame
        .hit
        .filter(|hit| matches!(at_start(hit.by), Some(RoomActor::Vent)))
        .map(|hit| hit.hit);
    Ok(Enemies {
        actors: Some(actors),
        contact,
        steam_hit,
        doors,
        blocking,
        frame: Some(frame),
        ..Enemies::none(quake)
    })
}

/// The random sequence's step: the number after `number`.
fn next_random(number: u16) -> u16 {
    let mut sequence = types::RandomSequence {
        number: types::RandomNumber(number),
    };
    game_random::advance_random(&mut sequence);
    sequence.number.0
}

/// For each place in the list behind the head, the index of its vent among the list's vents.
fn vent_indices(actors: &StationActors) -> Vec<Option<usize>> {
    let mut next = 0_usize;
    actors
        .rest
        .iter()
        .map(|actor| match actor {
            RoomActor::Vent => {
                let index = next;
                next = next.saturating_add(1);
                Some(index)
            }
            RoomActor::Door(_) => None,
        })
        .collect()
}

/// The colour sets the frame's turns show, each to the screen, in turn order
/// (`ColoursTogether`).
fn show_colours(
    frame: &ActorsFrame,
    turns: &Turns<'_>,
    content: &Content,
    palette: &mut Palette,
) -> Result<(), Fault> {
    for shown in frame.colours() {
        match shown {
            ShownColours::Ridley(colours) => {
                let run = turns.ridley.as_ref().ok_or(Fault::StationActor)?;
                ridley::show(colours, run, content, palette)?;
            }
            ShownColours::Beacon => {
                let lights = turns.lights.ok_or(Fault::StationActor)?;
                crate::production::shaft::show(lights, &content.rooms.actors.beacon, palette)
                    .map_err(Fault::Lights)?;
            }
            ShownColours::Glow => {
                let output = turns.warning.as_ref().ok_or(Fault::StationActor)?;
                warning::show_glow(output, palette)?;
            }
        }
    }
    Ok(())
}

/// The turns of the actors the station's model doesn't run, from their own state, and what
/// each gave.
struct Turns<'a> {
    state: &'a super::State,
    running: Running<'a>,
    passing: &'a Passing,
    /// The frame's random number as the actors start their turns.
    random: types::RandomSequence,
    /// The number the frame's one draw returns.
    drawn: u16,
    content: &'a Content,
    rules: &'a Rules,
    /// For each place behind the head, its vent's index among the list's vents.
    vent_index: Vec<Option<usize>>,
    ridley: Option<RidleyRun>,
    warning: Option<warning::Output>,
    shaft: Option<shaft::EscapeShaft>,
    overlay: Option<OverlayTurn>,
    lights: Option<Lights>,
    vents: Vec<Vent>,
    /// The mounted vents' drawing participation, in turn order.
    mounted: Vec<enemy_interactions::actor::Participation>,
    /// The first fault a turn met; the frame is refused.
    fault: Option<Fault>,
}

impl Turns<'_> {
    fn refuse(&mut self, fault: Fault) {
        self.fault = self.fault.or(Some(fault));
    }

    const fn her(&self) -> Option<&Her> {
        match self.running {
            Running::Play(her) => her,
            Running::Passage => None,
        }
    }
}

impl OwnTurns for Turns<'_> {
    fn ridley(&mut self) -> RidleyTurn {
        let quiet = RidleyTurn {
            shake: None,
            touch: None,
            stage: None,
            walls: None,
            colours: Vec::new(),
            flyby: None,
        };
        let Some(ridley) = self.state.station.ridley else {
            self.refuse(Fault::StationActor);
            return quiet;
        };
        let run = match ridley::run(
            ridley,
            self.running,
            (
                self.random,
                types::GameFrames(self.state.frame.finished_frames),
            ),
            self.state.health.0.energy.whole.get(),
            self.content,
            self.rules,
        ) {
            Ok(run) => run,
            Err(fault) => {
                self.refuse(fault);
                return quiet;
            }
        };
        self.ridley = Some(run);
        ridley::turn(&run)
    }

    fn warning(&mut self) -> WarningTurn {
        let quiet = WarningTurn {
            starts_escape: false,
            glow: false,
        };
        let station = &self.state.station;
        let state = station.warning.unwrap_or_else(WarningState::ready);
        let Some(content) = self.content.warning.as_ref() else {
            self.refuse(Fault::RidleyWarning);
            return quiet;
        };
        match warning::run(
            state,
            content,
            self.state.frame,
            matches!(self.running, Running::Play(_)) && self.passing.work_begun,
            (self.state.passage.doors, &self.state.palette),
        ) {
            Ok(output) => {
                let turn = WarningTurn {
                    starts_escape: output.activation.is_some(),
                    glow: !output.glow.is_empty(),
                };
                self.warning = Some(output);
                turn
            }
            Err(fault) => {
                self.refuse(fault);
                quiet
            }
        }
    }

    fn overlay(&mut self) -> OverlayTurn {
        let quiet = OverlayTurn {
            figure: None,
            lights: None,
            burst: None,
            start_rotation: None,
        };
        let turn = match &mut self.shaft {
            Some(shaft) => shaft.overlay_turn(self.state, self.drawn, self.rules),
            None => self.state.calm_overlay(self.rules),
        };
        match turn {
            Ok(turn) => {
                self.overlay = Some(turn);
                self.lights = turn.lights;
                turn
            }
            Err(fault) => {
                self.refuse(fault);
                quiet
            }
        }
    }

    fn vent(&mut self, at: ActorPosition) -> VentTurn {
        let behind =
            at.0.checked_sub(usize::from(self.state.station.actors.head.is_some()));
        let Some(index) = behind
            .and_then(|behind| self.vent_index.get(behind).copied())
            .flatten()
        else {
            self.refuse(Fault::StationActor);
            return VentTurn { touch: None };
        };
        let camera = self.state.vent_camera();
        let her = self.her().copied();
        let touch = if let Some(shaft) = &mut self.shaft {
            if let Some((touch, turn)) = shaft.run_vent(index, camera, her.as_ref(), self.rules) {
                self.mounted.push(turn);
                touch
            } else {
                self.refuse(Fault::StationActor);
                None
            }
        } else if let Some(vent) = self.vents.get_mut(index..=index) {
            boss_ceres_ridley::run_vents(vent, camera, her.as_ref(), &self.rules.ceres)
        } else {
            self.refuse(Fault::StationActor);
            None
        };
        VentTurn { touch }
    }
}

/// What the flyby and its room owners publish when Samus's movement is outside the scope.
pub struct FlybyOutput {
    /// The flyby's complete effects, including its unserved request to movement.
    pub picture: boss_ceres_ridley::GetawayEffects,
    /// The room quake's offsets after the request.
    pub quake: world_quake::Effects,
}

impl super::State {
    /// Advance the same room actors and late flyby effects without stepping Samus.
    ///
    /// The caller provides one complete turn in Ridley's room. The carried Samus position
    /// remains available to the doors. This entry returns the side-free request to movement.
    ///
    /// # Errors
    /// Returns a typed fault for a missing flyby, warning handoff or invalid room turn.
    pub fn step_flyby(
        &mut self,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<FlybyOutput, Fault> {
        if !passing.work_begun
            || !passing.work_done
            || self.passage.doors != world_doors::Doors::Play
        {
            return Err(Fault::RidleyGetawayPush);
        }
        let mut random = self.frame.drawn(passing);
        let mut palette = self.palette;
        let mut enemies = self.enemies(
            Running::Play(None),
            &mut random,
            passing,
            content,
            rules,
            &mut palette,
        )?;
        let picture = enemies
            .ridley
            .and_then(|run| run.getaway)
            .ok_or(Fault::RidleyGetawayPush)?;
        let mut quake = enemies.quake;
        if let Some(requests) = enemies.flyby() {
            ridley::flyby_after_moves(requests, &picture, &mut quake, &mut palette);
        }
        let offsets = super::quake::update(&mut quake)?;
        enemies.shake_ridley(offsets.actors_asked);
        self.station.ran(&mut enemies);
        self.palette = palette;
        self.quake = canonical::model::Model(quake);
        self.frame = self.frame.after(world_doors::Finishing::Finished, random);
        Ok(FlybyOutput {
            picture,
            quake: offsets,
        })
    }
}

/// The walls his getaway places, as the station's model takes them.
pub(super) const fn placed_walls(backdrop: &boss_ceres_ridley::GetawayBackdrop) -> PlacedWalls {
    PlacedWalls {
        left: backdrop.left_wall.door,
        right: backdrop.right_wall.door,
    }
}

/// Ridley's colour sets, as his run gives them.
pub(super) fn ridley_colours(run: &RidleyRun) -> Vec<RidleyColours> {
    let mut colours = Vec::new();
    if run.colours.is_some() {
        colours.push(RidleyColours::Baby);
    }
    if run.eye_colours.is_some() {
        colours.push(RidleyColours::Eye);
    }
    if run.body_colours.is_some() {
        colours.push(RidleyColours::Body);
    }
    if run.backdrop.is_some() {
        colours.extend([
            RidleyColours::GetawayBody,
            RidleyColours::GetawayWalls,
            RidleyColours::GetawaySpriteWalls,
        ]);
    }
    colours
}

#[cfg(test)]
mod tests {
    use super::Running;
    use crate::production::played::State;
    use crate::production::played::tests::{content, passing, play, rules, state};
    use crate::production::tests::fixtures;
    use boss_ceres_ridley::{
        CeresDoor, CeresRidley, DoorKind, FlightPhase, Phase, RidleyPhase, Stage, Wait,
    };
    use core::num::Wrapping;
    use types::{Pair, Parts as _, Side};
    use world_quake::{QuakeDirection, QuakeReach};

    /// Ceres Ridley in flight, `phase`, at `position`, moving by `speed`.
    fn flying(phase: FlightPhase, position: Pair<i16>, speed: Pair<i16>) -> CeresRidley {
        CeresRidley {
            phase: RidleyPhase::InFlight(phase),
            position: Pair {
                x: Wrapping(position.x.cast_unsigned()),
                y: Wrapping(position.y.cast_unsigned()),
            },
            fraction: Pair { x: 0, y: 0 },
            speed: Pair {
                x: Wrapping(speed.x),
                y: Wrapping(speed.y),
            },
            ..CeresRidley::place(false).unwrap().ridley
        }
    }

    /// Her room with Ridley in it, her energy `energy` as the frame starts.
    fn his_room(ridley: CeresRidley, energy: u16, doors: Vec<CeresDoor>) -> State {
        let mut room = state(doors);
        room.station.ridley = Some(ridley);
        room.station.actors.head = Some(boss_ceres_ridley::HeadActor::Ridley);
        room.health.0.energy.whole = samus_health::WholeEnergy::new(energy).unwrap();
        room
    }

    /// Slowing at x 41 with 1,000/256 px a run leftward: his move meets the room's left side
    /// fast.
    fn into_the_left_side() -> CeresRidley {
        flying(
            FlightPhase::Slowing,
            Pair { x: 41, y: 100 },
            Pair { x: -1000, y: 0 },
        )
    }

    /// A Ceres door open, far right of her.
    fn far_door() -> CeresDoor {
        let her = fixtures::samus().position;
        CeresDoor {
            kind: DoorKind::Door,
            facing: Side::Left,
            position: Pair {
                x: Wrapping(her.x.pixel().0.wrapping_add(200)),
                y: her.y.pixel(),
            },
            phase: Phase::Open {
                wait: Wait::new(2).unwrap(),
            },
        }
    }

    /// Hovering far from his point, he reads her energy as the frame starts it: at 29 he gives
    /// up and starts retreating, at 30 he hovers on.
    #[test]
    fn her_energy_as_the_frame_starts_reaches_his_hover() {
        let hovering = flying(
            FlightPhase::Hovering,
            Pair { x: 100, y: 40 },
            Pair { x: 0, y: 0 },
        );
        let mut room = his_room(hovering, 29, Vec::new());
        play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
        let retreating = room.station.ridley.unwrap();
        assert_eq!(retreating.phase, RidleyPhase::Retreating);
        assert_ne!(retreating.speed, hovering.speed);

        let mut room = his_room(hovering, 30, Vec::new());
        play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
        assert_eq!(
            room.station.ridley.map(|ridley| ridley.phase),
            Some(hovering.phase)
        );
    }

    /// Meeting the room's left side fast, his shake reaches the room's quake: the back layers,
    /// sideways, 3 px, for 12 frames, of which the frame's update spends the first.
    #[test]
    fn his_sideways_shake_reaches_the_rooms_quake() {
        let mut room = his_room(into_the_left_side(), 99, Vec::new());
        play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
        let ridley = room.station.ridley.unwrap();
        assert_eq!(ridley.position.x, Wrapping(40));
        assert_eq!(ridley.speed.x, Wrapping(0));
        let shake = room.quake.0.shake.expect("his shake runs");
        assert_eq!(shake.kind.reach, QuakeReach::Back);
        assert_eq!(shake.kind.direction, QuakeDirection::Sideways);
        assert_eq!(shake.kind.size.pixels(), 3);
        assert_eq!(shake.remaining.get(), 11);
    }

    #[test]
    fn the_shaft_door_reads_the_overlay_bursts_draw() {
        use boss_ceres_ridley::{BurstPoint, BurstWait, RumbleTurns, ShaftOverlayPhase};
        use types::ceres_shaft::{ShaftOverlay, ShaftRotation, ShaftView, TiltDirection};

        let door = CeresDoor {
            kind: DoorKind::ShaftDoor,
            phase: Phase::Wall {
                wait: Wait::new(1).unwrap(),
            },
            ..far_door()
        };
        let mut room = state(vec![door]);
        room.station.stage = Stage::Escape;
        room.station.actors.head = Some(boss_ceres_ridley::HeadActor::Overlay);
        room.station.escape_shaft = Some(super::shaft::EscapeShaft {
            overlay: ShaftOverlay {
                anchor: door.position,
                phase: ShaftOverlayPhase::Rumbling {
                    remaining: RumbleTurns::MAX,
                    wait: BurstWait::ZERO,
                    point: BurstPoint::First,
                },
            },
            rotation: ShaftRotation {
                active: false,
                next: 34,
                direction: TiltDirection::Forward,
                hold: 0,
                view: ShaftView {
                    pivot: door.position,
                    matrix: [256, 0, 0, 256],
                },
            },
            vents: Vec::new(),
            actor_clocks: super::shaft::actor_picture::Clocks::placed(&[]).unwrap(),
            effects: super::shaft::ShaftEffects::default(),
            locked: false,
        });
        // Zero would start a strong shake. The burst's shared draw crosses the door's threshold.
        let mut random = room.frame.random;
        let mut palette = room.palette;
        let mut content = content();
        let picture = || data::assets::room_effects::Picture {
            hold: core::num::NonZeroU16::MIN,
            sprites: data::spritemap::Spritemap::default(),
        };
        content.shaft_burst_art = Some(super::shaft::BurstArt::new(
            data::assets::room_effects::ShaftBurst {
                smoke: core::array::from_fn(|_| picture()),
                small_explosion: core::array::from_fn(|_| picture()),
            },
        ));
        let actors = room
            .enemies(
                Running::Passage,
                &mut random,
                &passing(),
                &content,
                &rules(),
                &mut palette,
            )
            .unwrap();
        assert!(actors.shaft_actors.and_then(|turn| turn.burst).is_some());
        let shake = actors.quake.shake.unwrap();
        assert_eq!(shake.kind.reach, QuakeReach::Whole);
        assert_eq!(shake.kind.direction, QuakeDirection::Diagonal);
        assert_eq!(shake.kind.size.pixels(), 1);
        assert_eq!(shake.remaining.get(), 2);
    }

    /// Ridley runs before the doors: a door that would start the escape's shake on a steady
    /// room finds his under way and starts none, so his shake is the one that runs. The game
    /// never has both on one run (a door shakes only in the escape, he only in the fight), so
    /// this is the order of the room's enemies, unproved by any record.
    #[test]
    fn a_door_finds_his_shake_under_way_and_starts_none() {
        let mut steady = state(vec![far_door()]);
        let outputs = play(&mut steady, types::Buttons::default(), Stage::Escape).unwrap();
        assert!(outputs.ceres_doors[0].shake.is_some());

        let mut room = his_room(into_the_left_side(), 99, vec![far_door()]);
        let outputs = play(&mut room, types::Buttons::default(), Stage::Escape).unwrap();
        assert_eq!(outputs.ceres_doors[0].shake, None);
        let shake = room.quake.0.shake.expect("his shake runs");
        assert_eq!(shake.kind.direction, QuakeDirection::Sideways);
        assert_eq!(shake.remaining.get(), 11);
    }
}
