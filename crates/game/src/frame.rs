#[path = "frame/zebes.rs"]
pub mod zebes;

use crate::State;
use enum_map::{Enum, EnumMap};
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
}

pub type Selection = EnumMap<System, bool>;

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub movement: Option<Box<super::MovementContent>>,
    pub appearance: Option<Box<AppearanceContent>>,
    pub audio: Option<Box<super::audio::Content>>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
    pub camera: camera::Rules,
    pub progress: session::progress::Rules,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            movement: MovementRules::default(),
            appearance: appearance::AppearanceRules::VANILLA,
            camera: camera::Rules::REFERENCE,
            progress: session::progress::Rules::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Borrowed<'a> {
    pub movement: Option<MovementFrame<'a>>,
    pub appearance: Option<&'a player::appearance::AppearanceFrame>,
    pub camera: Option<&'a camera::Frame<'a>>,
    pub progress: Option<&'a [session::progress::Report]>,
    pub audio: Option<AudioFrame<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct MovementFrame<'a> {
    pub inputs: super::MovementInputs,
    pub world: &'a super::world::MovementWorld,
}

#[derive(Clone, Copy, Debug)]
pub struct AudioFrame<'a> {
    pub offers: &'a [sound::Offer],
    pub cadence: sound::frame::FrameCadence,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput<'a> {
    pub borrowed: Borrowed<'a>,
}

impl<'a> From<MovementFrame<'a>> for super::AdvanceInput<'a> {
    fn from(frame: MovementFrame<'a>) -> Self {
        Self::Systems(FrameInput {
            borrowed: Borrowed {
                movement: Some(frame),
                ..Borrowed::default()
            },
        })
    }
}

impl<'a> From<AudioFrame<'a>> for super::AdvanceInput<'a> {
    fn from(frame: AudioFrame<'a>) -> Self {
        Self::Systems(FrameInput {
            borrowed: Borrowed {
                audio: Some(frame),
                ..Borrowed::default()
            },
        })
    }
}

impl<'a> From<&'a [session::progress::Report]> for super::AdvanceInput<'a> {
    fn from(reports: &'a [session::progress::Report]) -> Self {
        Self::Systems(FrameInput {
            borrowed: Borrowed {
                progress: Some(reports),
                ..Borrowed::default()
            },
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bus {
    pub movement: Option<player::movement::Outcome>,
    pub appearance: Option<player::appearance::FrameOutputs>,
    pub progress: Option<session::progress::Asked>,
}

const ROOM_ORDER: &[System] = &[
    System::Movement,
    System::Appearance,
    System::Camera,
    System::Progress,
    System::Audio,
];

pub(super) fn validate(
    world: &State,
    selection: Selection,
    content: &Content,
) -> Result<(), AdmissionFault> {
    if !selection.iter().any(|(_, &selected)| selected) {
        return Err(AdmissionFault::EmptySelection);
    }
    for (system, &selected) in &selection {
        if !selected {
            continue;
        }
        let (has_state, has_content) = match system {
            System::Movement => (world.movement.is_some(), content.movement.is_some()),
            System::Appearance => (world.appearance.is_some(), content.appearance.is_some()),
            System::Camera => (world.camera.is_some(), true),
            System::Progress => (world.progress.is_some(), true),
            System::Audio => (world.audio.is_some(), content.audio.is_some()),
        };
        if !has_state {
            return Err(AdmissionFault::MissingSystemState(system));
        }
        if !has_content {
            return Err(AdmissionFault::MissingSystemContent(system));
        }
    }
    if let Some(movement) = content.movement.as_deref()
        && let Some(samus) = world.movement
        && selection[System::Movement]
    {
        movement.validate()?;
        if movement.pose(samus.pose).is_none() {
            return Err(AdmissionFault::MissingPose(samus.pose));
        }
    }
    if let Some(content) = content.audio.as_deref()
        && let Some(state) = world.audio.as_deref()
        && selection[System::Audio]
    {
        super::audio::validate(state, content)?;
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct FrameWork<'a> {
    movement: Option<(
        &'a mut player::movement::Samus,
        &'a super::MovementContent,
        &'a MovementRules,
    )>,
    appearance: Option<(
        &'a mut appearance::AppearanceState,
        &'a AppearanceContent,
        &'a appearance::AppearanceRules,
    )>,
    camera: Option<(&'a mut camera::Camera, &'a camera::Rules)>,
    progress: Option<(
        &'a mut session::progress::Progress,
        &'a session::progress::Rules,
    )>,
    audio: Option<(&'a mut sound::State, &'a super::audio::Content)>,
}

impl<'a> FrameWork<'a> {
    pub(super) fn systems(world: &'a mut State, content: &'a Content, rules: &'a Rules) -> Self {
        Self {
            movement: world
                .movement
                .as_mut()
                .zip(content.movement.as_deref())
                .map(|(state, content)| (state, content, &rules.movement)),
            appearance: world
                .appearance
                .as_mut()
                .zip(content.appearance.as_deref())
                .map(|(state, content)| (state, content, &rules.appearance)),
            camera: world.camera.as_mut().map(|state| (state, &rules.camera)),
            progress: world
                .progress
                .as_mut()
                .map(|state| (state, &rules.progress)),
            audio: world.audio.as_deref_mut().zip(content.audio.as_deref()),
        }
    }

    pub(super) fn movement(
        state: &'a mut player::movement::Samus,
        content: &'a super::MovementContent,
        rules: &'a MovementRules,
        frame: MovementFrame<'_>,
    ) -> Result<player::movement::Outcome, ProductionFault> {
        let work = Self {
            movement: Some((state, content, rules)),
            ..Self::default()
        };
        let borrowed = Borrowed {
            movement: Some(frame),
            ..Borrowed::default()
        };
        work.advance(
            Selection::from_fn(|system| system == System::Movement),
            borrowed,
        )?
        .movement
        .ok_or(ProductionFault::WrongScope)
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
        work.advance(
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

    pub(super) fn audio(
        state: &'a mut sound::State,
        content: &'a super::audio::Content,
        frame: AudioFrame<'_>,
    ) -> Result<(), ProductionFault> {
        let work = Self {
            audio: Some((state, content)),
            ..Self::default()
        };
        let borrowed = Borrowed {
            audio: Some(frame),
            ..Borrowed::default()
        };
        work.advance(
            Selection::from_fn(|system| system == System::Audio),
            borrowed,
        )?;
        Ok(())
    }

    pub(super) fn advance(
        mut self,
        selection: Selection,
        borrowed: Borrowed<'_>,
    ) -> Result<Bus, ProductionFault> {
        let mut bus = Bus::default();
        for system in ROOM_ORDER
            .iter()
            .copied()
            .filter(|system| selection[*system])
        {
            self.step(system, borrowed, &mut bus)?;
        }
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
                let (state, content, rules) =
                    self.movement.take().ok_or(ProductionFault::WrongScope)?;
                let frame = borrowed.movement.ok_or(missing)?;
                bus.movement = Some(
                    movement::advance_scoped(
                        state,
                        (content, rules),
                        &frame.inputs,
                        &frame.world.room(),
                    )?
                    .map_err(ProductionFault::Movement)?,
                );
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
                super::camera_semantic::step(state, rules, borrowed.camera.ok_or(missing)?);
            }
            System::Progress => {
                let (state, rules) = self.progress.take().ok_or(ProductionFault::WrongScope)?;
                bus.progress = Some(state.apply(rules, borrowed.progress.ok_or(missing)?));
            }
            System::Audio => {
                let (state, content) = self.audio.take().ok_or(ProductionFault::WrongScope)?;
                let frame = borrowed.audio.ok_or(missing)?;
                super::audio::play(state, content, frame.offers, frame.cadence);
            }
        }
        Ok(())
    }
}

impl super::Production {
    pub fn admit_world(
        world: State,
        selection: Selection,
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit(
            super::OwnedState::Systems {
                world: Box::new(world),
                selection,
            },
            super::ProductionContent::Systems(Box::new(content)),
            super::ProductionRules::Systems(Box::new(rules)),
        )
    }

    #[must_use]
    pub const fn world(&self) -> Option<&State> {
        if let crate::state::owned::OwnedState::Systems { world, .. } = &self.state {
            Some(world)
        } else {
            None
        }
    }
}
