use crate::World;
use enum_map::{Enum, EnumMap};

use super::{
    AdmissionFault, AppearanceContent, CameraRules, ProductionFault, Unsupported, animation,
    camera_semantic,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum System {
    Appearance,
    Camera,
}

pub type Selection = EnumMap<System, bool>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub appearance: Option<Box<AppearanceContent>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub appearance: Option<samus_appearance::Rules>,
    pub camera: Option<CameraRules>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Borrowed<'a> {
    pub appearance: Option<&'a samus_appearance::Frame>,
    pub camera: Option<&'a world_camera::Frame<'a>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput<'a> {
    pub borrowed: Borrowed<'a>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bus {
    pub appearance: Option<samus_appearance::FrameOutputs>,
}

const ORDER: [System; 2] = [System::Appearance, System::Camera];

pub(super) fn validate(
    world: &World,
    selection: Selection,
    content: &Content,
    rules: &Rules,
) -> Result<(), AdmissionFault> {
    if !selection.iter().any(|(_, &selected)| selected) {
        return Err(AdmissionFault::EmptySelection);
    }
    for system in ORDER.into_iter().filter(|system| selection[*system]) {
        let (has_state, has_content, has_rules) = match system {
            System::Appearance => (
                world.appearance.is_some(),
                content.appearance.is_some(),
                rules.appearance.is_some(),
            ),
            System::Camera => (world.camera.is_some(), true, rules.camera.is_some()),
        };
        if !has_state {
            return Err(AdmissionFault::MissingSystemState(system));
        }
        if !has_content || !has_rules {
            return Err(AdmissionFault::MissingSystemContext(system));
        }
    }
    Ok(())
}

pub(super) fn advance(
    world: &mut World,
    selection: Selection,
    content: &Content,
    rules: &Rules,
    input: FrameInput<'_>,
) -> Result<Bus, ProductionFault> {
    let mut bus = Bus::default();
    for system in ORDER.into_iter().filter(|system| selection[*system]) {
        step(system, world, content, rules, input.borrowed, &mut bus)?;
    }
    Ok(bus)
}

fn step(
    system: System,
    world: &mut World,
    content: &Content,
    rules: &Rules,
    borrowed: Borrowed<'_>,
    bus: &mut Bus,
) -> Result<(), ProductionFault> {
    let missing = ProductionFault::Unsupported(Unsupported::MissingSystemInput(system));
    match system {
        System::Appearance => {
            let (Some(state), Some(content), Some(rules)) = (
                world.appearance.as_mut(),
                content.appearance.as_deref(),
                rules.appearance.as_ref(),
            ) else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = borrowed.appearance.ok_or(missing)?;
            bus.appearance = Some(
                animation::play(state, content, rules, frame)
                    .map_err(ProductionFault::Appearance)?,
            );
        }
        System::Camera => {
            let (Some(state), Some(rules)) = (world.camera.as_mut(), rules.camera.as_ref()) else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = borrowed.camera.ok_or(missing)?;
            camera_semantic::step(state, rules.get(), frame);
        }
    }
    Ok(())
}

impl super::Production {
    pub fn admit_world(
        world: World,
        selection: Selection,
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit(
            super::ProductionSeed::Systems(Box::new(world), selection),
            super::ProductionContent::Systems(Box::new(content)),
            super::ProductionRules::Systems(Box::new(rules)),
        )
    }

    #[must_use]
    pub const fn world(&self) -> Option<&World> {
        if let crate::state::owned::OwnedState::Systems { world, .. } = &self.state {
            Some(world)
        } else {
            None
        }
    }
}
