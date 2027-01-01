use super::passage::{Passing, Timing};
use super::{Content, Fault, Rules, ceres_doors, ridley, shaft, warning};
use crate::content::encounter::Sources;
use crate::production::systems::encounter;
use actors::bosses::ridley::phase::RidleyPassage;
use actors::bosses::ridley::{RidleyPlacing, RidleyRun};
use actors::clock::Participation;
use actors::door::CeresDoor;
use actors::population::contact::SamusTarget;
use actors::population::encounter::{SavedWarningEncounter, WarningWait};
use actors::population::roster::{
    ActorsFrame, FlybyRequests, FrameStart, SamusPresence, ShownColours, StationActors,
};
use actors::population::stage::Stage;
use actors::population::{HeadInputs, HeadReport, PopulationRefusal, PopulationTurn, TurnInputs};
use actors::shaft::lights::Lights;
use actors::shaft::overlay::OverlayTurn;
use actors::shaft::pad::PadAndCover;
use actors::warning::WarningTurnMode;
use actors::{PopulationFrame, PopulationScope, ScopedFrameStart, take_population_turn};
use data::assets::art::Tile;
use effects::quake::QuakeDuration;
use play::{
    ContactGeometry, FrameStartBlocking, OwnerCandidate, PlayerPresence, PopulationEncounter,
    PopulationOffer, PopulationReceipt,
};
use render::Palettes;
use session::progress::Progress;
use types::{Hit, Pair, Parts, Position};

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
    pub warning_wait: Option<WarningWait>,
    pub contacts: Option<crate::production::contacts::Saved>,
    pub supplementary: actors::SupplementaryActors,
    pub pad_cover: PadAndCover,
    pub escape_shaft: Option<shaft::EscapeShaft>,
    pub stage: Stage,
}

#[derive(Clone, Copy)]
struct Passage {
    samus: SamusPresence,
    ridley: RidleyPassage,
    warning: WarningTurnMode,
}

#[derive(Clone, Copy)]
struct Running {
    presence: PlayerPresence,
    contact: Option<SamusTarget>,
}

impl Running {
    const fn passage(self, timing: Timing) -> Passage {
        match self.presence {
            PlayerPresence::Ordinary(_) => Passage {
                samus: SamusPresence::InTheRoom,
                ridley: RidleyPassage::Clear,
                warning: if timing.work_begun.has_begun() {
                    WarningTurnMode::Playing
                } else {
                    WarningTurnMode::Held
                },
            },
            PlayerPresence::Passage => Passage {
                samus: SamusPresence::InPassage,
                ridley: RidleyPassage::UnderWay,
                warning: WarningTurnMode::PlayingThroughPassage,
            },
        }
    }
}

pub(in crate::production) struct Enemies {
    pub(super) actors: Option<StationActors>,
    pub(super) warning_wait: Option<WarningWait>,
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
pub(in crate::production) struct Deferred {
    doors: Vec<actors::door::Run>,
    lights: Option<Lights>,
    steam_hit: Option<Hit>,
}

pub(in crate::production) struct OwnerInputs {
    pub(in crate::production) random: shared_random::RandomSequence,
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

struct StationRun {
    population: PopulationFrame,
    warning_wait: Option<WarningWait>,
    ridley: Option<RidleyRun>,
    warning: Option<warning::Output>,
}

impl From<PopulationRefusal> for Fault {
    fn from(reason: PopulationRefusal) -> Self {
        Self::Actor(match reason {
            PopulationRefusal::Station => ActorFault::STATION_STATE,
            PopulationRefusal::Attack => ActorFault::RIDLEY_ATTACKS,
            PopulationRefusal::Retreat => ActorFault::RIDLEY_GIVES_UP,
            PopulationRefusal::Warning => ActorFault::WARNING_STATE,
        })
    }
}

#[derive(Clone, Copy)]
struct EnemyVisit {
    running: Running,
    position: Position,
    scope: PopulationScope,
}

pub(in crate::production) struct Population<'a> {
    pub(in crate::production) state: &'a super::State,
    pub(in crate::production) timing: Timing,
    pub(super) clock: super::frame::State,
    pub(super) progress: &'a Progress,
    pub(in crate::production) content: &'a Content,
    pub(in crate::production) rules: &'a Rules,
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
    pub(in crate::production) fn turn(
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
    fn held_receipt(self) -> PopulationReceipt<Self, Deferred> {
        PopulationReceipt {
            sounds: sound::PopulationSoundOffers::default(),
            owner: OwnerCandidate {
                candidate: self,
                deferred: Deferred::default(),
            },
            encounter: PopulationEncounter::QUIET,
        }
    }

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
            warning_wait: None,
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
    pub(in crate::production) fn saved_encounter(&self) -> SavedWarningEncounter {
        SavedWarningEncounter {
            actors: self.actors.clone(),
            waited: self.warning_wait.map(|wait| i64::from(wait.get())),
        }
    }

    pub fn doors(&self) -> impl DoubleEndedIterator<Item = &CeresDoor> {
        self.actors.doors()
    }

    #[must_use]
    pub fn has_shaft_overlay(&self) -> bool {
        self.actors.has_lights()
    }

    pub(in crate::production) const fn begin_warning(&mut self, wait: Option<WarningWait>) {
        self.warning_wait = wait;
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
            self.warning_wait = enemies.warning_wait;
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
            self.warning_wait = placement.warning_wait;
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
    fn population_turn(
        &self,
        start: ScopedFrameStart,
        running: Running,
        drawn: u16,
    ) -> Result<Option<StationRun>, Fault> {
        let inputs = self.turn_inputs(running, drawn)?;
        let mode = running.passage(self.timing).warning;
        encounter::advance(
            self.state,
            Sources {
                content: self.content,
                rules: self.rules,
            },
            mode,
            |selected| self.advance_population(start, inputs, selected),
        )
    }

    fn advance_population(
        &self,
        start: ScopedFrameStart,
        inputs: TurnInputs<'_, Tile>,
        selected: Option<encounter::Selected<'_>>,
    ) -> Result<Option<StationRun>, Fault> {
        let station = &self.state.station;
        let Some(encounter::Selected { encounter, visit }) = selected else {
            return self.scheduled_population(start, &inputs).map(Some);
        };
        let mut live = encounter.restore(station.saved_encounter())?;
        let turn = live.advance(
            &station.supplementary,
            start,
            &TurnInputs {
                warning: visit,
                ..inputs
            },
        )?;
        turn.map(|result| self.translate(result, live.waited()))
            .transpose()
    }

    fn scheduled_population(
        &self,
        start: ScopedFrameStart,
        inputs: &TurnInputs<'_, Tile>,
    ) -> Result<StationRun, Fault> {
        let station = &self.state.station;
        let turn = take_population_turn(
            station.actors.schedule(),
            &station.supplementary,
            start,
            inputs,
        )?;
        self.translate(turn, None)
    }

    fn translate(
        &self,
        turn: PopulationTurn<'_, Tile>,
        warning_wait: Option<WarningWait>,
    ) -> Result<StationRun, Fault> {
        let population = turn.frame;
        match turn.head {
            Some(HeadReport::Ridley(run)) => Ok(StationRun {
                population,
                warning_wait,
                ridley: Some(*run),
                warning: None,
            }),
            Some(HeadReport::Warning { state, effects }) => {
                let sets = self.state.passage.room.owner_sets(self.content)?;
                Ok(StationRun {
                    population,
                    warning_wait,
                    ridley: None,
                    warning: Some(warning::publish(state, *effects, sets)?),
                })
            }
            None => Ok(StationRun {
                population,
                warning_wait,
                ridley: None,
                warning: None,
            }),
        }
    }

    pub(in crate::production) fn frame_start(
        &self,
        position: Position,
        presence: SamusPresence,
        random: u16,
    ) -> Result<FrameStart, Fault> {
        let QuakeDuration(shake_frames_left) = self.state.quake.remaining();
        Ok(FrameStart {
            samus: Pair {
                x: position.x.pixel(),
                y: position.y.pixel(),
            },
            presence,
            progress: self
                .rules
                .encounter
                .warning()?
                .progress(self.state.station.stage, &self.progress.defeated),
            shake_frames_left,
            random,
        })
    }

    fn enemies(
        self,
        visit: EnemyVisit,
        owners: &mut OwnerInputs,
    ) -> Result<PopulationReceipt<Enemies, Deferred>, Fault> {
        let room = self.state;
        let station = &room.station;
        let running = visit.running;
        let passage = running.passage(self.timing);
        let start = ScopedFrameStart {
            start: self.frame_start(visit.position, passage.samus, owners.random.number.word())?,
            scope: visit.scope,
        };
        let drawn = owners.random.number.next_draw().word();
        let Some(StationRun {
            population,
            warning_wait,
            ridley,
            warning,
        }) = self.population_turn(start, running, drawn)?
        else {
            return Ok(Enemies::none(room.quake).held_receipt());
        };
        let frame = &population.station;
        owners.resume_random(shared_random::RandomNumber(frame.random));
        let quake = followed_quake(room, frame);
        let overlay = population.overlay;
        let shaft = advanced_shaft(room, overlay, self.content)?;
        self.show_population_colours(&population, warning.as_ref(), owners)?;
        Enemies {
            ridley,
            warning,
            warning_wait,
            shaft,
            shaft_actors: overlay.filter(|_| station.escape_shaft.is_some()),
            ..Enemies::none(quake)
        }
        .receipt(population)
    }

    pub(in crate::production) fn doors(
        &self,
        population: PopulationFrame,
        owners: &mut OwnerInputs,
    ) -> Result<PopulationReceipt<Enemies, Deferred>, Fault> {
        owners.resume_random(shared_random::RandomNumber(population.station.random));
        let quake = followed_quake(self.state, &population.station);
        self.show_population_colours(&population, None, owners)?;
        Enemies::none(quake).receipt(population)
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

impl Population<'_> {
    fn turn_inputs(&self, running: Running, drawn: u16) -> Result<TurnInputs<'_, Tile>, Fault> {
        let room = self.state;
        let content = self.content;
        Ok(TurnInputs {
            head: HeadInputs {
                fight: actors::bosses::ridley::flight::Fight {
                    samus_energy: room.health.energy.whole.get(),
                    hits_taken: 0,
                },
                passage: running.passage(self.timing).ridley,
                finished: actors::population::inputs::GameFrames(self.clock.finished_frames),
                picture: actors::bosses::ridley::fight::picture::FightPictureInputs::LEFT_UNHURT,
            },
            ridley_content: &content.ridley,
            door_program: &content.door_program,
            vent_content: &content.vent_content,
            overlay_program: &content.overlay_program,
            owners: content.ceres_colours.owners,
            warning: None,
            lights: room.shaft_lights(self.clock, content)?,
            camera: room.vent_camera(),
            contact: running.contact,
            view: room
                .station
                .escape_shaft
                .as_ref()
                .map(|shaft| shaft.rotation.view),
            drawn,
            rules: self.rules.ceres,
        })
    }
}

const fn followed_quake(room: &super::State, frame: &ActorsFrame) -> effects::quake::State {
    let mut quake = room.quake;
    if let Some(under_way) = frame.shake {
        effects::quake::follow_order(&mut quake, ceres_doors::order(under_way.start));
    }
    quake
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
