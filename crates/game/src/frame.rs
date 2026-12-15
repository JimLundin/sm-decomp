#[path = "frame/zebes.rs"]
pub mod zebes;

use crate::State;
use enum_map::{Enum, EnumMap};
use player::appearance;
use player::movement::MovementRules;

use super::{
    AdmissionFault, AppearanceContent, ProductionFault, Unsupported, animation, connected, movement,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum System {
    Movement,
    Hud,
    Appearance,
    Camera,
}

pub type Selection = EnumMap<System, bool>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub movement: Option<Box<super::MovementContent>>,
    pub appearance: Option<Box<AppearanceContent>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: player::movement::MovementRules,
    pub appearance: player::appearance::AppearanceRules,
    pub camera: camera::Rules,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            movement: MovementRules::default(),
            appearance: appearance::AppearanceRules::VANILLA,
            camera: camera::Rules::REFERENCE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Borrowed<'a> {
    pub movement: Option<MovementFrame<'a>>,
    pub connected: Option<connected::FrameInput<'a>>,
    pub appearance: Option<&'a player::appearance::AppearanceFrame>,
    pub camera: Option<&'a camera::Frame<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct MovementFrame<'a> {
    pub inputs: super::MovementInputs,
    pub world: &'a super::world::MovementWorld,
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bus {
    pub movement: Option<player::movement::Outcome>,
    pub appearance: Option<player::appearance::FrameOutputs>,
}

const ROOM_ORDER: &[System] = &[
    System::Movement,
    System::Hud,
    System::Appearance,
    System::Camera,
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
            System::Hud => (world.hud.is_some(), true),
            System::Appearance => (world.appearance.is_some(), content.appearance.is_some()),
            System::Camera => (world.camera.is_some(), true),
        };
        if !has_state {
            return Err(AdmissionFault::MissingSystemState(system));
        }
        if !has_content {
            return Err(AdmissionFault::MissingSystemContent(system));
        }
    }
    let connected = selection[System::Movement] && world.playing.is_some();
    if let Some(movement) = content.movement.as_deref()
        && let Some(samus) = world.movement
        && selection[System::Movement]
    {
        movement.validate()?;
        if !connected && movement.pose(samus.pose).is_none() {
            return Err(AdmissionFault::MissingPose(samus.pose));
        }
    }
    if (connected && !selection[System::Appearance]) || (selection[System::Hud] && !connected) {
        return Err(AdmissionFault::Connected(connected::Fault::Family));
    }
    if connected {
        connected::validate(world, content).map_err(AdmissionFault::Connected)?;
    }
    Ok(())
}

pub(super) struct FrameWork<'a> {
    pub(super) content: &'a Content,
    pub(super) rules: &'a Rules,
    pub(super) borrowed: Borrowed<'a>,
}

impl FrameWork<'_> {
    pub(super) fn advance(
        &self,
        world: &mut State,
        selection: Selection,
    ) -> Result<Bus, ProductionFault> {
        if selection[System::Movement] && world.playing.is_some() {
            let frame = self.borrowed.connected.ok_or(ProductionFault::Unsupported(
                Unsupported::MissingSystemInput(System::Movement),
            ))?;
            return connected::frame(world, selection, self.content, self.rules, frame)
                .map_err(ProductionFault::Connected);
        }
        let mut bus = Bus::default();
        for system in ROOM_ORDER
            .iter()
            .copied()
            .filter(|system| selection[*system])
        {
            step(system, world, self, &mut bus)?;
        }
        Ok(bus)
    }
}

fn step(
    system: System,
    world: &mut State,
    work: &FrameWork<'_>,
    bus: &mut Bus,
) -> Result<(), ProductionFault> {
    let missing = ProductionFault::Unsupported(Unsupported::MissingSystemInput(system));
    match system {
        System::Movement => {
            let (Some(state), Some(content)) =
                (world.movement.as_mut(), work.content.movement.as_deref())
            else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = work.borrowed.movement.ok_or(missing)?;
            bus.movement = Some(
                movement::advance_scoped(
                    state,
                    content,
                    &work.rules.movement,
                    &frame.inputs,
                    &frame.world.room(),
                )?
                .map_err(ProductionFault::Movement)?,
            );
        }
        System::Hud => return Err(ProductionFault::WrongScope),
        System::Appearance => {
            let (Some(state), Some(content)) = (
                world.appearance.as_mut(),
                work.content.appearance.as_deref(),
            ) else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = work.borrowed.appearance.ok_or(missing)?;
            bus.appearance = Some(
                animation::play(state, content, &work.rules.appearance, frame)
                    .map_err(ProductionFault::Appearance)?,
            );
        }
        System::Camera => {
            let Some(state) = world.camera.as_mut() else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = work.borrowed.camera.ok_or(missing)?;
            super::camera_semantic::step(state, &work.rules.camera, frame);
        }
    }
    Ok(())
}

impl super::Production {
    pub fn admit_world(
        world: State,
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
    pub const fn world(&self) -> Option<&State> {
        if let crate::state::owned::OwnedState::Systems { world, .. } = &self.state {
            Some(world)
        } else {
            None
        }
    }
}
