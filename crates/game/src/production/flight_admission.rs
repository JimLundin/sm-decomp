use super::played::{flight, front_end, room_video::EnemyStaging};
use super::{
    AdmissionFault, Content, Production, ProductionFault, SceneContent, SceneFrame, SceneOutputs,
    Unsupported, systems,
};
use crate::exact::encode::{colours, display, tiles};
use crate::exact::save_files::Format;
use crate::state::video::Video;
use data::assets::art::{AffineTileIndex, TileSheet};
use data::assets::explosion::{AFFINE_DRAWING_CELLS, STATION_PLANE_LAYOUT, StationMap};
use data::assets::flight::{Art, CeresFlight};
use flow::modes::{OpeningCutFailure, OpeningMusicState};
use render::colour_effects::ColourEffectsState;
use scenes::flight::{
    Flight, FlightPictureRequest, FlightReport,
    state::{FlightStage, Scene},
};
use serde::{Deserialize, Serialize};

pub(super) const fn flight_fault(error: OpeningCutFailure<flight::Fault>) -> flight::Fault {
    match error {
        OpeningCutFailure::Opening(refusal) => flight::Fault::Opening(refusal),
        OpeningCutFailure::Scene(refusal) => refusal,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrivalCarry {
    pub play_time: types::PlayTime,
    pub language: types::options::Language,
    pub health: player::health::State,
    pub quake: effects::quake::State,
    pub enemy_staging: Option<EnemyStaging>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomGoal {
    Fresh,
    Seeded(Box<render::Palette>),
}

impl RoomGoal {
    pub(super) fn colours(&self) -> render::Palette {
        match self {
            Self::Fresh => render::Palette::BLACK,
            Self::Seeded(goal) => goal.as_ref().clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Continuation<Opening> {
    pub journey: flight::Journey,
    pub effects: ColourEffectsState,
    pub opening: Opening,
    pub arrival: ArrivalCarry,
    pub goal: RoomGoal,
}

impl Continuation<flow::modes::SavedOpeningMusic> {
    pub(crate) fn restore_music(
        self,
        content: &CheckpointContent,
    ) -> Result<Continuation<OpeningMusicState>, AdmissionFault> {
        Ok(Continuation {
            journey: self.journey,
            effects: self.effects,
            opening: self
                .opening
                .restore(&content.bank)
                .map_err(|_| AdmissionFault::Checkpoint(canonical::DecodeError::Refused))?,
            arrival: self.arrival,
            goal: self.goal,
        })
    }
}

struct IntroHandoff {
    continuation: Continuation<OpeningMusicState>,
    controls: types::save_files::ControlBindings,
}

impl Continuation<OpeningMusicState> {
    const fn starting_light(&self) -> Option<render::light::ScreenLight> {
        let flight::Stage::Flight(scenes::flight::state::State {
            stage: FlightStage::Starting,
            brightness,
            ..
        }) = self.journey.stage
        else {
            return None;
        };
        Some(brightness)
    }

    fn travelled(&mut self, journey: flight::Journey, opening: flow::modes::OpeningMusicState) {
        self.journey = journey;
        self.opening = opening;
    }

    #[must_use]
    fn after_intro(
        front: &front_end::State<OpeningMusicState>,
        handoff: &flow::modes::HandOn<()>,
        cartridge: &front_end::Cartridge,
        effects: effects::palette::Rules,
    ) -> Option<IntroHandoff> {
        let front_end::Mode::FlightToCeres = handoff.owner else {
            return None;
        };
        let front_end::State::Screens(front_end::Screens {
            screen: front_end::Screen::Intro(intro),
            enemy_staging,
            opening,
            ..
        }) = front
        else {
            return None;
        };
        let flow::modes::OpeningMusicPass::AwaitingPass = opening.pass() else {
            return None;
        };
        let journey = flight::Journey::after_intro(&intro.scene)?;
        let arrival = ArrivalCarry {
            play_time: cartridge.started()?.profile.play_time,
            language: intro.actors.entry.settings.language,
            health: intro.actors.rooms.as_ref()?.actor.health,
            enemy_staging: Some(*enemy_staging),
            quake: super::played::quake::AT_ARRIVAL,
        };
        Some(IntroHandoff {
            continuation: Self {
                journey,
                effects: ColourEffectsState::all_free(effects.places),
                arrival,
                goal: RoomGoal::Fresh,
                opening: opening.clone(),
            },
            controls: intro.actors.entry.controls,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub scene: scenes::flight::Rules,
    pub sprites: render::budget::Rules,
    pub effects: effects::palette::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        scene: scenes::flight::Rules::REFERENCE,
        sprites: render::budget::Rules::REFERENCE,
        effects: effects::palette::Rules::REFERENCE,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceFault {
    Checkpoint,
    Journey(flight::Fault),
    Sprites(super::sprite_budget::Refusal),
    Picture(crate::exact::art::VideoFault),
    ColourEffect(effects::palette::Unsupported),
    Cartridge(front_end::Fault),
}

#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub work: session::modes::WorkStart,
    pub end: scenes::menu::FrameEnd,
    pub load: flow::modes::MusicLoadTiming,
}

impl Cut {
    pub(in crate::production) const fn finishing(self) -> rooms::doors::Finishing {
        match self.end {
            scenes::menu::FrameEnd::NoneFinished => rooms::doors::Finishing::Overrun,
            scenes::menu::FrameEnd::OneFinished(_) | scenes::menu::FrameEnd::TwoFinished(_) => {
                rooms::doors::Finishing::Finished
            }
        }
    }
}

pub(super) struct FlightMachine<'a> {
    pub state: &'a mut Continuation<OpeningMusicState>,
    pub video: &'a mut Video,
    pub cartridge: Option<&'a mut front_end::Cartridge>,
    pub clock: &'a mut super::played::frame::State,
}

pub struct Assets {
    pub flight: CeresFlight,
    pub gunship: Gunship,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gunship {
    pub front: StationMap,
    pub rear: Vec<AffineTileIndex>,
    pub tiles: TileSheet,
}

impl Gunship {
    fn has_valid_layout(&self) -> bool {
        self.front.drawing.len() == AFFINE_DRAWING_CELLS
            && self.rear.len() == AFFINE_DRAWING_CELLS
            && STATION_PLANE_LAYOUT.can_accept(&self.tiles)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointContent {
    gunship: Gunship,
    flight: Flight,
    art: Art,
    effects: effects::palette::Rules,
    format: Format,
    bank: sound::MusicBank,
}

#[derive(Serialize)]
struct CheckpointWire<'a> {
    gunship: &'a Gunship,
    scene: &'a Scene,
    art: &'a Art,
    format: &'a Format,
    bank: &'a sound::MusicBank,
}

impl Serialize for CheckpointContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        CheckpointWire {
            gunship: &self.gunship,
            scene: &self.flight.scene,
            art: &self.art,
            format: &self.format,
            bank: &self.bank,
        }
        .serialize(serializer)
    }
}

impl CheckpointContent {
    #[must_use]
    pub fn new(
        Assets {
            flight: CeresFlight { scene, art },
            gunship,
        }: Assets,
        format: Format,
        rules: Rules,
        bank: sound::MusicBank,
    ) -> Self {
        Self {
            gunship,
            art,
            effects: rules.effects,
            flight: Flight {
                scene,
                rules: rules.scene,
                sprite_budget: rules.sprites,
            },
            format,
            bank,
        }
    }

    #[must_use]
    pub const fn scene(&self) -> &Scene {
        &self.flight.scene
    }

    #[must_use]
    pub const fn gunship(&self) -> &Gunship {
        &self.gunship
    }

    #[must_use]
    pub const fn art(&self) -> &Art {
        &self.art
    }

    #[must_use]
    pub const fn format(&self) -> &Format {
        &self.format
    }

    #[must_use]
    pub const fn rules(&self) -> Rules {
        Rules {
            scene: self.flight.rules,
            sprites: self.flight.sprite_budget,
            effects: self.effects,
        }
    }

    pub(super) fn advance(
        &self,
        FlightMachine {
            state,
            video,
            cartridge,
            clock,
        }: FlightMachine<'_>,
        cut: Cut,
    ) -> Result<flight::Report, AdvanceFault> {
        let mut journey = state.journey;
        let mut opening = state.opening.clone();
        let mut next_clock = *clock;
        let report = journey
            .step(
                flight::FlightWork {
                    clock: &mut next_clock,
                    opening: &mut opening,
                    scene: &self.flight,
                    bank: &self.bank,
                },
                cut,
            )
            .map_err(AdvanceFault::Journey)?;
        let candidate = self.next_cartridge(
            cartridge.as_deref(),
            save_work(state.journey.stage, journey.stage),
            cut,
        )?;
        if let Some(scene_report) = &report.scene {
            self.publish(video, &mut state.effects, scene_report)?;
        }
        state.travelled(journey, opening);
        clock.commit(next_clock);
        if let Some((target, next_cartridge)) = cartridge.zip(candidate) {
            target.commit(next_cartridge);
        }
        Ok(report)
    }

    fn publish(
        &self,
        video: &mut Video,
        places: &mut ColourEffectsState,
        report: &FlightReport,
    ) -> Result<(), AdvanceFault> {
        let mut initial = None;
        let requests = report
            .picture_requests
            .iter()
            .filter_map(|&request| self.request(video, &mut initial, request).transpose())
            .collect::<Result<_, _>>()?;
        if let Some(letter) = report.typed {
            tiles::station_letter(video, letter, &self.art).map_err(AdvanceFault::Picture)?;
        }
        let mut palette = initial
            .or_else(|| colours::read_palette(&video.memory.cgram))
            .ok_or(AdvanceFault::Checkpoint)?;
        effects::palette::play_cut(
            places,
            &mut palette,
            effects::palette::Cut {
                content: &self.art.effects,
                rules: self.effects,
                requests,
                finished_frames: 1,
            },
        )
        .map_err(AdvanceFault::ColourEffect)?;
        flight::publish(video, report).map_err(AdvanceFault::Sprites)?;
        video.batch.stage_palette(&palette);
        video.upload_cgram();
        Ok(())
    }

    fn request(
        &self,
        video: &mut Video,
        initial: &mut Option<render::Palette>,
        request: FlightPictureRequest,
    ) -> Result<Option<effects::palette::Request>, AdvanceFault> {
        match request {
            FlightPictureRequest::InstallFlightArt => {
                tiles::station_pages(
                    video,
                    &self.gunship.front,
                    &self.gunship.tiles,
                    &self.art.sprite_tiles,
                )
                .map_err(AdvanceFault::Picture)?;
                video.batch.registers.clear_gunship_flash();
                let _ = initial.replace(self.art.palette.clone());
                Ok(None)
            }
            FlightPictureRequest::ClearStationLabel => {
                tiles::clear_label(video).map_err(AdvanceFault::Picture)?;
                Ok(None)
            }
            FlightPictureRequest::ShowGunshipRear => {
                video.batch.registers.enable_gunship_flash();
                tiles::station_drawing(
                    video,
                    scenes::explosion::MapRegion::Upper,
                    &self.gunship.rear,
                )
                .map_err(AdvanceFault::Picture)?;
                Ok(None)
            }
            FlightPictureRequest::ColourEffect(effect) => Ok(Some(effect)),
        }
    }

    fn next_cartridge(
        &self,
        cartridge: Option<&front_end::Cartridge>,
        work: ::save_files::FrameOfWork,
        cut: Cut,
    ) -> Result<Option<front_end::Cartridge>, AdvanceFault> {
        let mut candidate = cartridge.cloned();
        if let Some(mounted) = &mut candidate {
            mounted
                .frame_end(&self.format, work, cut.end.cut())
                .map_err(AdvanceFault::Cartridge)?;
        }
        Ok(candidate)
    }

    fn begin_video(
        &self,
        world: &mut crate::State<OpeningMusicState>,
    ) -> Result<(), AdmissionFault> {
        let Some(crate::ModeState::CeresFlight(owners)) = &world.mode else {
            return Err(AdmissionFault::WrongScope);
        };
        let video = world
            .video
            .as_mut()
            .and_then(crate::VideoState::platform_mut)
            .ok_or(AdmissionFault::WrongScope)?;
        display::begin_ceres_flight(video, self.flight.sprite_budget, owners.starting_light());
        Ok(())
    }

    pub(super) fn validate(
        &self,
        state: &Continuation<OpeningMusicState>,
        video: Option<&Video>,
    ) -> Result<(), AdmissionFault> {
        use canonical::DecodeError::Refused;

        self.art
            .validate(&self.flight.scene)
            .map_err(|_| AdmissionFault::Checkpoint(Refused))?;
        effects::palette::check_state(&state.effects, &self.art.effects, self.effects)
            .map_err(|_| AdmissionFault::Checkpoint(Refused))?;
        let active = match state.journey.stage {
            flight::Stage::Flight(_) => flow::modes::Mode::FlightToCeres,
            flight::Stage::Arrival(_) => flow::modes::Mode::Arrival,
        };
        state
            .opening
            .validate(active, &self.bank)
            .map_err(|_| AdmissionFault::Checkpoint(Refused))?;
        if !self.gunship.has_valid_layout()
            || !matches!(video, Some(image) if image.has_sprite_rules(self.flight.sprite_budget))
            || state.journey.pending_arrival().is_some() != state.opening.pending_end().is_some()
        {
            Err(AdmissionFault::Checkpoint(Refused))
        } else {
            self.check_showing(state)
        }
    }

    fn check_showing(&self, state: &Continuation<OpeningMusicState>) -> Result<(), AdmissionFault> {
        use canonical::DecodeError::Refused;

        let flight::Stage::Flight(scene) = state.journey.stage else {
            return Ok(());
        };
        let art = &self.flight.scene;
        if matches!(scene.stage, FlightStage::Label(cursor) if art.label.showing(cursor).is_none())
            || matches!(scene.sprites.vortex.and_then(|vortex| vortex.cursor), Some(cursor) if art.vortex.showing(cursor).is_none())
        {
            Err(AdmissionFault::Checkpoint(Refused))
        } else {
            Ok(())
        }
    }
}

fn check_bank(
    opening: &front_end::CheckpointContent,
    flight: &CheckpointContent,
) -> Result<(), AdmissionFault> {
    if opening.format == flight.format && opening.scenes.music == flight.bank {
        Ok(())
    } else {
        Err(AdmissionFault::WrongScope)
    }
}

#[must_use]
pub const fn save_work(before: flight::Stage, after: flight::Stage) -> ::save_files::FrameOfWork {
    use ::save_files::{FlightFrame, FrameOfWork};
    use flight::Stage;

    match (before, after) {
        (Stage::Flight(_), Stage::Arrival(_)) => FrameOfWork::Flight(FlightFrame::HandsOn),
        (Stage::Flight(_), Stage::Flight(_)) => FrameOfWork::Flight(FlightFrame::Continues),
        (Stage::Arrival(_), _) => FrameOfWork::Arrival,
    }
}

struct FlightScope {
    content: Content,
    rules: super::Rules,
}

impl super::Context {
    pub(super) fn restore_flight_context(
        &self,
        flight: &CheckpointContent,
    ) -> Result<Box<Self>, AdmissionFault> {
        let FlightScope { content, rules } = self.for_flight(flight);
        let identity = super::Identity::new(&content, &rules)?;
        Ok(Box::new(Self {
            content,
            rules,
            identity,
        }))
    }

    fn for_flight(&self, flight: &CheckpointContent) -> FlightScope {
        let rules = super::Rules {
            ceres_flight: Some(flight.rules()),
            ..self.rules.after_opening()
        };
        let content = Content {
            scene: Some(SceneContent::CeresFlight(Box::new(flight.clone()))),
            ..self.content.clone()
        };
        FlightScope { content, rules }
    }
}

impl Production {
    pub fn enter_flight(
        &mut self,
        handoff: &flow::modes::HandOn<()>,
        flight: &CheckpointContent,
    ) -> Result<(), AdmissionFault> {
        let Some(SceneContent::FrontEnd(opening)) = &self.context.content.scene else {
            return Err(AdmissionFault::WrongScope);
        };
        systems::check_scope(self.selection(), systems::scene_selection())?;
        check_bank(opening, flight)?;
        let IntroHandoff {
            continuation,
            controls,
        } = Continuation::after_intro(
            self.front_end().ok_or(AdmissionFault::WrongScope)?,
            handoff,
            self.state
                .cartridge
                .as_deref()
                .ok_or(AdmissionFault::WrongScope)?,
            flight.effects,
        )
        .ok_or(AdmissionFault::WrongScope)?;
        let mut world = Box::new(crate::State {
            mode: Some(crate::ModeState::CeresFlight(Box::new(continuation))),
            ..self.state.as_ref().clone()
        });
        world
            .cartridge
            .as_mut()
            .and_then(|cartridge| cartridge.state.run.as_mut())
            .ok_or(AdmissionFault::WrongScope)?
            .profile
            .follow_controls(controls);
        flight.begin_video(&mut world)?;
        let FlightScope { content, rules } = self.context.for_flight(flight);
        let next = Self::admit(world, self.selection(), content, rules)?;
        self.commit(next);
        Ok(())
    }

    pub fn seed_flight(
        owners: Continuation<OpeningMusicState>,
        clock: super::played::frame::State,
        flight: CheckpointContent,
    ) -> Result<Self, AdmissionFault> {
        let rules = super::Rules {
            ceres_flight: Some(flight.rules()),
            ..super::Rules::default()
        };
        let mut world = crate::State {
            mode: Some(crate::ModeState::CeresFlight(Box::new(owners))),
            video: Some(Box::<Video>::default().into()),
            frame_clock: Some(clock),
            ..crate::State::default()
        };
        flight.begin_video(&mut world)?;
        Self::admit_scene_state(world, SceneContent::CeresFlight(Box::new(flight)), rules)
    }

    #[must_use]
    pub fn flight(&self) -> Option<&Continuation<OpeningMusicState>> {
        let crate::ModeState::CeresFlight(state) = self.state.mode.as_ref()? else {
            return None;
        };
        Some(state)
    }

    pub fn advance_flight(&mut self, cut: Cut) -> Result<flight::Report, AdvanceFault> {
        match self.advance(SceneFrame::CeresFlight(cut).into()) {
            Ok(super::Bus {
                scene: Some(SceneOutputs::CeresFlight(report)),
                ..
            }) => Ok(*report),
            Err(ProductionFault::Unsupported(Unsupported::CeresFlight(fault))) => Err(fault),
            _ => Err(AdvanceFault::Checkpoint),
        }
    }
}
