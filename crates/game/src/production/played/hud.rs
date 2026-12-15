use super::{Content, Fault, Rules};
use crate::production::ridley;
use actors::ceres::RidleyPlacing;
use hud::{
    CancelButton, Controls, Countdown, CountdownInputs, CountdownRuns, Dropped, FinishedFrames,
    FrameInputs, FrameOutputs, MiniMapInputs, MovedBy, Mute, NewArea, OutOfPlayInputs,
    PassageDraws, SelectButton, StartTime, StockAtStart,
};
use player::pose::Action;
use rooms::doors::Activity;
use types::{Pair, Parts};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    pub buttons: (SelectButton, CancelButton),
    pub stock_at_start: StockAtStart,
    pub map_collected: bool,
    pub countdown: CountdownRuns,
    pub countdown_starts: Option<StartTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnproducedInput {
    Drop,
    GrappleBeam,
}

pub(in crate::production) fn unproduced(
    stock_at_start: StockAtStart,
    outputs: &FrameOutputs,
) -> Option<UnproducedInput> {
    if outputs.selection_after_controls != hud::Selection::None {
        Some(UnproducedInput::Drop)
    } else if stock_at_start.has(hud::Selectable::GrappleBeam) {
        Some(UnproducedInput::GrappleBeam)
    } else {
        None
    }
}

const MINI_MAP_RUNS: bool = true;

pub(super) const fn countdown_begun(hud: &hud::HudState) -> bool {
    matches!(hud.countdown, Countdown::Begun(_))
}

impl super::State {
    pub(super) fn hud_frame(
        &self,
        hud: &HudFrame,
        samus: &player::movement::Samus,
        after_moves: types::Position,
        health: player::health::State,
        content: &Content,
        rules: &Rules,
    ) -> Result<(hud::HudState, FrameOutputs), Fault> {
        let mut hud_state = self.hud.clone();
        let outputs = hud_state
            .frame_of_play(
                hud::HudContent {
                    look: hud::HudLook {
                        rules: &rules.hud,
                        pictures: &content.hud,
                    },
                    map: &content.map,
                },
                &hud_inputs(hud, self, samus, after_moves, health.energy.whole),
            )
            .map_err(|_| Fault::Hud)?;
        if let Some(input) = unproduced(hud.stock_at_start, &outputs) {
            return Err(Fault::HudInput(input));
        }
        Ok((hud_state, outputs))
    }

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

    #[must_use]
    pub fn ordinary_hud(
        &self,
        (stock, room): (scenes::blackout::StatusBarStock, scenes::blackout::RoomName),
    ) -> Option<scenes::blackout::OrdinaryHudInputs> {
        let at = self.samus.movement.position;
        Some(scenes::blackout::OrdinaryHudInputs {
            stock,
            facing: self.samus.movement.pose.facing,
            position: Pair {
                x: at.x.pixel(),
                y: at.y.pixel(),
            },
            room,
            map: types::save_files::ExploredCells::new(
                super::save_snapshot::explored(&self.hud)
                    .to_bitmap()
                    .to_vec(),
            )?,
            mini_map_runs: MINI_MAP_RUNS,
            mini_map_off: self.hud.mini_map == hud::MiniMapPower::Off,
        })
    }

    pub(super) fn meet_the_boss(
        &mut self,
        placing: &RidleyPlacing,
        content: &Content,
        rules: &Rules,
    ) {
        self.hud.boss_blanks_the_map(
            hud::HudLook {
                rules: &rules.hud,
                pictures: &content.hud,
            },
            ridley::encountered(placing.boss),
            self.passage.map_room.cell,
        );
    }
}

pub(super) fn out_of_play(report: &rooms::doors::Report) -> OutOfPlayInputs<'static> {
    OutOfPlayInputs {
        mini_map_turned_on: report.minimap_on.turns_on().into(),
        new_area: NewArea::SameArea,
        dropped: Dropped::Nothing,
        doors_draw: match (report.runs[Activity::Timer], report.runs[Activity::Drawn]) {
            (true, _) => PassageDraws::Countdown,
            (false, true) => PassageDraws::OtherSprites,
            (false, false) => PassageDraws::Nothing,
        },
    }
}

fn hud_inputs(
    hud: &HudFrame,
    state: &super::State,
    samus: &player::movement::Samus,
    after_moves: types::Position,
    energy: types::WholeEnergy,
) -> FrameInputs {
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
            facing: state.samus.movement.pose.facing,
        },
        mini_map: MiniMapInputs {
            runs: hud::MiniMapTurn::Runs,
            turned_on: hud::MiniMapWake::Unchanged,
            position: Pair {
                x: after_moves.x.pixel().0,
                y: after_moves.y.pixel().0,
            },
            room: state.passage.map_room,
            map_collected: hud.map_collected.into(),
        },
        mother_brain_falls: hud::MotherBrainFall::NoFall,
        energy,
        supplies: state.progress.inventory.supplies,
        collected: None,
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
            finished: FinishedFrames(state.frame.finished_frames),
        },
    }
}

#[cfg(test)]
mod tests;
