//! Concrete input and output boundaries for existing clean production entries.

use super::{
    AdmissionFault, AdvanceInput, ProductionContent, ProductionFault, ProductionOutputs,
    ProductionRules, ProductionSeed, Unsupported,
};
use crate::state::owned::OwnedState;
use canonical::model::Model;
use core::num::Wrapping;
use types::Parts;

/// Complete passage state, including the scene the passage retains and moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageState {
    /// Play or the complete retained passage phase.
    pub doors: world_doors::Doors,
    /// Carried player/view positions and all current and target colours.
    pub scene: world_doors::Scene,
}

/// One independently admitted block entry.
#[derive(Clone, Copy)]
pub enum BlocksInput<'a> {
    /// The room's screens at its start and its exact ordered placements, from imported room
    /// content.
    StartRoom {
        /// Its screens: a table, or a preset room's own.
        screens: &'a world_blocks::ScreensAtStart,
        /// Its placements, in the room's order.
        placements: &'a [world_blocks::Placement],
    },
    /// Actual ordered collision requests and the selected run permission.
    Frame {
        /// Requests from the selected producer or admitted causal source.
        requests: &'a [world_blocks::Request],
        /// Actual movement modes for this frame.
        moving: types::Set<types::Motion>,
        /// Whether this frame runs the scripts.
        run: world_blocks::Run,
        /// The camera as it left the frame before; its view is the one the run draws against.
        camera: &'a world_camera::Camera,
        /// What the frame's other parts queue before the run and take at their places in it,
        /// from their producers.
        others: &'a world_blocks::OtherParts,
    },
}

/// Complete block publications; state remains the clean model's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlocksOutputs {
    /// Every admitted placement was applied successfully.
    RoomStarted,
    /// Every ordered answer, tile/screen write, drawn line and sound request from the clean step.
    Frame(world_blocks::Report),
}

pub(super) fn admit(
    seed: ProductionSeed,
    content: &ProductionContent,
    rules: &ProductionRules,
) -> Result<OwnedState, AdmissionFault> {
    Ok(match (seed, content, rules) {
        (
            ProductionSeed::Departure(run),
            ProductionContent::Departure(content),
            ProductionRules::Departure(_),
        ) => {
            run.validate(content).map_err(AdmissionFault::Departure)?;
            OwnedState::Departure(run)
        }
        (
            ProductionSeed::Escape(state),
            ProductionContent::Escape(content),
            ProductionRules::Departure(_),
        ) => {
            state.validate(content)?;
            OwnedState::Escape(state)
        }
        (
            ProductionSeed::Blackout(state),
            ProductionContent::Blackout(content),
            ProductionRules::Blackout,
        ) => {
            state.validate(content).map_err(AdmissionFault::Blackout)?;
            OwnedState::Blackout(state)
        }
        (seed, content, rules) => admit_standalone(seed, content, rules)?,
    })
}

fn admit_standalone(
    seed: ProductionSeed,
    content: &ProductionContent,
    rules: &ProductionRules,
) -> Result<OwnedState, AdmissionFault> {
    Ok(match (seed, content, rules) {
        (ProductionSeed::Intro(state), ProductionContent::Intro(_), ProductionRules::Intro(_)) => {
            OwnedState::Intro(state)
        }
        (
            ProductionSeed::IntroRooms(state),
            ProductionContent::IntroRooms(content),
            ProductionRules::IntroRooms(_),
        ) => {
            content.movement.validate()?;
            OwnedState::IntroRooms(state)
        }
        (
            ProductionSeed::Discovery(state),
            ProductionContent::Discovery(_),
            ProductionRules::Discovery,
        ) => OwnedState::Discovery(Model(state)),
        (
            ProductionSeed::LandingSite(state),
            ProductionContent::LandingSite(_),
            ProductionRules::LandingSite,
        ) => OwnedState::LandingSite(state),
        (
            ProductionSeed::Zebes(state),
            ProductionContent::Zebes(content),
            ProductionRules::Zebes(_),
        ) => {
            state.validate(content).map_err(AdmissionFault::Zebes)?;
            OwnedState::Zebes(state)
        }
        (
            ProductionSeed::HealthTail(state),
            ProductionContent::HealthTail(content),
            ProductionRules::HealthTail(_),
        ) => {
            state.validate(content)?;
            OwnedState::HealthTail(state)
        }
        (
            ProductionSeed::Audio(state),
            ProductionContent::Audio(content),
            ProductionRules::Audio,
        ) => {
            super::audio::validate(&state, content)?;
            OwnedState::Audio(Model(state))
        }
        (
            ProductionSeed::Blocks(state),
            ProductionContent::Blocks(_),
            ProductionRules::Blocks(_),
        ) => OwnedState::Blocks(state),
        (ProductionSeed::Camera(state), ProductionContent::Camera, ProductionRules::Camera(_)) => {
            OwnedState::Camera(Model(state))
        }
        (
            ProductionSeed::Appearance(state),
            ProductionContent::Appearance(_),
            ProductionRules::Appearance(_),
        ) => OwnedState::Appearance(Model(state)),
        (
            ProductionSeed::Progress(state),
            ProductionContent::Progress,
            ProductionRules::Progress(_),
        ) => OwnedState::Progress(state),
        (ProductionSeed::Doors(state), ProductionContent::Doors, ProductionRules::Doors(_)) => {
            OwnedState::Doors(state)
        }
        _ => return Err(AdmissionFault::WrongScope),
    })
}

pub(super) fn advance_scene(
    state: &mut OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
    input: AdvanceInput<'_>,
) -> Result<ProductionOutputs, ProductionFault> {
    Ok(match (state, content, rules, input) {
        (
            OwnedState::Escape(state),
            ProductionContent::Escape(content),
            ProductionRules::Departure(rules),
            AdvanceInput::Departure(input),
        ) => state.advance(content, *rules, input)?,
        (
            OwnedState::IntroMissiles(state),
            ProductionContent::IntroMissiles(content),
            ProductionRules::IntroMissiles(rules),
            AdvanceInput::IntroMissiles(input),
        ) => ProductionOutputs::IntroMissiles(Box::new(super::intro_missile_scope::advance(
            state, input, content, *rules,
        )?)),
        (
            OwnedState::Intro(state),
            ProductionContent::Intro(content),
            ProductionRules::Intro(rules),
            AdvanceInput::Intro(frame),
        ) => ProductionOutputs::Intro(
            super::played::intro::played(state, frame, content, *rules)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Intro(fault)))?
                .map(Box::new),
        ),
        (
            OwnedState::Discovery(state),
            ProductionContent::Discovery(art),
            ProductionRules::Discovery,
            AdvanceInput::Discovery(cut),
        ) => ProductionOutputs::Discovery(art.scoped(&mut state.0, cut)),
        (
            OwnedState::Zebes(state),
            ProductionContent::Zebes(content),
            ProductionRules::Zebes(rules),
            AdvanceInput::Zebes(cut),
        ) => {
            ProductionOutputs::Zebes(Box::new(state.advance(content, *rules, cut).map_err(
                |fault| ProductionFault::Unsupported(super::Unsupported::Zebes(fault)),
            )?))
        }
        (
            OwnedState::LandingSite(state),
            ProductionContent::LandingSite(content),
            ProductionRules::LandingSite,
            AdvanceInput::LandingSite(work),
        ) => {
            state
                .advance(content, work)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::LandingSite(fault)))?;
            ProductionOutputs::LandingSite
        }
        (
            OwnedState::Departure(state),
            ProductionContent::Departure(content),
            ProductionRules::Departure(rules),
            AdvanceInput::Departure(input),
        ) => state
            .advance(content, *rules, input)
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Departure(fault)))?,
        (state, content, rules, input) => advance(state, content, rules, input)?,
    })
}

fn advance(
    state: &mut OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
    input: AdvanceInput<'_>,
) -> Result<ProductionOutputs, ProductionFault> {
    Ok(match (state, content, rules, input) {
        (
            OwnedState::Blackout(state),
            ProductionContent::Blackout(content),
            ProductionRules::Blackout,
            AdvanceInput::Blackout(cut),
        ) => state.output(content, cut)?,
        (
            OwnedState::HealthTail(state),
            ProductionContent::HealthTail(content),
            ProductionRules::HealthTail(rules),
            AdvanceInput::HealthTail(input),
        ) => ProductionOutputs::HealthTail(state.advance(content, *rules, input)?),
        (
            OwnedState::WeaponsContact(state),
            ProductionContent::WeaponsContact(content),
            ProductionRules::WeaponsContact(rules),
            AdvanceInput::WeaponsContactDrawing { shot, drawing },
        ) => ProductionOutputs::WeaponsContactDrawing(Box::new(
            super::weapons::advance_with_drawing(&mut state.0, shot, content, *rules, drawing)?,
        )),

        (
            OwnedState::Blocks(state),
            ProductionContent::Blocks(content),
            ProductionRules::Blocks(rules),
            AdvanceInput::Blocks(input),
        ) => ProductionOutputs::Blocks(advance_blocks(state, content, rules, input)?),
        (
            OwnedState::Camera(state),
            ProductionContent::Camera,
            ProductionRules::Camera(rules),
            AdvanceInput::Camera(frame),
        ) => {
            super::camera_semantic::step(&mut state.0, rules.get(), frame);
            ProductionOutputs::Camera(state.0)
        }
        (
            OwnedState::Appearance(state),
            ProductionContent::Appearance(content),
            ProductionRules::Appearance(rules),
            AdvanceInput::Appearance(frame),
        ) => ProductionOutputs::Appearance(
            super::animation::play(&mut state.0, content, rules, frame)
                .map_err(ProductionFault::Appearance)?,
        ),
        (
            OwnedState::Progress(state),
            ProductionContent::Progress,
            ProductionRules::Progress(rules),
            AdvanceInput::Progress(reports),
        ) => {
            state.apply(rules, reports);
            ProductionOutputs::Progress
        }
        (
            OwnedState::Doors(state),
            ProductionContent::Doors,
            ProductionRules::Doors(rules),
            AdvanceInput::Doors(inputs),
        ) => {
            let output = state.doors.step(state.scene, inputs, rules);
            state.doors = output.doors;
            state.scene = output.scene;
            ProductionOutputs::Doors(Box::new(output))
        }
        (
            OwnedState::Audio(state),
            ProductionContent::Audio(content),
            ProductionRules::Audio,
            AdvanceInput::Audio { offers, cadence },
        ) => {
            super::audio::play(&mut state.0, content, offers, cadence);
            ProductionOutputs::Audio
        }
        _ => return Err(ProductionFault::WrongScope),
    })
}

fn advance_blocks(
    state: &mut world_blocks::State,
    content: &world_blocks::RoomContent,
    rules: &world_blocks::Rules,
    input: BlocksInput<'_>,
) -> Result<BlocksOutputs, ProductionFault> {
    Ok(match input {
        BlocksInput::StartRoom {
            screens,
            placements,
        } => {
            state
                .start_room(screens, placements)
                .map_err(ProductionFault::Blocks)?;
            BlocksOutputs::RoomStarted
        }
        BlocksInput::Frame {
            requests,
            moving,
            run,
            camera,
            others,
        } => BlocksOutputs::Frame(
            state
                .step(
                    rules,
                    content,
                    world_blocks::Frame {
                        requests,
                        moving,
                        run,
                        view: view(camera)?,
                        others,
                    },
                )
                .map_err(ProductionFault::Blocks)?,
        ),
    })
}

/// The blocks' view: the camera's top-left in whole pixels. The spec's views are 0 or more, so a
/// camera left of or above the room has none.
fn view(camera: &world_camera::Camera) -> Result<world_blocks::View, ProductionFault> {
    let pixel = |at: types::Fixed| {
        let Wrapping(pixel) = at.pixel();
        (pixel.cast_signed() >= 0)
            .then_some(pixel)
            .ok_or(ProductionFault::Unsupported(Unsupported::BlocksView))
    };
    let at = camera.position();
    Ok(world_blocks::View(types::Pair {
        x: pixel(at.x)?,
        y: pixel(at.y)?,
    }))
}
