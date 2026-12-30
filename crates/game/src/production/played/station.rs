use super::passage::{Passing, Timing};
use super::{Content, Fault, Rules, ceres_doors, ridley, shaft, warning};
use actors::bosses::ridley::outcome::CeresDefeat;
use actors::bosses::ridley::phase::RidleyPassage;
use actors::bosses::ridley::{RidleyPlacing, RidleyRun};
use actors::clock::Participation;
use actors::door::CeresDoor;
use actors::population::TurnInputs;
use actors::population::contact::SamusTarget;
use actors::population::roster::{
    ActorsFrame, FlybyRequests, FrameStart, SamusPresence, ShownColours, StationActors,
    StationProgress, WarningGlowUpdate,
};
use actors::population::stage::Stage;
use actors::shaft::lights::Lights;
use actors::shaft::overlay::OverlayTurn;
use actors::shaft::pad::PadAndCover;
use actors::{PopulationFrame, PopulationScope, ScopedFrameStart, take_population_turn};
use effects::quake::QuakeDuration;
use play::{
    ContactGeometry, FrameStartBlocking, OwnerCandidate, PlayerPresence, PopulationEncounter,
    PopulationOffer, PopulationReceipt,
};
use render::Palettes;
use session::progress::Progress;
use types::{Hit, Pair, Parts, Position};

pub(super) fn progress_at(stage: Stage, progress: &Progress) -> StationProgress {
    StationProgress {
        stage,
        ridley: CeresDefeat::MainBoss.outcome(&progress.defeated),
    }
}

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
    EffectContent,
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
    pub const SHAFT_EFFECT_CONTENT: Self =
        Self::new(FaultOwner::Shaft, ActorRefusal::EffectContent);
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
    pub actor_pass: Option<actors::population::roster::ActorsFrame>,
    pub attached_ridley_door: Option<core::ops::Range<usize>>,
    pub ceres_doors: Vec<actors::door::Run>,
    pub lights: Option<Lights>,
    pub shaft_overlay_placement: Option<actors::shaft::overlay::OverlaySpriteUpload>,
    pub shaft_actors: Option<actors::shaft::overlay::OverlayTurn>,
    pub ridley: Option<RidleyRun>,
    pub warning: Option<warning::Output>,
    pub steam_hit: Option<types::Hit>,
    pub ridley_placed: Option<RidleyPlacing>,
}

impl Report {
    pub(super) fn played(
        enemies: Enemies,
        attached_ridley_door: Option<core::ops::Range<usize>>,
    ) -> Self {
        Self {
            attached_ridley_door,
            ..Self::from_enemies(enemies)
        }
    }

    pub(super) fn from_enemies(enemies: Enemies) -> Self {
        Self {
            actor_pass: enemies.frame,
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
            attached_ridley_door: None,
            ceres_doors: Vec::new(),
            lights: None,
            shaft_overlay_placement: None,
            shaft_actors: None,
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
    pub pad_cover: PadAndCover,
    pub escape_shaft: Option<shaft::EscapeShaft>,
    pub stage: Stage,
}

#[derive(Clone, Copy)]
struct Passage {
    samus: SamusPresence,
    ridley: RidleyPassage,
}

#[derive(Clone, Copy)]
struct Running {
    presence: PlayerPresence,
    contact: Option<SamusTarget>,
}

impl Running {
    const fn passage(self) -> Passage {
        match self.presence {
            PlayerPresence::Ordinary(_) => Passage {
                samus: SamusPresence::InTheRoom,
                ridley: RidleyPassage::Clear,
            },
            PlayerPresence::Passage => Passage {
                samus: SamusPresence::InPassage,
                ridley: RidleyPassage::UnderWay,
            },
        }
    }

    const fn warning_mode(self, timing: Timing) -> actors::warning::WarningTurnMode {
        use actors::warning::WarningTurnMode;
        match (self.presence, timing.work_begun) {
            (PlayerPresence::Ordinary(_), super::passage::WorkStart::Began) => {
                WarningTurnMode::Playing
            }
            _ => WarningTurnMode::Held,
        }
    }
}

pub(super) struct Enemies {
    pub(super) actors: Option<StationActors>,
    supplementary: Option<actors::SupplementaryActors>,
    pub(super) frame: Option<ActorsFrame>,
    pub(super) ridley: Option<RidleyRun>,
    pub(super) warning: Option<warning::Output>,
    pub(super) deferred: Deferred,
    pub(super) shaft: Option<shaft::EscapeShaft>,
    pub(super) shaft_actors: Option<OverlayTurn>,
    pub(super) quake: effects::quake::State,
}

#[derive(Default)]
pub(super) struct Deferred {
    doors: Vec<actors::door::Run>,
    lights: Option<Lights>,
    steam_hit: Option<Hit>,
}

pub(super) struct OwnerInputs {
    pub(super) random: shared_random::RandomSequence,
    pub(super) palette: Palettes,
}

impl super::frame::State {
    const fn finish_flyby(&mut self, random: shared_random::RandomSequence) {
        let Self {
            count,
            finished_frames,
            random: drawn,
        } = self.after(rooms::doors::Finishing::Finished, random);
        self.count = count;
        self.finished_frames = finished_frames;
        self.random = drawn;
    }
}

impl OwnerInputs {
    pub(super) fn follow_palette(&mut self, palette: &Palettes) {
        self.palette.clone_from(palette);
    }

    const fn resume_random(&mut self, number: shared_random::RandomNumber) {
        self.random = shared_random::RandomSequence { number };
    }
}

struct ContactDraw {
    contact: Option<SamusTarget>,
    drawn: u16,
}

struct EnemyVisit {
    running: Running,
    position: Position,
    scope: PopulationScope,
}

pub(super) struct Population<'a> {
    pub(super) state: &'a super::State,
    pub(super) timing: Timing,
    pub(super) clock: super::frame::State,
    pub(super) progress: &'a Progress,
    pub(super) content: &'a Content,
    pub(super) rules: &'a Rules,
}

impl<'a> Population<'a> {
    pub(super) const fn of_room(
        state: &'a super::State,
        work: &'a super::frame::RoomTurnFrame<'_>,
    ) -> Self {
        Self {
            state,
            timing: work.turn.passing.timing,
            clock: *work.clock,
            progress: work.progress,
            content: work.content,
            rules: work.rules,
        }
    }
}

impl Population<'_> {
    pub(super) fn turn(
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
            contact,
        };
        self.enemies(
            EnemyVisit {
                running,
                position,
                scope: PopulationScope::Room,
            },
            inputs,
        )
    }
}

fn population_hit(hit: actors::population::roster::FrameHit) -> Result<play::PopulationHit, Fault> {
    types::WholeEnergy::new(hit.worth)
        .map(|worth| play::PopulationHit {
            hit: hit.hit,
            worth,
        })
        .ok_or(Fault::Actor(ActorFault::STATION_STATE))
}

impl Enemies {
    fn receipt(
        self,
        population: PopulationFrame,
    ) -> Result<PopulationReceipt<Self, Deferred>, Fault> {
        let PopulationFrame {
            actors,
            station: frame,
            supplementary,
            blocking,
            sound_offers,
            overlay,
        } = population;
        let hit = frame.hit.map(population_hit).transpose()?;
        let deferred = Deferred {
            doors: frame.door_runs(),
            lights: overlay.and_then(|turn| turn.lights),
            steam_hit: frame.steam_hit(&actors),
        };
        Ok(PopulationReceipt {
            sounds: sound_offers,
            owner: OwnerCandidate {
                candidate: Self {
                    actors: Some(actors),
                    supplementary,
                    frame: Some(frame),
                    ..self
                },
                deferred,
            },
            encounter: PopulationEncounter {
                hit,
                blocking: FrameStartBlocking(blocking),
            },
        })
    }

    pub(super) fn from_turn(
        owner: Option<OwnerCandidate<Self, Deferred>>,
        quake: effects::quake::State,
    ) -> Self {
        let Some(current) = owner else {
            return Self::none(quake);
        };
        let candidate = current.candidate;
        Self {
            deferred: current.deferred,
            ..candidate
        }
    }

    pub(super) fn shake_ridley(&mut self, actors_asked: effects::quake::ActorShake) {
        let shaken = self
            .actors
            .as_mut()
            .filter(|_| actors_asked.is_asked())
            .and_then(StationActors::ridley_mut);
        if let Some(ridley) = shaken {
            ridley.clock.refresh(Participation::Ran);
        }
    }

    pub(super) fn flyby(&self) -> Option<FlybyRequests> {
        self.frame.as_ref().and_then(|frame| frame.flyby)
    }

    #[cfg(test)]
    pub(super) fn with_ridley(
        quake: effects::quake::State,
        actors: Option<StationActors>,
        ridley: Option<RidleyRun>,
    ) -> Self {
        Self {
            actors,
            ridley,
            ..Self::none(quake)
        }
    }

    pub(super) fn none(quake: effects::quake::State) -> Self {
        Self {
            actors: None,
            supplementary: None,
            frame: None,
            ridley: None,
            warning: None,
            deferred: Deferred::default(),
            shaft: None,
            shaft_actors: None,
            quake,
        }
    }
}

impl State {
    pub fn doors(&self) -> impl DoubleEndedIterator<Item = &CeresDoor> {
        self.actors.doors()
    }

    #[must_use]
    pub fn has_shaft_overlay(&self) -> bool {
        self.actors.has_lights()
    }

    pub(in crate::production) fn is_shaft_consistent(&self) -> bool {
        self.actors.can_accept_shaft(
            self.stage,
            self.escape_shaft.as_ref().map(|shaft| &shaft.rotation),
        )
    }

    pub(super) const fn cover(&mut self, cover: PadAndCover) {
        self.pad_cover = cover;
    }

    pub(super) fn ran(&mut self, enemies: &mut Enemies) {
        if let Some(actors) = enemies.actors.take() {
            self.actors = actors;
        }
        self.supplementary.accept(enemies.supplementary.take());
        if let Some(frame) = &enemies.frame {
            self.stage = frame.progress.stage;
        }
        if let Some(shaft) = enemies.shaft.take() {
            self.escape_shaft = Some(shaft);
        }
    }

    pub(super) fn passed(&mut self, enemies: &mut Enemies, taken: Option<super::passage::Taken>) {
        self.ran(enemies);
        if let Some(placement) = taken {
            let placed = placement.placed;
            self.actors = placed.actors;
            self.supplementary = placed.supplementary;
            self.stage = placed.station.stage;
            self.escape_shaft = placement.shaft;
        }
    }
}

impl super::State {
    fn enemy_contact(
        &self,
        position: Position,
        geometry: ContactGeometry,
        content: &Content,
    ) -> Result<Option<SamusTarget>, Fault> {
        if matches!(geometry, ContactGeometry::Withheld) || !self.station.actors.is_contact_needed()
        {
            Ok(None)
        } else {
            self.samus_contact(position, content).map(Some)
        }
    }

    fn samus_contact(&self, position: Position, content: &Content) -> Result<SamusTarget, Fault> {
        let samus = &self.samus.movement;
        let body = content
            .movement
            .radius(samus.pose)
            .ok_or(Fault::Player(player::Unplayed::Body(samus.pose)))?;
        Ok(SamusTarget {
            position: Pair {
                x: position.x.pixel(),
                y: position.y.pixel(),
            },
            body,
            protection: u16::from(self.health.protection.get()),
        })
    }

    pub(super) fn vent_camera(&self) -> Pair<types::Px> {
        let view = self.camera.position();
        Pair {
            x: view.x.pixel(),
            y: view.y.pixel(),
        }
    }
}

impl Population<'_> {
    fn run_warning(
        &self,
        state: actors::warning::state::WarningState,
        mode: actors::warning::WarningTurnMode,
    ) -> Result<warning::Output, Fault> {
        let room = self.state;
        let loaded = self
            .content
            .warning
            .as_ref()
            .ok_or(Fault::Actor(ActorFault::WARNING_STATE))?;
        warning::run(
            state,
            loaded,
            warning::Turn {
                sets: room.passage.room.owner_sets(self.content)?,
                clock: self.clock,
                mode,
            },
            room,
        )
    }

    fn ridley_turn(
        &self,
        passage: RidleyPassage,
        contact: Option<SamusTarget>,
        random: shared_random::RandomSequence,
    ) -> Result<Option<RidleyRun>, Fault> {
        self.state
            .station
            .actors
            .ridley_for_turn()
            .map(|&ridley| {
                ridley::run(
                    ridley,
                    actors::bosses::ridley::RidleyFrame {
                        random: random.number.word(),
                        samus: contact,
                        fight: actors::bosses::ridley::flight::Fight {
                            samus_energy: self.state.health.energy.whole.get(),
                            hits_taken: 0,
                        },
                        passage,
                        finished: actors::population::inputs::GameFrames(
                            self.clock.finished_frames,
                        ),
                        picture:
                            actors::bosses::ridley::fight::picture::FightPictureInputs::LEFT_UNHURT,
                    },
                    self.content,
                    self.rules,
                )
            })
            .transpose()
    }

    fn population_turn(
        &self,
        start: ScopedFrameStart,
        inputs: TurnInputs<'_>,
    ) -> Result<PopulationFrame, Fault> {
        let station = &self.state.station;
        take_population_turn(&station.actors, &station.supplementary, start, inputs)
            .ok_or(Fault::Actor(ActorFault::STATION_STATE))
    }

    fn turn_warning(&self, running: Running) -> Result<Option<warning::Output>, Fault> {
        self.state
            .station
            .actors
            .warning_for_turn()
            .map(|state| self.run_warning(state, running.warning_mode(self.timing)))
            .transpose()
    }

    fn frame_start(&self, position: Position, presence: SamusPresence, random: u16) -> FrameStart {
        let QuakeDuration(shake_frames_left) = self.state.quake.remaining();
        FrameStart {
            samus: Pair {
                x: position.x.pixel(),
                y: position.y.pixel(),
            },
            presence,
            progress: progress_at(self.state.station.stage, self.progress),
            shake_frames_left,
            random,
        }
    }

    fn enemies(
        self,
        EnemyVisit {
            running,
            position,
            scope,
        }: EnemyVisit,
        owners: &mut OwnerInputs,
    ) -> Result<PopulationReceipt<Enemies, Deferred>, Fault> {
        let room = self.state;
        let station = &room.station;
        let passage = running.passage();
        let start = self.frame_start(position, passage.samus, owners.random.number.word());
        let ridley = self.ridley_turn(passage.ridley, running.contact, owners.random)?;
        let warning = self.turn_warning(running)?;
        let draw = ContactDraw {
            contact: running.contact,
            drawn: owners.random.number.next_draw().word(),
        };
        let inputs = turn_inputs(&self, ridley.as_ref(), warning.as_ref(), draw)?;
        let population = self.population_turn(ScopedFrameStart { start, scope }, inputs)?;
        let frame = &population.station;
        owners.resume_random(shared_random::RandomNumber(frame.random));
        let quake = followed_quake(room, frame)?;
        let overlay = population.overlay;
        let shaft = advanced_shaft(room, overlay, self.content)?;
        self.show_population_colours(&population, warning.as_ref(), owners)?;
        Enemies {
            ridley,
            warning,
            shaft,
            shaft_actors: overlay.filter(|_| station.escape_shaft.is_some()),
            ..Enemies::none(quake)
        }
        .receipt(population)
    }

    fn show_population_colours(
        &self,
        population: &PopulationFrame,
        warning: Option<&warning::Output>,
        owners: &mut OwnerInputs,
    ) -> Result<(), Fault> {
        let content = self.content;
        let sets = self.state.passage.room.owner_sets(content)?;
        show_colours(
            population,
            warning,
            ridley::RoomColours { content, sets },
            &mut owners.palette,
        )
    }
}

fn turn_inputs<'r>(
    population: &'r Population<'_>,
    ridley: Option<&'r RidleyRun>,
    warning: Option<&warning::Output>,
    ContactDraw { contact, drawn }: ContactDraw,
) -> Result<TurnInputs<'r>, Fault> {
    let room = population.state;
    let content = population.content;
    Ok(TurnInputs {
        ridley,
        ridley_content: &content.ridley,
        door_program: &content.door_program,
        vent_content: &content.vent_content,
        overlay_program: &content.overlay_program,
        owners: content.ceres_colours.owners,
        warning: warning.map(warning_turn),
        lights: room.shaft_lights(population.clock, content)?,
        camera: room.vent_camera(),
        contact,
        view: room
            .station
            .escape_shaft
            .as_ref()
            .map(|shaft| shaft.rotation.view),
        drawn,
        rules: population.rules.ceres,
    })
}

fn warning_turn(output: &warning::Output) -> actors::population::WarningTurn {
    actors::population::WarningTurn {
        state: output.state,
        defeat: output.activation.map(|activation| activation.defeat),
        glow: if output.colours.is_empty() {
            WarningGlowUpdate::Keep
        } else {
            WarningGlowUpdate::Publish
        },
        sound: output.stroke,
    }
}

fn followed_quake(
    room: &super::State,
    frame: &ActorsFrame,
) -> Result<effects::quake::State, Fault> {
    let mut quake = room.quake;
    if let Some(under_way) = frame.shake {
        effects::quake::follow_order(&mut quake, ceres_doors::order(under_way.start)?);
    }
    Ok(quake)
}

fn advanced_shaft(
    room: &super::State,
    overlay: Option<OverlayTurn>,
    content: &Content,
) -> Result<Option<shaft::EscapeShaft>, Fault> {
    let mut shaft = room.station.escape_shaft.clone();
    if let Some(current) = &mut shaft {
        current.advance_effects(
            overlay.and_then(|turn| turn.burst),
            room.vent_camera(),
            content.shaft_burst_art.as_ref(),
        )?;
    }
    Ok(shaft)
}

fn show_colours(
    receipt: &PopulationFrame,
    warning: Option<&warning::Output>,
    ridley::RoomColours { content, sets }: ridley::RoomColours<'_>,
    palette: &mut Palettes,
) -> Result<(), Fault> {
    let frame = &receipt.station;
    let lights = receipt.overlay.and_then(|turn| turn.lights);
    for shown in frame.colours() {
        match shown {
            ShownColours::Ridley(_, run) => ridley::show(run, sets, palette)?,
            ShownColours::Beacon => {
                let station_lights = lights.ok_or(Fault::Actor(ActorFault::STATION_STATE))?;
                crate::production::shaft::show(
                    station_lights,
                    content.beacon.program(),
                    sets,
                    palette,
                )
                .map_err(Fault::Lights)?;
            }
            ShownColours::Glow => {
                let output = warning.ok_or(Fault::Actor(ActorFault::STATION_STATE))?;
                warning::show_glow(output, sets, palette)?;
            }
        }
    }
    if let Some(colours) = frame.goal {
        let ceres = &content.ceres_colours;
        let render::SeenColours(door_colours) = &ceres.doors[colours.colours];
        palette
            .target
            .lay(sets, ceres.owners.of(colours.over), door_colours)
            .map_err(|_| Fault::Actor(ActorFault::STATION_STATE))?;
    }
    Ok(())
}

fn flyby_ready(passing: &Passing, doors: &rooms::doors::Doors) -> Result<(), Fault> {
    if !passing.timing.work_begun.has_begun()
        || !passing.timing.work_done.is_ready()
        || doors != &rooms::doors::Doors::Play
    {
        Err(Fault::Actor(ActorFault::RIDLEY_GETAWAY_PUSH))
    } else {
        Ok(())
    }
}

pub(in crate::production) struct FlybyWork<'a> {
    pub room_video: &'a mut super::RoomVideo,
    pub clock: &'a mut super::frame::State,
    pub progress: &'a session::progress::Progress,
    pub passing: &'a Passing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlybyOutput {
    pub effects: Vec<sound::EffectOfferResult>,
    pub effect_writes: sound::EffectServiceResult,
    pub picture: actors::bosses::ridley::flyby::GetawayEffects,
    pub quake: effects::quake::Effects,
}

impl super::State {
    pub(in crate::production) fn step_flyby(
        &mut self,
        work: &mut FlybyWork<'_>,
        content: &Content,
        rules: &Rules,
    ) -> Result<FlybyOutput, Fault> {
        let passing = work.passing;
        flyby_ready(passing, &self.passage.doors)?;
        let FlybyPopulation { population, owners } = self.flyby_population(work, content, rules)?;
        let mut palette = owners.palette;
        let mut enemies = population.owner.candidate;
        let mut quake = enemies.quake;
        let picture = self.sample_flyby(
            content,
            &enemies,
            ridley::FlybyOwners {
                quake: &mut quake,
                palette: &mut palette,
            },
        )?;
        let offsets = super::quake::update(&mut quake)?;
        prepare_flyby_picture(work.room_video, content, picture.view, passing.timing)?;
        enemies.shake_ridley(offsets.actor_shake);
        let effects = self.flyby_effects(content, passing, population.sounds)?;
        self.sender = effects.sender.into_state();
        self.station.ran(&mut enemies);
        self.palette = palette;
        self.prepare_room_palette(work.room_video, passing.timing, super::RoomDisplay::Encode);
        self.quake = quake;
        work.clock.finish_flyby(owners.random);
        Ok(FlybyOutput {
            effects: effects.offers,
            effect_writes: effects.writes,
            picture,
            quake: offsets,
        })
    }

    fn sample_flyby(
        &self,
        content: &Content,
        enemies: &Enemies,
        owners: ridley::FlybyOwners<'_>,
    ) -> Result<actors::bosses::ridley::flyby::GetawayEffects, Fault> {
        let sets = self.passage.room.owner_sets(content)?;
        flyby_moves(enemies, ridley::RoomColours { content, sets }, owners)
    }

    fn flyby_population(
        &self,
        work: &FlybyWork<'_>,
        content: &Content,
        rules: &Rules,
    ) -> Result<FlybyPopulation, Fault> {
        let mut owners = OwnerInputs {
            random: work.clock.drawn(work.passing.timing),
            palette: self.palette.clone(),
        };
        let population = Population {
            state: self,
            timing: work.passing.timing,
            clock: *work.clock,
            progress: work.progress,
            content,
            rules,
        }
        .enemies(self.flyby_visit(), &mut owners)?;
        Ok(FlybyPopulation { population, owners })
    }

    const fn flyby_visit(&self) -> EnemyVisit {
        EnemyVisit {
            running: Running {
                presence: PlayerPresence::Ordinary(ContactGeometry::Withheld),
                contact: None,
            },
            position: self.samus.movement.position,
            scope: PopulationScope::RidleyFlyby,
        }
    }

    fn flyby_effects(
        &self,
        content: &Content,
        passing: &Passing,
        sounds: sound::PopulationSoundOffers,
    ) -> Result<play::RoomSoundReport, Fault> {
        play::RoomSound::new(self.effect_sender(content)?)
            .finish(
                None,
                &[],
                play::OrdinarySoundOffers {
                    warning: None,
                    held_drawing: None,
                    late_population: Some(sounds),
                    service: passing.admitted.audio.service,
                },
            )
            .map_err(Fault::Sound)
    }
}

struct FlybyPopulation {
    population: PopulationReceipt<Enemies, Deferred>,
    owners: OwnerInputs,
}

fn flyby_moves(
    enemies: &Enemies,
    colours: ridley::RoomColours<'_>,
    owners: ridley::FlybyOwners<'_>,
) -> Result<actors::bosses::ridley::flyby::GetawayEffects, Fault> {
    let run = enemies
        .ridley
        .as_ref()
        .ok_or(Fault::Actor(ActorFault::RIDLEY_GETAWAY_PUSH))?;
    let picture = run
        .getaway
        .ok_or(Fault::Actor(ActorFault::RIDLEY_GETAWAY_PUSH))?;
    if let Some(requests) = enemies.flyby() {
        ridley::flyby_after_moves(requests, run, colours, owners)?;
    }
    Ok(picture)
}

#[cfg(test)]
mod tests;

fn prepare_flyby_picture(
    room_video: &mut super::RoomVideo,
    content: &Content,
    view: actors::bosses::ridley::flyby::GetawayView,
    timing: super::passage::Timing,
) -> Result<(), Fault> {
    room_video.prepare_flyby(view, content.ridley_flyby_art.as_ref())?;
    if timing.is_publishing() {
        room_video.publish_flyby()?;
    }
    Ok(())
}
