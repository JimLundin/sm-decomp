#[path = "frame/zebes.rs"]
pub mod zebes;

use crate::World;
use enum_map::{Enum, EnumMap};

use super::{
    AdmissionFault, AppearanceContent, ProductionFault, Unsupported, animation, camera_semantic,
    connected, movement, save_files,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum System {
    Movement,
    Hud,
    Appearance,
    Camera,
    Cartridge,
}

pub type Selection = EnumMap<System, bool>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub movement: Option<Box<super::MovementContent>>,
    pub save_files: Option<Box<crate::exact::save_files::Format>>,
    pub appearance: Option<Box<AppearanceContent>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: samus_movement::Rules,
    pub appearance: samus_appearance::Rules,
    pub camera: world_camera::Rules,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            movement: samus_movement::Rules::default(),
            appearance: samus_appearance::Rules::VANILLA,
            camera: world_camera::Rules::REFERENCE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Borrowed<'a> {
    pub movement: Option<MovementFrame<'a>>,
    pub connected: Option<connected::FrameInput<'a>>,
    pub appearance: Option<&'a samus_appearance::Frame>,
    pub camera: Option<&'a world_camera::Frame<'a>>,
    pub save_files: Option<save_files::Input<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct MovementFrame<'a> {
    pub inputs: super::MovementInputs,
    pub world: super::world::Admitted<'a>,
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
    pub movement: Option<samus_movement::Outcome>,
    pub save_files: Option<Box<save_files::Output>>,
    pub appearance: Option<samus_appearance::FrameOutputs>,
}

const ROOM_ORDER: &[System] = &[
    System::Movement,
    System::Hud,
    System::Appearance,
    System::Camera,
];

pub(super) fn validate(
    world: &World,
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
            System::Cartridge => (world.cartridge.is_some(), content.save_files.is_some()),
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
        if world.playing.is_some() {
            if !selection[System::Appearance] {
                return Err(AdmissionFault::Connected(connected::Fault::Family));
            }
            connected::validate(world, content).map_err(AdmissionFault::Connected)?;
        } else if movement.pose(samus.pose).is_none() {
            return Err(AdmissionFault::MissingPose(samus.pose));
        }
    }
    if selection[System::Hud] && (!selection[System::Movement] || world.playing.is_none()) {
        return Err(AdmissionFault::Connected(connected::Fault::Family));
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
    let mut bus = if selection[System::Movement] && world.playing.is_some() {
        let frame = input
            .borrowed
            .connected
            .ok_or(ProductionFault::Unsupported(
                Unsupported::MissingSystemInput(System::Movement),
            ))?;
        connected::frame(world, selection, content, rules, frame)
            .map_err(ProductionFault::Connected)?
    } else {
        let mut bus = Bus::default();
        for system in ROOM_ORDER
            .iter()
            .copied()
            .filter(|system| selection[*system])
        {
            step(system, world, content, rules, input.borrowed, &mut bus)?;
        }
        bus
    };
    if selection[System::Cartridge] {
        step(
            System::Cartridge,
            world,
            content,
            rules,
            input.borrowed,
            &mut bus,
        )?;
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
        System::Movement => {
            let (Some(state), Some(content)) =
                (world.movement.as_mut(), content.movement.as_deref())
            else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = borrowed.movement.ok_or(missing)?;
            bus.movement = Some(
                movement::advance_scoped(
                    state,
                    content,
                    &rules.movement,
                    &frame.inputs,
                    &frame.world,
                )?
                .map_err(ProductionFault::Movement)?,
            );
        }
        System::Hud => return Err(ProductionFault::WrongScope),
        System::Appearance => {
            let (Some(state), Some(content)) =
                (world.appearance.as_mut(), content.appearance.as_deref())
            else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = borrowed.appearance.ok_or(missing)?;
            bus.appearance = Some(
                animation::play(state, content, &rules.appearance, frame)
                    .map_err(ProductionFault::Appearance)?,
            );
        }
        System::Camera => {
            let Some(state) = world.camera.as_mut() else {
                return Err(ProductionFault::WrongScope);
            };
            let frame = borrowed.camera.ok_or(missing)?;
            camera_semantic::step(state, &rules.camera, frame);
        }
        System::Cartridge => {
            let (Some(state), Some(format)) =
                (world.cartridge.as_mut(), content.save_files.as_deref())
            else {
                return Err(ProductionFault::WrongScope);
            };
            let input = borrowed.save_files.ok_or(missing)?;
            bus.save_files = Some(Box::new(state.advance(format, input).map_err(|fault| {
                ProductionFault::Unsupported(Unsupported::SaveFiles(fault))
            })?));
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
