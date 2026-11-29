//! The HUD's frame of play, its step outside play, and its meeting with the station's boss.
//!
//! The HUD plays after her moves, reading her position after them and the energy Health leaves.

use super::{Content, Fault, Rules};
use crate::production::ridley;
use boss_ceres_ridley::RidleyPlacing;
use interface_hud::{
    Ammunition, CancelButton, Controls, Countdown, CountdownInputs, CountdownRuns, Dropped, Energy,
    FinishedFrames, FrameInputs, FrameOutputs, MiniMapInputs, MovedBy, Mute, NewArea,
    OutOfPlayInputs, PassageDraws, Reserve, SelectButton, StartTime, Status, StockAtStart,
};
use types::{Action, Facing, Pair, Parts};
use world_doors::Activity;

/// What a frame of play brings the HUD from owners outside this loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    /// Item select and item cancel this frame.
    pub buttons: (SelectButton, CancelButton),
    /// Her stock as the frame begins.
    pub stock_at_start: StockAtStart,
    /// Her energy capacity as the frame ends.
    pub capacity: u16,
    /// Her reserve tanks as the frame ends.
    pub reserve: Reserve,
    /// Her ammunition as the frame ends.
    pub ammunition: Ammunition,
    /// She has collected her map.
    pub map_collected: bool,
    /// Whether the scene runs the escape countdown this frame.
    pub countdown: CountdownRuns,
    /// The escape's scene starts the countdown this frame at this time, or not.
    pub countdown_starts: Option<StartTime>,
}

/// A HUD input the played loop has no producer for, which the frame could carry: the loop
/// feeds its absent value only while game can see that it is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnproducedInput {
    /// Something is selected after the controls, which a drop could clear: the drops have no
    /// producer.
    Drop,
    /// She has the grapple beam on, which could be out and mute a switch: the grapple beam has
    /// no producer.
    GrappleBeam,
}

/// The input a frame with her stock as it begins and `outputs` could carry that game can't
/// supply, if any.
pub(in crate::production) fn unproduced(
    stock_at_start: StockAtStart,
    outputs: &FrameOutputs,
) -> Option<UnproducedInput> {
    if outputs.selection_after_controls != interface_hud::Selection::None {
        Some(UnproducedInput::Drop)
    } else if stock_at_start.equipped.grapple_beam {
        Some(UnproducedInput::GrappleBeam)
    } else {
        None
    }
}

/// The played rooms' frames of play all run the mini-map.
const MINI_MAP_RUNS: bool = true;

/// Whether an escape countdown has begun in `hud`: the doors read it to draw the countdown
/// through a passage and keep its colours lit.
pub(super) const fn countdown_begun(hud: &interface_hud::HudState) -> bool {
    matches!(hud.countdown, Countdown::Begun(_))
}

impl super::State {
    /// The HUD's frame of play, from `hud`, `samus` as the frame leaves her, where her moves
    /// left her and the `health` the frame leaves; State's HUD is not changed.
    pub(super) fn hud_frame(
        &self,
        hud: &HudFrame,
        samus: &samus_movement::Samus,
        after_moves: types::Position,
        health: samus_health::State,
        content: &Content,
        rules: &Rules,
    ) -> Result<(interface_hud::HudState, FrameOutputs), Fault> {
        let mut hud_state = self.hud.0.clone();
        let outputs = hud_state
            .frame_of_play(
                &rules.hud,
                &content.hud,
                &hud_inputs(hud, self, samus, after_moves, health, content),
            )
            .map_err(|_| Fault::Hud)?;
        if let Some(input) = unproduced(hud.stock_at_start, &outputs) {
            return Err(Fault::HudInput(input));
        }
        Ok((hud_state, outputs))
    }

    /// Retain the ordinary room HUD when the elevator locks her.
    #[must_use]
    pub fn locked_hud(
        &self,
        content: &Content,
        rules: &Rules,
        frame: &HudFrame,
    ) -> (
        crate::production::blackout::LockedHud,
        crate::production::blackout::HudContent,
    ) {
        crate::production::blackout::LockedHud::from_ordinary(
            &self.hud,
            (content.hud, content.map.clone(), self.passage.map_room),
            rules.hud.clone(),
            frame,
        )
    }

    /// Spec: screens-blackout `LockedStatusBar`. The HUD inputs `frame` leaves the locked
    /// status bar, with her facing and place and the mini-map as this frame runs it. Her stock
    /// word and the room's name have no producer here; the caller gives them as it observed
    /// them, only because the model's interface requires them. Nothing reads them, and #1161
    /// deletes them.
    #[must_use]
    pub fn ordinary_hud(
        &self,
        frame: &HudFrame,
        (stock, room): (
            types::ceres_blackout::StatusBarStock,
            types::ceres_blackout::RoomName,
        ),
    ) -> Option<types::ceres_blackout::OrdinaryHudInputs> {
        use types::save_files::{Ammunition, ReserveMode, Supply};
        let supply = |ammo| {
            let stock = frame.ammunition.of(ammo);
            Supply {
                current: stock.count,
                maximum: stock.capacity,
            }
        };
        let at = self.samus.movement.0.position;
        Some(types::ceres_blackout::OrdinaryHudInputs {
            capacity: types::WholeEnergy::new(frame.capacity)?,
            reserve: types::WholeEnergy::new(frame.reserve.energy)?,
            reserve_mode: match frame.reserve.mode {
                interface_hud::ReserveMode::Auto => ReserveMode::Automatic,
                interface_hud::ReserveMode::Manual => ReserveMode::Manual,
            },
            ammunition: enum_map::enum_map! {
                Ammunition::Missiles => supply(interface_hud::Ammo::Missiles),
                Ammunition::SuperMissiles => supply(interface_hud::Ammo::SuperMissiles),
                Ammunition::PowerBombs => supply(interface_hud::Ammo::PowerBombs),
            },
            stock,
            facing: self.samus.movement.0.pose.facing,
            position: Pair {
                x: at.x.pixel(),
                y: at.y.pixel(),
            },
            room,
            map: types::save_files::ExploredCells::new(
                super::save_snapshot::explored(&self.hud.0)
                    .to_bitmap()
                    .to_vec(),
            )?,
            mini_map_runs: MINI_MAP_RUNS,
            mini_map_off: self.hud.0.mini_map == interface_hud::MiniMapPower::Off,
        })
    }

    /// The HUD meets the boss as his placing hands it on, outside a frame of play, in the room
    /// the door she touched leads to.
    pub(super) fn meet_the_boss(
        &mut self,
        placing: RidleyPlacing,
        content: &Content,
        rules: &Rules,
    ) {
        let room = self
            .passage
            .held()
            .and_then(|through| super::passage::map_room(content, through));
        self.hud.0.boss_blanks_the_map(
            &rules.hud,
            &content.hud,
            ridley::encountered(placing.boss),
            room.map_or(self.passage.map_room.cell, |room| room.cell),
        );
    }
}

/// What a passage's frame brings the HUD's step outside play.
pub(super) fn out_of_play(report: &world_doors::Report) -> OutOfPlayInputs<'_> {
    OutOfPlayInputs {
        mini_map_turned_on: report.minimap_on,
        new_area: NewArea::SameArea,
        dropped: Dropped::Nothing,
        doors_draw: PassageDraws {
            sprites: report.runs[Activity::Drawn],
            countdown: report.runs[Activity::Timer],
        },
    }
}

/// What the HUD reads this frame: her moves, the energy Health leaves, and its neighbours.
fn hud_inputs<'a>(
    hud: &HudFrame,
    state: &super::State,
    samus: &samus_movement::Samus,
    after_moves: types::Position,
    health: samus_health::State,
    content: &'a Content,
) -> FrameInputs<'a> {
    let (select, cancel) = hud.buttons;
    let pose = samus.pose;
    FrameInputs {
        frame: state.frame.count,
        stock_at_start: hud.stock_at_start,
        moved_by: if state.elevator_locked() {
            MovedBy::Elevator
        } else {
            MovedBy::Player
        },
        controls: Controls {
            select,
            cancel,
            facing: facing(state.samus.movement.0.pose.facing),
        },
        mini_map: MiniMapInputs {
            runs: MINI_MAP_RUNS,
            turned_on: false,
            position: Pair {
                x: after_moves.x.pixel().0,
                y: after_moves.y.pixel().0,
            },
            room: state.passage.map_room,
            map: &content.map,
            map_collected: hud.map_collected,
        },
        mother_brain_falls: false,
        status: Status {
            energy: Energy {
                now: health.energy.whole.get(),
                capacity: hud.capacity,
            },
            reserve: hud.reserve,
            ammunition: hud.ammunition,
        },
        collected: None,
        // Neither the grapple beam nor stopped time is in this loop.
        muted_by: match pose.action {
            Action::Spinning => Some(Mute::SpinJump),
            Action::WallJumping => Some(Mute::WallJump),
            Action::AgainstWall
            | Action::Crouching
            | Action::Falling
            | Action::Jumping
            | Action::Landing(_)
            | Action::Leaping
            | Action::Moonwalking
            | Action::Morphing
            | Action::Recoiling
            | Action::Rolling
            | Action::Running
            | Action::StandingUp
            | Action::Still
            | Action::TakingOff
            | Action::Turning(_)
            | Action::Unmorphing => None,
        },
        dropped_before_status_bar: Dropped::Nothing,
        dropped_after_status_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: hud.countdown,
            start: hud.countdown_starts,
            // The count as the last frame left it: this frame's isn't counted yet.
            finished: FinishedFrames(state.frame.finished_frames),
        },
    }
}

/// Her pose's facing, as the HUD's switch reads it.
pub(in crate::production) const fn facing(facing: Facing) -> interface_hud::Facing {
    match facing {
        Facing::Screen => interface_hud::Facing::Screen,
        Facing::Left | Facing::Right => interface_hud::Facing::Away,
    }
}

#[cfg(test)]
mod tests;
