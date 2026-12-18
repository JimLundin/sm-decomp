use super::passage::{Passing, Timing};
use super::{Content, Fault, Rules, ceres_doors, ridley, shaft, warning};
use actors::actor::{ActorClock, Participation};
use actors::ceres::ceres_warning::WarningState;
use actors::ceres::{
    ActorsFrame, CeresDoor, CeresRidley, FlybyRequests, FrameStart, HeadActor, Her, HerPresence,
    Lights, OverlayTurn, OwnTurns, PadAndCover, PlacedWalls, RidleyPlacing, RidleyRun, RidleyTurn,
    RoomActor, ShownColours, Stage, StationActor, StationActors, StationProgress, Vent,
    VentOrdinal, VentTurn, WarningTurn,
};
use actors::slots::Slot;
pub(super) use play::PopulationHit as Contact;
use play::{
    ContactGeometry, FrameStartBlocking, OwnerCandidate, PlayerPresence, PopulationEncounter,
    PopulationOffer, PopulationReceipt, PopulationTurn,
};
use render::Palettes;
use session::progress::Progress;
use types::{Hit, Pair, Parts as _, Position};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultOwner {
    Shaft,
    Ridley,
    Station,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorRefusal {
    Cursor,
    VentClocks,
    Raster,
    EffectContent,
    SoundAllowance,
    MainScreen,
    Attacks,
    Retreat,
    GetawayPush,
    InvalidState,
    Picture,
    Ribs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorFault {
    pub owner: FaultOwner,
    pub reason: ActorRefusal,
}

impl ActorFault {
    pub const SHAFT_CURSOR: Self = Self::new(FaultOwner::Shaft, ActorRefusal::Cursor);
    pub const SHAFT_VENT_CLOCKS: Self = Self::new(FaultOwner::Shaft, ActorRefusal::VentClocks);
    pub const SHAFT_RASTER: Self = Self::new(FaultOwner::Shaft, ActorRefusal::Raster);
    pub const SHAFT_EFFECT_CONTENT: Self =
        Self::new(FaultOwner::Shaft, ActorRefusal::EffectContent);
    pub const SHAFT_SOUND_ALLOWANCE: Self =
        Self::new(FaultOwner::Shaft, ActorRefusal::SoundAllowance);
    pub const RIDLEY_MAIN_SCREEN: Self = Self::new(FaultOwner::Ridley, ActorRefusal::MainScreen);
    pub const RIDLEY_ATTACKS: Self = Self::new(FaultOwner::Ridley, ActorRefusal::Attacks);
    pub const RIDLEY_GIVES_UP: Self = Self::new(FaultOwner::Ridley, ActorRefusal::Retreat);
    pub const RIDLEY_GETAWAY_PUSH: Self = Self::new(FaultOwner::Ridley, ActorRefusal::GetawayPush);
    pub const STATION_STATE: Self = Self::new(FaultOwner::Station, ActorRefusal::InvalidState);
    pub const WARNING_STATE: Self = Self::new(FaultOwner::Warning, ActorRefusal::InvalidState);
    pub const RIDLEY_PICTURE: Self = Self::new(FaultOwner::Ridley, ActorRefusal::Picture);
    pub const RIDLEY_RIBS: Self = Self::new(FaultOwner::Ridley, ActorRefusal::Ribs);

    const fn new(owner: FaultOwner, reason: ActorRefusal) -> Self {
        Self { owner, reason }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub actor_pass: Option<actors::ceres::ActorsFrame>,
    pub population_sounds: Vec<sound::Offer>,
    pub attached_ridley_door: Option<core::ops::Range<usize>>,
    pub ceres_doors: Vec<actors::ceres::Run>,
    pub lights: Option<Lights>,
    pub shaft_overlay_placement: Option<actors::ceres::OverlaySpriteUpload>,
    pub shaft_actors: Option<actors::ceres::OverlayTurn>,
    pub shaft_sound_offer: Option<sound::Offer>,
    pub ridley: Option<RidleyRun>,
    pub warning: Option<warning::Output>,
    pub steam_hit: Option<types::Hit>,
    pub ridley_placed: Option<RidleyPlacing>,
}

impl Report {
    pub(super) fn played(
        enemies: Enemies,
        attached_ridley_door: Option<core::ops::Range<usize>>,
        shaft_sound_offer: Option<sound::Offer>,
    ) -> Self {
        Self {
            attached_ridley_door,
            shaft_sound_offer,
            ..Self::from_enemies(enemies)
        }
    }

    pub(super) fn from_enemies(enemies: Enemies) -> Self {
        Self {
            actor_pass: enemies.frame,
            population_sounds: enemies.deferred.population_sounds,
            ceres_doors: enemies.deferred.doors,
            lights: enemies.deferred.lights,
            shaft_actors: enemies.shaft_actors,
            ridley: enemies.ridley,
            warning: enemies.warning,
            steam_hit: enemies.deferred.steam_hit,
            ..Self::quiet()
        }
    }

    pub(super) const fn quiet() -> Self {
        Self {
            actor_pass: None,
            population_sounds: Vec::new(),
            attached_ridley_door: None,
            ceres_doors: Vec::new(),
            lights: None,
            shaft_overlay_placement: None,
            shaft_actors: None,
            shaft_sound_offer: None,
            ridley: None,
            warning: None,
            steam_hit: None,
            ridley_placed: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub actors: StationActors,
    pub supplementary: actors::SupplementaryActors,
    pub vents: Vec<Vent>,
    pub pad_and_cover: PadAndCover,
    pub escape_shaft: Option<shaft::EscapeShaft>,
    pub ridley: Option<CeresRidley>,
    pub ridley_clock: ActorClock,
    pub warning: Option<WarningState>,
    pub stage: Stage,
}

#[derive(Clone, Copy)]
struct Running<'a> {
    presence: PlayerPresence,
    contact: Option<&'a Her>,
}

impl Running<'_> {
    const fn ridley_passage(self) -> actors::ceres::RidleyPassage {
        match self.presence {
            PlayerPresence::Ordinary(_) => actors::ceres::RidleyPassage::Clear,
            PlayerPresence::Passage => actors::ceres::RidleyPassage::UnderWay,
        }
    }

    fn warning_mode(self, timing: Timing) -> actors::ceres::WarningTurnMode {
        (matches!(self.presence, PlayerPresence::Ordinary(_)) && timing.work_begun.began()).into()
    }
}

pub(super) struct Enemies {
    pub(super) actors: Option<StationActors>,
    supplementary: Option<actors::SupplementaryActors>,
    pub(super) frame: Option<ActorsFrame>,
    pub(super) ridley: Option<RidleyRun>,
    pub(super) ridley_clock: Option<ActorClock>,
    pub(super) warning: Option<warning::Output>,
    pub(super) vents: Option<Vec<Vent>>,
    contact: Option<Contact>,
    pub(super) deferred: Deferred,
    pub(super) shaft: Option<shaft::EscapeShaft>,
    pub(super) shaft_actors: Option<OverlayTurn>,
    pub(super) quake: effects::quake::State,
}

#[derive(Default)]
pub(super) struct Deferred {
    doors: Vec<actors::ceres::Run>,
    population_sounds: Vec<sound::Offer>,
    lights: Option<Lights>,
    steam_hit: Option<Hit>,
}

pub(super) struct OwnerInputs {
    pub(super) random: shared_random::RandomSequence,
    pub(super) palette: Palettes,
}

pub(super) struct Population<'a> {
    pub(super) state: &'a super::State,
    pub(super) timing: Timing,
    pub(super) clock: super::frame::State,
    pub(super) progress: &'a Progress,
    pub(super) content: &'a Content,
    pub(super) rules: &'a Rules,
}

impl PopulationTurn for Population<'_> {
    type Inputs = OwnerInputs;
    type Candidate = Enemies;
    type Deferred = Deferred;
    type Refusal = Fault;

    fn turn(
        self,
        offer: PopulationOffer,
        inputs: &mut OwnerInputs,
    ) -> Result<PopulationReceipt<Enemies, Deferred>, Fault> {
        let position = offer.view.start;
        let contact = self
            .state
            .enemy_contact(position, offer.contact_geometry(), self.content)?;
        let running = Running {
            presence: offer.view.presence,
            contact: contact.as_ref(),
        };
        let mut enemies = self.state.enemies(
            ((running, self.timing, position), self.clock, self.progress),
            (self.content, self.rules),
            (&mut inputs.random, &mut inputs.palette),
        )?;
        let mut blocking = enemies
            .frame
            .as_ref()
            .map(|frame| frame.blocking.clone())
            .unwrap_or_default();
        let supplementary = self
            .state
            .station
            .supplementary
            .turn(match offer.view.presence {
                PlayerPresence::Ordinary(_) => actors::ceres::HerPresence::InTheRoom,
                PlayerPresence::Passage => actors::ceres::HerPresence::InPassage,
            });
        blocking.extend(supplementary.blocking);
        enemies.supplementary = Some(supplementary.candidate);
        enemies.deferred.population_sounds = supplementary.deferred;
        let hit = enemies.contact.take();
        let deferred = core::mem::take(&mut enemies.deferred);
        Ok(PopulationReceipt {
            owner: OwnerCandidate {
                candidate: enemies,
                deferred,
            },
            encounter: PopulationEncounter {
                hit,
                blocking: FrameStartBlocking(blocking),
            },
        })
    }
}

impl Enemies {
    pub(super) fn from_turn(
        owner: Option<OwnerCandidate<Self, Deferred>>,
        quake: effects::quake::State,
    ) -> Self {
        let Some(owner) = owner else {
            return Self::none(quake);
        };
        Self {
            deferred: owner.deferred,
            ..owner.candidate
        }
    }

    pub(super) fn shake_ridley(&mut self, actors_asked: effects::quake::ActorShake) {
        if let Some(clock) = self.ridley_clock.as_mut().filter(|_| actors_asked.asked()) {
            clock.refresh(Participation::Ran);
        }
    }

    pub(super) fn flyby(&self) -> Option<FlybyRequests> {
        self.frame.as_ref().and_then(|frame| frame.flyby)
    }

    pub(super) fn none(quake: effects::quake::State) -> Self {
        Self {
            actors: None,
            supplementary: None,
            frame: None,
            ridley: None,
            ridley_clock: None,
            warning: None,
            vents: None,
            contact: None,
            deferred: Deferred::default(),
            shaft: None,
            shaft_actors: None,
            quake,
        }
    }
}

impl State {
    #[must_use]
    pub const fn ridley_warning_ready(&self) -> bool {
        let Some(ridley) = self.ridley else {
            return false;
        };
        ridley.phase.warning_ready()
    }

    pub fn doors(&self) -> impl Iterator<Item = &CeresDoor> {
        self.actors.doors()
    }

    #[must_use]
    pub fn shaft_overlay(&self) -> bool {
        self.actors.get(Slot::FIRST) == Some(&StationActor::Head(HeadActor::Overlay))
    }

    pub(super) fn ran(&mut self, enemies: &mut Enemies) {
        if let Some(actors) = enemies.actors.take() {
            self.actors = actors;
        }
        if let Some(supplementary) = enemies.supplementary.take() {
            self.supplementary = supplementary;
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

    pub(super) fn passed(&mut self, enemies: &mut Enemies, taken: Option<super::passage::Taken>) {
        self.ran(enemies);
        if let Some(placed) = taken.and_then(|taken| taken.placed) {
            self.actors = placed.actors;
            self.supplementary = placed.supplementary;
            self.stage = placed.station.stage;
            self.vents = placed.vents;
            self.ridley = placed.ridley.map(|placing| placing.ridley);
            self.ridley_clock = ActorClock::default();
            self.warning = None;
            self.escape_shaft = placed.shaft;
        }
    }
}

impl super::State {
    fn enemy_contact(
        &self,
        position: Position,
        geometry: ContactGeometry,
        content: &Content,
    ) -> Result<Option<Her>, Fault> {
        if matches!(geometry, ContactGeometry::Withheld)
            || (self.station.ridley.is_none()
                && self.station.vents.is_empty()
                && self.station.escape_shaft.is_none())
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
                x: position.x.pixel(),
                y: position.y.pixel(),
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

    fn enemies(
        &self,
        ((running, timing, position), clock, progress): (
            (Running<'_>, Timing, Position),
            super::frame::State,
            &session::progress::Progress,
        ),
        (content, rules): (&Content, &Rules),
        (random, palette): (&mut shared_random::RandomSequence, &mut Palettes),
    ) -> Result<Enemies, Fault> {
        let station = &self.station;
        let mut actors = station.actors.clone();
        let warning_ready = station.ridley_warning_ready();
        let start = FrameStart {
            her: Pair {
                x: position.x.pixel(),
                y: position.y.pixel(),
            },
            presence: match running.presence {
                PlayerPresence::Ordinary(_) => HerPresence::InTheRoom,
                PlayerPresence::Passage => HerPresence::InPassage,
            },
            progress: StationProgress {
                stage: station.stage,
                ridley: progress.defeated[types::Area::Ceres][types::BossKind::MainBoss].into(),
            },
            shake_frames_left: self.quake.remaining().0,
            random: random.number.0,
            warning: warning_ready.into(),
        };
        let drawn = next_random(random.number.0);
        let mut turns = Turns {
            state: self,
            clock,
            running,
            timing,
            random: *random,
            drawn,
            content,
            rules,
            ridley: None,
            warning: None,
            shaft: station.escape_shaft.clone(),
            overlay: None,
            lights: None,
            vents: station.vents.clone(),
            fault: None,
        };
        let frame = actors.take_turns(&start, &mut turns, (|_| drawn, &rules.ceres));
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
            let ceres = &content.ceres_colours;
            palette
                .target
                .lay(
                    &content.owner_sets,
                    ceres.owners.of(colours.over),
                    &ceres.doors[colours.colours].0,
                )
                .map_err(|_| Fault::Actor(ActorFault::STATION_STATE))?;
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
            shaft: turns.shaft,
            shaft_actors: turns.overlay.filter(|_| station.escape_shaft.is_some()),
            ..answered(actors, frame, quake, turns.lights)?
        })
    }
}

fn answered(
    actors: StationActors,
    frame: ActorsFrame,
    quake: effects::quake::State,
    lights: Option<Lights>,
) -> Result<Enemies, Fault> {
    let doors = frame
        .turns
        .iter()
        .filter_map(|turn| {
            let door = turn.door?;
            let StationActor::Room(RoomActor::Door(after)) = actors.get(turn.at)? else {
                return None;
            };
            Some(actors::ceres::Run {
                door: *after,
                sound: door.sound,
                shake: turn.shake,
            })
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
                .ok_or(Fault::Actor(ActorFault::STATION_STATE))
        })
        .transpose()?;
    let steam_hit = frame
        .hit
        .filter(|hit| {
            matches!(
                actors.get(hit.by),
                Some(StationActor::Room(RoomActor::Vent))
            )
        })
        .map(|hit| hit.hit);
    Ok(Enemies {
        actors: Some(actors),
        contact,
        deferred: Deferred {
            doors,
            population_sounds: Vec::new(),
            lights,
            steam_hit,
        },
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

fn show_colours(
    frame: &ActorsFrame,
    turns: &Turns<'_>,
    content: &Content,
    palette: &mut Palettes,
) -> Result<(), Fault> {
    for shown in frame.colours() {
        match shown {
            ShownColours::Ridley(_, run) => ridley::show(run, content, palette)?,
            ShownColours::Beacon => {
                let lights = turns
                    .lights
                    .ok_or(Fault::Actor(ActorFault::STATION_STATE))?;
                crate::production::shaft::show(lights, &content.rooms.actors.beacon, palette)
                    .map_err(Fault::Lights)?;
            }
            ShownColours::Glow => {
                let output = turns
                    .warning
                    .as_ref()
                    .ok_or(Fault::Actor(ActorFault::STATION_STATE))?;
                warning::show_glow(output, palette)?;
            }
        }
    }
    Ok(())
}

struct Turns<'a> {
    state: &'a super::State,
    clock: super::frame::State,
    running: Running<'a>,
    timing: Timing,
    random: shared_random::RandomSequence,
    drawn: u16,
    content: &'a Content,
    rules: &'a Rules,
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
        self.running.contact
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
            self.refuse(Fault::Actor(ActorFault::STATION_STATE));
            return quiet;
        };
        let run = match ridley::run(
            ridley,
            actors::ceres::RidleyFrame {
                passage: self.running.ridley_passage(),
                finished: actors::ceres::GameFrames(self.clock.finished_frames),
                picture: actors::ceres::FightPictureInputs::LEFT_UNHURT,
            },
            (
                self.random,
                self.her(),
                actors::ceres::Fight {
                    her_energy: self.state.health.energy.whole.get(),
                    hits_taken: 0,
                },
            ),
            (self.content, self.rules),
        ) {
            Ok(run) => run,
            Err(fault) => {
                self.refuse(fault);
                return quiet;
            }
        };
        let turn = ridley::turn(&run, self.content);
        self.ridley = Some(run);
        turn
    }

    fn warning(&mut self) -> WarningTurn {
        let quiet = WarningTurn {
            defeat: None,
            glow: actors::ceres::WarningGlowUpdate::Keep,
        };
        let station = &self.state.station;
        let state = station.warning.unwrap_or(WarningState::ready());
        let Some(content) = self.content.warning.as_ref() else {
            self.refuse(Fault::Actor(ActorFault::WARNING_STATE));
            return quiet;
        };
        match warning::run(
            state,
            content,
            (self.clock, self.running.warning_mode(self.timing)),
            (&self.state.passage.doors, &self.state.palette),
        ) {
            Ok(output) => {
                let turn = WarningTurn {
                    defeat: output.activation.map(|activation| activation.defeat),
                    glow: (!output.glow.is_empty()).into(),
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
            Some(shaft) => shaft.overlay_turn((self.state, self.clock), self.drawn, self.rules),
            None => self.state.calm_overlay(self.clock, self.rules),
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

    fn vent(&mut self, _at: Slot, ordinal: VentOrdinal) -> VentTurn {
        let index = usize::from(ordinal.get());
        let camera = self.state.vent_camera();
        let her = self.her().copied();
        if self.shaft.is_some() {
            return self.mounted_vent(index, camera, her.as_ref());
        }
        VentTurn::Unmounted {
            touch: self.unmounted_vent(index, camera, her.as_ref()),
        }
    }
}

impl Turns<'_> {
    fn mounted_vent(
        &mut self,
        index: usize,
        camera: Pair<types::Px>,
        her: Option<&Her>,
    ) -> VentTurn {
        let run = self
            .shaft
            .as_mut()
            .and_then(|shaft| shaft.run_vent(index, (camera, her), self.rules));
        let Some(turn) = run else {
            self.refuse(Fault::Actor(ActorFault::STATION_STATE));
            return VentTurn::Unmounted { touch: None };
        };
        VentTurn::Mounted(turn)
    }

    fn unmounted_vent(
        &mut self,
        index: usize,
        camera: Pair<types::Px>,
        her: Option<&Her>,
    ) -> Option<Hit> {
        let Some(vent) = self.vents.get_mut(index..=index) else {
            self.refuse(Fault::Actor(ActorFault::STATION_STATE));
            return None;
        };
        actors::ceres::run_vents(vent, camera, her, &self.rules.ceres)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlybyOutput {
    pub picture: actors::ceres::GetawayEffects,
    pub quake: effects::quake::Effects,
}

impl super::State {
    pub(in crate::production) fn step_flyby(
        &mut self,
        (clock, progress): (&mut super::frame::State, &session::progress::Progress),
        passing: &Passing,
        (content, rules): (&Content, &Rules),
    ) -> Result<FlybyOutput, Fault> {
        if !passing.timing.work_begun.began()
            || !passing.timing.work_done.is_ready()
            || self.passage.doors != rooms::doors::Doors::Play
        {
            return Err(Fault::Actor(ActorFault::RIDLEY_GETAWAY_PUSH));
        }
        let mut random = clock.drawn(passing.timing, passing.admitted.random);
        let mut palette = self.palette.clone();
        let mut enemies = self.enemies(
            (
                (
                    Running {
                        presence: PlayerPresence::Ordinary(ContactGeometry::Withheld),
                        contact: None,
                    },
                    passing.timing,
                    self.samus.movement.position,
                ),
                *clock,
                progress,
            ),
            (content, rules),
            (&mut random, &mut palette),
        )?;
        let run = enemies
            .ridley
            .as_ref()
            .ok_or(Fault::Actor(ActorFault::RIDLEY_GETAWAY_PUSH))?;
        let picture = run
            .getaway
            .ok_or(Fault::Actor(ActorFault::RIDLEY_GETAWAY_PUSH))?;
        let mut quake = enemies.quake;
        if let Some(requests) = enemies.flyby() {
            ridley::flyby_after_moves(requests, run, content, (&mut quake, &mut palette))?;
        }
        let offsets = super::quake::update(&mut quake)?;
        enemies.shake_ridley(offsets.actor_shake);
        self.station.ran(&mut enemies);
        self.palette = palette;
        self.quake = quake;
        *clock = clock.after(rooms::doors::Finishing::Finished, random);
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

#[cfg(test)]
mod tests;
