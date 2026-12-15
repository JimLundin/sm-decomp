pub mod early_map;
mod world;

use super::played::{FrameActivity, Inputs};
use super::{AppearanceContent, Bus, Content, Rules, Selection, System, animation};
use crate::State;
use player::appearance::Figure;
use player::pose::{Action, Sprite};
use types::Facing;

#[derive(Clone, Copy, Debug)]
pub struct FrameInput<'a> {
    pub inputs: &'a Inputs,
    pub map: Option<early_map::MapFrame<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Inputs,
    Family,
    Movement,
    Figure,
    Camera,
    HudMap,
}

#[must_use]
pub fn selection(map: bool) -> Selection {
    let mut selection = Selection::default();
    selection[System::Movement] = true;
    selection[System::Appearance] = true;
    selection[System::Camera] = true;
    selection[System::Hud] = map;
    selection
}

pub fn seed(
    movement: player::movement::Samus,
    appearance: player::appearance::AppearanceState,
    playing: Figure,
    camera: camera::Camera,
) -> Result<State, Fault> {
    if playing.pose != movement.pose
        || playing.sprite != Sprite::Plain
        || movement.pose.action != Action::Running
    {
        return Err(Fault::Figure);
    }
    Ok(State {
        movement: Some(movement),
        appearance: Some(appearance),
        playing: Some(playing),
        camera: Some(camera),
        ..State::default()
    })
}

pub(super) fn validate(world: &State, content: &Content) -> Result<(), Fault> {
    drawn(
        world.playing.ok_or(Fault::Figure)?,
        content.appearance.as_deref().ok_or(Fault::Figure)?,
    )?;
    if world.early_map_position.is_some() && world.hud.is_none() {
        return Err(Fault::HudMap);
    }
    Ok(())
}

pub(super) fn frame(
    state: &mut State,
    selection: Selection,
    content: &Content,
    rules: &Rules,
    frame: FrameInput<'_>,
) -> Result<Bus, Fault> {
    let FrameInput { inputs: input, map } = frame;
    if selection[System::Hud] != map.is_some() {
        return Err(Fault::HudMap);
    }
    if input.activity != FrameActivity::Inactive
        || input.items[types::Item::SpeedBooster]
        || input.liquid != player::appearance::Liquid::NONE
    {
        return Err(Fault::Family);
    }
    let appearance_content = content.appearance.as_deref().ok_or(Fault::Figure)?;
    let playing = state.playing.ok_or(Fault::Figure)?;
    let movement = state.movement.as_mut().ok_or(Fault::Movement)?;
    let appearance = state.appearance.as_mut().ok_or(Fault::Figure)?;
    let previous = *movement;
    running(playing, appearance_content)?;
    if playing.pose != previous.pose {
        return Err(Fault::Figure);
    }
    let ahead = player::appearance::Ahead::of(appearance, playing, appearance_content)
        .map_err(|_| Fault::Figure)?;

    let guard = world::Guard {
        world: input.geometry.room(),
    };
    let outcome = super::movement::advance_scoped(
        movement,
        (
            content.movement.as_deref().ok_or(Fault::Movement)?,
            &rules.movement,
        ),
        &super::MovementInputs {
            sprite_before_movement: playing.sprite,
            cinematic: input.activities[player::appearance::Activity::Cinematic].into(),
            pad: input.held,
            pressed: input.pressed,
            items: input.items,
            spin_turn: ahead.spin_turn,
            elevator: player::movement::ElevatorMotion::Held,
            parity: input.parity,
            animation_ends: ahead.end,
        },
        &guard,
    )
    .map_err(|_| Fault::Movement)?
    .map_err(|refused| unmoved(&refused))?;
    if let (Some(hud), Some(premises)) = (&mut state.hud, map) {
        let position = outcome.position_after_moves;
        early_map::play(hud, position, premises)?;
        state.early_map_position = Some([position.x.0, position.y.0]);
    }

    let selected = Figure {
        pose: movement.pose,
        sprite: outcome.sprite,
    };
    drawn(selected, appearance_content)?;
    let shown = animation::play(
        appearance,
        appearance_content,
        &rules.appearance,
        &player::appearance::AppearanceFrame::of_play(
            player::appearance_inputs(
                playing,
                selected,
                &outcome,
                &super::played::samus::frame_inputs(input, None, input.energy),
            ),
            None,
        ),
    )
    .map_err(|_| Fault::Figure)?;

    if selection[System::Camera] {
        let camera = state.camera.as_mut().ok_or(Fault::Camera)?;
        let room = super::camera_semantic::checked_room(*camera, previous.position, &input.camera)
            .ok_or(Fault::Camera)?;
        let frame =
            super::camera_semantic::frame(movement, Some(&outcome), &room, input.camera_frame);
        *camera = camera.step(&rules.camera, &frame);
    }

    state.playing = Some(selected);
    Ok(Bus {
        movement: Some(outcome),
        appearance: Some(shown),
    })
}

fn running(figure: Figure, content: &AppearanceContent) -> Result<(), Fault> {
    if figure.pose.action != Action::Running
        || !matches!(figure.pose.facing, Facing::Left | Facing::Right)
    {
        return Err(Fault::Figure);
    }
    drawn(figure, content)
}

fn drawn(figure: Figure, content: &AppearanceContent) -> Result<(), Fault> {
    if figure.sprite != Sprite::Plain || content.get(figure).is_none() {
        return Err(Fault::Figure);
    }
    Ok(())
}

const fn unmoved<R>(unmoved: &player::movement::Unmoved<R>) -> Fault {
    match unmoved {
        player::movement::Unmoved::Refused(_) => Fault::Family,
        player::movement::Unmoved::UnknownPose(_) => Fault::Movement,
    }
}

#[cfg(test)]
mod tests;
