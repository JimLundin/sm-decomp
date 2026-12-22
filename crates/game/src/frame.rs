#[path = "frame/intro_timing.rs"]
pub(super) mod intro_timing;
#[path = "frame/shaft_picture.rs"]
pub(crate) mod shaft_picture;
use super::escape_departure::{self, State as Escape};
use super::played::front_end;
use super::played::{departure, landing_site, zebes as flight};
use super::{blackout, flight_admission, played};
use crate::VideoState;
use crate::state::video::Video;
use session::progress::Progress;
use std::sync::Arc;
#[path = "frame/zebes.rs"]
pub(crate) mod zebes;

use super::played::{discovery, flashback, intro, intro_rooms};
use crate::{IntroState, ModeState, State};
use enum_map::Enum;
use player::appearance;
use player::movement::MovementRules;

use super::{AdmissionFault, AppearanceContent, ProductionFault, Unsupported, animation, movement};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum System {
    Movement,
    Appearance,
    Camera,
    Progress,
    Audio,
    Projectiles,
    Scene,
}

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
    Selection::from_fn(|system| system == System::Scene)
}

pub(super) fn check_scope(actual: Selection, expected: Selection) -> Result<(), AdmissionFault> {
    if actual != expected {
        return Err(AdmissionFault::WrongScope);
    }
    Ok(())
}

fn selected_frame(selection: Selection) -> flow::SelectedFrame<System> {
    let selected = |system| {
        if selection.contains(system) {
            Some(system)
        } else {
            None
        }
    };
    flow::SelectedFrame {
        systems: play::SelectedSystems {
            movement: selected(System::Movement),
            appearance: selected(System::Appearance),
            camera: selected(System::Camera),
            progress: selected(System::Progress),
            audio: selected(System::Audio),
            projectiles: selected(System::Projectiles),
        },
        scene: selected(System::Scene),
    }
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub movement: Option<Box<super::MovementContent>>,
    pub appearance: Option<Box<AppearanceContent>>,
    pub audio: Option<Box<super::audio::Content>>,
    pub projectiles: Option<ProjectileContent>,
    pub scene: Option<SceneContent>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
    pub camera: camera::Rules,
    pub progress: session::progress::Rules,
    pub projectiles: projectiles::Rules,
    pub flashback: flashback::Rules,
    pub intro: scenes::intro::Rules,
    pub departure: departure::Rules,
    pub zebes: flight::Rules,
    pub played: Option<Arc<played::Rules>>,
    pub front_end: Option<front_end::Rules>,
    #[serde(skip)]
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
            flashback: flashback::Rules::REFERENCE,
            intro: scenes::intro::Rules::REFERENCE,
            departure: departure::Rules::REFERENCE,
            zebes: flight::Rules::REFERENCE,
            played: None,
            front_end: None,
            ceres_flight: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Borrowed<'a> {
    pub movement: Option<MovementFrame<'a>>,
    pub touchdown: Option<super::movement_touchdown::Input<'a>>,
    pub appearance: Option<(
        &'a player::appearance::AppearanceFrame,
        sound::SoundsWaiting,
    )>,
    pub camera: Option<&'a camera::Frame<'a>>,
    pub progress: Option<&'a [session::progress::Report]>,
    pub audio: Option<AudioFrame<'a>>,
    pub projectiles: Option<ProjectileFrame<'a>>,
    pub scene: Option<SceneFrame<'a>>,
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
    Intro(Box<scenes::intro::IntroContent>, Arc<sound::MusicBank>),
    Escape(Box<escape_departure::Content>),
    Departure(Box<departure::Content>),
    Zebes(Box<data::assets::zebes::Zebes>),
    LandingSite(Box<data::assets::landing_site::Graphics>),
    Played(Arc<played::Content>),
    FrontEnd(Arc<front_end::CheckpointContent>),
    Blackout(Box<blackout::Content>),
    CeresFlight(Arc<flight_admission::CheckpointContent>),
}

#[derive(Clone, Copy, Debug)]
pub enum SceneFrame<'a> {
    IntroRooms(intro_rooms::Opportunity),
    Playback(super::playback::Cut),
    Flashback(flashback::Cut<'a>),
    Discovery(discovery::Frame),
    Intro(intro::ScriptCut),
    Departure(&'a departure::Input),
    Zebes(flight::Cut),
    LandingSite(landing_site::Work),
    Played(super::RoomCut<'a>),
    Station {
        pad: player::controls::ControllerSample,
        passing: &'a played::passage::Passing,
    },
    RidleyFlyby(&'a played::passage::Passing),
    FrontEnd(front_end::Cut<'a>),
    Blackout(blackout::Cut),
    CeresFlight(flight_admission::Cut),
    SavedArrival(super::saved_arrival::FirstCut<'a>),
}

impl<'a> From<SceneFrame<'a>> for super::AdvanceInput<'a> {
    fn from(frame: SceneFrame<'a>) -> Self {
        Self {
            borrowed: Borrowed {
                scene: Some(frame),
                ..Borrowed::default()
            },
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
    RidleyFlyby(Box<played::station::FlybyOutput>),
    FrontEnd(Box<front_end::FrameReport>),
    SavedArrival(Box<super::saved_arrival::Started>),
    Blackout(Box<blackout::Output>),
    CeresFlight(Box<played::flight::Report>),
}

impl super::ProductionOutputs {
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
        mode: Option<&ModeState>,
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
    Ordinary {
        shot: super::weapons::Opportunity<'a>,
        drawing: Option<super::weapons::FlyingDraw<'a>>,
    },
    IntroMissiles(super::intro_missile_scope::Input<'a>),
}

impl<'a> From<super::intro_missile_scope::Input<'a>> for super::AdvanceInput<'a> {
    fn from(input: super::intro_missile_scope::Input<'a>) -> Self {
        ProjectileFrame::IntroMissiles(input).into()
    }
}

impl<'a> From<super::weapons::Opportunity<'a>> for super::AdvanceInput<'a> {
    fn from(shot: super::weapons::Opportunity<'a>) -> Self {
        ProjectileFrame::Ordinary {
            shot,
            drawing: None,
        }
        .into()
    }
}

impl<'a> From<ProjectileFrame<'a>> for super::AdvanceInput<'a> {
    fn from(frame: ProjectileFrame<'a>) -> Self {
        Self {
            borrowed: Borrowed {
                projectiles: Some(frame),
                ..Borrowed::default()
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectileOutputs {
    Contact(super::weapons::WeaponsOutputs),
    Drawing(Box<super::weapons::ShotDrawingOutputs>),
    IntroMissiles(Box<super::intro_missile_scope::Output>),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput<'a> {
    pub borrowed: Borrowed<'a>,
}

impl<'a> From<MovementFrame<'a>> for super::AdvanceInput<'a> {
    fn from(frame: MovementFrame<'a>) -> Self {
        Self {
            borrowed: Borrowed {
                movement: Some(frame),
                ..Borrowed::default()
            },
        }
    }
}

impl<'a> From<AudioFrame<'a>> for super::AdvanceInput<'a> {
    fn from(frame: AudioFrame<'a>) -> Self {
        Self {
            borrowed: Borrowed {
                audio: Some(frame),
                ..Borrowed::default()
            },
        }
    }
}

impl<'a> From<&'a [session::progress::Report]> for super::AdvanceInput<'a> {
    fn from(reports: &'a [session::progress::Report]) -> Self {
        Self {
            borrowed: Borrowed {
                progress: Some(reports),
                ..Borrowed::default()
            },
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
    world: &State,
    selection: Selection,
    content: &Content,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    if selection.is_empty() {
        return Err(AdmissionFault::EmptySelection);
    }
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
    if let Some(movement) = content.movement.as_deref()
        && let Some(samus) = world.movement
        && selection.contains(System::Movement)
    {
        movement.validate()?;
        if movement.pose(samus.pose).is_none() {
            return Err(AdmissionFault::MissingPose(samus.pose));
        }
    }
    if let Some(audio) = content.audio.as_deref()
        && let Some(state) = world.audio.as_deref()
        && selection.contains(System::Audio)
    {
        super::audio::validate(state, audio)?;
    }
    if let Some(projectiles) = content.projectiles.as_ref()
        && let Some(state) = world.projectiles.as_deref()
        && selection.contains(System::Projectiles)
    {
        projectiles.validate(state, world.mode.as_ref())?;
    }
    if selection.contains(System::Scene) {
        validate_scene(world, selection, content, rules)?;
    }
    if let Some(figure) = world.figure
        && !intro_room_selected(selection, world.mode.as_ref())
    {
        let movement = world
            .movement
            .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
        if !selection.contains(System::Movement) || !selection.contains(System::Audio) {
            return Err(AdmissionFault::WrongScope);
        }
        if figure.pose != movement.pose {
            return Err(AdmissionFault::MovementTouchdownFigure);
        }
    }
    Ok(())
}

fn intro_room_selected(selection: Selection, mode: Option<&ModeState>) -> bool {
    selection.contains(System::Scene)
        && matches!(mode, Some(ModeState::Intro(IntroState::Rooms(_))))
}

fn validate_intro_room(
    world: &State,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    if selection.contains(System::Movement) || selection.contains(System::Appearance) {
        return Err(AdmissionFault::WrongScope);
    }
    if world.movement.is_none() || world.figure.is_none() {
        return Err(AdmissionFault::MissingSystemState(System::Movement));
    }
    if world.appearance.is_none() {
        return Err(AdmissionFault::MissingSystemState(System::Appearance));
    }
    if world.projectiles.is_none() {
        return Err(AdmissionFault::MissingSystemState(System::Projectiles));
    }
    if content.appearance.is_none() {
        return Err(AdmissionFault::MissingSystemContent(System::Appearance));
    }
    content
        .movement
        .as_deref()
        .ok_or(AdmissionFault::MissingSystemContent(System::Movement))?
        .validate()
}

fn validate_scene(
    world: &State,
    selection: Selection,
    content: &Content,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    match (&world.mode, &content.scene) {
        (Some(ModeState::Intro(IntroState::Rooms(_))), Some(SceneContent::IntroRooms(_))) => {
            validate_intro_room(world, selection, content)
        }
        (
            Some(ModeState::Intro(IntroState::Playback(phase))),
            Some(SceneContent::Playback(playback)),
        ) => {
            if playback.accepts_phase(*phase) {
                Ok(())
            } else {
                Err(AdmissionFault::Playback)
            }
        }
        (
            Some(ModeState::Intro(IntroState::Flashback(state))),
            Some(SceneContent::Flashback(art)),
        ) if scenes::flashback::admits(state, &art.scene) => Ok(()),
        (Some(ModeState::Intro(IntroState::Discovery(_))), Some(SceneContent::Discovery(_))) => {
            Ok(())
        }
        (
            Some(ModeState::Intro(IntroState::Script(script))),
            Some(SceneContent::Intro(_, bank)),
        ) => script
            .validate(bank)
            .map_err(|_| AdmissionFault::WrongScope),
        (Some(ModeState::Escape(state)), Some(escape)) => validate_escape(
            state,
            (
                world.video.as_ref().and_then(VideoState::platform),
                world.progress.as_ref(),
                world.cartridge.as_deref(),
                world.frame_clock.as_ref(),
            ),
            escape,
        ),
        (Some(ModeState::Played(state)), Some(SceneContent::Played(played)))
            if rules.played.is_some()
                && world.frame_clock.is_some()
                && world.progress.is_some() =>
        {
            let video = world
                .video
                .as_ref()
                .and_then(VideoState::room)
                .ok_or(AdmissionFault::WrongScope)?;
            super::room_admission::validate(state, video, played)
        }
        (Some(ModeState::FrontEnd(state)), Some(SceneContent::FrontEnd(front_end)))
            if world.cartridge.is_some() && state.has_clock(world.frame_clock) =>
        {
            state
                .validate(
                    world.video.as_ref().and_then(VideoState::platform),
                    front_end,
                    rules.front_end.ok_or(AdmissionFault::WrongScope)?.power_on,
                )
                .map_err(AdmissionFault::FrontEnd)
        }
        (Some(ModeState::CeresFlight(state)), Some(SceneContent::CeresFlight(flight)))
            if rules.ceres_flight == Some(flight.rules()) && world.frame_clock.is_some() =>
        {
            flight.validate(state, world.video.as_ref().and_then(VideoState::platform))
        }
        (Some(ModeState::Blackout(state)), Some(SceneContent::Blackout(blackout)))
            if world.frame_clock.is_some() =>
        {
            state
                .validate(
                    (
                        world.video.as_ref().and_then(VideoState::platform),
                        world
                            .cartridge
                            .as_deref()
                            .ok_or(AdmissionFault::WrongScope)?,
                    ),
                    blackout,
                )
                .map_err(AdmissionFault::Blackout)
        }
        _ => Err(AdmissionFault::WrongScope),
    }
}

type SceneOwners<'a> = (
    Option<&'a mut ModeState>,
    Option<&'a mut VideoState>,
    Option<&'a mut front_end::Cartridge>,
    Option<&'a mut Option<played::frame::State>>,
    Option<&'a mut Progress>,
);

fn advance_video_mode(
    (state, video, cartridge, clock, progress): SceneOwners<'_>,
    admitted: Option<(&SceneContent, &Rules)>,
    input: SceneFrame<'_>,
) -> Result<SceneOutputs, ProductionFault> {
    let missing = ProductionFault::WrongScope;
    match (state, admitted, input) {
        (
            Some(ModeState::FrontEnd(front_end)),
            Some((SceneContent::FrontEnd(content), rules)),
            SceneFrame::FrontEnd(cut),
        ) => {
            let front_end_rules = rules.front_end.as_ref().ok_or(missing)?;
            front_end
                .advance(
                    (
                        video.and_then(VideoState::platform_mut).ok_or(missing)?,
                        cartridge.ok_or(missing)?,
                        clock.ok_or(missing)?,
                    ),
                    (content, front_end_rules),
                    cut,
                )
                .map(|out| SceneOutputs::FrontEnd(Box::new(out)))
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::FrontEnd(fault)))
        }
        (
            Some(ModeState::CeresFlight(flight)),
            Some((SceneContent::CeresFlight(content), rules)),
            SceneFrame::CeresFlight(cut),
        ) if rules.ceres_flight == Some(content.rules()) => content
            .advance(
                (
                    flight,
                    video.and_then(VideoState::platform_mut).ok_or(missing)?,
                    cartridge,
                    clock.and_then(Option::as_mut).ok_or(missing)?,
                ),
                cut,
            )
            .map(|report| SceneOutputs::CeresFlight(Box::new(report)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::CeresFlight(fault))),
        (Some(ModeState::Escape(escape)), Some((content, rules)), frame) => advance_escape(
            escape,
            (
                video.and_then(VideoState::platform_mut),
                progress.as_deref(),
                cartridge,
                clock.and_then(Option::as_mut),
                content,
            ),
            rules,
            frame,
        )
        .map(SceneOutputs::Escape),
        (
            Some(ModeState::Played(played)),
            Some((SceneContent::Played(content), rules)),
            SceneFrame::Played(cut),
        ) => super::room_admission::advance_room(
            (
                played,
                video.and_then(VideoState::room_mut).ok_or(missing)?,
                cartridge,
                clock.and_then(Option::as_mut).ok_or(missing)?,
                progress.ok_or(missing)?,
            ),
            cut,
            (content, rules.played.as_deref().ok_or(missing)?),
        )
        .map(|out| SceneOutputs::Played(Box::new(out))),
        (
            Some(ModeState::Played(played)),
            Some((SceneContent::Played(content), rules)),
            SceneFrame::RidleyFlyby(passing),
        ) => played
            .step_flyby(
                (
                    video.and_then(VideoState::room_mut).ok_or(missing)?,
                    clock.and_then(Option::as_mut).ok_or(missing)?,
                    progress.ok_or(missing)?,
                ),
                passing,
                (content, rules.played.as_deref().ok_or(missing)?),
            )
            .map(|out| SceneOutputs::RidleyFlyby(Box::new(out)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Played(fault))),
        (
            Some(ModeState::Blackout(blackout)),
            Some((SceneContent::Blackout(content), _)),
            SceneFrame::Blackout(cut),
        ) => blackout
            .output(
                (
                    video.and_then(VideoState::platform_mut).ok_or(missing)?,
                    cartridge.ok_or(missing)?,
                    clock.and_then(Option::as_mut).ok_or(missing)?,
                ),
                content,
                cut,
            )
            .map(|out| SceneOutputs::Blackout(Box::new(out))),
        _ => Err(ProductionFault::WrongScope),
    }
}

fn validate_escape(
    state: &Escape,
    (video, progress, cartridge, clock): (
        Option<&Video>,
        Option<&Progress>,
        Option<&front_end::Cartridge>,
        Option<&played::frame::State>,
    ),
    content: &SceneContent,
) -> Result<(), AdmissionFault> {
    match (state, content) {
        (Escape::Shaft(_) | Escape::Cinematics(_), SceneContent::Escape(scenes))
            if progress.is_some() && clock.is_some() =>
        {
            let mounted = cartridge.ok_or(AdmissionFault::WrongScope)?;
            state.validate((video, mounted), scenes)
        }
        (Escape::Departure(run), SceneContent::Departure(departure))
            if progress.is_some() && clock.is_some() =>
        {
            run.validate(video, departure)
                .map_err(AdmissionFault::Departure)
        }
        (Escape::Zebes(zebes), SceneContent::Zebes(zebes_content))
            if progress.is_some() && clock.is_some() && Video::has_valid_image(video) =>
        {
            zebes.validate(zebes_content).map_err(AdmissionFault::Zebes)
        }
        (Escape::LandingSite(_), SceneContent::LandingSite(_))
            if progress.is_some() && clock.is_some() && Video::has_valid_image(video) =>
        {
            Ok(())
        }
        _ => Err(AdmissionFault::WrongScope),
    }
}

fn advance_escape(
    state: &mut Escape,
    (video, progress, cartridge, clock, content): (
        Option<&mut Video>,
        Option<&Progress>,
        Option<&mut front_end::Cartridge>,
        Option<&mut played::frame::State>,
        &SceneContent,
    ),
    rules: &Rules,
    input: SceneFrame<'_>,
) -> Result<escape_departure::Output, ProductionFault> {
    use escape_departure::Output;
    let missing = ProductionFault::WrongScope;
    match (state, content, input) {
        (
            active @ (Escape::Shaft(_) | Escape::Cinematics(_)),
            SceneContent::Escape(escape_content),
            SceneFrame::Departure(departure_input),
        ) => active.advance(
            (
                video.ok_or(missing)?,
                cartridge.ok_or(missing)?,
                clock.ok_or(missing)?,
            ),
            (progress.ok_or(missing)?, escape_content, rules.departure),
            departure_input.clone(),
        ),
        (
            Escape::Departure(run),
            SceneContent::Departure(departure_content),
            SceneFrame::Departure(departure_input),
        ) => run
            .advance(
                (video.ok_or(missing)?, clock.ok_or(missing)?),
                (progress.ok_or(missing)?, departure_content, rules.departure),
                departure_input.clone(),
            )
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Departure(fault))),
        (Escape::Zebes(zebes), SceneContent::Zebes(zebes_content), SceneFrame::Zebes(cut)) => zebes
            .advance(
                (video.ok_or(missing)?, zebes_content),
                (
                    flight::Frame {
                        rules: rules.zebes,
                        cut,
                    },
                    clock.ok_or(missing)?,
                ),
                progress.ok_or(missing)?.inventory.supplies.energy_capacity,
            )
            .map(|out| Output::Zebes(Box::new(out)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Zebes(fault))),
        (
            Escape::LandingSite(landing),
            SceneContent::LandingSite(landing_content),
            SceneFrame::LandingSite(work),
        ) => landing
            .advance(
                (
                    video.ok_or(missing)?,
                    clock.ok_or(missing)?,
                    landing_content,
                ),
                work,
            )
            .map(|()| Output::LandingSite)
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::LandingSite(fault))),
        _ => Err(ProductionFault::WrongScope),
    }
}

#[derive(Default)]
pub(super) struct FrameWork<'a> {
    mode: Option<&'a mut ModeState>,
    video: Option<&'a mut VideoState>,
    cartridge: Option<&'a mut front_end::Cartridge>,
    clock: Option<&'a mut Option<played::frame::State>>,
    scene: Option<(&'a SceneContent, &'a Rules)>,
    figure: Option<&'a mut appearance::Figure>,
    movement: Option<(
        &'a mut player::movement::Samus,
        &'a super::MovementContent,
        &'a MovementRules,
    )>,
    appearance: Option<(
        &'a mut appearance::Appearance,
        &'a AppearanceContent,
        &'a appearance::AppearanceRules,
    )>,
    camera: Option<(&'a mut camera::Camera, &'a camera::Rules)>,
    progress: Option<(
        &'a mut session::progress::Progress,
        &'a session::progress::Rules,
    )>,
    audio: Option<(&'a mut sound::State, &'a super::audio::Content)>,
    projectiles: Option<(
        &'a mut projectiles::State,
        &'a ProjectileContent,
        projectiles::Rules,
    )>,
}

impl<'a> FrameWork<'a> {
    pub(super) fn systems(world: &'a mut State, content: &'a Content, rules: &'a Rules) -> Self {
        Self {
            mode: world.mode.as_mut(),
            video: world.video.as_mut(),
            cartridge: world.cartridge.as_deref_mut(),
            clock: Some(&mut world.frame_clock),
            scene: content.scene.as_ref().map(|scene| (scene, rules)),
            figure: world.figure.as_mut(),
            movement: world
                .movement
                .as_mut()
                .zip(content.movement.as_deref())
                .map(|(state, movement)| (state, movement, &rules.movement)),
            appearance: world
                .appearance
                .as_mut()
                .zip(content.appearance.as_deref())
                .map(|(state, appearance)| (state, appearance, &rules.appearance)),
            camera: world.camera.as_mut().map(|state| (state, &rules.camera)),
            progress: world
                .progress
                .as_mut()
                .map(|state| (state, &rules.progress)),
            audio: world.audio.as_deref_mut().zip(content.audio.as_deref()),
            projectiles: world
                .projectiles
                .as_deref_mut()
                .zip(content.projectiles.as_ref())
                .map(|(state, projectiles)| (state, projectiles, rules.projectiles)),
        }
    }

    pub(super) fn camera(
        mut camera: camera::Camera,
        rules: &camera::Rules,
        frame: &camera::Frame<'_>,
    ) -> Result<camera::Camera, ProductionFault> {
        let work = FrameWork {
            camera: Some((&mut camera, rules)),
            ..FrameWork::default()
        };
        let borrowed = Borrowed {
            camera: Some(frame),
            ..Borrowed::default()
        };
        let _ = work.advance(
            Selection::from_fn(|system| system == System::Camera),
            borrowed,
        )?;
        Ok(camera)
    }

    pub(super) fn progress(
        state: &'a mut session::progress::Progress,
        rules: &'a session::progress::Rules,
        reports: &[session::progress::Report],
    ) -> Result<session::progress::Asked, ProductionFault> {
        let work = Self {
            progress: Some((state, rules)),
            ..Self::default()
        };
        let borrowed = Borrowed {
            progress: Some(reports),
            ..Borrowed::default()
        };
        work.advance(
            Selection::from_fn(|system| system == System::Progress),
            borrowed,
        )?
        .progress
        .ok_or(ProductionFault::WrongScope)
    }

    pub(super) fn advance(
        mut self,
        selection: Selection,
        borrowed: Borrowed<'_>,
    ) -> Result<Bus, ProductionFault> {
        if borrowed.touchdown.is_some()
            != (self.figure.is_some() && !intro_room_selected(selection, self.mode.as_deref()))
            || borrowed.touchdown.is_some()
                && (borrowed.movement.is_some() || borrowed.audio.is_some())
        {
            return Err(ProductionFault::WrongScope);
        }
        let selected = selected_frame(selection);
        let mut bus = Bus::default();
        selected.visit(|system| self.step(system, borrowed, &mut bus))?;
        Ok(bus)
    }

    fn step(
        &mut self,
        system: System,
        borrowed: Borrowed<'_>,
        bus: &mut Bus,
    ) -> Result<(), ProductionFault> {
        let missing = ProductionFault::Unsupported(Unsupported::MissingSystemInput(system));
        match system {
            System::Movement => {
                bus.movement = Some(self.step_movement(borrowed, missing)?);
            }
            System::Appearance => {
                let (state, content, rules) =
                    self.appearance.take().ok_or(ProductionFault::WrongScope)?;
                let frame = borrowed.appearance.ok_or(missing)?;
                bus.appearance = Some(
                    animation::play(state, content, rules, frame)
                        .map_err(ProductionFault::Appearance)?,
                );
            }
            System::Camera => {
                let (state, rules) = self.camera.take().ok_or(ProductionFault::WrongScope)?;
                *state = state.step(rules, borrowed.camera.ok_or(missing)?);
            }
            System::Progress => {
                let (state, rules) = self.progress.as_mut().ok_or(ProductionFault::WrongScope)?;
                bus.progress = Some(state.apply(rules, borrowed.progress.ok_or(missing)?));
            }
            System::Audio => self.step_audio(borrowed, bus, missing)?,
            System::Projectiles => {
                bus.projectiles = Some(self.projectiles(borrowed.projectiles.ok_or(missing)?)?);
            }
            System::Scene => {
                bus.scene = Some(self.scene(borrowed.scene.ok_or(missing)?)?);
            }
        }
        Ok(())
    }

    fn step_movement(
        &mut self,
        borrowed: Borrowed<'_>,
        missing: ProductionFault,
    ) -> Result<player::movement::Outcome, ProductionFault> {
        let (state, content, rules) = self.movement.as_mut().ok_or(ProductionFault::WrongScope)?;
        let frame = borrowed
            .touchdown
            .map(super::movement_touchdown::Input::movement_frame)
            .or(borrowed.movement)
            .ok_or(missing)?;
        if let Some(figure) = self.figure.as_deref()
            && frame.inputs.sprite_before_movement != figure.sprite
        {
            return Err(ProductionFault::Unsupported(
                Unsupported::MovementTouchdownCurrent,
            ));
        }
        movement::advance_scoped(state, (content, rules), &frame.inputs, &frame.world.room())?
            .map_err(ProductionFault::Movement)
    }

    fn step_audio(
        &mut self,
        borrowed: Borrowed<'_>,
        bus: &mut Bus,
        missing: ProductionFault,
    ) -> Result<(), ProductionFault> {
        let (state, content) = self.audio.take().ok_or(ProductionFault::WrongScope)?;
        if let Some(input) = borrowed.touchdown {
            let (samus, ..) = self.movement.as_ref().ok_or(ProductionFault::WrongScope)?;
            let figure = self
                .figure
                .as_deref_mut()
                .ok_or(ProductionFault::WrongScope)?;
            let movement = bus.movement.as_ref().ok_or(ProductionFault::WrongScope)?;
            bus.touchdown = Some(super::movement_touchdown::publish(
                (samus, figure),
                movement,
                (state, content),
                input,
            )?);
        } else {
            let frame = borrowed.audio.ok_or(missing)?;
            bus.audio = Some(super::audio::play(
                state,
                content,
                frame.work,
                frame.cadence,
            )?);
        }
        Ok(())
    }
    fn scene(&mut self, input: SceneFrame<'_>) -> Result<SceneOutputs, ProductionFault> {
        match (self.mode.as_deref_mut(), self.scene, input) {
            (
                Some(ModeState::Intro(IntroState::Rooms(state))),
                Some((SceneContent::IntroRooms(rooms), _)),
                SceneFrame::IntroRooms(intro_input),
            ) => {
                let (movement, movement_content, movement_rules) =
                    self.movement.take().ok_or(ProductionFault::WrongScope)?;
                let (appearance, appearance_content, appearance_rules) =
                    self.appearance.take().ok_or(ProductionFault::WrongScope)?;
                let figure = self.figure.take().ok_or(ProductionFault::WrongScope)?;
                state
                    .advance(
                        (movement, appearance, figure),
                        intro_input,
                        intro_rooms::RoomMotion {
                            content: rooms,
                            motion: &intro_rooms::Motion {
                                movement: movement_content,
                                appearance: appearance_content,
                                movement_rules,
                                appearance_rules,
                                items: intro_input.items,
                                sounds_waiting: intro_input.sounds_waiting,
                                charge: intro_input.charge,
                                hurt: intro_input.hurt,
                            },
                        },
                    )
                    .map(|turn| SceneOutputs::IntroRooms(turn.map(Box::new)))
                    .map_err(|fault| ProductionFault::Unsupported(Unsupported::IntroRooms(fault)))
            }
            (
                Some(ModeState::Intro(IntroState::Playback(phase))),
                Some((SceneContent::Playback(content), _)),
                SceneFrame::Playback(cut),
            ) => Ok(SceneOutputs::Playback(super::playback::advance(
                phase, content, cut,
            ))),
            (
                Some(ModeState::Intro(IntroState::Flashback(state))),
                Some((SceneContent::Flashback(art), rules)),
                SceneFrame::Flashback(cut),
            ) => Ok(SceneOutputs::Flashback(Box::new(flashback::advance(
                state,
                art,
                rules.flashback,
                cut,
            )))),
            (
                Some(ModeState::Intro(IntroState::Discovery(state))),
                Some((SceneContent::Discovery(art), _)),
                SceneFrame::Discovery(cut),
            ) => Ok(SceneOutputs::Discovery(Box::new(art.scoped(state, cut)))),
            (
                Some(ModeState::Intro(IntroState::Script(state))),
                Some((SceneContent::Intro(content, bank), rules)),
                SceneFrame::Intro(cut),
            ) => state
                .advance((content, rules.intro), bank, cut)
                .map(|report| SceneOutputs::Intro(report.map(Box::new)))
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Intro(fault))),
            (state, content, scene_input) => advance_video_mode(
                (
                    state,
                    self.video.as_deref_mut(),
                    self.cartridge.as_deref_mut(),
                    self.clock.as_deref_mut(),
                    self.progress.as_mut().map(|(progress, _)| &mut **progress),
                ),
                content,
                scene_input,
            ),
        }
    }

    fn shot_outputs(
        weapons: super::weapons::WeaponsOutputs,
        drawing: Option<super::weapons::FlyingPicture>,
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
        let (state, content, rules) = self.projectiles.take().ok_or(ProductionFault::WrongScope)?;
        match (content, frame, self.mode.as_deref_mut()) {
            (
                ProjectileContent::Ordinary(ordinary),
                ProjectileFrame::Ordinary { shot, drawing },
                None,
            ) => {
                let (weapons, shot_drawing) =
                    super::weapons::advance(state, (shot, drawing), ordinary, rules)?;
                Ok(Self::shot_outputs(weapons, shot_drawing))
            }
            (
                ProjectileContent::IntroMissiles(missiles),
                ProjectileFrame::IntroMissiles(input),
                Some(ModeState::Intro(IntroState::Missiles(mode))),
            ) => super::intro_missile_scope::advance((state, mode), input, missiles, rules)
                .map(|output| ProjectileOutputs::IntroMissiles(Box::new(output))),
            _ => Err(ProductionFault::WrongScope),
        }
    }
}

impl super::Production {
    pub(super) fn admit_known_scene(
        world: State,
        context: super::Context,
    ) -> Result<Self, AdmissionFault> {
        let selection = scene_selection();
        validate(&world, selection, &context.content, &context.rules)?;
        Ok(Self {
            state: Box::new(world),
            selection,
            context: Arc::new(context),
            journey: None,
        })
    }

    pub fn admit_scene(
        mode: ModeState,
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
        world: State,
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
        world: State,
        selection: Selection,
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit((Box::new(world), selection), content, rules)
    }

    #[must_use]
    pub const fn world(&self) -> &State {
        &self.state
    }
}
