use super::{Content, Fault, Rules};
use crate::production::ridley;
use boss_ceres_ridley::RidleyPlacing;
use interface_hud::{
    Ammunition, CancelButton, Controls, Countdown, CountdownInputs, CountdownRuns, Dropped, Energy,
    FinishedFrames, FrameInputs, FrameOutputs, MiniMapInputs, MovedBy, Mute, NewArea,
    OutOfPlayInputs, PassageDraws, Reserve, SelectButton, StartTime, Status, StockAtStart,
};
use types::supplies::{Ammo, ReserveMode, Supplies};
use types::{Action, Facing, Pair, Parts};
use world_doors::Activity;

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
    if outputs.selection_after_controls != interface_hud::Selection::None {
        Some(UnproducedInput::Drop)
    } else if stock_at_start.equipped.grapple_beam {
        Some(UnproducedInput::GrappleBeam)
    } else {
        None
    }
}

const MINI_MAP_RUNS: bool = true;

pub(super) const fn countdown_begun(hud: &interface_hud::HudState) -> bool {
    matches!(hud.countdown, Countdown::Begun(_))
}

impl super::State {
    pub(super) fn hud_frame(
        &self,
        hud: &HudFrame,
        samus: &samus_movement::Samus,
        after_moves: types::Position,
        health: samus_health::State,
        content: &Content,
        rules: &Rules,
    ) -> Result<(interface_hud::HudState, FrameOutputs), Fault> {
        let status = status(health, &self.progress.inventory.supplies).ok_or(Fault::Hud)?;
        let mut hud_state = self.hud.clone();
        let outputs = hud_state
            .frame_of_play(
                &rules.hud,
                &content.hud,
                &hud_inputs(hud, self, samus, after_moves, status, content),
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
        (stock, room): (
            types::ceres_blackout::StatusBarStock,
            types::ceres_blackout::RoomName,
        ),
    ) -> Option<types::ceres_blackout::OrdinaryHudInputs> {
        let supplies = &self.progress.inventory.supplies;
        let at = self.samus.movement.position;
        Some(types::ceres_blackout::OrdinaryHudInputs {
            capacity: supplies.energy_capacity,
            reserve: supplies.reserve.energy,
            reserve_mode: supplies.reserve.mode,
            ammunition: supplies.ammunition,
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
            mini_map_off: self.hud.mini_map == interface_hud::MiniMapPower::Off,
        })
    }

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
        self.hud.boss_blanks_the_map(
            &rules.hud,
            &content.hud,
            ridley::encountered(placing.boss),
            room.map_or(self.passage.map_room.cell, |room| room.cell),
        );
    }
}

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

fn status(health: samus_health::State, supplies: &Supplies) -> Option<Status> {
    let ammunition = Ammunition::new(enum_map::EnumMap::from_fn(|ammo| {
        let kind = match ammo {
            interface_hud::Ammo::Missiles => Ammo::Missiles,
            interface_hud::Ammo::SuperMissiles => Ammo::SuperMissiles,
            interface_hud::Ammo::PowerBombs => Ammo::PowerBombs,
        };
        let stock = supplies.ammunition[kind];
        interface_hud::Stock {
            count: stock.count,
            capacity: stock.capacity,
        }
    }))?;
    let mode = if supplies.reserve.mode == ReserveMode::Automatic {
        interface_hud::ReserveMode::Auto
    } else {
        interface_hud::ReserveMode::Manual
    };
    Some(Status {
        energy: Energy {
            now: health.energy.whole.get(),
            capacity: supplies.energy_capacity.get(),
        },
        reserve: Reserve {
            energy: supplies.reserve.energy.get(),
            mode,
        },
        ammunition,
    })
}

fn hud_inputs<'a>(
    hud: &HudFrame,
    state: &super::State,
    samus: &samus_movement::Samus,
    after_moves: types::Position,
    status: Status,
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
            facing: facing(state.samus.movement.pose.facing),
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
        status,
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

pub(in crate::production) const fn facing(facing: Facing) -> interface_hud::Facing {
    match facing {
        Facing::Screen => interface_hud::Facing::Screen,
        Facing::Left | Facing::Right => interface_hud::Facing::Away,
    }
}

#[cfg(test)]
mod tests;
