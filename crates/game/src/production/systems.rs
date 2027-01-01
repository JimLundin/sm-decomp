use flow::modes::OpeningMusicState;
pub mod contacts;
pub(super) mod encounter;
pub(super) mod intro_timing;
pub mod power;
pub(crate) mod shaft_picture;
use self::ProjectileContent::Ordinary;
use super::escape_departure;
use super::played::front_end;
use super::played::{departure, landing_site};
use super::{blackout, flight_admission, played};
use crate::VideoState;
use crate::state::video::Video;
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

impl ProjectileContent {
    fn validate(
        &self,
        state: &projectiles::State,
        mode: Option<&ModeState<OpeningMusicState>>,
    ) -> Result<(), AdmissionFault> {
        match (self, mode) {
            (Self::Ordinary(content), None) => content
                .validate_state(state)
                .map_err(AdmissionFault::Weapons),
            (Self::IntroMissiles(_), Some(ModeState::Intro(IntroState::Missiles(_)))) => Ok(()),
            _ => Err(AdmissionFault::WrongScope),
        }
    }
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
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    if selection.is_empty() {
        Err(AdmissionFault::EmptySelection)
    } else {
        validate_selected(world, selection, content, rules)
    }
}

fn validate_selected(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
    rules: &Rules,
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
    validate_projectiles(world, selection, content)?;
    if selection.contains(System::Scene) {
        validate_scene(world, selection, content, rules)?;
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

fn validate_projectiles(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    match content
        .projectiles
        .as_ref()
        .zip(world.projectiles.as_deref())
        .filter(|_| selection.contains(System::Projectiles))
    {
        Some((projectiles, state)) => projectiles.validate(state, world.mode.as_ref()),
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

fn validate_intro_room(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    if selection.contains(System::Movement) || selection.contains(System::Appearance) {
        Err(AdmissionFault::WrongScope)
    } else {
        require_intro_parts(world, content)
    }
}

fn require_intro_parts(
    world: &State<OpeningMusicState>,
    content: &Content,
) -> Result<(), AdmissionFault> {
    let _ = world
        .movement
        .as_ref()
        .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
    let _ = world
        .figure
        .as_ref()
        .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
    let _ = world
        .appearance
        .as_ref()
        .ok_or(AdmissionFault::MissingSystemState(System::Appearance))?;
    let _ = world
        .projectiles
        .as_ref()
        .ok_or(AdmissionFault::MissingSystemState(System::Projectiles))?;
    let _ = content
        .appearance
        .as_ref()
        .ok_or(AdmissionFault::MissingSystemContent(System::Appearance))?;
    content
        .movement
        .as_deref()
        .ok_or(AdmissionFault::MissingSystemContent(System::Movement))?
        .validate()
}

fn validate_scene(
    world: &State<OpeningMusicState>,
    selection: Selection,
    content: &Content,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    match (&world.mode, &content.scene) {
        (Some(ModeState::Intro(IntroState::Rooms(_))), Some(SceneContent::IntroRooms(_))) => {
            validate_intro_room(world, selection, content)
        }
        (
            &Some(ModeState::Intro(IntroState::Playback(phase))),
            Some(SceneContent::Playback(playback)),
        ) => {
            if playback.can_accept_phase(phase) {
                Ok(())
            } else {
                Err(AdmissionFault::Playback)
            }
        }
        (
            Some(ModeState::Intro(IntroState::Flashback(state))),
            Some(SceneContent::Flashback(art)),
        ) => {
            if art.scene.can_accept_brain() && scenes::flashback::can_admit(state, &art.scene) {
                Ok(())
            } else {
                Err(AdmissionFault::WrongScope)
            }
        }
        (
            Some(ModeState::Intro(IntroState::Discovery(state))),
            Some(SceneContent::Discovery(art)),
        ) => {
            if art.can_accept_state(state) {
                Ok(())
            } else {
                Err(AdmissionFault::WrongScope)
            }
        }
        (
            Some(ModeState::Intro(IntroState::Script(script))),
            Some(SceneContent::Intro(_, bank)),
        ) => script
            .validate(bank)
            .map_err(|_| AdmissionFault::WrongScope),
        (Some(ModeState::Escape(state)), Some(escape)) => {
            validate_escape(state, world, escape, rules)
        }
        (Some(ModeState::Played(state)), Some(SceneContent::Played(played))) => {
            validate_mixed_room(
                world,
                state,
                played,
                Mixed {
                    selection,
                    content,
                    rules,
                },
            )
        }
        (Some(ModeState::FrontEnd(state)), Some(SceneContent::FrontEnd(front_end))) => {
            if selection == scene_selection() {
                Ok(())
            } else {
                validate_front_end(world, state, front_end, rules)
            }
        }
        (Some(ModeState::CeresFlight(state)), Some(SceneContent::CeresFlight(flight))) => {
            if rules.ceres_flight == Some(flight.rules()) && world.frame_clock.is_some() {
                flight.validate(state, world.video.as_ref().and_then(VideoState::platform))
            } else {
                Err(AdmissionFault::WrongScope)
            }
        }
        (Some(ModeState::Blackout(state)), Some(SceneContent::Blackout(blackout))) => {
            validate_blackout(world, state, blackout)
        }
        _ => Err(AdmissionFault::WrongScope),
    }
}

struct Mixed<'a> {
    selection: Selection,
    content: &'a Content,
    rules: &'a Rules,
}

fn validate_mixed_room(
    world: &State<OpeningMusicState>,
    state: &played::State,
    played: &played::Content,
    Mixed {
        selection,
        content,
        rules,
    }: Mixed<'_>,
) -> Result<(), AdmissionFault> {
    if selection == scene_selection() {
        return Ok(());
    }
    let selected = rules.played.as_ref().ok_or(AdmissionFault::WrongScope)?;
    session_scope(world)?;
    let video = world
        .video
        .as_ref()
        .and_then(VideoState::room)
        .ok_or(AdmissionFault::WrongScope)?;
    super::room_admission::validate(state, video, played, selected)?;
    let sources = crate::content::encounter::Sources {
        content: played,
        rules: selected,
    };
    contacts::validate(
        state,
        sources,
        rules.door_contacts.as_ref(),
        world.projectiles.as_deref(),
    )?;
    if world.projectiles.is_some() || content.projectiles.is_some() {
        return Err(AdmissionFault::WrongScope);
    }
    Ok(())
}

fn validate_front_end(
    world: &State<OpeningMusicState>,
    state: &front_end::Continuation<OpeningMusicState>,
    front_end: &front_end::CheckpointContent,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    if world.cartridge.is_some() && state.has_clock(world.frame_clock) {
        state
            .validate(
                world.video.as_ref().and_then(VideoState::platform),
                front_end,
                rules.front_end.ok_or(AdmissionFault::WrongScope)?.power_on,
            )
            .map_err(AdmissionFault::FrontEnd)
    } else {
        Err(AdmissionFault::WrongScope)
    }
}

fn validate_blackout(
    world: &State<OpeningMusicState>,
    state: &blackout::State,
    blackout: &blackout::Content,
) -> Result<(), AdmissionFault> {
    match world.frame_clock {
        Some(_) => state
            .validate(
                blackout::MachineView {
                    video: world.video.as_ref().and_then(VideoState::platform),
                    cartridge: world
                        .cartridge
                        .as_deref()
                        .ok_or(AdmissionFault::WrongScope)?,
                },
                blackout,
            )
            .map_err(AdmissionFault::Blackout),
        None => Err(AdmissionFault::WrongScope),
    }
}

const MISSING: ProductionFault = ProductionFault::WrongScope;

fn advance_video_mode(
    world: &mut crate::State<OpeningMusicState>,
    scene: Option<&SceneContent>,
    rules: &Rules,
    input: SceneFrame<'_>,
) -> Result<SceneOutputs, ProductionFault> {
    match (world.mode.as_mut(), scene, input) {
        (
            Some(ModeState::FrontEnd(front_end)),
            Some(SceneContent::FrontEnd(content)),
            SceneFrame::FrontEnd(cut),
        ) => front_end
            .advance(
                front_end::Machine {
                    video: world
                        .video
                        .as_mut()
                        .and_then(VideoState::platform_mut)
                        .ok_or(MISSING)?,
                    cartridge: world.cartridge.as_deref_mut().ok_or(MISSING)?,
                    clock: world.frame_clock,
                },
                front_end::CheckpointScope {
                    content,
                    rules: &front_end::OpeningRules {
                        screens: rules.front_end.ok_or(MISSING)?,
                        flashback: rules.flashback,
                    },
                },
                cut,
            )
            .map(|clocked| SceneOutputs::FrontEnd(Box::new(world.keep_clock(clocked))))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::FrontEnd(fault))),
        (
            Some(ModeState::CeresFlight(flight)),
            Some(SceneContent::CeresFlight(content)),
            SceneFrame::CeresFlight(cut),
        ) => {
            if rules.ceres_flight == Some(content.rules()) {
                content
                    .advance(
                        super::flight_admission::FlightMachine {
                            state: flight,
                            video: world
                                .video
                                .as_mut()
                                .and_then(VideoState::platform_mut)
                                .ok_or(MISSING)?,
                            cartridge: world.cartridge.as_deref_mut(),
                            clock: world.frame_clock.as_mut().ok_or(MISSING)?,
                        },
                        cut,
                    )
                    .map(|report| SceneOutputs::CeresFlight(Box::new(report)))
                    .map_err(|fault| ProductionFault::Unsupported(Unsupported::CeresFlight(fault)))
            } else {
                Err(ProductionFault::WrongScope)
            }
        }
        (_, Some(SceneContent::Played(content)), frame) => super::room_admission::advance_mixed(
            world,
            content,
            rules.played.as_ref().ok_or(MISSING)?,
            frame,
        ),
        (
            Some(ModeState::Blackout(blackout)),
            Some(SceneContent::Blackout(content)),
            SceneFrame::Blackout(cut),
        ) => blackout
            .output(
                blackout::MachineWork {
                    video: world
                        .video
                        .as_mut()
                        .and_then(VideoState::platform_mut)
                        .ok_or(MISSING)?,
                    cartridge: world.cartridge.as_deref_mut().ok_or(MISSING)?,
                    clock: world.frame_clock.as_mut().ok_or(MISSING)?,
                },
                content,
                cut,
            )
            .map(|out| SceneOutputs::Blackout(Box::new(out))),
        _ => Err(ProductionFault::WrongScope),
    }
}

fn session_scope(world: &State<OpeningMusicState>) -> Result<(), AdmissionFault> {
    let _ = world.progress.as_ref().ok_or(AdmissionFault::WrongScope)?;
    let _ = world
        .frame_clock
        .as_ref()
        .ok_or(AdmissionFault::WrongScope)?;
    Ok(())
}

fn validate_escape(
    state: &escape_departure::State,
    world: &State<OpeningMusicState>,
    content: &SceneContent,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    let video = world.video.as_ref().and_then(VideoState::platform);
    session_scope(world)?;
    let mounted = world.cartridge.as_deref();
    match (state, content) {
        (
            escape_departure::State::Shaft(_) | escape_departure::State::Cinematics(_),
            SceneContent::Escape(scenes),
        ) => {
            let cartridge = mounted.ok_or(AdmissionFault::WrongScope)?;
            state.validate(
                blackout::MachineView { video, cartridge },
                scenes,
                rules.departure,
            )
        }
        (escape_departure::State::Departure(run), SceneContent::Departure(departure)) => run
            .validate(video, departure, rules.departure)
            .map_err(AdmissionFault::Departure),
        (escape_departure::State::Zebes(zebes), SceneContent::Zebes(zebes_content)) => {
            require_image(video)?;
            zebes
                .validate(zebes_content, rules.zebes)
                .map_err(AdmissionFault::Zebes)
        }
        (escape_departure::State::LandingSite(_), SceneContent::LandingSite(_)) => {
            require_image(video)
        }
        _ => Err(AdmissionFault::WrongScope),
    }
}

const fn require_image(video: Option<&Video>) -> Result<(), AdmissionFault> {
    if Video::has_valid_image(video) {
        Ok(())
    } else {
        Err(AdmissionFault::WrongScope)
    }
}

struct EscapeWork<'a> {
    video: Option<&'a mut Video>,
    progress: Option<&'a Progress>,
    cartridge: Option<&'a mut front_end::Cartridge>,
    clock: Option<&'a mut played::frame::State>,
    content: &'a SceneContent,
}

fn advance_escape(
    state: &mut escape_departure::State,
    EscapeWork {
        video,
        progress,
        cartridge,
        clock,
        content,
    }: EscapeWork<'_>,
    rules: &Rules,
    input: SceneFrame<'_>,
) -> Result<escape_departure::Output, ProductionFault> {
    match (state, content, input) {
        (
            active @ (escape_departure::State::Shaft(_) | escape_departure::State::Cinematics(_)),
            SceneContent::Escape(escape_content),
            SceneFrame::Departure(departure_input),
        ) => active.advance(
            blackout::MachineWork {
                video: video.ok_or(MISSING)?,
                cartridge: cartridge.ok_or(MISSING)?,
                clock: clock.ok_or(MISSING)?,
            },
            escape_departure::Scope {
                progress: progress.ok_or(MISSING)?,
                content: escape_content,
                rules: rules.departure,
            },
            departure_input.clone(),
        ),
        (
            escape_departure::State::Departure(run),
            SceneContent::Departure(departure_content),
            SceneFrame::Departure(departure_input),
        ) => run
            .advance(
                played::frame::Screen {
                    video: video.ok_or(MISSING)?,
                    clock: clock.ok_or(MISSING)?,
                },
                played::departure::Scope {
                    progress: progress.ok_or(MISSING)?,
                    content: departure_content,
                    rules: rules.departure,
                },
                departure_input.clone(),
            )
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Departure(fault))),
        (
            escape_departure::State::Zebes(zebes),
            SceneContent::Zebes(zebes_content),
            SceneFrame::Zebes(cut),
        ) => zebes
            .advance(
                played::frame::Screen {
                    video: video.ok_or(MISSING)?,
                    clock: clock.ok_or(MISSING)?,
                },
                zebes_content,
                played::zebes::Frame {
                    rules: rules.zebes,
                    cut,
                    capacity: progress.ok_or(MISSING)?.inventory.supplies.energy_capacity,
                },
            )
            .map(|out| escape_departure::Output::Zebes(Box::new(out)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Zebes(fault))),
        (
            escape_departure::State::LandingSite(landing),
            SceneContent::LandingSite(landing_content),
            SceneFrame::LandingSite(work),
        ) => landing
            .advance(
                played::frame::Screen {
                    video: video.ok_or(MISSING)?,
                    clock: clock.ok_or(MISSING)?,
                },
                landing_content,
                work,
            )
            .map(|()| escape_departure::Output::LandingSite)
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::LandingSite(fault))),
        _ => Err(ProductionFault::WrongScope),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Admitted {
    FrontEnd(Box<super::front_end_admission::scope::Opening>),
    Played(Box<super::scope::Played>),
    Appearance(appearance::Appearance),
    Camera(camera::Camera),
    Progress(Box<Progress>),
    Composed {
        world: Box<State<OpeningMusicState>>,
        selection: Selection,
    },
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

    pub(super) fn scene_only(self) -> Result<SceneFrame<'a>, ProductionFault> {
        self.require_separate()?;
        self.scene.ok_or(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene),
        ))
    }
}

impl Admitted {
    pub(super) fn new(
        world: Box<State<OpeningMusicState>>,
        selection: Selection,
        context: &mut super::Context,
    ) -> Result<Self, AdmissionFault> {
        if selection == scene_selection() && matches!(world.mode, Some(ModeState::Played(_))) {
            return super::scope::RoomState::from_scene(*world)?.admit(context);
        }
        if selection == scene_selection() && matches!(world.mode, Some(ModeState::FrontEnd(_))) {
            return super::front_end_admission::scope::Snapshot::from_scene(*world)?.admit(context);
        }
        Self::from_systems(world, selection)
    }

    fn from_systems(
        world: Box<State<OpeningMusicState>>,
        selection: Selection,
    ) -> Result<Self, AdmissionFault> {
        let appearance_only = is_selected_only(selection, System::Appearance);
        let camera_only = is_selected_only(selection, System::Camera);
        if !appearance_only && !camera_only && !is_selected_only(selection, System::Progress) {
            return Ok(Self::Composed { world, selection });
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
        } = *world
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
            Self::FrontEnd(_) | Self::Played(_) => scene_selection(),
            Self::Appearance(_) => types::set_of([System::Appearance]),
            Self::Camera(_) => types::set_of([System::Camera]),
            Self::Progress(_) => types::set_of([System::Progress]),
            Self::Composed { selection, .. } => *selection,
        }
    }

    pub(super) fn save(&self) -> Result<canonical::CheckpointBytes, canonical::EncodeError> {
        match self {
            Self::FrontEnd(opening) => canonical::try_to_bytes(&opening.snapshot),
            Self::Played(scope) => scope.save(),
            Self::Appearance(state) => canonical::try_to_bytes(state),
            Self::Camera(state) => canonical::try_to_bytes(state),
            Self::Progress(state) => canonical::try_to_bytes(state),
            Self::Composed { world, .. } => crate::exact::checkpoint::save_world(world),
        }
    }

    #[cfg(test)]
    pub(super) fn composed_mut(&mut self) -> Option<&mut State<OpeningMusicState>> {
        match self {
            Self::FrontEnd(_)
            | Self::Played(_)
            | Self::Appearance(_)
            | Self::Camera(_)
            | Self::Progress(_) => None,
            Self::Composed { world, .. } => Some(world),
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

    pub(super) fn bind(
        world: &'a mut State<OpeningMusicState>,
        rules: &'a Rules,
    ) -> Result<Self, ProductionFault> {
        Ok(Self {
            state: world.progress.as_mut().ok_or(ProductionFault::WrongScope)?,
            rules: &rules.progress,
        })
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
    world: &'a mut State<OpeningMusicState>,
    content: &'a Content,
    rules: &'a Rules,
    appearance: Option<&'a AppearanceContent>,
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
    pub(super) fn systems<'a>(
        world: &'a mut State<OpeningMusicState>,
        content: &'a Content,
        rules: &'a Rules,
    ) -> FrameWork<'a> {
        let appearance = content.appearance.as_deref();
        FrameWork {
            world,
            content,
            rules,
            appearance,
        }
    }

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
            == (self.world.figure.is_some() && !has_intro_room(selection, self.world.mode.as_ref()))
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
                progress: Some(ProgressScope::bind(self.world, self.rules)?.step(borrowed)?),
                ..bus
            }),
            System::Audio => self.step_audio(
                borrowed.movement_audio,
                bus,
                ProductionFault::Unsupported(Unsupported::MissingSystemInput(System::Audio)),
            ),
            System::Projectiles => Ok(Bus {
                projectiles: Some(self.projectiles(borrowed.projectiles.ok_or(
                    ProductionFault::Unsupported(Unsupported::MissingSystemInput(
                        System::Projectiles,
                    )),
                )?)?),
                ..bus
            }),
            System::Scene => Ok(Bus {
                scene: Some(
                    self.scene(borrowed.scene.ok_or(ProductionFault::Unsupported(
                        Unsupported::MissingSystemInput(System::Scene),
                    ))?)?,
                ),
                ..bus
            }),
        }
    }

    fn step_appearance(
        &mut self,
        borrowed: FrameInput<'_>,
    ) -> Result<appearance::FrameOutputs, ProductionFault> {
        let updated = Self::animate(
            self.world.appearance.ok_or(ProductionFault::WrongScope)?,
            self.appearance.take(),
            &self.rules.appearance,
            borrowed.appearance,
        )?;
        self.world.hold_appearance(updated.after);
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
        let camera = Self::step_camera(
            self.world.camera.ok_or(ProductionFault::WrongScope)?,
            &self.rules.camera,
            borrowed,
        )?;
        self.world.hold_camera(camera);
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
        let state = self.world.movement.as_mut().ok_or(wrong)?;
        let content = self.content.movement.as_deref().ok_or(wrong)?;
        let frame = match work {
            MovementAudioWork::Separate { movement, .. } => movement.ok_or(missing)?,
            MovementAudioWork::Touchdown(input) => input.movement,
        };
        match self
            .world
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
        let state = self.world.audio.as_deref_mut().ok_or(wrong)?;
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
                let _ = self.content.movement.as_deref().ok_or(wrong)?;
                let samus = self.world.movement.as_ref().ok_or(wrong)?;
                let _ = self.world.figure.ok_or(wrong)?;
                let owners = super::movement_touchdown::Owners {
                    samus,
                    audio: state,
                    content,
                };
                let movement = bus.movement.as_ref().ok_or(wrong)?;
                let touchdown = super::movement_touchdown::publish(owners, movement, input)?;
                self.world.hold_figure(touchdown.figure);
                Bus {
                    touchdown: Some(touchdown.publications),
                    ..bus
                }
            }
        })
    }
    fn scene(&mut self, input: SceneFrame<'_>) -> Result<SceneOutputs, ProductionFault> {
        match (self.world.mode.as_mut(), self.content.scene.as_ref(), input) {
            (
                Some(ModeState::Intro(IntroState::Rooms(_))),
                Some(SceneContent::IntroRooms(rooms)),
                SceneFrame::IntroRooms(intro_input),
            ) => self.intro_rooms_scene(rooms, intro_input),
            (
                Some(ModeState::Intro(IntroState::Playback(phase))),
                Some(SceneContent::Playback(content)),
                SceneFrame::Playback(cut),
            ) => Ok(SceneOutputs::Playback(super::playback::advance(
                phase, content, cut,
            ))),
            (
                Some(ModeState::Intro(IntroState::Flashback(state))),
                Some(SceneContent::Flashback(art)),
                SceneFrame::Flashback(cut),
            ) => flashback::advance(state, art, self.rules.flashback, cut)
                .map(Box::new)
                .map(SceneOutputs::Flashback)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Sprites(fault))),
            (
                Some(ModeState::Intro(IntroState::Discovery(state))),
                Some(SceneContent::Discovery(art)),
                SceneFrame::Discovery(cut),
            ) => Ok(SceneOutputs::Discovery(Box::new(art.scoped(state, cut)))),
            (
                Some(ModeState::Intro(IntroState::Script(state))),
                Some(SceneContent::Intro(content, bank)),
                SceneFrame::Intro(cut),
            ) => state
                .advance(
                    intro::Script {
                        content,
                        rules: self.rules.intro,
                        bank,
                    },
                    cut,
                )
                .map(|report| SceneOutputs::Intro(report.map(Box::new)))
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Intro(fault))),
            (Some(ModeState::Escape(escape)), Some(content), frame) => advance_escape(
                escape,
                EscapeWork {
                    video: self.world.video.as_mut().and_then(VideoState::platform_mut),
                    progress: self.world.progress.as_ref(),
                    cartridge: self.world.cartridge.as_deref_mut(),
                    clock: self.world.frame_clock.as_mut(),
                    content,
                },
                self.rules,
                frame,
            )
            .map(SceneOutputs::Escape),
            (_, content, scene_input) => {
                advance_video_mode(self.world, content, self.rules, scene_input)
            }
        }
    }

    fn intro_rooms_scene(
        &mut self,
        rooms: &intro_rooms::Content,
        intro_input: intro_rooms::Opportunity,
    ) -> Result<SceneOutputs, ProductionFault> {
        let rules = self.rules;
        let Some(ModeState::Intro(IntroState::Rooms(state))) = self.world.mode.as_mut() else {
            return Err(ProductionFault::WrongScope);
        };
        let missing = ProductionFault::WrongScope;
        let movement = self.world.movement.ok_or(missing)?;
        let movement_content = self.content.movement.as_deref().ok_or(missing)?;
        let appearance = self.world.appearance.ok_or(missing)?;
        let appearance_content = self.appearance.take().ok_or(missing)?;
        let figure = self.world.figure.ok_or(missing)?;
        let advanced = state
            .advance(
                intro_rooms::SamusParts {
                    movement,
                    appearance,
                    figure,
                },
                intro_input,
                intro_rooms::RoomMotion {
                    content: rooms,
                    motion: intro_motion(&intro_input, movement_content, appearance_content, rules),
                },
            )
            .map_err(Unsupported::IntroRooms)
            .map_err(ProductionFault::Unsupported)?;
        self.world.hold_samus(advanced.samus);
        Ok(SceneOutputs::IntroRooms(advanced.turn.map(Box::new)))
    }

    fn shot_outputs(
        super::weapons::ShotTurn { weapons, drawing }: super::weapons::ShotTurn,
    ) -> ProjectileOutputs {
        match drawing {
            Some(picture) => {
                ProjectileOutputs::Drawing(Box::new(super::weapons::ShotDrawingOutputs {
                    weapons,
                    pictures: picture.pictures,
                    first_sprite: picture.first_sprite,
                    batch: picture.batch,
                }))
            }
            None => ProjectileOutputs::Contact(weapons),
        }
    }

    fn projectiles(
        &mut self,
        frame: ProjectileFrame<'_>,
    ) -> Result<ProjectileOutputs, ProductionFault> {
        let wrong = ProductionFault::WrongScope;
        let state = self.world.projectiles.as_deref_mut().ok_or(wrong)?;
        let content = self.content.projectiles.as_ref().ok_or(wrong)?;
        let rules = self.rules.projectiles;
        match (content, frame, self.world.mode.as_mut()) {
            (Ordinary(ordinary), ProjectileFrame::Power(input), None) => input
                .advance(state, ordinary, rules)
                .map(ProjectileOutputs::Power),
            (Ordinary(ordinary), ProjectileFrame::Ordinary { shot, drawing }, None) => {
                super::weapons::ShotOwner {
                    state,
                    shot,
                    content: ordinary,
                    rules,
                }
                .advance(drawing)
                .map(Self::shot_outputs)
            }
            (
                ProjectileContent::IntroMissiles(missiles),
                ProjectileFrame::IntroMissiles(input),
                Some(ModeState::Intro(IntroState::Missiles(mode))),
            ) => super::intro_missile_scope::advance(
                super::intro_missile_scope::Fight {
                    weapons: state,
                    state: mode,
                },
                input,
                missiles,
                rules,
            )
            .map(|output| ProjectileOutputs::IntroMissiles(Box::new(output))),
            _ => Err(ProductionFault::WrongScope),
        }
    }
}

impl super::Production {
    #[must_use]
    pub(crate) const fn composed(&self) -> Option<&State<OpeningMusicState>> {
        match &self.admitted {
            Admitted::FrontEnd(_)
            | Admitted::Played(_)
            | Admitted::Appearance(_)
            | Admitted::Camera(_)
            | Admitted::Progress(_) => None,
            Admitted::Composed { world, .. } => Some(world),
        }
    }

    #[must_use]
    pub fn has_same_state(&self, other: &Self) -> bool {
        match (&self.admitted, &other.admitted) {
            (Admitted::FrontEnd(left), Admitted::FrontEnd(right)) => {
                left.snapshot == right.snapshot
            }
            (Admitted::Played(left), Admitted::Played(right)) => {
                left.snapshot == right.snapshot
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
        if saved.selection == scene_selection() {
            if let Some(SceneContent::FrontEnd(opening)) = &context.content.scene {
                return super::front_end_admission::scope::Snapshot::restore(
                    &saved.state,
                    opening,
                )?
                .admit(context);
            }
            if matches!(context.content.scene, Some(SceneContent::Played(_))) {
                return super::scope::RoomState::decode(&saved.state)
                    .map_err(AdmissionFault::Checkpoint)?
                    .admit(context);
            }
        }
        Self::restore_systems(saved, context)
    }

    fn restore_systems(
        saved: &super::SavedProduction,
        context: &mut super::Context,
    ) -> Result<Admitted, AdmissionFault> {
        let super::Context { content, rules, .. } = context;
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
            validate(&seed, saved.selection, content, rules)?;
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
    pub fn video(&self) -> Option<&crate::state::video::Video> {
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
        if let Some(opening) = self.opening() {
            return Some(&opening.snapshot.cartridge);
        }
        if let Some(scope) = self.room_scope() {
            return scope.snapshot.cartridge.as_deref();
        }
        self.composed()?.cartridge.as_deref()
    }

    #[must_use]
    pub fn frame_clock(&self) -> Option<played::frame::State> {
        if let Some(opening) = self.opening() {
            return opening.snapshot.clock;
        }
        if let Some(scope) = self.room_scope() {
            return Some(scope.snapshot.clock);
        }
        self.composed()?.frame_clock
    }

    #[must_use]
    pub fn movement(&self) -> Option<&player::movement::Samus> {
        if let Some(opening) = self.opening() {
            return opening.snapshot.carried.movement.as_ref();
        }
        if let Some(scope) = self.room_scope() {
            return scope.carried.movement.as_ref();
        }
        self.composed()?.movement.as_ref()
    }

    #[must_use]
    pub fn projectiles(&self) -> Option<&projectiles::State> {
        if let Some(opening) = self.opening() {
            return opening.snapshot.projectiles.as_deref();
        }
        if let Some(scope) = self.room_scope() {
            return scope.armed.as_ref().map(|armed| &*armed.shots);
        }
        self.composed()?.projectiles.as_deref()
    }

    #[must_use]
    pub fn transport(&self) -> Option<&sound::State> {
        if let Some(opening) = self.opening() {
            return opening.snapshot.carried.audio.as_deref();
        }
        if let Some(scope) = self.room_scope() {
            return scope.carried.audio.as_deref();
        }
        self.composed()?.audio.as_deref()
    }

    #[must_use]
    pub const fn appearance(&self) -> Option<&appearance::Appearance> {
        match &self.admitted {
            Admitted::Appearance(state) => Some(state),
            Admitted::Camera(_) | Admitted::Progress(_) => None,
            Admitted::FrontEnd(opening) => opening.snapshot.carried.appearance.as_ref(),
            Admitted::Played(scope) => scope.carried.appearance.as_ref(),
            Admitted::Composed { world, .. } => world.appearance.as_ref(),
        }
    }

    #[must_use]
    pub const fn camera(&self) -> Option<&camera::Camera> {
        match &self.admitted {
            Admitted::Camera(state) => Some(state),
            Admitted::Appearance(_) | Admitted::Progress(_) => None,
            Admitted::FrontEnd(opening) => opening.snapshot.carried.camera.as_ref(),
            Admitted::Played(scope) => scope.carried.camera.as_ref(),
            Admitted::Composed { world, .. } => world.camera.as_ref(),
        }
    }

    #[must_use]
    pub const fn progress(&self) -> Option<&Progress> {
        match &self.admitted {
            Admitted::Appearance(_) | Admitted::Camera(_) => None,
            Admitted::Progress(state) => Some(state),
            Admitted::FrontEnd(opening) => opening.snapshot.progress.as_ref(),
            Admitted::Played(scope) => Some(&scope.snapshot.progress),
            Admitted::Composed { world, .. } => world.progress.as_ref(),
        }
    }
}
