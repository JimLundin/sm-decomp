pub mod early_map;
pub mod inputs;
mod world;

use super::animation;
use crate::production::{AppearanceContent, CameraRules, MovementContent, MovementInputs};
use samus_appearance::Figure;
use serde::{Deserialize, Serialize};
use types::{Action, Facing, Sprite};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub movement: samus_movement::Rules,
    pub appearance: samus_appearance::Rules,
    pub camera: CameraRules,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub movement: samus_movement::Samus,
    pub appearance: samus_appearance::AppearanceState,
    pub playing: samus_appearance::Figure,
    pub camera: world_camera::Camera,
    completed: u64,
    early_map: Option<Box<early_map::State>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    pub sounds: Vec<samus_appearance::SoundOffer>,
    pub contact: Option<samus_appearance::GraphicalContact>,
    pub movement: samus_movement::Outcome,
    pub camera: world_camera::Camera,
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

impl State {
    pub fn new(
        movement: samus_movement::Samus,
        appearance: samus_appearance::AppearanceState,
        playing: Figure,
        camera: world_camera::Camera,
    ) -> Result<Self, Fault> {
        if playing.pose != movement.pose
            || playing.sprite != Sprite::Plain
            || movement.pose.action != Action::Running
        {
            return Err(Fault::Figure);
        }
        Ok(Self {
            movement,
            appearance,
            playing,
            camera,
            completed: 0,
            early_map: None,
        })
    }

    pub fn with_early_map(mut self, hud: interface_hud::HudState) -> Result<Self, Fault> {
        if self.completed != 0 || self.early_map.is_some() {
            return Err(Fault::HudMap);
        }
        self.early_map = Some(Box::new(early_map::State {
            hud,
            position: None,
        }));
        Ok(self)
    }

    #[must_use]
    pub fn early_map(&self) -> Option<(&interface_hud::HudState, Option<[u32; 2]>)> {
        self.early_map.as_ref().map(|map| (&map.hud, map.position))
    }

    #[must_use]
    pub const fn completed(&self) -> u64 {
        self.completed
    }

    pub fn validate(&self, content: &Content) -> Result<(), Fault> {
        drawn(self.playing, &content.appearance)?;
        if let Some(map) = &self.early_map
            && map.position.is_some() != (self.completed > 0)
        {
            return Err(Fault::HudMap);
        }
        Ok(())
    }

    pub fn advance(
        &mut self,
        input: &inputs::Inputs,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        self.advance_with_map(input, content, rules, None)
    }

    pub(super) fn advance_with_map(
        &mut self,
        input: &inputs::Inputs,
        content: &Content,
        rules: &Rules,
        map: Option<early_map::Inputs<'_>>,
    ) -> Result<Outputs, Fault> {
        if self.early_map.is_some() != map.is_some() {
            return Err(Fault::HudMap);
        }
        let mut candidate = self.clone();
        candidate.validate(content)?;
        let outputs = candidate.frame(input, content, rules, map)?;
        candidate.validate(content)?;
        *self = candidate;
        Ok(outputs)
    }

    fn frame(
        &mut self,
        input: &inputs::Inputs,
        content: &Content,
        rules: &Rules,
        map: Option<early_map::Inputs<'_>>,
    ) -> Result<Outputs, Fault> {
        if input.activity != inputs::Activity::Inactive
            || input.items[types::Item::SpeedBooster]
            || input.liquid != samus_appearance::Liquid::NONE
        {
            return Err(Fault::Family);
        }
        running(self.playing, &content.appearance)?;
        if self.playing.pose != self.movement.pose {
            return Err(Fault::Figure);
        }
        let playing = self.playing;
        let previous = self.movement;
        let ahead = samus_appearance::Ahead::of(&self.appearance, playing, &content.appearance)
            .map_err(|_| Fault::Figure)?;

        let guard = world::Guard {
            world: input.geometry.within_rows(),
        };
        let mut samus = previous;
        let outcome = super::movement::advance_scoped(
            &mut samus,
            &content.movement,
            &rules.movement,
            &MovementInputs {
                sprite_before_movement: playing.sprite,
                cinematic_active: input.activities[samus_appearance::Activity::Cinematic],
                pad: input.held,
                pressed: input.pressed,
                items: input.items,
                spin_turned_far: ahead.turned_far,
                elevator_moving: false,
                parity: input.parity,
                animation_ends: ahead.end,
            },
            &guard,
        )
        .map_err(|_| Fault::Movement)?
        .map_err(|refused| unmoved(&refused))?;
        if let (Some(owner), Some(premises)) = (&mut self.early_map, map) {
            owner.play(outcome.position_after_moves, premises)?;
        }

        let selected = Figure {
            pose: samus.pose,
            sprite: outcome.sprite,
        };
        drawn(selected, &content.appearance)?;
        let mut appearance = self.appearance;
        let shown = animation::play(
            &mut appearance,
            &content.appearance,
            &rules.appearance,
            &animation::frame_of_play(
                super::played::animation_inputs(playing, selected, &outcome, input, input.energy),
                None,
            ),
        )
        .map_err(|_| Fault::Figure)?;

        let mut camera = self.camera;
        super::camera_semantic::follow(
            &mut camera,
            &previous,
            &samus,
            &outcome,
            &input.camera,
            input.camera_frame,
            rules.camera.get(),
        )?;

        self.movement = samus;
        self.appearance = appearance;
        self.playing = selected;
        self.camera = camera;
        self.completed = self.completed.saturating_add(1);
        Ok(Outputs {
            sounds: shown.sounds,
            contact: shown.contact,
            movement: outcome,
            camera,
        })
    }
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

const fn unmoved<R>(unmoved: &samus_movement::Unmoved<R>) -> Fault {
    match unmoved {
        samus_movement::Unmoved::Refused(_) => Fault::Family,
        samus_movement::Unmoved::UnknownPose(_) => Fault::Movement,
    }
}

#[cfg(test)]
mod tests;
