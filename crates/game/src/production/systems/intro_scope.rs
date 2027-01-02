use super::{
    AdmissionFault, Admitted, Bus, Content, FrameInput, FrameWork, ProductionFault, Rules,
    SceneContent, SceneFrame, SceneOutputs, Selection, System, Unsupported, discovery, flashback,
    front_end, intro, intro_rooms, played,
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
    fn bind(
        world: &mut State<OpeningMusicState>,
        inputs: &mut Content,
        rules: &Rules,
    ) -> Result<Self, AdmissionFault> {
        let Some(ModeState::Intro(intro)) = world.mode.take() else {
            return Err(AdmissionFault::WrongScope);
        };
        let content = inputs
            .scene
            .take()
            .ok_or(AdmissionFault::MissingSystemContent(System::Scene))?;
        Self::pair(intro, content, world, inputs, rules)
    }

    fn pair(
        intro: IntroState<OpeningMusicState>,
        content: SceneContent,
        world: &mut State<OpeningMusicState>,
        inputs: &mut Content,
        rules: &Rules,
    ) -> Result<Self, AdmissionFault> {
        match (intro, content) {
            (IntroState::Rooms(state), SceneContent::IntroRooms(rooms)) => {
                Room::bind(state, rooms, world, inputs)
                    .map(Box::new)
                    .map(Self::Rooms)
            }
            (IntroState::Playback(phase), SceneContent::Playback(pad)) => {
                if pad.can_accept_phase(phase) {
                    Ok(Self::Playback(phase, Arc::new(pad)))
                } else {
                    Err(AdmissionFault::Playback)
                }
            }
            (IntroState::Flashback(state), SceneContent::Flashback(art))
                if art.scene.can_accept_brain()
                    && scenes::flashback::can_admit(&state, &art.scene) =>
            {
                Ok(Self::Flashback {
                    state,
                    art: Arc::from(art),
                    rules: rules.flashback,
                })
            }
            (IntroState::Discovery(state), SceneContent::Discovery(art))
                if art.can_accept_state(&state) =>
            {
                Ok(Self::Discovery(state, Arc::from(art)))
            }
            (IntroState::Script(state), SceneContent::Intro(content, bank)) => {
                state
                    .validate(&bank)
                    .map_err(|_| AdmissionFault::WrongScope)?;
                Ok(Self::Script {
                    state,
                    content: Arc::from(content),
                    bank: Arc::from(bank),
                    rules: rules.intro,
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

    fn state(&self) -> IntroState<OpeningMusicState> {
        match self {
            Self::Rooms(room) => IntroState::Rooms(room.state.clone()),
            Self::Playback(phase, _) => IntroState::Playback(*phase),
            Self::Flashback { state, .. } => IntroState::Flashback(state.clone()),
            Self::Discovery(state, _) => IntroState::Discovery(state.clone()),
            Self::Script { state, .. } => IntroState::Script(state.clone()),
        }
    }
}

impl Content {
    pub(in crate::production) fn install_intro(&mut self, scope: &Scope) {
        self.scene = Some(match &scope.scene {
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
        let scene = Scene::bind(&mut world, &mut inputs.content, &inputs.rules)?;
        Ok(Admitted::Intro(Box::new(Self {
            scene,
            other: world.into(),
            selection,
        })))
    }

    pub(in crate::production) fn checkpoint(&self) -> State<OpeningMusicState> {
        let state = State::from(self.other.clone());
        let mode = Some(ModeState::Intro(self.scene.state()));
        match &self.scene {
            Scene::Rooms(room) => State {
                mode,
                movement: Some(room.samus.movement),
                figure: Some(room.samus.figure),
                appearance: Some(room.samus.appearance),
                projectiles: Some(room.shots.clone()),
                ..state
            },
            _ => State { mode, ..state },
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
        Ok(Bus {
            scene: Some(self.scene.advance(cut, &inputs.rules)?),
            ..bus
        })
    }

    fn before_scene(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        if super::scene_with_progress(self.selection) {
            return super::scene_progress(
                self.selection,
                &mut self.other.progress,
                &inputs.rules,
                input,
            );
        }
        let mut systems = self.selection;
        systems.remove(System::Scene);
        let mut world = State::from(self.other.clone());
        let bus = FrameWork::systems(&mut world, &inputs.content, &inputs.rules)
            .advance(systems, input)?;
        self.other = world.into();
        Ok(bus)
    }

    pub(in crate::production) const fn appearance(
        &self,
    ) -> Option<&player::appearance::Appearance> {
        match &self.scene {
            Scene::Rooms(room) => Some(&room.samus.appearance),
            _ => self.other.carried.appearance.as_ref(),
        }
    }
}

impl Production {
    pub(in crate::production) fn intro_scope(&self) -> Option<&Scope> {
        let Admitted::Intro(scope) = &self.admitted else {
            return None;
        };
        Some(scope)
    }

    #[must_use]
    pub fn intro_script(&self) -> Option<&intro::Playback<OpeningMusicState>> {
        let Scene::Script { state, .. } = &self.intro_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn intro_content(&self) -> Option<&scenes::intro::IntroContent> {
        let Scene::Script { content, .. } = &self.intro_scope()?.scene else {
            return None;
        };
        Some(content)
    }

    #[must_use]
    pub fn intro_rooms(&self) -> Option<&intro_rooms::Scoped> {
        let Scene::Rooms(room) = &self.intro_scope()?.scene else {
            return None;
        };
        Some(&room.state)
    }

    #[must_use]
    pub fn flashback(&self) -> Option<&scenes::flashback::EncounterState> {
        let Scene::Flashback { state, .. } = &self.intro_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn discovery(&self) -> Option<&scenes::discovery::state::DiscoveryState> {
        let Scene::Discovery(state, _) = &self.intro_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn discovery_content(&self) -> Option<&discovery::Discovery> {
        let Scene::Discovery(_, art) = &self.intro_scope()?.scene else {
            return None;
        };
        Some(art)
    }

    #[must_use]
    pub fn playback_phase(&self) -> Option<scenes::playback::ScenePhase> {
        let Scene::Playback(phase, _) = &self.intro_scope()?.scene else {
            return None;
        };
        Some(*phase)
    }
}

impl Scope {
    pub(in crate::production) fn movement(&self) -> Option<&player::movement::Samus> {
        match &self.scene {
            Scene::Rooms(room) => Some(&room.samus.movement),
            _ => self.other.carried.movement.as_ref(),
        }
    }

    pub(in crate::production) fn projectiles(&self) -> Option<&projectiles::State> {
        match &self.scene {
            Scene::Rooms(room) => Some(&room.shots),
            _ => self.other.shots.as_deref(),
        }
    }

    pub(in crate::production) fn figure(&self) -> Option<player::appearance::Figure> {
        match &self.scene {
            Scene::Rooms(room) => Some(room.samus.figure),
            _ => self.other.figure,
        }
    }
}
