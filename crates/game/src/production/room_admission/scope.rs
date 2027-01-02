use crate::content::encounter::Sources;
use crate::production::{
    AdmissionFault, Bus, Content, Context, FrameInput, Production, ProductionFault,
    ProjectileContent, RoomAdmission, RoomSnapshot, SceneContent, SceneFrame, Unsupported,
    contacts, played, power, room_admission, systems,
};
use crate::{ModeState, State, VideoState};
use flow::modes::OpeningMusicState;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::production) struct Carried {
    pub movement: Option<player::movement::Samus>,
    pub appearance: Option<player::appearance::Appearance>,
    pub camera: Option<camera::Camera>,
    pub audio: Option<Box<sound::State>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::production) struct RoomState<Room, Systems, Shots> {
    pub snapshot: Room,
    pub carried: Systems,
    pub shots: Option<Shots>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Played {
    pub before: systems::EarlierTurns,
    pub snapshot: Box<RoomSnapshot>,
    pub carried: Carried,
    pub admission: Arc<RoomAdmission>,
    pub armed: Option<Armed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Armed {
    pub shots: Box<projectiles::State>,
    pub beam: Arc<contacts::Beam>,
}

impl Armed {
    pub(in crate::production) fn commit(&mut self, shots: projectiles::State) {
        let _ = std::mem::replace(self.shots.as_mut(), shots);
    }

    fn admit(
        pool: Option<Box<projectiles::State>>,
        inputs: &mut Context,
    ) -> Result<Option<Self>, AdmissionFault> {
        match (pool, inputs.content.projectiles.take()) {
            (None, None) => Ok(None),
            (Some(shots), Some(ProjectileContent::Ordinary(power))) => {
                power
                    .validate_state(&shots)
                    .map_err(AdmissionFault::Weapons)?;
                Ok(Some(Self {
                    shots,
                    beam: Arc::new(contacts::Beam {
                        power,
                        rules: inputs.rules.projectiles,
                    }),
                }))
            }
            _ => Err(AdmissionFault::WrongScope),
        }
    }
}

impl RoomState<Box<RoomSnapshot>, Carried, Box<projectiles::State>> {
    pub(in crate::production) fn decode(
        bytes: &canonical::CheckpointBytes,
    ) -> Result<Self, canonical::DecodeError> {
        canonical::from_bytes(bytes)
    }

    pub(in crate::production) fn new(
        snapshot: RoomSnapshot,
        shots: Option<Box<projectiles::State>>,
    ) -> Self {
        Self {
            snapshot: Box::new(snapshot),
            shots,
            carried: Carried::default(),
        }
    }

    pub(in crate::production) fn from_scene(
        world: State<OpeningMusicState>,
    ) -> Result<Self, AdmissionFault> {
        let State {
            mode: Some(ModeState::Played(room)),
            video: Some(VideoState::Room(video)),
            frame_clock: Some(clock),
            progress: Some(progress),
            cartridge,
            projectiles: shots,
            audio,
            movement,
            appearance,
            camera,
            figure: _,
        } = world
        else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok(Self {
            snapshot: Box::new(RoomSnapshot {
                room: *room,
                video,
                clock,
                progress,
                cartridge,
            }),
            shots,
            carried: Carried {
                movement,
                appearance,
                camera,
                audio,
            },
        })
    }

    pub(in crate::production) fn admit(
        self,
        inputs: &mut Context,
        before: systems::EarlierTurns,
    ) -> Result<systems::Admitted, AdmissionFault> {
        let (Some(SceneContent::Played(content)), Some(rules)) =
            (inputs.content.scene.take(), inputs.rules.played.take())
        else {
            return Err(AdmissionFault::WrongScope);
        };
        let sources = Sources {
            content: &content,
            rules: &rules,
        };
        room_admission::validate(&self.snapshot.room, &self.snapshot.video, &content, &rules)?;
        contacts::validate(
            &self.snapshot.room,
            sources,
            inputs.rules.door_contacts.as_ref(),
            self.shots.as_deref(),
        )?;
        if before.selection != systems::scene_selection()
            && (self.shots.is_some() || inputs.content.projectiles.is_some())
        {
            return Err(AdmissionFault::WrongScope);
        }
        let armed = Armed::admit(self.shots, inputs)?;
        Ok(systems::Admitted::Played(Box::new(Played {
            before,
            snapshot: self.snapshot,
            carried: self.carried,
            admission: Arc::new(RoomAdmission {
                content,
                rules: Box::new(rules),
                identity: inputs.identity,
            }),
            armed,
        })))
    }
}

impl Played {
    pub(in crate::production) fn save(
        &self,
    ) -> Result<canonical::CheckpointBytes, canonical::EncodeError> {
        if self.before.selection == systems::scene_selection() {
            canonical::try_to_bytes(&RoomState {
                snapshot: &self.snapshot,
                carried: &self.carried,
                shots: self.armed.as_ref().map(|armed| &armed.shots),
            })
        } else {
            let world = State {
                mode: Some(ModeState::Played(Box::new(self.snapshot.room.clone()))),
                video: Some(VideoState::Room(self.snapshot.video.clone())),
                figure: self.before.figure,
                ..self.leaving()
            };
            crate::exact::checkpoint::save_world(&world)
        }
    }

    pub(super) fn install_look(&mut self, station: RoomAdmission) {
        self.admission = Arc::new(station);
    }

    pub(in crate::production) fn advance(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        if self.armed.is_some()
            && (!matches!(input.scene, Some(SceneFrame::DoorContacts(_)))
                || input.projectiles.is_some())
        {
            return Err(ProductionFault::Unsupported(Unsupported::Power(
                power::Refusal::UnsupportedVisit,
            )));
        }
        let bus = self.before.advance(
            (&mut self.carried, Some(&mut self.snapshot.progress)),
            inputs,
            input,
        )?;
        let turn = input.required_scene()?;
        let sources = self.admission.sources();
        let scene = match (&mut self.armed, turn) {
            (Some(armed), SceneFrame::DoorContacts(cut)) => {
                contacts::advance(&mut self.snapshot, armed, sources, *cut)
            }
            (None, frame) => {
                room_admission::PlayedWorld::from(&mut *self.snapshot).advance(sources, frame)
            }
            _ => Err(ProductionFault::WrongScope),
        }?;
        Ok(Bus {
            scene: Some(scene),
            ..bus
        })
    }
}

impl Content {
    fn install_room(&mut self, scope: &Played) {
        self.scene = Some(SceneContent::Played(scope.admission.content.clone()));
        self.projectiles = scope
            .armed
            .as_ref()
            .map(|armed| ProjectileContent::Ordinary(armed.beam.power.clone()));
    }
}

impl Context {
    fn install_room(&mut self, scope: &Played) {
        self.content.install_room(scope);
        let _ = self.rules.played.insert(scope.admission.rules().clone());
    }
}

impl Production {
    pub(in crate::production) fn room_scope(&self) -> Option<&Played> {
        let systems::Admitted::Played(scope) = &self.admitted else {
            return None;
        };
        Some(scope)
    }

    pub(in crate::production) fn full_context(&self) -> Box<Context> {
        let mut context = self.context.clone();
        if let Some(scope) = self.projectile_scope() {
            context.content.install_projectiles(scope);
        }
        if let Some(scope) = self.scene_scope() {
            context.content.install_scene(scope);
        }
        if let Some(scope) = self.escape_scope() {
            context.content.install_escape(scope);
        }
        if let Some(scope) = self.room_scope() {
            context.install_room(scope);
        }
        if let Some(opening) = self.opening() {
            let _ = context
                .content
                .scene
                .insert(SceneContent::FrontEnd(Box::new((*opening.content).clone())));
            let _ = context.rules.front_end.insert(opening.rules.screens);
        }
        context
    }

    #[must_use]
    pub fn checkpoint_content(&self) -> Content {
        let mut content = self.context.content.clone();
        if let Some(scope) = self.projectile_scope() {
            content.install_projectiles(scope);
        }
        if let Some(scope) = self.scene_scope() {
            content.install_scene(scope);
        }
        if let Some(scope) = self.escape_scope() {
            content.install_escape(scope);
        }
        if let Some(scope) = self.room_scope() {
            content.install_room(scope);
        }
        if let Some(opening) = self.opening() {
            let _ = content
                .scene
                .insert(SceneContent::FrontEnd(Box::new((*opening.content).clone())));
        }
        content
    }

    #[must_use]
    pub fn room_snapshot(&self) -> Option<&RoomSnapshot> {
        Some(&self.room_scope()?.snapshot)
    }

    #[must_use]
    pub fn played_content(&self) -> Option<&played::Content> {
        if let Some(scope) = self.room_scope() {
            return Some(scope.admission.content());
        }
        self.context.content.scene.as_ref()?.played()
    }
}

impl Carried {
    pub(in crate::production) fn replace_from(&mut self, world: &mut State<OpeningMusicState>) {
        *self = Self {
            movement: world.movement,
            appearance: world.appearance,
            camera: world.camera,
            audio: world.audio.take(),
        };
    }
}
