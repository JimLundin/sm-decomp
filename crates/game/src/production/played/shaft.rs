//! The Ceres shaft: the elevator's pad and the cover below it, and the overlay's lights.
//!
//! In the shaft as she arrives, the elevator's pad holds her: while it does, her moves and her
//! animation don't run, and the pad sets her height after her frame. The shaft's overlay, run
//! with the room's enemies, steps the lights, whose beacon sets screen colours.

pub(super) mod actor_picture;
pub mod vent;

use super::{Fault, Rules, station};
use crate::production::shaft;
use boss_ceres_ridley::{
    EarlierShaftPose, ElevatorLock, MountedVent, OverlayPlacement, OverlayTurn, PadAndCover,
    ShaftOverlay, ShaftPlacement, ShaftRotation, ShaftView, StartShaftRotation, TiltSample,
    TiltTrack, place_shaft_overlay, turn_shaft, turn_shaft_overlay,
};
use core::num::Wrapping;
use enemy_interactions::actor::Participation;
use types::ceres_shaft::TiltDirection;
use types::{Pair, Parts as _, Side, VerticalSpeed};

mod burst;
mod composition;
pub(super) mod dust;

pub use burst::{BurstArt, ShaftEffects};

/// Complete B8 state for the escape room's overlay, rotation and mounted vents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EscapeShaft {
    /// The overlay and its current rumble.
    pub overlay: ShaftOverlay,
    /// The room's complete stationary effect pool.
    pub effects: ShaftEffects,
    /// The late view and the next sample.
    pub rotation: ShaftRotation,
    /// Mounted vents in population order.
    pub vents: Vec<MountedVent>,
    /// Drawing clocks of the overlay and mounted vents.
    pub actor_clocks: actor_picture::Clocks,
    /// The elevator has taken ordinary control.
    pub locked: bool,
}

/// Imported samples in playback order.
pub type Track = [TiltSample; data::assets::shaft::ROTATION_SAMPLES];

/// Convert the asset order to the clean rotation content.
#[must_use]
pub fn track(shaft: &data::assets::shaft::Shaft) -> Track {
    shaft.rotation.map(|sample| TiltSample {
        hold: sample.hold,
        diagonal: sample.diagonal,
        cross: sample.cross,
    })
}

impl EscapeShaft {
    const CENTRE_SAMPLE: usize = data::assets::shaft::ROTATION_SAMPLES / 2;

    pub(super) fn place(
        entry: &crate::production::shaft_entry::View,
        stage: boss_ceres_ridley::Stage,
        actors: &mut crate::production::room_loading::CeresActors,
    ) -> Result<(Self, OverlayPlacement), Fault> {
        let placement = actors
            .shaft_overlay
            .and_then(|anchor| place_shaft_overlay(stage, anchor))
            .ok_or(Fault::Escape)?;
        if actors.mounted_vents != actors.slots.vents {
            return Err(Fault::Escape);
        }
        let transform = entry.transform();
        let [x, y] = transform.centre;
        let next = Self::CENTRE_SAMPLE
            .checked_add_signed(isize::from(entry.rotation.sample))
            .filter(|&index| index < data::assets::shaft::ROTATION_SAMPLES)
            .ok_or(Fault::Escape)?;
        Ok((
            Self {
                overlay: placement.overlay,
                effects: ShaftEffects::default(),
                rotation: ShaftRotation {
                    active: false,
                    next,
                    direction: if entry.rotation.reverse {
                        TiltDirection::Backward
                    } else {
                        TiltDirection::Forward
                    },
                    hold: entry.rotation.hold,
                    view: ShaftView {
                        matrix: transform.matrix,
                        pivot: Pair {
                            x: Wrapping(x.cast_unsigned()),
                            y: Wrapping(y.cast_unsigned()),
                        },
                    },
                },
                vents: actors.vents.drain(..).map(MountedVent::new).collect(),
                actor_clocks: actor_picture::Clocks::placed(&actors.slots.vents)?,
                locked: false,
            },
            placement,
        ))
    }

    /// The overlay's turn. A burst reads `drawn`, the number the station's draw returns.
    pub(super) fn overlay_turn(
        &mut self,
        state: &super::State,
        drawn: u16,
        rules: &Rules,
    ) -> Result<OverlayTurn, Fault> {
        let inputs = shaft::light_inputs(
            state.frame.finished_frames,
            state.passage.doors,
            state.station.stage,
        )
        .map_err(Fault::Lights)?;
        let turn = turn_shaft_overlay(&mut self.overlay, inputs, || drawn, &rules.ceres);
        self.actor_clocks.overlay.0.advance(Participation::Ran);
        Ok(turn)
    }

    /// The turn of the mounted vent at `index`, with its drawing's participation; none for a
    /// vent the shaft doesn't hold.
    pub(super) fn run_vent(
        &mut self,
        index: usize,
        camera: Pair<types::Px>,
        her: Option<&boss_ceres_ridley::Her>,
        rules: &Rules,
    ) -> Option<(Option<types::Hit>, Participation)> {
        let view = self.rotation.view;
        let vent = self.vents.get_mut(index)?;
        let clock = self.actor_clocks.vents.get_mut(index)?;
        let before = vent.vent.phase;
        let touch = vent.run(camera, view, her, &rules.ceres);
        let turn = actor_picture::participation(before, vent.vent.phase);
        clock.clock.0.advance(turn);
        Some((touch, turn))
    }

    pub(super) fn late_turn(
        &mut self,
        start: Option<StartShaftRotation>,
        track: &Track,
        samus: &samus_movement::Samus,
        earlier: types::Pose,
    ) -> Result<Option<ElevatorLock>, Fault> {
        let track = TiltTrack::new(track).ok_or(Fault::Escape)?;
        let standing = |side| {
            samus_appearance::ElevatorReach {
                side,
                clip: samus_appearance::StandingClip::Keeps,
            }
            .figure()
            .pose
        };
        let earlier_pose = if earlier == standing(Side::Left) {
            EarlierShaftPose::Standing(Side::Left)
        } else if earlier == standing(Side::Right) {
            EarlierShaftPose::Standing(Side::Right)
        } else {
            EarlierShaftPose::Other
        };
        let placement = (!self.locked).then_some(ShaftPlacement {
            centre: Pair {
                x: samus.position.x.pixel(),
                y: samus.position.y.pixel(),
            },
            vertical_speed: VerticalSpeed(samus.vertical.speed),
            facing: samus.pose.facing,
            earlier_pose,
        });
        let turn = turn_shaft(&mut self.rotation, start, track, placement);
        self.locked |= turn.elevator.is_some();
        Ok(turn.elevator)
    }

    pub(super) fn update_entry(
        &self,
        entry: &mut crate::production::shaft_entry::State,
        publishes: bool,
    ) {
        entry.view.room.0.transform.matrix = self.rotation.view.matrix;
        entry.view.rotation.sample = i16::try_from(self.rotation.next)
            .unwrap_or_default()
            .saturating_sub(i16::try_from(Self::CENTRE_SAMPLE).unwrap_or_default());
        entry.view.rotation.reverse = self.rotation.direction == TiltDirection::Backward;
        entry.view.rotation.hold = self.rotation.hold;
        if publishes {
            entry.displayed = entry.view.transform();
        }
    }
}

impl station::State {
    /// The pad's run, which sets `samus`'s height while it holds her.
    pub(super) fn pad(&self, samus: &mut samus_movement::Samus, rules: &Rules) -> PadAndCover {
        shaft::run_pad(self.pad_and_cover, samus, &rules.ceres)
    }
}

impl super::State {
    /// The calm shaft's overlay's turn: its lights' step.
    pub(super) fn calm_overlay(&self, rules: &Rules) -> Result<OverlayTurn, Fault> {
        if self.station.stage == boss_ceres_ridley::Stage::Escape {
            return Err(Fault::Escape);
        }
        let lights = shaft::lights(
            self.frame.finished_frames,
            self.passage.doors,
            self.station.stage,
            &rules.ceres,
        )
        .map_err(Fault::Lights)?;
        Ok(OverlayTurn {
            figure: None,
            lights: Some(lights),
            burst: None,
            start_rotation: None,
        })
    }
}

#[cfg(test)]
mod tests;
