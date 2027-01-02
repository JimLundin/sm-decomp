use super::{
    AdmissionFault, Admitted, Bus, Content, FrameInput, FrameWork, ProductionFault, ProgressScope,
    Rules, SceneContent, SceneFrame, SceneOutputs, Selection, System, Unsupported, blackout,
    departure, escape_departure, front_end, landing_site, played,
};
use crate::production::{
    Context, Production,
    escape_departure::{Journey, Output},
    scope::Carried,
};
use crate::state::video::Video;
use crate::{ModeState, State, VideoState};
use flow::modes::OpeningMusicState;
use session::progress::Progress;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Scope {
    scene: Scene,
    pub video: Box<Video>,
    pub clock: played::frame::State,
    pub progress: Progress,
    pub selection: Selection,
    pub carried: Carried,
    pub shots: Option<Box<projectiles::State>>,
    pub figure: Option<player::appearance::Figure>,
    spare: Option<Box<front_end::Cartridge>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Scene {
    Mounted {
        state: Journey,
        cartridge: Box<front_end::Cartridge>,
        content: Arc<escape_departure::Content>,
        rules: departure::Rules,
    },
    Departure(
        Box<departure::Run>,
        Arc<departure::Content>,
        departure::Rules,
    ),
    Zebes(
        Box<played::zebes::State>,
        Arc<data::assets::zebes::Zebes>,
        departure::CinematicRules,
    ),
    LandingSite(
        Box<landing_site::Run>,
        Arc<data::assets::landing_site::Graphics>,
    ),
}

struct Platform<'a> {
    video: Option<&'a Video>,
    cartridge: &'a mut Option<Box<front_end::Cartridge>>,
}

impl Scene {
    fn bind(
        state: escape_departure::State,
        content: SceneContent,
        platform: &mut Platform<'_>,
        rules: &Rules,
    ) -> Result<Self, AdmissionFault> {
        match (state, content) {
            (escape_departure::State::Shaft(shaft), SceneContent::Escape(assets)) => {
                Self::mount(Journey::Shaft(shaft), platform, assets, rules.departure)
            }
            (escape_departure::State::Cinematics(run), SceneContent::Escape(assets)) => {
                Self::mount(Journey::Cinematics(run), platform, assets, rules.departure)
            }
            (escape_departure::State::Departure(run), SceneContent::Departure(assets)) => {
                run.validate(platform.video, &assets, rules.departure)
                    .map_err(AdmissionFault::Departure)?;
                Ok(Self::Departure(run, Arc::from(assets), rules.departure))
            }
            (escape_departure::State::Zebes(run), SceneContent::Zebes(assets))
                if Video::has_valid_image(platform.video) =>
            {
                run.validate(&assets, rules.zebes)
                    .map_err(AdmissionFault::Zebes)?;
                Ok(Self::Zebes(run, Arc::from(assets), rules.zebes))
            }
            (escape_departure::State::LandingSite(run), SceneContent::LandingSite(assets))
                if Video::has_valid_image(platform.video) =>
            {
                Ok(Self::LandingSite(run, Arc::from(assets)))
            }
            _ => Err(AdmissionFault::WrongScope),
        }
    }

    fn mount(
        state: Journey,
        platform: &mut Platform<'_>,
        assets: Box<escape_departure::Content>,
        rules: departure::Rules,
    ) -> Result<Self, AdmissionFault> {
        let cartridge = platform
            .cartridge
            .take()
            .ok_or(AdmissionFault::WrongScope)?;
        state.validate(
            blackout::MachineView {
                video: platform.video,
                cartridge: &cartridge,
            },
            &assets,
            rules,
        )?;
        Ok(Self::Mounted {
            state,
            cartridge,
            content: Arc::from(assets),
            rules,
        })
    }

    fn snapshot(&self) -> escape_departure::State {
        match self {
            Self::Mounted {
                state: Journey::Shaft(shaft),
                ..
            } => escape_departure::State::Shaft(shaft.clone()),
            Self::Mounted {
                state: Journey::Cinematics(run),
                ..
            } => escape_departure::State::Cinematics(run.clone()),
            Self::Departure(run, ..) => escape_departure::State::Departure(run.clone()),
            Self::Zebes(run, ..) => escape_departure::State::Zebes(run.clone()),
            Self::LandingSite(run, _) => escape_departure::State::LandingSite(run.clone()),
        }
    }

    fn advance(
        &mut self,
        screen: played::frame::Screen<'_>,
        progress: &Progress,
        input: SceneFrame<'_>,
    ) -> Result<Output, ProductionFault> {
        match (self, input) {
            (
                Self::Mounted {
                    state,
                    cartridge,
                    content,
                    rules,
                },
                SceneFrame::Departure(cut),
            ) => state.advance(
                blackout::MachineWork {
                    video: screen.video,
                    cartridge,
                    clock: screen.clock,
                },
                escape_departure::Scope {
                    progress,
                    content,
                    rules: *rules,
                },
                cut.clone(),
            ),
            (Self::Departure(run, content, rules), SceneFrame::Departure(cut)) => run
                .advance(
                    screen,
                    departure::Scope {
                        progress,
                        content,
                        rules: *rules,
                    },
                    cut.clone(),
                )
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Departure(fault))),
            (Self::Zebes(run, content, rules), SceneFrame::Zebes(cut)) => run
                .advance(
                    screen,
                    content,
                    played::zebes::Frame {
                        rules: *rules,
                        cut,
                        capacity: progress.inventory.supplies.energy_capacity,
                    },
                )
                .map(|out| Output::Zebes(Box::new(out)))
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Zebes(fault))),
            (Self::LandingSite(run, content), SceneFrame::LandingSite(work)) => run
                .advance(screen, content, work)
                .map(|()| Output::LandingSite)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::LandingSite(fault))),
            _ => Err(ProductionFault::WrongScope),
        }
    }
}

impl Scope {
    pub(super) fn admit(
        state: escape_departure::State,
        world: State<OpeningMusicState>,
        selection: Selection,
        inputs: &mut Context,
    ) -> Result<Admitted, AdmissionFault> {
        let wrong = || AdmissionFault::WrongScope;
        let progress = world.progress.ok_or_else(wrong)?;
        let clock = world.frame_clock.ok_or_else(wrong)?;
        let mut spare = world.cartridge;
        let video = world.video.and_then(VideoState::into_platform);
        let content = inputs
            .content
            .scene
            .take()
            .ok_or(AdmissionFault::MissingSystemContent(System::Scene))?;
        let mut platform = Platform {
            video: video.as_deref(),
            cartridge: &mut spare,
        };
        let scene = Scene::bind(state, content, &mut platform, &inputs.rules)?;
        let carried = Carried {
            movement: world.movement,
            appearance: world.appearance,
            camera: world.camera,
            audio: world.audio,
        };
        Ok(Admitted::Escape(Box::new(Self {
            scene,
            video: video.ok_or_else(wrong)?,
            clock,
            progress,
            selection,
            carried,
            shots: world.projectiles,
            figure: world.figure,
            spare,
        })))
    }

    pub(super) fn cartridge(&self) -> Option<&front_end::Cartridge> {
        if let Scene::Mounted { cartridge, .. } = &self.scene {
            return Some(cartridge);
        }
        self.spare.as_deref()
    }

    pub(super) fn checkpoint(&self) -> State<OpeningMusicState> {
        State {
            mode: Some(ModeState::Escape(Box::new(self.scene.snapshot()))),
            movement: self.carried.movement,
            appearance: self.carried.appearance,
            camera: self.carried.camera,
            audio: self.carried.audio.clone(),
            figure: self.figure,
            progress: Some(self.progress.clone()),
            projectiles: self.shots.clone(),
            video: Some(self.video.clone().into()),
            cartridge: self.cartridge().cloned().map(Box::new),
            frame_clock: Some(self.clock),
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let mut next = self.clone();
        let bus = next.before_scene(inputs, input)?;
        let cut = input.scene.ok_or(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene),
        ))?;
        let screen = played::frame::Screen {
            video: &mut next.video,
            clock: &mut next.clock,
        };
        let output = next.scene.advance(screen, &next.progress, cut)?;
        *self = next;
        Ok(Bus {
            scene: Some(SceneOutputs::Escape(output)),
            ..bus
        })
    }

    fn before_scene(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        if self.selection == super::scene_selection() {
            input.require_separate()?;
            Ok(Bus::default())
        } else if super::is_scene_pair(self.selection) {
            ProgressScope::new(&mut self.progress, &inputs.rules.progress).advance(input)
        } else {
            self.mixed(inputs, input)
        }
    }

    fn mixed(&mut self, inputs: &Context, input: FrameInput<'_>) -> Result<Bus, ProductionFault> {
        let mut selection = self.selection;
        selection.remove(System::Scene);
        let mut world = State {
            movement: self.carried.movement,
            appearance: self.carried.appearance,
            camera: self.carried.camera,
            audio: self.carried.audio.take(),
            figure: self.figure,
            progress: Some(self.progress.clone()),
            ..State::default()
        };
        let bus = FrameWork::systems(&mut world, &inputs.content, &inputs.rules)
            .advance(selection, input)?;
        self.carried = Carried {
            movement: world.movement,
            appearance: world.appearance,
            camera: world.camera,
            audio: world.audio,
        };
        self.figure = world.figure;
        self.progress = world.progress.ok_or(ProductionFault::WrongScope)?;
        Ok(bus)
    }
}

impl Content {
    pub(in crate::production) fn install_escape(&mut self, scope: &Scope) {
        self.scene = Some(match &scope.scene {
            Scene::Mounted { content, .. } => SceneContent::Escape(Box::new((**content).clone())),
            Scene::Departure(_, assets, _) => SceneContent::Departure(Box::new((**assets).clone())),
            Scene::Zebes(_, assets, _) => SceneContent::Zebes(Box::new((**assets).clone())),
            Scene::LandingSite(_, assets) => {
                SceneContent::LandingSite(Box::new((**assets).clone()))
            }
        });
    }
}

impl Production {
    pub(in crate::production) fn escape_scope(&self) -> Option<&Scope> {
        let Admitted::Escape(scope) = &self.admitted else {
            return None;
        };
        Some(scope)
    }

    fn carried_escape(&self) -> Option<&escape_departure::State> {
        let ModeState::Escape(state) = self.mode()? else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn escape_shaft(&self) -> Option<&escape_departure::Shaft> {
        if let Some(escape_departure::State::Shaft(shaft)) = self.carried_escape() {
            return Some(shaft);
        }
        let Scene::Mounted {
            state: Journey::Shaft(shaft),
            ..
        } = &self.escape_scope()?.scene
        else {
            return None;
        };
        Some(shaft)
    }

    #[must_use]
    pub fn escape_content(&self) -> Option<&escape_departure::Content> {
        if let (Some(_), Some(SceneContent::Escape(assets))) =
            (self.carried_escape(), &self.content().scene)
        {
            return Some(assets);
        }
        let Scene::Mounted { content, .. } = &self.escape_scope()?.scene else {
            return None;
        };
        Some(content)
    }

    #[must_use]
    pub fn departure(&self) -> Option<&departure::Run> {
        if let Some(
            escape_departure::State::Cinematics(run) | escape_departure::State::Departure(run),
        ) = self.carried_escape()
        {
            return Some(run);
        }
        match &self.escape_scope()?.scene {
            Scene::Mounted {
                state: Journey::Cinematics(run),
                ..
            }
            | Scene::Departure(run, ..) => Some(run),
            Scene::Mounted {
                state: Journey::Shaft(_),
                ..
            }
            | Scene::Zebes(..)
            | Scene::LandingSite(..) => None,
        }
    }

    #[must_use]
    pub fn departure_content(&self) -> Option<&departure::Content> {
        if let Scene::Departure(_, assets, _) = &self.escape_scope()?.scene {
            return Some(assets);
        }
        Some(&self.escape_content()?.departure)
    }

    #[must_use]
    pub fn zebes(&self) -> Option<&played::zebes::State> {
        let Scene::Zebes(state, ..) = &self.escape_scope()?.scene else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn landing_site(&self) -> Option<&landing_site::Run> {
        let Scene::LandingSite(run, _) = &self.escape_scope()?.scene else {
            return None;
        };
        Some(run)
    }
}
