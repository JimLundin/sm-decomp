use flow::modes::OpeningMusicState;
pub mod contacts;
pub(super) mod encounter;
pub(super) mod escape_scope;
pub(super) mod intro_timing;
pub mod power;
pub(super) mod projectile_scope;
pub(super) mod scene_scope;
pub(crate) mod shaft_picture;
use super::escape_departure;
use super::played::front_end;
use super::played::{departure, landing_site};
use super::{blackout, flight_admission, played};
use session::progress::Progress;
pub(crate) mod zebes;

use super::played::{discovery, flashback, intro, intro_rooms};
use crate::{IntroState, ModeState, State};
pub use flow::System;
use player::appearance;
use player::movement::MovementRules;

use super::{AdmissionFault, AppearanceContent, ProductionFault, Unsupported, animation, movement};

pub type Selection = types::Set<System>;

pub(super) fn intro_press(
    pressed: &types::Set<types::ControllerButton>,
) -> scenes::intro::AdvancePress {
    if pressed.is_empty() {
        scenes::intro::AdvancePress::None
    } else {
        scenes::intro::AdvancePress::Any
    }
}

pub(super) fn scene_selection() -> Selection {
    types::set_of([System::Scene])
}

pub(super) fn check_scope(actual: Selection, expected: Selection) -> Result<(), AdmissionFault> {
    if actual == expected {
        Ok(())
    } else {
        Err(AdmissionFault::WrongScope)
    }
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub movement: Option<Box<super::MovementContent>>,
    pub appearance: Option<Box<AppearanceContent>>,
    pub audio: Option<Box<super::audio::Content>>,
    pub projectiles: Option<ProjectileContent>,
    pub scene: Option<SceneContent>,
    pub authored: crate::content::authored::SelectedRoom,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
    pub camera: camera::Rules,
    pub progress: session::progress::Rules,
    pub projectiles: projectiles::Rules,
    pub door_contacts: Option<contacts::Policy>,
    pub flashback: flashback::Rules,
    pub intro: scenes::intro::Rules,
    pub departure: departure::Rules,
    pub zebes: departure::CinematicRules,
    pub played: Option<played::Rules>,
    pub front_end: Option<front_end::Rules>,
    pub ceres_flight: Option<flight_admission::Rules>,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            movement: MovementRules::default(),
            appearance: appearance::AppearanceRules::VANILLA,
            camera: camera::Rules::REFERENCE,
            progress: session::progress::Rules::default(),
            projectiles: projectiles::Rules::REFERENCE,
            door_contacts: None,
            flashback: flashback::Rules::REFERENCE,
            intro: scenes::intro::Rules::REFERENCE,
            departure: departure::Rules::REFERENCE,
            zebes: departure::Rules::REFERENCE.flight(),
            played: None,
            front_end: None,
            ceres_flight: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ObservedAppearance<'a> {
    pub frame: &'a player::appearance::AppearanceFrame,
    pub waiting: sound::SoundsWaiting,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput<'a> {
    pub movement_audio: MovementAudioWork<'a>,
    pub appearance: Option<ObservedAppearance<'a>>,
    pub camera: Option<camera::Frame<'a>>,
    pub progress: Option<&'a [session::progress::Report]>,
    pub projectiles: Option<ProjectileFrame<'a>>,
    pub scene: Option<SceneFrame<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub enum MovementAudioWork<'a> {
    Separate {
        movement: Option<MovementFrame<'a>>,
        audio: Option<AudioFrame<'a>>,
    },
    Touchdown(super::movement_touchdown::Input<'a>),
}

impl Default for MovementAudioWork<'_> {
    fn default() -> Self {
        Self::Separate {
            movement: None,
            audio: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MovementFrame<'a> {
    pub inputs: super::MovementInputs,
    pub world: &'a super::world::MovementWorld,
}

#[derive(Clone, Copy, Debug)]
pub struct AudioFrame<'a> {
    pub work: &'a [sound::EffectWork],
    pub cadence: sound::frame::FrameCadence,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub enum SceneContent {
    IntroRooms(Box<intro_rooms::Content>),
    Playback(super::playback::Content),
    Flashback(Box<data::assets::flashback::Scene>),
    Discovery(Box<discovery::Discovery>),
    Intro(Box<scenes::intro::IntroContent>, Box<sound::MusicBank>),
    Escape(Box<escape_departure::Content>),
    Departure(Box<departure::Content>),
    Zebes(Box<data::assets::zebes::Zebes>),
    LandingSite(Box<data::assets::landing_site::Graphics>),
    Played(Box<played::Content>),
    FrontEnd(Box<front_end::CheckpointContent>),
    Blackout(Box<blackout::Content>),
    CeresFlight(Box<flight_admission::CheckpointContent>),
}

impl SceneContent {
    #[must_use]
    pub fn played(&self) -> Option<&played::Content> {
        let Self::Played(content) = self else {
            return None;
        };
        Some(content)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum SceneFrame<'a> {
    IntroRooms(intro_rooms::Opportunity),
    Playback(super::playback::Cut),
    Flashback(flashback::Cut<'a>),
    Discovery(discovery::Frame),
    Intro(intro::ScriptCut),
    Departure(&'a departure::Input),
    Zebes(played::zebes::Cut),
    LandingSite(landing_site::Work),
    Played(super::RoomCut<'a>),
    DoorContacts(&'a contacts::Cut<'a>),
    Station {
        pad: player::controls::ControllerSample,
        passing: &'a played::passage::Passing,
    },
    RidleyFlyby(&'a played::passage::Passing),
    FrontEnd(front_end::Cut),
    Blackout(blackout::Cut),
    CeresFlight(flight_admission::Cut),
    SavedArrival(super::saved_arrival::FirstCut<'a>),
}

impl<'a> From<SceneFrame<'a>> for super::FrameInput<'a> {
    fn from(frame: SceneFrame<'a>) -> Self {
        Self {
            scene: Some(frame),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneOutputs {
    IntroRooms(Option<Box<intro_rooms::FirstTurn>>),
    Playback(super::playback::CutReport),
    Flashback(Box<flashback::Publication>),
    Discovery(Box<discovery::Publication>),
    Intro(Option<Box<scenes::intro::IntroReport>>),
    Escape(escape_departure::Output),
    Played(Box<super::RoomOutput>),
    DoorContacts(Box<contacts::Output>),
    RidleyFlyby(Box<played::station::FlybyOutput>),
    FrontEnd(Box<front_end::FrameReport>),
    SavedArrival(Box<super::saved_arrival::Started>),
    Blackout(Box<blackout::Output>),
    CeresFlight(Box<played::flight::Report>),
}

impl SceneOutputs {
    #[must_use]
    pub fn into_played(self) -> Option<Box<super::RoomOutput>> {
        let Self::Played(output) = self else {
            return None;
        };
        Some(output)
    }
}

impl super::Bus {
    #[must_use]
    pub const fn escape(&self) -> Option<&escape_departure::Output> {
        let Some(SceneOutputs::Escape(output)) = &self.scene else {
            return None;
        };
        Some(output)
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub enum ProjectileContent {
    Ordinary(Box<crate::weapons_projectiles_bridge::PowerContent>),
    IntroMissiles(Box<super::played::intro_missiles::Content>),
}

#[derive(Clone, Copy, Debug)]
pub enum ProjectileFrame<'a> {
    Power(&'a power::Input),
    Ordinary {
        shot: super::weapons::Opportunity<'a>,
        drawing: Option<super::weapons::FlyingDraw<'a>>,
    },
    IntroMissiles(super::intro_missile_scope::Input<'a>),
}

impl<'a> From<super::intro_missile_scope::Input<'a>> for super::FrameInput<'a> {
    fn from(input: super::intro_missile_scope::Input<'a>) -> Self {
        ProjectileFrame::IntroMissiles(input).into()
    }
}

impl<'a> From<super::weapons::Opportunity<'a>> for super::FrameInput<'a> {
    fn from(shot: super::weapons::Opportunity<'a>) -> Self {
        ProjectileFrame::Ordinary {
            shot,
            drawing: None,
        }
        .into()
    }
}

impl<'a> From<ProjectileFrame<'a>> for super::FrameInput<'a> {
    fn from(frame: ProjectileFrame<'a>) -> Self {
        Self {
            projectiles: Some(frame),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectileOutputs {
    Power(Box<power::Output>),
    Contact(super::weapons::WeaponsOutputs),
    Drawing(Box<super::weapons::ShotDrawingOutputs>),
    IntroMissiles(Box<super::intro_missile_scope::Output>),
}

impl<'a> From<MovementFrame<'a>> for super::FrameInput<'a> {
    fn from(frame: MovementFrame<'a>) -> Self {
        Self {
            movement_audio: MovementAudioWork::Separate {
                movement: Some(frame),
                audio: None,
            },
            ..Self::default()
        }
    }
}

impl<'a> From<AudioFrame<'a>> for super::FrameInput<'a> {
    fn from(frame: AudioFrame<'a>) -> Self {
        Self {
            movement_audio: MovementAudioWork::Separate {
                movement: None,
                audio: Some(frame),
            },
            ..Self::default()
        }
    }
}

impl<'a> From<&'a [session::progress::Report]> for super::FrameInput<'a> {
    fn from(reports: &'a [session::progress::Report]) -> Self {
        Self {
            progress: Some(reports),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bus {
    pub outgoing: Option<super::Production>,
    pub movement: Option<player::movement::Outcome>,
    pub touchdown: Option<super::movement_touchdown::Publications>,
    pub appearance: Option<player::appearance::FrameOutputs>,
    pub progress: Option<session::progress::Asked>,
    pub audio: Option<sound::frame::AudioFrameReport>,
    pub projectiles: Option<ProjectileOutputs>,
    pub scene: Option<SceneOutputs>,
}

fn require<S, C>(
    system: System,
    state: Option<S>,
    content: Option<C>,
) -> Result<(), AdmissionFault> {
    let _ = state.ok_or(AdmissionFault::MissingSystemState(system))?;
    let _ = content.ok_or(AdmissionFault::MissingSystemContent(system))?;
    Ok(())
}

pub(super) fn validate(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    if selection.is_empty() {
        Err(AdmissionFault::EmptySelection)
    } else {
        validate_selected(world, selection, content)
    }
}

fn validate_selected(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    for system in selection.members() {
        match system {
            System::Movement => require(system, world.movement.as_ref(), content.movement.as_ref()),
            System::Appearance => require(
                system,
                world.appearance.as_ref(),
                content.appearance.as_ref(),
            ),
            System::Camera => require(system, world.camera.as_ref(), Some(())),
            System::Progress => require(system, world.progress.as_ref(), Some(())),
            System::Audio => require(system, world.audio.as_ref(), content.audio.as_ref()),
            System::Projectiles => require(
                system,
                world.projectiles.as_ref(),
                content.projectiles.as_ref(),
            ),
            System::Scene => require(system, world.mode.as_ref(), content.scene.as_ref()),
        }?;
    }
    validate_movement(world, selection, content)?;
    validate_audio(world, selection, content)?;
    if selection.contains(System::Scene) && selection.contains(System::Projectiles) {
        return Err(AdmissionFault::WrongScope);
    }
    if has_intro_room(selection, world.mode.as_ref())
        && (selection.contains(System::Movement) || selection.contains(System::Appearance))
    {
        return Err(AdmissionFault::WrongScope);
    }
    validate_figure(world, selection)
}

fn validate_movement(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    match content
        .movement
        .as_deref()
        .zip(world.movement)
        .filter(|_| selection.contains(System::Movement))
    {
        Some((movement, samus)) => {
            movement.validate()?;
            let _ = movement
                .pose(samus.pose)
                .ok_or(AdmissionFault::MissingPose(samus.pose))?;
            Ok(())
        }
        None => Ok(()),
    }
}

fn validate_audio(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    match content
        .audio
        .as_deref()
        .zip(world.audio.as_deref())
        .filter(|_| selection.contains(System::Audio))
    {
        Some((audio, state)) => super::audio::validate(state, audio),
        None => Ok(()),
    }
}

fn validate_figure(
    world: &State<OpeningMusicState>,
    selection: Selection,
) -> Result<(), AdmissionFault> {
    match world
        .figure
        .filter(|_| !has_intro_room(selection, world.mode.as_ref()))
    {
        Some(figure) => {
            let movement = world
                .movement
                .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
            check_figure(selection, figure.pose, movement.pose)
        }
        None => Ok(()),
    }
}

fn check_figure(
    selection: Selection,
    figure: player::pose::Pose,
    movement: player::pose::Pose,
) -> Result<(), AdmissionFault> {
    if selection.contains(System::Movement) && selection.contains(System::Audio) {
        check_touchdown(figure, movement)
    } else {
        Err(AdmissionFault::WrongScope)
    }
}

fn check_touchdown(
    figure: player::pose::Pose,
    movement: player::pose::Pose,
) -> Result<(), AdmissionFault> {
    if figure == movement {
        Ok(())
    } else {
        Err(AdmissionFault::MovementTouchdownFigure)
    }
}

fn has_intro_room(selection: Selection, mode: Option<&ModeState<OpeningMusicState>>) -> bool {
    selection.contains(System::Scene)
        && matches!(mode, Some(ModeState::Intro(IntroState::Rooms(_))))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::production) struct EarlierTurns {
    pub selection: Selection,
    pub figure: Option<appearance::Figure>,
}

impl EarlierTurns {
    fn earlier(&self) -> Selection {
        let mut selection = self.selection;
        selection.remove(System::Scene);
        selection.remove(System::Projectiles);
        selection
    }

    pub(in crate::production) fn alone() -> Self {
        Self {
            selection: scene_selection(),
            figure: None,
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        owners: (&mut super::scope::Carried, Option<&mut Progress>),
        inputs: &super::Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let selection = self.earlier();
        let (carried, progress) = owners;
        FrameWork {
            carried,
            progress,
            figure: &mut self.figure,
            content: &inputs.content,
            rules: &inputs.rules,
        }
        .advance(selection, input)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Admitted {
    Projectiles(Box<projectile_scope::Scope>),
    Scene(Box<scene_scope::Scope>),
    Escape(Box<escape_scope::Scope>),
    FrontEnd(Box<super::front_end_admission::scope::Opening>),
    Played(Box<super::scope::Played>),
    Appearance(appearance::Appearance),
    Camera(camera::Camera),
    Progress(Box<Progress>),
    Independent(Box<Independent>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Independent {
    pub before: EarlierTurns,
    pub other: scene_scope::Other,
    pub mode: Option<ModeState<OpeningMusicState>>,
}

impl Independent {
    pub(super) fn checkpoint(&self) -> State<OpeningMusicState> {
        State {
            mode: self.mode.clone(),
            figure: self.before.figure,
            ..State::from(self.other.clone())
        }
    }

    fn step(
        &mut self,
        inputs: &super::Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        self.before.advance(
            (&mut self.other.carried, self.other.progress.as_mut()),
            inputs,
            input,
        )
    }
}

fn is_selected_only(selection: Selection, turn: System) -> bool {
    selection == types::set_of([turn]) && FrameWork::selected(selection).turns().eq([turn])
}

impl<'a> FrameInput<'a> {
    const fn require_separate(self) -> Result<(), ProductionFault> {
        match self.movement_audio {
            MovementAudioWork::Separate { .. } => Ok(()),
            MovementAudioWork::Touchdown(_) => Err(ProductionFault::WrongScope),
        }
    }

    pub(super) fn required_scene(self) -> Result<SceneFrame<'a>, ProductionFault> {
        self.scene.ok_or(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene),
        ))
    }
}

impl Admitted {
    pub(super) fn step(
        &mut self,
        context: &super::Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        match self {
            Self::Escape(scope) => scope.step_selected(context, input),
            Self::Projectiles(scope) => scope.step_selected(context, input),
            Self::Scene(scope) => scope.step_selected(context, input),
            Self::FrontEnd(scope) => scope.advance(context, input),
            Self::Played(scope) => scope.advance(context, input),
            Self::Independent(scope) => scope.step(context, input),
            Self::Appearance(state) => {
                let update = FrameWork::advance_appearance(
                    *state,
                    context.content.appearance.as_deref(),
                    &context.rules.appearance,
                    input,
                )?;
                *self = Self::Appearance(update.after);
                Ok(Bus {
                    appearance: Some(update.outputs),
                    ..Bus::default()
                })
            }
            Self::Camera(state) => {
                *self = Self::Camera(FrameWork::advance_camera(
                    *state,
                    &context.rules.camera,
                    input,
                )?);
                Ok(Bus::default())
            }
            Self::Progress(state) => {
                ProgressScope::new(state, &context.rules.progress).advance(input)
            }
        }
    }

    pub(super) fn new(
        world: Box<State<OpeningMusicState>>,
        selection: Selection,
        context: &mut super::Context,
    ) -> Result<Self, AdmissionFault> {
        let before = EarlierTurns {
            selection,
            figure: world.figure,
        };
        if selection.contains(System::Projectiles) {
            return projectile_scope::Scope::admit(*world, before, context);
        }
        if !selection.contains(System::Scene) {
            return Self::from_systems(*world, before);
        }
        match world.mode {
            Some(ModeState::Played(_)) => {
                super::scope::RoomState::from_scene(*world)?.admit(context, before)
            }
            Some(ModeState::FrontEnd(_)) => {
                super::front_end_admission::scope::Snapshot::from_scene(*world)?
                    .admit(context, before)
            }
            Some(ModeState::Intro(_) | ModeState::CeresFlight(_) | ModeState::Blackout(_)) => {
                scene_scope::Scope::admit(*world, selection, context)
            }
            Some(ModeState::Escape(state)) => {
                let rest = State {
                    mode: None,
                    ..*world
                };
                escape_scope::Scope::admit(*state, rest, before, context)
            }
            None => Err(AdmissionFault::MissingSystemState(System::Scene)),
        }
    }

    fn from_systems(
        mut world: State<OpeningMusicState>,
        before: EarlierTurns,
    ) -> Result<Self, AdmissionFault> {
        let selection = before.selection;
        let appearance_only = is_selected_only(selection, System::Appearance);
        let camera_only = is_selected_only(selection, System::Camera);
        if !appearance_only && !camera_only && !is_selected_only(selection, System::Progress) {
            return Ok(Self::Independent(Box::new(Independent {
                mode: world.mode.take(),
                before,
                other: world.into(),
            })));
        }
        let State {
            movement: None,
            figure: None,
            mode: None,
            appearance,
            camera,
            progress,
            projectiles: None,
            audio: None,
            video: None,
            cartridge: None,
            frame_clock: None,
        } = world
        else {
            return Err(AdmissionFault::WrongScope);
        };
        match (appearance, camera, progress) {
            (Some(state), None, None) if appearance_only => Ok(Self::Appearance(state)),
            (None, Some(state), None) if camera_only => Ok(Self::Camera(state)),
            (None, None, Some(state)) if !appearance_only && !camera_only => {
                Ok(Self::Progress(Box::new(state)))
            }
            _ => Err(AdmissionFault::WrongScope),
        }
    }

    pub(super) fn selection(&self) -> Selection {
        match self {
            Self::Escape(scope) => scope.before.selection,
            Self::Projectiles(scope) => scope.before.selection,
            Self::Scene(scope) => scope.before.selection,
            Self::FrontEnd(opening) => opening.before.selection,
            Self::Played(scope) => scope.before.selection,
            Self::Appearance(_) => types::set_of([System::Appearance]),
            Self::Camera(_) => types::set_of([System::Camera]),
            Self::Progress(_) => types::set_of([System::Progress]),
            Self::Independent(scope) => scope.before.selection,
        }
    }

    pub(super) fn save(&self) -> Result<canonical::CheckpointBytes, canonical::EncodeError> {
        match self {
            Self::Escape(scope) => crate::exact::checkpoint::save_world(&scope.checkpoint()),
            Self::Projectiles(scope) => crate::exact::checkpoint::save_world(&scope.checkpoint()),
            Self::Scene(scope) => crate::exact::checkpoint::save_world(&scope.checkpoint()),
            Self::FrontEnd(opening) => opening.save(),
            Self::Played(scope) => scope.save(),
            Self::Appearance(state) => canonical::try_to_bytes(state),
            Self::Camera(state) => canonical::try_to_bytes(state),
            Self::Progress(state) => canonical::try_to_bytes(state),
            Self::Independent(scope) => crate::exact::checkpoint::save_world(&scope.checkpoint()),
        }
    }
}

pub(super) struct ProgressScope<'a> {
    state: &'a mut Progress,
    rules: &'a session::progress::Rules,
}

impl<'a> ProgressScope<'a> {
    pub(super) const fn new(state: &'a mut Progress, rules: &'a session::progress::Rules) -> Self {
        Self { state, rules }
    }

    pub(super) fn advance(self, input: FrameInput<'_>) -> Result<Bus, ProductionFault> {
        input.require_separate()?;
        Ok(Bus {
            progress: Some(self.step(input)?),
            ..Bus::default()
        })
    }

    fn step(self, borrowed: FrameInput<'_>) -> Result<session::progress::Asked, ProductionFault> {
        let Self { state, rules } = self;
        let missing =
            ProductionFault::Unsupported(Unsupported::MissingSystemInput(System::Progress));
        Ok(state.apply(rules, borrowed.progress.ok_or(missing)?))
    }
}

pub(super) struct FrameWork<'a> {
    carried: &'a mut super::scope::Carried,
    progress: Option<&'a mut Progress>,
    figure: &'a mut Option<appearance::Figure>,
    content: &'a Content,
    rules: &'a Rules,
}

const fn intro_motion<'a>(
    intro_input: &intro_rooms::Opportunity,
    movement: &'a super::MovementContent,
    appearance: &'a AppearanceContent,
    rules: &'a Rules,
) -> intro_rooms::Motion<'a> {
    intro_rooms::Motion {
        movement,
        appearance,
        movement_rules: &rules.movement,
        appearance_rules: &rules.appearance,
        items: intro_input.items,
        sounds_waiting: intro_input.sounds_waiting,
        charge: intro_input.charge,
        hurt: intro_input.hurt,
    }
}

impl FrameWork<'_> {
    pub(super) fn camera(
        camera: camera::Camera,
        rules: &camera::Rules,
        &frame: &camera::Frame<'_>,
    ) -> Result<camera::Camera, ProductionFault> {
        let borrowed = FrameInput {
            camera: Some(frame),
            ..FrameInput::default()
        };
        let selected = Self::selected(types::set_of([System::Camera]));
        if selected.systems.camera.is_some() {
            Self::step_camera(camera, rules, borrowed)
        } else {
            Ok(camera)
        }
    }

    pub(super) fn progress(
        state: &mut Progress,
        rules: &session::progress::Rules,
        reports: &[session::progress::Report],
    ) -> Result<session::progress::Asked, ProductionFault> {
        let borrowed = FrameInput {
            progress: Some(reports),
            ..FrameInput::default()
        };
        ProgressScope { state, rules }.step(borrowed)
    }

    pub(super) fn advance(
        mut self,
        selection: Selection,
        borrowed: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        if matches!(borrowed.movement_audio, MovementAudioWork::Touchdown(_))
            == self.figure.is_some()
        {
            self.run_selected(selection, borrowed)
        } else {
            Err(ProductionFault::WrongScope)
        }
    }

    fn selected(selection: Selection) -> flow::SelectedFrame<System> {
        flow::SelectedFrame::from_selection(selection)
    }

    fn run_selected(
        &mut self,
        selection: Selection,
        borrowed: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let mut turns = Self::selected(selection).turns();
        let empty = Bus::default();
        turns.try_fold(empty, |bus, turn| self.step(turn, borrowed, bus))
    }

    fn step(
        &mut self,
        system: System,
        borrowed: FrameInput<'_>,
        bus: Bus,
    ) -> Result<Bus, ProductionFault> {
        match system {
            System::Movement => Ok(Bus {
                movement: Some(self.step_movement(
                    borrowed.movement_audio,
                    ProductionFault::Unsupported(Unsupported::MissingSystemInput(System::Movement)),
                )?),
                ..bus
            }),
            System::Appearance => Ok(Bus {
                appearance: Some(self.step_appearance(borrowed)?),
                ..bus
            }),
            System::Camera => self.camera_bus(borrowed, bus),
            System::Progress => Ok(Bus {
                progress: Some(
                    ProgressScope::new(
                        self.progress.take().ok_or(ProductionFault::WrongScope)?,
                        &self.rules.progress,
                    )
                    .step(borrowed)?,
                ),
                ..bus
            }),
            System::Audio => self.step_audio(
                borrowed.movement_audio,
                bus,
                ProductionFault::Unsupported(Unsupported::MissingSystemInput(System::Audio)),
            ),
            System::Projectiles | System::Scene => Err(ProductionFault::WrongScope),
        }
    }

    fn step_appearance(
        &mut self,
        borrowed: FrameInput<'_>,
    ) -> Result<appearance::FrameOutputs, ProductionFault> {
        let state = self
            .carried
            .appearance
            .as_mut()
            .ok_or(ProductionFault::WrongScope)?;
        let updated = Self::animate(
            *state,
            self.content.appearance.as_deref(),
            &self.rules.appearance,
            borrowed.appearance,
        )?;
        *state = updated.after;
        Ok(updated.outputs)
    }

    pub(super) fn advance_appearance(
        state: appearance::Appearance,
        content: Option<&AppearanceContent>,
        rules: &appearance::AppearanceRules,
        borrowed: FrameInput<'_>,
    ) -> Result<appearance::AppearanceUpdate, ProductionFault> {
        borrowed.require_separate()?;
        Self::animate(state, content, rules, borrowed.appearance)
    }

    fn animate(
        state: appearance::Appearance,
        content: Option<&AppearanceContent>,
        rules: &appearance::AppearanceRules,
        frame: Option<ObservedAppearance<'_>>,
    ) -> Result<appearance::AppearanceUpdate, ProductionFault> {
        let clips = content.ok_or(ProductionFault::WrongScope)?;
        let observed = frame.ok_or(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Appearance),
        ))?;
        let model = appearance::AppearanceModel {
            content: clips.content(),
            rules,
        };
        animation::play(state, &model, observed).map_err(ProductionFault::Appearance)
    }

    fn camera_bus(&mut self, borrowed: FrameInput<'_>, bus: Bus) -> Result<Bus, ProductionFault> {
        let camera = self
            .carried
            .camera
            .as_mut()
            .ok_or(ProductionFault::WrongScope)?;
        *camera = Self::step_camera(*camera, &self.rules.camera, borrowed)?;
        Ok(bus)
    }

    pub(super) fn advance_camera(
        state: camera::Camera,
        rules: &camera::Rules,
        borrowed: FrameInput<'_>,
    ) -> Result<camera::Camera, ProductionFault> {
        borrowed.require_separate()?;
        Self::step_camera(state, rules, borrowed)
    }

    fn step_camera(
        state: camera::Camera,
        rules: &camera::Rules,
        borrowed: FrameInput<'_>,
    ) -> Result<camera::Camera, ProductionFault> {
        let missing = ProductionFault::Unsupported(Unsupported::MissingSystemInput(System::Camera));
        Ok(state.step(rules, &borrowed.camera.ok_or(missing)?))
    }

    fn step_movement(
        &mut self,
        work: MovementAudioWork<'_>,
        missing: ProductionFault,
    ) -> Result<player::movement::Outcome, ProductionFault> {
        let wrong = ProductionFault::WrongScope;
        let state = self.carried.movement.as_mut().ok_or(wrong)?;
        let content = self.content.movement.as_deref().ok_or(wrong)?;
        let frame = match work {
            MovementAudioWork::Separate { movement, .. } => movement.ok_or(missing)?,
            MovementAudioWork::Touchdown(input) => input.movement,
        };
        match self
            .figure
            .as_ref()
            .filter(|figure| frame.inputs.sprite_before_movement != figure.sprite)
        {
            Some(_) => Err(ProductionFault::Unsupported(
                Unsupported::MovementTouchdownCurrent,
            )),
            None => movement::advance_scoped(
                state,
                movement::Scope {
                    content,
                    rules: &self.rules.movement,
                },
                &frame.inputs,
                &frame.world.room(),
            )?
            .map_err(ProductionFault::Movement),
        }
    }

    fn step_audio(
        &mut self,
        work: MovementAudioWork<'_>,
        bus: Bus,
        missing: ProductionFault,
    ) -> Result<Bus, ProductionFault> {
        let wrong = ProductionFault::WrongScope;
        let state = self.carried.audio.as_deref_mut().ok_or(wrong)?;
        let content = self.content.audio.as_deref().ok_or(wrong)?;
        Ok(match work {
            MovementAudioWork::Separate { audio, .. } => {
                let frame = audio.ok_or(missing)?;
                let report = super::audio::play(state, content, frame.work, frame.cadence)?;
                Bus {
                    audio: Some(report),
                    ..bus
                }
            }
            MovementAudioWork::Touchdown(input) => {
                let samus = self.carried.movement.as_ref().ok_or(wrong)?;
                let owners = super::movement_touchdown::Owners {
                    samus,
                    audio: state,
                    content,
                };
                let movement = bus.movement.as_ref().ok_or(wrong)?;
                let touchdown = super::movement_touchdown::publish(owners, movement, input)?;
                let _ = self.figure.insert(touchdown.figure);
                Bus {
                    touchdown: Some(touchdown.publications),
                    ..bus
                }
            }
        })
    }
}

impl super::Production {
    #[cfg(test)]
    pub(super) fn independent(&self) -> Option<&Independent> {
        let Admitted::Independent(scope) = &self.admitted else {
            return None;
        };
        Some(scope)
    }

    #[must_use]
    pub fn has_same_state(&self, other: &Self) -> bool {
        match (&self.admitted, &other.admitted) {
            (Admitted::Escape(left), Admitted::Escape(right)) => {
                left.before == right.before && left.checkpoint() == right.checkpoint()
            }
            (Admitted::Projectiles(left), Admitted::Projectiles(right)) => {
                left.before == right.before && left.checkpoint() == right.checkpoint()
            }
            (Admitted::Scene(left), Admitted::Scene(right)) => {
                left.before == right.before && left.checkpoint() == right.checkpoint()
            }
            (Admitted::FrontEnd(left), Admitted::FrontEnd(right)) => {
                left.before == right.before && left.snapshot == right.snapshot
            }
            (Admitted::Played(left), Admitted::Played(right)) => {
                left.before == right.before
                    && left.snapshot == right.snapshot
                    && left.carried == right.carried
                    && self.projectiles() == other.projectiles()
            }
            _ => self.admitted == other.admitted,
        }
    }

    pub(super) fn restore_state(
        saved: &super::SavedProduction,
        context: &mut super::Context,
    ) -> Result<Admitted, AdmissionFault> {
        if saved.selection != scene_selection() {
            return Self::restore_systems(saved, context);
        }
        if let Some(SceneContent::FrontEnd(opening)) = &context.content.scene {
            return super::front_end_admission::scope::Snapshot::restore(&saved.state, opening)?
                .admit(context, EarlierTurns::alone());
        }
        if matches!(context.content.scene, Some(SceneContent::Played(_))) {
            return super::scope::RoomState::decode(&saved.state)
                .map_err(AdmissionFault::Checkpoint)?
                .admit(context, EarlierTurns::alone());
        }
        Self::restore_systems(saved, context)
    }

    fn restore_systems(
        saved: &super::SavedProduction,
        context: &mut super::Context,
    ) -> Result<Admitted, AdmissionFault> {
        let super::Context { content, .. } = context;
        if is_selected_only(saved.selection, System::Appearance) {
            saved.require_scoped()?;
            let _ = content
                .appearance
                .as_ref()
                .ok_or(AdmissionFault::MissingSystemContent(System::Appearance))?;
            canonical::from_bytes(&saved.state)
                .map(Admitted::Appearance)
                .map_err(AdmissionFault::Checkpoint)
        } else if is_selected_only(saved.selection, System::Camera) {
            saved.require_scoped()?;
            canonical::from_bytes(&saved.state)
                .map(Admitted::Camera)
                .map_err(AdmissionFault::Checkpoint)
        } else if is_selected_only(saved.selection, System::Progress) {
            saved.require_scoped()?;
            canonical::from_bytes(&saved.state)
                .map(Admitted::Progress)
                .map_err(AdmissionFault::Checkpoint)
        } else {
            let seed =
                crate::exact::checkpoint::restore_seed(content, &saved.state, saved.selection)?;
            validate(&seed, saved.selection, content)?;
            Admitted::new(seed, saved.selection, context)
        }
    }

    pub fn admit_scene(
        mode: ModeState<OpeningMusicState>,
        scene: SceneContent,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit_scene_state(
            State {
                mode: Some(mode),
                ..State::default()
            },
            scene,
            rules,
        )
    }

    pub fn admit_scene_state(
        world: State<OpeningMusicState>,
        scene: SceneContent,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit_world(
            world,
            scene_selection(),
            Content {
                scene: Some(scene),
                ..Content::default()
            },
            rules,
        )
    }

    pub fn admit_world(
        world: State<OpeningMusicState>,
        selection: Selection,
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit(Box::new(world), selection, content, rules)
    }

    #[must_use]
    pub fn figure(&self) -> Option<player::appearance::Figure> {
        match &self.admitted {
            Admitted::Scene(scope) => scope.figure(),
            Admitted::Escape(scope) => scope.before.figure,
            Admitted::Projectiles(scope) => scope.before.figure,
            Admitted::FrontEnd(opening) => opening.before.figure,
            Admitted::Played(scope) => scope.before.figure,
            Admitted::Independent(scope) => scope.before.figure,
            Admitted::Appearance(_) | Admitted::Camera(_) | Admitted::Progress(_) => None,
        }
    }

    fn other(&self) -> Option<&scene_scope::Other> {
        match &self.admitted {
            Admitted::Scene(scope) => Some(&scope.other),
            Admitted::Projectiles(scope) => Some(&scope.other),
            Admitted::Independent(scope) => Some(&scope.other),
            Admitted::Escape(_)
            | Admitted::FrontEnd(_)
            | Admitted::Played(_)
            | Admitted::Appearance(_)
            | Admitted::Camera(_)
            | Admitted::Progress(_) => None,
        }
    }

    #[must_use]
    pub fn video_state(&self) -> Option<&crate::VideoState> {
        self.other()?.video.as_ref()
    }

    #[must_use]
    pub fn video(&self) -> Option<&crate::state::video::Video> {
        if let Some(scope) = self.blackout_scope() {
            return Some(&scope.machine.video);
        }
        if let Some(flight) = self.flight_scope() {
            return Some(&flight.video);
        }
        if let Some(scope) = self.escape_scope() {
            return Some(&scope.video);
        }
        if let Some(opening) = self.opening() {
            return Some(&opening.snapshot.video);
        }
        if let Some(scope) = self.room_scope() {
            return Some(&scope.snapshot.video.video);
        }
        self.video_state().map(crate::VideoState::image)
    }

    #[must_use]
    pub fn cartridge(&self) -> Option<&played::front_end::Cartridge> {
        if let Some(scope) = self.escape_scope() {
            return scope.cartridge();
        }
        if let Some(scope) = self.blackout_scope() {
            return Some(&scope.machine.cartridge);
        }
        if let Some(flight) = self.flight_scope() {
            return flight.cartridge.as_deref();
        }
        if let Some(opening) = self.opening() {
            return Some(&opening.snapshot.cartridge);
        }
        if let Some(scope) = self.room_scope() {
            return scope.snapshot.cartridge.as_deref();
        }
        self.other()?.cartridge.as_deref()
    }

    #[must_use]
    pub fn frame_clock(&self) -> Option<played::frame::State> {
        if let Some(scope) = self.escape_scope() {
            return Some(scope.clock);
        }
        if let Some(scope) = self.blackout_scope() {
            return Some(scope.machine.clock);
        }
        if let Some(flight) = self.flight_scope() {
            return Some(flight.clock);
        }
        if let Some(opening) = self.opening() {
            return opening.snapshot.clock;
        }
        if let Some(scope) = self.room_scope() {
            return Some(scope.snapshot.clock);
        }
        self.other()?.clock
    }

    #[must_use]
    pub fn movement(&self) -> Option<&player::movement::Samus> {
        if let Some(scope) = self.escape_scope() {
            return scope.carried.movement.as_ref();
        }
        if let Some(scope) = self.scene_scope() {
            return scope.movement();
        }
        if let Some(opening) = self.opening() {
            return opening.snapshot.carried.movement.as_ref();
        }
        if let Some(scope) = self.room_scope() {
            return scope.carried.movement.as_ref();
        }
        self.other()?.carried.movement.as_ref()
    }

    #[must_use]
    pub fn projectiles(&self) -> Option<&projectiles::State> {
        if let Some(scope) = self.escape_scope() {
            return scope.shots.as_deref();
        }
        if let Some(scope) = self.projectile_scope() {
            return Some(&scope.shots);
        }
        if let Some(scope) = self.scene_scope() {
            return scope.projectiles();
        }
        if let Some(opening) = self.opening() {
            return opening.snapshot.projectiles.as_deref();
        }
        if let Some(scope) = self.room_scope() {
            return scope.armed.as_ref().map(|armed| &*armed.shots);
        }
        self.other()?.shots.as_deref()
    }

    #[must_use]
    pub fn transport(&self) -> Option<&sound::State> {
        if let Some(scope) = self.escape_scope() {
            return scope.carried.audio.as_deref();
        }
        if let Some(opening) = self.opening() {
            return opening.snapshot.carried.audio.as_deref();
        }
        if let Some(scope) = self.room_scope() {
            return scope.carried.audio.as_deref();
        }
        self.other()?.carried.audio.as_deref()
    }

    #[must_use]
    pub const fn appearance(&self) -> Option<&appearance::Appearance> {
        match &self.admitted {
            Admitted::Appearance(state) => Some(state),
            Admitted::Camera(_) | Admitted::Progress(_) => None,
            Admitted::Escape(scope) => scope.carried.appearance.as_ref(),
            Admitted::Projectiles(scope) => scope.other.carried.appearance.as_ref(),
            Admitted::Scene(scope) => scope.appearance(),
            Admitted::FrontEnd(opening) => opening.snapshot.carried.appearance.as_ref(),
            Admitted::Played(scope) => scope.carried.appearance.as_ref(),
            Admitted::Independent(scope) => scope.other.carried.appearance.as_ref(),
        }
    }

    #[must_use]
    pub const fn camera(&self) -> Option<&camera::Camera> {
        match &self.admitted {
            Admitted::Camera(state) => Some(state),
            Admitted::Appearance(_) | Admitted::Progress(_) => None,
            Admitted::Escape(scope) => scope.carried.camera.as_ref(),
            Admitted::Projectiles(scope) => scope.other.carried.camera.as_ref(),
            Admitted::Scene(scope) => scope.other.carried.camera.as_ref(),
            Admitted::FrontEnd(opening) => opening.snapshot.carried.camera.as_ref(),
            Admitted::Played(scope) => scope.carried.camera.as_ref(),
            Admitted::Independent(scope) => scope.other.carried.camera.as_ref(),
        }
    }

    #[must_use]
    pub const fn progress(&self) -> Option<&Progress> {
        match &self.admitted {
            Admitted::Appearance(_) | Admitted::Camera(_) => None,
            Admitted::Progress(state) => Some(state),
            Admitted::Escape(scope) => Some(&scope.progress),
            Admitted::Projectiles(scope) => scope.other.progress.as_ref(),
            Admitted::Scene(scope) => scope.other.progress.as_ref(),
            Admitted::FrontEnd(opening) => opening.snapshot.progress.as_ref(),
            Admitted::Played(scope) => Some(&scope.snapshot.progress),
            Admitted::Independent(scope) => scope.other.progress.as_ref(),
        }
    }
}
