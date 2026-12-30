use super::passage::Timing;
use rooms::doors::PassagePublication;

use super::{Content, Fault, station};
use crate::production::shaft;
use crate::production::shaft_entry;
use actors::shaft::lights::LightsInputs;
use actors::shaft::overlay::StartShaftRotation;
use actors::shaft::pad::PadAndCover;
use actors::shaft::picture::ElevatorAtStart;
use actors::shaft::rotation::{
    EarlierShaftPose, ElevatorLock, ShaftPlacement, ShaftRotation, ShaftRotationMode, TiltSample,
    TiltTrack, turn_shaft,
};
use rooms::shaft_entry::state::RoomView;
use types::ceres_shaft::ShaftView;
use types::{Pair, Parts, Side, VerticalSpeed};

mod burst;
pub(super) mod composition;
pub(crate) mod dust;

pub use burst::{BurstArt, BurstArtEncoding, ShaftEffects, burst_picture};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EscapeShaft {
    pub effects: ShaftEffects,
    pub rotation: ShaftRotation,
    pub locked: ElevatorAtStart,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    samples: [TiltSample; data::assets::shaft::ROTATION_SAMPLES],
}

impl Track {
    #[must_use]
    pub const fn new(samples: [TiltSample; data::assets::shaft::ROTATION_SAMPLES]) -> Self {
        Self { samples }
    }

    #[must_use]
    pub const fn samples(&self) -> &[TiltSample; data::assets::shaft::ROTATION_SAMPLES] {
        &self.samples
    }

    pub const fn reverse(&mut self) {
        self.samples.reverse();
    }
}

impl serde::Serialize for Track {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.samples.as_slice().serialize(serializer)
    }
}

#[must_use]
pub fn track(shaft: &data::assets::shaft::Shaft) -> Track {
    Track::new(shaft.rotation.map(|sample| TiltSample {
        hold: sample.hold,
        diagonal: sample.diagonal,
        cross: sample.cross,
    }))
}

impl EscapeShaft {
    const CENTRE_SAMPLE: usize = data::assets::shaft::ROTATION_SAMPLES / 2;

    pub fn clear_effects(&mut self) {
        self.effects = ShaftEffects::default();
    }

    pub(super) fn place(entry: &crate::production::shaft_entry::View) -> Result<Self, Fault> {
        let next = Self::CENTRE_SAMPLE
            .checked_add_signed(isize::from(entry.rotation.sample))
            .filter(|&index| index < data::assets::shaft::ROTATION_SAMPLES)
            .ok_or(Fault::Escape)?;
        Ok(Self {
            effects: ShaftEffects::default(),
            rotation: ShaftRotation {
                mode: ShaftRotationMode::Still,
                next,
                direction: crate::production::systems::shaft_picture::tilt(entry.rotation.reverse),
                hold: entry.rotation.hold,
                view: entry.room.transform,
            },
            locked: ElevatorAtStart::Unlocked,
        })
    }

    pub(super) fn late_turn(
        &mut self,
        start: Option<StartShaftRotation>,
        track: &Track,
        player: &play::LateRoomReach,
    ) -> Option<ElevatorLock> {
        let tilt = TiltTrack::from_array(track.samples());
        let earlier = player.carried_pose();
        let contact_agrees = |candidate: &Side| {
            let &side = candidate;
            earlier
                == player::appearance::ElevatorReach {
                    side,
                    clip: player::appearance::StandingClip::Keeps,
                }
                .figure()
                .pose
        };
        let contact_priority = [Side::Left, Side::Right];
        let earlier_pose = match contact_priority.into_iter().find(contact_agrees) {
            Some(side) => EarlierShaftPose::Standing(side),
            None => EarlierShaftPose::Other,
        };
        let samus = player.current();
        let placement = self.locked.before_reach(|| ShaftPlacement {
            centre: Pair {
                x: samus.position.x.pixel(),
                y: samus.position.y.pixel(),
            },
            vertical_speed: VerticalSpeed(samus.vertical.speed),
            facing: samus.pose.facing,
            earlier_pose,
        });
        let turn = turn_shaft(&mut self.rotation, start, &tilt, placement);
        self.locked = self.locked.reached(turn.elevator);
        turn.elevator
    }

    fn validate_cursor(&self, content: &Content) -> Result<(), Fault> {
        content
            .shaft_track
            .as_ref()
            .and_then(|track| track.samples().get(self.rotation.next))
            .map(|_| ())
            .ok_or(Fault::Actor(station::ActorFault::SHAFT_CURSOR))
    }

    fn entry_update(&self, content: &Content) -> Result<EntryUpdate, Fault> {
        self.validate_cursor(content)?;
        let fault = Fault::Actor(station::ActorFault::SHAFT_CURSOR);
        let offset = self
            .rotation
            .next
            .checked_signed_diff(Self::CENTRE_SAMPLE)
            .ok_or(fault)?;
        Ok(EntryUpdate {
            view: self.rotation.view,
            rotation: shaft_entry::Rotation {
                sample: i16::try_from(offset).map_err(|_| fault)?,
                reverse: crate::production::systems::shaft_picture::direction(
                    self.rotation.direction,
                ),
                hold: self.rotation.hold,
            },
        })
    }
}

impl station::Enemies {
    pub(super) fn shaft_update(&self, content: &Content) -> Result<Option<EntryUpdate>, Fault> {
        self.shaft
            .as_ref()
            .map(|shaft| shaft.entry_update(content))
            .transpose()
    }
}

pub(super) struct EntryUpdate {
    view: ShaftView,
    rotation: shaft_entry::Rotation,
}

impl shaft_entry::State {
    pub(super) fn apply_rotation(&mut self, update: &EntryUpdate, timing: Timing) {
        let shaft_entry::View {
            room, hud, select, ..
        } = self.view;
        let RoomView { transform, .. } = room;
        self.view = shaft_entry::View {
            hud,
            select,
            room: RoomView {
                transform: ShaftView {
                    matrix: update.view.matrix,
                    ..transform
                },
                ..room
            },
            rotation: update.rotation,
        };
        if matches!(timing.publishes, PassagePublication::Publishes) {
            self.displayed = self.view.transform();
        }
    }
}

impl station::State {
    pub(in crate::production) fn validate_shaft_cursor(
        &self,
        content: &Content,
    ) -> Result<(), Fault> {
        let Some(shaft) = &self.escape_shaft else {
            return Ok(());
        };
        shaft.validate_cursor(content)
    }

    pub(super) fn pad(
        &self,
        samus: &mut player::movement::Samus,
        ceres: &actors::population::rules::Rules,
        program: &actors::shaft::pad::PadProgram,
    ) -> PadAndCover {
        let step = self.pad_cover.run(samus.position.y, ceres, program);
        samus.place_at_height(step.samus_y);
        step.pad_cover
    }
}

impl super::State {
    pub(super) fn shaft_lights<'a>(
        &self,
        clock: super::frame::State,
        content: &'a super::Content,
    ) -> Result<Option<LightsInputs<'a>>, Fault> {
        if self.station.has_shaft_overlay() {
            self.consistent_lights(clock, content).map(Some)
        } else {
            Ok(None)
        }
    }

    fn consistent_lights<'a>(
        &self,
        clock: super::frame::State,
        content: &'a super::Content,
    ) -> Result<LightsInputs<'a>, Fault> {
        if self.station.is_shaft_consistent() {
            shaft::light_inputs(
                clock.finished_frames,
                &self.passage.doors,
                self.station.stage,
                content.beacon.program(),
            )
            .map_err(Fault::Lights)
        } else {
            Err(Fault::Escape)
        }
    }
}

#[cfg(test)]
mod tests;
