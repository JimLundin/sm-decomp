use super::{
    AdmissionFault, Admitted, Bus, Content, FrameInput, FrameWork, ProductionFault, Rules,
    SceneContent, SceneFrame, SceneOutputs, Selection, System, Unsupported, blackout, discovery,
    flashback, flight_admission, front_end, intro, intro_rooms, played,
};
use crate::production::{
    AppearanceContent, Context, MovementContent, Production, playback, scope::Carried,
};
use crate::{IntroState, ModeState, State, VideoState};
use flow::modes::OpeningMusicState;
use session::progress::Progress;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Scope {
    scene: Scene,
    pub other: Other,
    pub selection: Selection,
    pub turn: super::SceneProgress,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::production) struct Other {
    pub carried: Carried,
    pub figure: Option<player::appearance::Figure>,
    pub progress: Option<Progress>,
    pub shots: Option<Box<projectiles::State>>,
    pub video: Option<VideoState>,
    pub cartridge: Option<Box<front_end::Cartridge>>,
    pub clock: Option<played::frame::State>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Scene {
    Blackout(Box<Blackout>),
    Flight(Box<Flight>),
    Rooms(Box<Room>),
    Playback(scenes::playback::ScenePhase, Arc<playback::Content>),
    Flashback {
        state: Box<scenes::flashback::EncounterState>,
        art: Arc<data::assets::flashback::Scene>,
        rules: flashback::Rules,
    },
    Discovery(
        Box<scenes::discovery::state::DiscoveryState>,
        Arc<discovery::Discovery>,
    ),
    Script {
        state: Box<intro::Playback<OpeningMusicState>>,
        content: Arc<scenes::intro::IntroContent>,
        bank: Arc<sound::MusicBank>,
        rules: scenes::intro::Rules,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Room {
    state: Box<intro_rooms::Scoped>,
    samus: intro_rooms::SamusParts,
    shots: Box<projectiles::State>,
    rooms: Arc<intro_rooms::Content>,
    movement: Arc<MovementContent>,
    appearance: Arc<AppearanceContent>,
}

impl Room {
    fn bind(
        state: Box<intro_rooms::Scoped>,
        rooms: Box<intro_rooms::Content>,
        world: &mut State<OpeningMusicState>,
        inputs: &mut Content,
    ) -> Result<Self, AdmissionFault> {
        let samus = Self::take_samus(world)?;
        let appearance = System::Appearance;
        let shots = world
            .projectiles
            .take()
            .ok_or(AdmissionFault::MissingSystemState(System::Projectiles))?;
        let clips = inputs
            .appearance
            .take()
            .ok_or(AdmissionFault::MissingSystemContent(appearance))?;
        let motion = inputs
            .movement
            .take()
            .ok_or(AdmissionFault::MissingSystemContent(System::Movement))?;
        motion.validate()?;
        Ok(Self {
            state,
            samus,
            shots,
            rooms: Arc::from(rooms),
            movement: Arc::from(motion),
            appearance: Arc::from(clips),
        })
    }

    fn take_samus(
        world: &mut State<OpeningMusicState>,
    ) -> Result<intro_rooms::SamusParts, AdmissionFault> {
        let movement = System::Movement;
        let appearance = System::Appearance;
        Ok(intro_rooms::SamusParts {
            movement: world
                .movement
                .take()
                .ok_or(AdmissionFault::MissingSystemState(movement))?,
            figure: world
                .figure
                .take()
                .ok_or(AdmissionFault::MissingSystemState(movement))?,
            appearance: world
                .appearance
                .take()
                .ok_or(AdmissionFault::MissingSystemState(appearance))?,
        })
    }

    fn advance(
        &mut self,
        cut: intro_rooms::Opportunity,
        rules: &Rules,
    ) -> Result<SceneOutputs, ProductionFault> {
        let advanced = self
            .state
            .advance(
                self.samus,
                cut,
                intro_rooms::RoomMotion {
                    content: &self.rooms,
                    motion: super::intro_motion(&cut, &self.movement, &self.appearance, rules),
                },
            )
            .map_err(Unsupported::IntroRooms)
            .map_err(ProductionFault::Unsupported)?;
        self.samus = advanced.samus;
        Ok(SceneOutputs::IntroRooms(advanced.turn.map(Box::new)))
    }
}

impl Scene {
    fn pair(
        intro: IntroState<OpeningMusicState>,
        assets: SceneContent,
        world: &mut State<OpeningMusicState>,
        inputs: &mut Context,
    ) -> Result<Self, AdmissionFault> {
        match (intro, assets) {
            (IntroState::Rooms(state), SceneContent::IntroRooms(rooms)) => {
                Room::bind(state, rooms, world, &mut inputs.content)
                    .map(Box::new)
                    .map(Self::Rooms)
            }
            (IntroState::Playback(phase), SceneContent::Playback(pad))
                if pad.can_accept_phase(phase) =>
            {
                Ok(Self::Playback(phase, Arc::new(pad)))
            }
            (IntroState::Playback(_), SceneContent::Playback(_)) => Err(AdmissionFault::Playback),
            (IntroState::Flashback(state), SceneContent::Flashback(art))
                if art.scene.can_accept_brain()
                    && scenes::flashback::can_admit(&state, &art.scene) =>
            {
                Ok(Self::Flashback {
                    state,
                    art: Arc::from(art),
                    rules: inputs.rules.flashback,
                })
            }
            (IntroState::Discovery(state), SceneContent::Discovery(art))
                if art.can_accept_state(&state) =>
            {
                Ok(Self::Discovery(state, Arc::from(art)))
            }
            (IntroState::Script(state), SceneContent::Intro(content, bank))
                if state.validate(&bank).is_ok() =>
            {
                Ok(Self::Script {
                    state,
                    content: Arc::from(content),
                    bank: Arc::from(bank),
                    rules: inputs.rules.intro,
                })
            }
            _ => Err(AdmissionFault::WrongScope),
        }
    }

    fn advance(
        &mut self,
        input: SceneFrame<'_>,
        rules: &Rules,
    ) -> Result<SceneOutputs, ProductionFault> {
        match (self, input) {
            (Self::Blackout(scope), SceneFrame::Blackout(cut)) => scope.advance(cut),
            (Self::Flight(flight), SceneFrame::CeresFlight(cut)) => flight.advance(cut),
            (Self::Rooms(room), SceneFrame::IntroRooms(cut)) => room.advance(cut, rules),
            (Self::Playback(phase, pad), SceneFrame::Playback(cut)) => {
                Ok(SceneOutputs::Playback(playback::advance(phase, pad, cut)))
            }
            (
                Self::Flashback {
                    state,
                    art,
                    rules: active,
                },
                SceneFrame::Flashback(cut),
            ) => flashback::advance(state, art, *active, cut)
                .map(Box::new)
                .map(SceneOutputs::Flashback)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Sprites(fault))),
            (Self::Discovery(state, art), SceneFrame::Discovery(cut)) => {
                Ok(SceneOutputs::Discovery(Box::new(art.scoped(state, cut))))
            }
            (
                Self::Script {
                    state,
                    content,
                    bank,
                    rules: active,
                },
                SceneFrame::Intro(cut),
            ) => state
                .advance(
                    intro::Script {
                        content,
                        rules: *active,
                        bank,
                    },
                    cut,
                )
                .map(|report| SceneOutputs::Intro(report.map(Box::new)))
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Intro(fault))),
            _ => Err(ProductionFault::WrongScope),
        }
    }

    fn mode(&self) -> ModeState<OpeningMusicState> {
        match self {
            Self::Blackout(scope) => ModeState::Blackout(scope.state.clone()),
            Self::Flight(flight) => ModeState::CeresFlight(flight.state.clone()),
            Self::Rooms(room) => ModeState::Intro(IntroState::Rooms(room.state.clone())),
            Self::Playback(phase, _) => ModeState::Intro(IntroState::Playback(*phase)),
            Self::Flashback { state, .. } => ModeState::Intro(IntroState::Flashback(state.clone())),
            Self::Discovery(state, _) => ModeState::Intro(IntroState::Discovery(state.clone())),
            Self::Script { state, .. } => ModeState::Intro(IntroState::Script(state.clone())),
        }
    }
}

impl Content {
    pub(in crate::production) fn install_scene(&mut self, scope: &Scope) {
        self.scene = Some(match &scope.scene {
            Scene::Blackout(bound) => SceneContent::Blackout(Box::new((*bound.content).clone())),
            Scene::Flight(flight) => SceneContent::CeresFlight(Box::new((*flight.content).clone())),
            Scene::Rooms(room) => {
                self.movement = Some(Box::new((*room.movement).clone()));
                self.appearance = Some(Box::new((*room.appearance).clone()));
                SceneContent::IntroRooms(Box::new((*room.rooms).clone()))
            }
            Scene::Playback(_, pad) => SceneContent::Playback((**pad).clone()),
            Scene::Flashback { art, .. } => SceneContent::Flashback(Box::new((**art).clone())),
            Scene::Discovery(_, art) => SceneContent::Discovery(Box::new((**art).clone())),
            Scene::Script { content, bank, .. } => {
                SceneContent::Intro(Box::new((**content).clone()), Box::new((**bank).clone()))
            }
        });
    }
}

impl From<State<OpeningMusicState>> for Other {
    fn from(world: State<OpeningMusicState>) -> Self {
        Self {
            carried: Carried {
                movement: world.movement,
                appearance: world.appearance,
                camera: world.camera,
                audio: world.audio,
            },
            figure: world.figure,
            progress: world.progress,
            shots: world.projectiles,
            video: world.video,
            cartridge: world.cartridge,
            clock: world.frame_clock,
        }
    }
}

impl From<Other> for State<OpeningMusicState> {
    fn from(other: Other) -> Self {
        Self {
            mode: None,
            movement: other.carried.movement,
            appearance: other.carried.appearance,
            camera: other.carried.camera,
            audio: other.carried.audio,
            figure: other.figure,
            progress: other.progress,
            projectiles: other.shots,
            video: other.video,
            cartridge: other.cartridge,
            frame_clock: other.clock,
        }
    }
}

impl Scope {
    pub(super) fn admit(
        mut world: State<OpeningMusicState>,
        selection: Selection,
        inputs: &mut Context,
    ) -> Result<Admitted, AdmissionFault> {
        let content = inputs
            .content
            .scene
            .take()
            .ok_or(AdmissionFault::MissingSystemContent(System::Scene))?;
        let scene = match (world.mode.take(), content) {
            (Some(ModeState::Intro(intro)), assets) => {
                Scene::pair(intro, assets, &mut world, inputs)
            }
            (Some(ModeState::Blackout(state)), SceneContent::Blackout(assets)) => {
                Blackout::bind(state, assets, &mut world)
            }
            (Some(ModeState::CeresFlight(state)), SceneContent::CeresFlight(assets))
                if inputs.rules.ceres_flight == Some(assets.rules()) =>
            {
                Flight::bind(state, assets, &mut world)
                    .map(Box::new)
                    .map(Scene::Flight)
            }
            _ => Err(AdmissionFault::WrongScope),
        }?;
        let turn = super::SceneProgress::take(selection, &mut world.progress)?;
        Ok(Admitted::Scene(Box::new(Self {
            scene,
            other: world.into(),
            selection,
            turn,
        })))
    }

    pub(in crate::production) fn checkpoint(&self) -> State<OpeningMusicState> {
        let mut state = State::from(self.other.clone());
        self.turn.restore(&mut state);
        let mode = Some(self.scene.mode());
        match &self.scene {
            Scene::Blackout(scope) => State {
                mode,
                video: Some(Box::new(scope.machine.video.clone()).into()),
                cartridge: Some(Box::new(scope.machine.cartridge.clone())),
                frame_clock: Some(scope.machine.clock),
                ..state
            },
            Scene::Flight(flight) => State {
                mode,
                video: Some(flight.video.clone().into()),
                cartridge: flight.cartridge.clone(),
                frame_clock: Some(flight.clock),
                ..state
            },
            Scene::Rooms(room) => State {
                mode,
                movement: Some(room.samus.movement),
                figure: Some(room.samus.figure),
                appearance: Some(room.samus.appearance),
                projectiles: Some(room.shots.clone()),
                ..state
            },
            Scene::Playback(..)
            | Scene::Flashback { .. }
            | Scene::Discovery(..)
            | Scene::Script { .. } => State { mode, ..state },
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let bus = self.before_scene(inputs, input)?;
        let cut = input.scene.ok_or(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene),
        ))?;
        let scene = self.scene.advance(cut, &inputs.rules)?;
        Ok(Bus {
            scene: Some(scene),
            ..bus
        })
    }

    fn before_scene(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        if super::is_scene_pair(self.selection) {
            return self.turn.advance(&inputs.rules, input);
        }
        let mut systems = self.selection;
        systems.remove(System::Scene);
        let mut world = State::from(std::mem::take(&mut self.other));
        let bus = FrameWork::systems(&mut world, &inputs.content, &inputs.rules)
            .advance(systems, input)?;
        self.other = world.into();
        Ok(bus)
    }

    pub(in crate::production) const fn appearance(
        &self,
    ) -> Option<&player::appearance::Appearance> {
        if let Scene::Rooms(room) = &self.scene {
            return Some(&room.samus.appearance);
        }
        self.other.carried.appearance.as_ref()
    }
}

impl Production {
    pub(in crate::production) fn scene_scope(&self) -> Option<&Scope> {
        let Admitted::Scene(scope) = &self.admitted else {
            return None;
        };
        Some(scope)
    }

    #[must_use]
    pub fn intro_script(&self) -> Option<&intro::Playback<OpeningMusicState>> {
        let Scene::Script { state, .. } = &self.scene_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn intro_content(&self) -> Option<&scenes::intro::IntroContent> {
        let Scene::Script { content, .. } = &self.scene_scope()?.scene else {
            return None;
        };
        Some(content)
    }

    #[must_use]
    pub fn intro_rooms(&self) -> Option<&intro_rooms::Scoped> {
        let Scene::Rooms(room) = &self.scene_scope()?.scene else {
            return None;
        };
        Some(&room.state)
    }

    #[must_use]
    pub fn flashback(&self) -> Option<&scenes::flashback::EncounterState> {
        let Scene::Flashback { state, .. } = &self.scene_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn discovery(&self) -> Option<&scenes::discovery::state::DiscoveryState> {
        let Scene::Discovery(state, _) = &self.scene_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn discovery_content(&self) -> Option<&discovery::Discovery> {
        let Scene::Discovery(_, art) = &self.scene_scope()?.scene else {
            return None;
        };
        Some(art)
    }

    #[must_use]
    pub fn playback_phase(&self) -> Option<scenes::playback::ScenePhase> {
        let Scene::Playback(phase, _) = &self.scene_scope()?.scene else {
            return None;
        };
        Some(*phase)
    }
}

impl Scope {
    pub(in crate::production) fn movement(&self) -> Option<&player::movement::Samus> {
        if let Scene::Rooms(room) = &self.scene {
            return Some(&room.samus.movement);
        }
        self.other.carried.movement.as_ref()
    }

    pub(in crate::production) fn projectiles(&self) -> Option<&projectiles::State> {
        if let Scene::Rooms(room) = &self.scene {
            return Some(&room.shots);
        }
        self.other.shots.as_deref()
    }

    pub(in crate::production) fn figure(&self) -> Option<player::appearance::Figure> {
        if let Scene::Rooms(room) = &self.scene {
            return Some(room.samus.figure);
        }
        self.other.figure
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Flight {
    pub state: Box<flight_admission::Continuation<OpeningMusicState>>,
    pub content: Arc<flight_admission::CheckpointContent>,
    pub video: Box<crate::state::video::Video>,
    pub clock: played::frame::State,
    pub cartridge: Option<Box<front_end::Cartridge>>,
}

impl Flight {
    fn bind(
        state: Box<flight_admission::Continuation<OpeningMusicState>>,
        assets: Box<flight_admission::CheckpointContent>,
        world: &mut State<OpeningMusicState>,
    ) -> Result<Self, AdmissionFault> {
        let clock = world.frame_clock.take().ok_or(AdmissionFault::WrongScope)?;
        let video = world
            .video
            .take()
            .and_then(VideoState::into_platform)
            .ok_or(AdmissionFault::Checkpoint(canonical::DecodeError::Refused))?;
        assets.validate(&state, &video)?;
        Ok(Self {
            state,
            content: Arc::from(assets),
            video,
            clock,
            cartridge: world.cartridge.take(),
        })
    }

    fn advance(&mut self, cut: flight_admission::Cut) -> Result<SceneOutputs, ProductionFault> {
        self.content
            .advance(
                flight_admission::FlightMachine {
                    state: &mut self.state,
                    video: &mut self.video,
                    cartridge: self.cartridge.as_deref_mut(),
                    clock: &mut self.clock,
                },
                cut,
            )
            .map(|report| SceneOutputs::CeresFlight(Box::new(report)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::CeresFlight(fault)))
    }
}

impl Production {
    pub(in crate::production) fn flight_scope(&self) -> Option<&Flight> {
        let Scene::Flight(flight) = &self.scene_scope()?.scene else {
            return None;
        };
        Some(flight)
    }

    #[must_use]
    pub fn flight_content(&self) -> Option<&flight_admission::CheckpointContent> {
        Some(&self.flight_scope()?.content)
    }
}

#[cfg(test)]
impl Production {
    pub(in crate::production) fn flight_video_mut(
        &mut self,
    ) -> Option<&mut crate::state::video::Video> {
        let Admitted::Scene(scope) = &mut self.admitted else {
            return None;
        };
        let Scene::Flight(flight) = &mut scope.scene else {
            return None;
        };
        Some(&mut flight.video)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Blackout {
    pub state: Box<blackout::State>,
    pub content: Arc<blackout::Content>,
    pub machine: blackout::Machine,
}

impl Blackout {
    fn bind(
        state: Box<blackout::State>,
        assets: Box<blackout::Content>,
        world: &mut State<OpeningMusicState>,
    ) -> Result<Scene, AdmissionFault> {
        let (Some(clock), Some(cartridge)) = (world.frame_clock.take(), world.cartridge.take())
        else {
            return Err(AdmissionFault::WrongScope);
        };
        let video = world.video.take().and_then(VideoState::into_platform);
        state
            .validate(
                blackout::MachineView {
                    video: video.as_deref(),
                    cartridge: &cartridge,
                },
                &assets,
            )
            .map_err(AdmissionFault::Blackout)?;
        let machine = blackout::Machine {
            video: *video.ok_or(AdmissionFault::Blackout(blackout::Fault::State))?,
            cartridge: *cartridge,
            clock,
        };
        Ok(Scene::Blackout(Box::new(Self {
            state,
            content: Arc::from(assets),
            machine,
        })))
    }

    fn advance(&mut self, cut: blackout::Cut) -> Result<SceneOutputs, ProductionFault> {
        self.state
            .output(&mut self.machine, &self.content, cut)
            .map(|report| SceneOutputs::Blackout(Box::new(report)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Blackout(fault)))
    }
}

impl Production {
    pub(in crate::production) fn blackout_scope(&self) -> Option<&Blackout> {
        let Scene::Blackout(scope) = &self.scene_scope()?.scene else {
            return None;
        };
        Some(scope)
    }

    #[must_use]
    pub fn blackout_content(&self) -> Option<&blackout::Content> {
        if let Some(scope) = self.blackout_scope() {
            return Some(&scope.content);
        }
        let SceneContent::Blackout(content) = self.content().scene.as_ref()? else {
            return None;
        };
        Some(content)
    }
}
