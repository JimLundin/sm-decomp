use super::passage::Passing;
use super::{Content, Fault, Rules, ceres_doors, ridley, shaft, warning};
use crate::production::room_loading::{self, CeresActors};
use actors::Clearing;
use actors::actor::{ActorClock, Participation};
use actors::ceres::ceres_warning::WarningState;
use actors::ceres::{
    ActorPosition, ActorsFrame, CeresDoor, CeresRidley, FlybyRequests, FrameStart, HeadActor, Her,
    HerPresence, Lights, OverlayTurn, OwnTurns, PadAndCover, PlacedWalls, RidleyColours, RidleyRun,
    RidleyTurn, RoomActor, ShownColours, Stage, StationActors, StationProgress, Vent, VentTurn,
    WarningTurn,
};
use render::Palettes;
use types::{Hit, Pair, Parts as _};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub actors: StationActors,
    pub cleared: usize,
    pub vents: Vec<Vent>,
    pub pad_and_cover: PadAndCover,
    pub escape_shaft: Option<shaft::EscapeShaft>,
    pub ridley: Option<CeresRidley>,
    pub ridley_clock: ActorClock,
    pub warning: Option<WarningState>,
    pub stage: Stage,
}

#[derive(Clone, Copy)]
pub(super) enum Running<'a> {
    Play(Option<&'a Her>),
    Passage,
}

#[derive(Clone, Copy)]
pub(super) struct Contact {
    pub(super) hit: Hit,
    pub(super) worth: types::WholeEnergy,
}

impl Contact {
    pub(super) const fn push(self) -> Hit {
        self.hit
    }
}

pub(super) struct Enemies {
    pub(super) actors: Option<StationActors>,
    pub(super) frame: Option<ActorsFrame>,
    pub(super) ridley: Option<RidleyRun>,
    pub(super) ridley_clock: Option<ActorClock>,
    pub(super) warning: Option<warning::Output>,
    pub(super) vents: Option<Vec<Vent>>,
    pub(super) contact: Option<Contact>,
    pub(super) steam_hit: Option<Hit>,
    pub(super) doors: Vec<actors::ceres::Run>,
    pub(super) lights: Option<Lights>,
    pub(super) shaft: Option<shaft::EscapeShaft>,
    pub(super) shaft_actors: Option<OverlayTurn>,
    pub(super) blocking: Vec<types::Hitbox>,
    pub(super) quake: effects::quake::State,
}

impl Enemies {
    pub(super) const fn contact(&self) -> Option<Contact> {
        self.contact
    }

    pub(super) fn shake_ridley(&mut self, actors_asked: bool) {
        if let Some(clock) = self.ridley_clock.as_mut().filter(|_| actors_asked) {
            clock.refresh(Participation::Ran);
        }
    }

    pub(super) fn flyby(&self) -> Option<FlybyRequests> {
        self.frame.as_ref().and_then(|frame| frame.flyby)
    }

    pub(super) const fn none(quake: effects::quake::State) -> Self {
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
            blocking: Vec::new(),
            quake,
        }
    }
}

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

fn vents_in(actors: &StationActors) -> usize {
    actors
        .rest
        .iter()
        .filter(|actor| matches!(actor, RoomActor::Vent))
        .count()
}

impl State {
    #[must_use]
    pub fn ridley_warning_ready(&self) -> bool {
        self.ridley.is_some_and(|ridley| {
            matches!(
                ridley.phase,
                actors::ceres::RidleyPhase::Getaway(
                    actors::ceres::ceres_getaway::GetawayState::WarningReady
                )
            )
        })
    }

    pub fn doors(&self) -> impl Iterator<Item = &CeresDoor> {
        self.actors.rest.iter().filter_map(|actor| match actor {
            RoomActor::Door(door) => Some(door),
            RoomActor::Vent => None,
        })
    }

    #[must_use]
    pub fn shaft_overlay(&self) -> bool {
        self.actors.head == Some(HeadActor::Overlay)
    }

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

    pub(super) fn cleared_before(&mut self, first_live: usize) {
        self.leave(Clearing::Leave(first_live.saturating_sub(self.cleared)));
    }

    pub(super) fn ran(&mut self, enemies: &mut Enemies) {
        if let Some(actors) = enemies.actors.take() {
            self.actors = actors;
        }
        if let Some(frame) = &enemies.frame {
            self.stage = frame.progress.stage;
        }
        if let Some(output) = &enemies.warning {
            self.warning = Some(output.state);
        } else if let Some(run) = &enemies.ridley {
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
                placed.ridley.as_ref().map(|placing| placing.stage),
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
    pub(super) fn pass_station(
        &mut self,
        enemies: &mut Enemies,
        loaded: &mut super::passage::Loaded,
        pad_and_cover: PadAndCover,
    ) {
        let ridley_beaten = room_loading::ridley_beaten(&self.progress);
        let placed = loaded.actors.take();
        let placing = placed.is_some();
        self.station
            .passed(enemies, placed, ridley_beaten, pad_and_cover);
        if placing {
            self.station.escape_shaft = loaded.shaft.take();
        }
    }

    pub(super) fn enemy_contact(&self, content: &Content) -> Result<Option<Her>, Fault> {
        if self.station.ridley.is_none()
            && self.station.vents.is_empty()
            && self.station.escape_shaft.is_none()
        {
            return Ok(None);
        }
        let samus = &self.samus.movement;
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
            protection: u16::from(self.health.protection.get()),
        }))
    }

    pub(super) fn vent_camera(&self) -> Pair<types::Px> {
        let view = self.camera.position();
        Pair {
            x: view.x.pixel(),
            y: view.y.pixel(),
        }
    }

    pub(super) fn enemies(
        &self,
        running: Running<'_>,
        random: &mut shared_random::RandomSequence,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
        palette: &mut Palettes,
    ) -> Result<Enemies, Fault> {
        let station = &self.station;
        let mut actors = station.actors.clone();
        let warning_ready = station.ridley_warning_ready();
        let start = FrameStart {
            her: Pair {
                x: self.samus.movement.position.x.pixel(),
                y: self.samus.movement.position.y.pixel(),
            },
            presence: match running {
                Running::Play(_) => HerPresence::InTheRoom,
                Running::Passage => HerPresence::InPassage,
            },
            progress: StationProgress {
                stage: station.stage,
                ridley_beaten: room_loading::ridley_beaten(&self.progress),
            },
            shake_frames_left: self.quake.remaining().0,
            random: random.number.0,
            warning_ready,
        };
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
            fault: None,
        };
        let before = actors.clone();
        let frame = actors.take_turns(&start, &mut turns, |_| drawn, &rules.ceres);
        if let Some(fault) = turns.fault {
            return Err(fault);
        }
        random.number = shared_random::RandomNumber(frame.random);
        let mut quake = self.quake;
        if let Some(under_way) = frame.shake {
            effects::quake::start_or_stop(&mut quake, ceres_doors::order(under_way.start)?);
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
            room_loading::door_goal(colours, &content.rooms.actors, &mut palette.target.0);
        }
        let ridley_clock = turns.ridley.as_ref().map(|_| {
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
            ..answered(&before, actors, frame, quake)?
        })
    }
}

fn answered(
    before: &StationActors,
    actors: StationActors,
    frame: ActorsFrame,
    quake: effects::quake::State,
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
                RoomActor::Door(after) => Some(actors::ceres::Run {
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
            types::WholeEnergy::new(hit.worth)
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

fn next_random(number: u16) -> u16 {
    let mut sequence = shared_random::RandomSequence {
        number: shared_random::RandomNumber(number),
    };
    shared_random::advance_random(&mut sequence);
    sequence.number.0
}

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

fn show_colours(
    frame: &ActorsFrame,
    turns: &Turns<'_>,
    content: &Content,
    palette: &mut Palettes,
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

struct Turns<'a> {
    state: &'a super::State,
    running: Running<'a>,
    passing: &'a Passing,
    random: shared_random::RandomSequence,
    drawn: u16,
    content: &'a Content,
    rules: &'a Rules,
    vent_index: Vec<Option<usize>>,
    ridley: Option<RidleyRun>,
    warning: Option<warning::Output>,
    shaft: Option<shaft::EscapeShaft>,
    overlay: Option<OverlayTurn>,
    lights: Option<Lights>,
    vents: Vec<Vent>,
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
                actors::ceres::GameFrames(self.state.frame.finished_frames),
            ),
            self.state.health.energy.whole.get(),
            self.content,
            self.rules,
        ) {
            Ok(run) => run,
            Err(fault) => {
                self.refuse(fault);
                return quiet;
            }
        };
        let turn = ridley::turn(&run);
        self.ridley = Some(run);
        turn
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
            return VentTurn::Unmounted { touch: None };
        };
        let camera = self.state.vent_camera();
        let her = self.her().copied();
        if let Some(shaft) = &mut self.shaft {
            return shaft
                .run_vent(index, camera, her.as_ref(), self.rules)
                .map_or_else(
                    || {
                        self.refuse(Fault::StationActor);
                        VentTurn::Unmounted { touch: None }
                    },
                    VentTurn::Mounted,
                );
        }
        let touch = if let Some(vent) = self.vents.get_mut(index..=index) {
            actors::ceres::run_vents(vent, camera, her.as_ref(), &self.rules.ceres)
        } else {
            self.refuse(Fault::StationActor);
            None
        };
        VentTurn::Unmounted { touch }
    }
}

pub struct FlybyOutput {
    pub picture: actors::ceres::GetawayEffects,
    pub quake: effects::quake::Effects,
}

impl super::State {
    pub fn step_flyby(
        &mut self,
        passing: &Passing,
        content: &Content,
        rules: &Rules,
    ) -> Result<FlybyOutput, Fault> {
        if !passing.work_begun
            || !passing.work_done
            || self.passage.doors != rooms::doors::Doors::Play
        {
            return Err(Fault::RidleyGetawayPush);
        }
        let mut random = self.frame.drawn(passing);
        let mut palette = self.palette.clone();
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
            .as_ref()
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
        self.quake = quake;
        self.frame = self.frame.after(rooms::doors::Finishing::Finished, random);
        Ok(FlybyOutput {
            picture,
            quake: offsets,
        })
    }
}

pub(super) const fn placed_walls(backdrop: &actors::ceres::GetawayBackdrop) -> PlacedWalls {
    PlacedWalls {
        left: backdrop.left_wall.door,
        right: backdrop.right_wall.door,
    }
}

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
mod tests;
