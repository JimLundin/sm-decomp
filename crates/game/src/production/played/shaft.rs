use super::passage::Timing;
use rooms::doors::PassagePublication;
pub(super) mod actor_picture;
pub mod vent;

use super::{Fault, Rules, station};
use crate::production::shaft;
use actors::actor::Participation;
use actors::ceres::picture::ElevatorAtStart;
use actors::ceres::{
    EarlierShaftPose, ElevatorLock, MountedVent, MountedVentParticipation, OverlayTurn,
    PadAndCover, ShaftOverlay, ShaftPlacement, ShaftRotation, ShaftRotationMode, ShaftView,
    StartShaftRotation, TiltSample, TiltTrack, turn_shaft, turn_shaft_overlay,
};
use core::num::Wrapping;
use types::{Pair, Parts as _, Side, VerticalSpeed};

mod burst;
pub(super) mod composition;
pub(crate) mod dust;

pub use burst::{BurstArt, ShaftEffects};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EscapeShaft {
    pub overlay: ShaftOverlay,
    pub effects: ShaftEffects,
    pub rotation: ShaftRotation,
    pub vents: Vec<MountedVent>,
    pub actor_clocks: actor_picture::Clocks,
    pub locked: ElevatorAtStart,
}

pub type Track = [TiltSample; data::assets::shaft::ROTATION_SAMPLES];

#[must_use]
pub fn track(shaft: &data::assets::shaft::Shaft) -> Track {
    shaft.rotation.map(|sample| TiltSample {
        hold: sample.hold,
        diagonal: sample.diagonal,
        cross: sample.cross,
    })
}

impl EscapeShaft {
    pub(super) fn validate(&self, content: &super::Content) -> Result<(), Fault> {
        let track = content.shaft_track.as_ref().ok_or(Fault::ShaftCursor)?;
        if track.get(self.rotation.next).is_none() {
            return Err(Fault::ShaftCursor);
        }
        if self.actor_clocks.vents.len() != self.vents.len() {
            return Err(Fault::ShaftVentClocks);
        }
        self.effects.validate(content.shaft_burst_art.as_ref())
    }

    const CENTRE_SAMPLE: usize = data::assets::shaft::ROTATION_SAMPLES / 2;

    pub(super) fn place(
        entry: &crate::production::shaft_entry::View,
        overlay: ShaftOverlay,
        vents: Vec<MountedVent>,
    ) -> Result<Self, Fault> {
        let transform = entry.transform();
        let [x, y] = transform.centre;
        let next = Self::CENTRE_SAMPLE
            .checked_add_signed(isize::from(entry.rotation.sample))
            .filter(|&index| index < data::assets::shaft::ROTATION_SAMPLES)
            .ok_or(Fault::Escape)?;
        Ok(Self {
            overlay,
            effects: ShaftEffects::default(),
            rotation: ShaftRotation {
                mode: ShaftRotationMode::Still,
                next,
                direction: crate::exact::shaft_picture::tilt(entry.rotation.reverse),
                hold: entry.rotation.hold,
                view: ShaftView {
                    matrix: transform.matrix,
                    pivot: Pair {
                        x: Wrapping(x.cast_unsigned()),
                        y: Wrapping(y.cast_unsigned()),
                    },
                },
            },
            actor_clocks: actor_picture::Clocks::placed(vents.len()),
            vents,
            locked: ElevatorAtStart::Unlocked,
        })
    }

    pub(super) fn overlay_turn(
        &mut self,
        state: &super::State,
        drawn: u16,
        rules: &Rules,
    ) -> Result<OverlayTurn, Fault> {
        let inputs = shaft::light_inputs(
            state.frame.finished_frames,
            &state.passage.doors,
            state.station.stage,
        )
        .map_err(Fault::Lights)?;
        let turn = turn_shaft_overlay(&mut self.overlay, inputs, || drawn, &rules.ceres);
        self.actor_clocks.overlay.advance(Participation::Ran);
        Ok(turn)
    }

    pub(super) fn run_vent(
        &mut self,
        index: usize,
        (camera, her): (Pair<types::Px>, Option<&actors::ceres::Her>),
        rules: &Rules,
    ) -> Option<MountedVentParticipation> {
        let view = self.rotation.view;
        let vent = self.vents.get_mut(index)?;
        let clock = self.actor_clocks.vents.get_mut(index)?;
        let turn = vent.run((camera, view), her, &rules.ceres);
        clock.clock.advance(actor_picture::participation(turn));
        Some(turn)
    }

    pub(super) fn late_turn(
        &mut self,
        start: Option<StartShaftRotation>,
        track: &Track,
        (samus, earlier): (&player::movement::Samus, player::pose::Pose),
    ) -> Result<Option<ElevatorLock>, Fault> {
        let track = TiltTrack::new(track).ok_or(Fault::Escape)?;
        let standing = |side| {
            player::appearance::ElevatorReach {
                side,
                clip: player::appearance::StandingClip::Keeps,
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
        let placement = self.locked.before_reach(|| ShaftPlacement {
            centre: Pair {
                x: samus.position.x.pixel(),
                y: samus.position.y.pixel(),
            },
            vertical_speed: VerticalSpeed(samus.vertical.speed),
            facing: samus.pose.facing,
            earlier_pose,
        });
        let turn = turn_shaft(&mut self.rotation, start, track, placement);
        self.locked = self.locked.reached(turn.elevator);
        Ok(turn.elevator)
    }

    pub(super) fn update_entry(
        &self,
        entry: &mut crate::production::shaft_entry::State,
        timing: Timing,
    ) {
        entry.view.room.transform.matrix = self.rotation.view.matrix;
        entry.view.rotation.sample = i16::try_from(self.rotation.next)
            .unwrap_or_default()
            .saturating_sub(i16::try_from(Self::CENTRE_SAMPLE).unwrap_or_default());
        entry.view.rotation.reverse =
            crate::exact::shaft_picture::direction(self.rotation.direction);
        entry.view.rotation.hold = self.rotation.hold;
        if matches!(timing.publishes, PassagePublication::Publishes) {
            entry.displayed = entry.view.transform();
        }
    }
}

impl station::State {
    pub(super) fn pad(&self, samus: &mut player::movement::Samus, rules: &Rules) -> PadAndCover {
        shaft::run_pad(self.pad_and_cover, samus, &rules.ceres)
    }
}

impl super::State {
    pub(super) fn calm_overlay(&self, rules: &Rules) -> Result<OverlayTurn, Fault> {
        if self.station.stage == actors::ceres::Stage::Escape {
            return Err(Fault::Escape);
        }
        let lights = shaft::lights(
            self.frame.finished_frames,
            &self.passage.doors,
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
