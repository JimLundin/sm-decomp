use super::{Content, Fault, Rules};
use crate::content::encounter::Sources;
use crate::production::{
    hud::{self as production_hud, ControlsTurn, Frame, FrameFault},
    ridley,
};
use actors::bosses::ridley::RidleyPlacing;
use hud::{
    ClickContext, Controls, CountdownInputs, CountdownRuns, Dropped, FinishedFrames, FrameOutputs,
    ItemButtons, ItemControlInputs, NewArea, PassageInputs, StartTime, StockAtStart,
};
use types::{Pair, Parts};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    pub buttons: ItemButtons,
    pub stock_at_start: StockAtStart,
    pub map_collected: hud::AreaMap,
    pub countdown: CountdownRuns,
}

pub(super) const fn countdown_begun(hud: &hud::HudState) -> rooms::doors::PassageTimer {
    play::passage_timer(&hud.countdown)
}

#[derive(Clone, Copy)]
pub(super) struct PostMoveHud {
    pub(super) pose: player::pose::Pose,
    pub(super) unfitted_position: types::Position,
    pub(super) energy: types::WholeEnergy,
    pub(super) countdown_start: Option<StartTime>,
}

#[derive(Clone, Copy)]
pub(super) struct HudTurn {
    pub clock: super::frame::State,
    pub supplies: types::supplies::Supplies,
    pub hud: HudFrame,
    pub after: PostMoveHud,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct EscapeHud {
    pub(in crate::production) ordinary: scenes::blackout::OrdinaryHudInputs,
    room: hud::Room,
    map_collected: hud::AreaMap,
    stock: StockAtStart,
}

impl EscapeHud {
    pub(in crate::production) fn content(
        &self,
        content: &Content,
        rules: &Rules,
    ) -> crate::production::blackout::HudContent {
        crate::production::blackout::HudContent {
            rules: rules.hud.clone(),
            pictures: content.hud,
            map: content.map.clone(),
            room: self.room,
            map_collected: self.map_collected,
            stock: self.stock,
        }
    }
}

impl super::State {
    #[cfg(test)]
    pub(super) fn hud_frame(
        &self,
        turn: HudTurn,
        content: &Content,
        rules: &Rules,
    ) -> Result<play::HudSample, Fault> {
        let mut state = self.hud.clone();
        let outputs = self.finish_hud(
            ControlsTurn::Late(&mut state),
            turn,
            Sources { content, rules },
        )?;
        Ok(play::HudSample { state, outputs })
    }

    pub(super) fn finish_hud(
        &self,
        controls: ControlsTurn<'_>,
        turn: HudTurn,
        Sources { content, rules }: Sources<'_>,
    ) -> Result<FrameOutputs, Fault> {
        let hud_content = hud::HudContent {
            look: hud::HudLook {
                rules: &rules.hud,
                pictures: &content.hud,
            },
            map: &content.map,
        };
        controls
            .finish(hud_content, hud_frame(self, turn))
            .map_err(|fault| match fault {
                FrameFault::Countdown => Fault::Hud,
                FrameFault::Input(input) => Fault::HudInput(input),
            })
    }

    #[must_use]
    pub(in crate::production) fn locked_hud(&self) -> crate::production::blackout::LockedHud {
        crate::production::blackout::LockedHud {
            model: self.hud.clone(),
        }
    }

    #[must_use]
    pub(in crate::production) fn escape_hud(
        &self,
        progress: &session::progress::Progress,
        ordinary: scenes::blackout::OrdinaryHudInputs,
    ) -> EscapeHud {
        EscapeHud {
            ordinary,
            room: self.passage.map_room,
            map_collected: HudFrame::map_collected(progress, self.passage.room.area),
            stock: HudFrame::stock_at_start(progress),
        }
    }

    #[must_use]
    pub fn ordinary_hud(
        &self,
        stock: scenes::blackout::StatusBarStock,
        room: scenes::blackout::RoomName,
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
            mini_map_turn: hud::MiniMapTurn::Runs,
            mini_map_power: self.hud.mini_map,
        })
    }

    pub(super) fn meet_the_boss(
        &mut self,
        placing: &RidleyPlacing,
        content: &Content,
        rules: &Rules,
    ) {
        self.hud.blank_boss_map(
            hud::HudLook {
                rules: &rules.hud,
                pictures: &content.hud,
            },
            ridley::encountered(placing.boss),
            self.passage.map_room.cell,
        );
    }
}

pub(super) fn out_of_play(report: &rooms::doors::Report) -> PassageInputs {
    PassageInputs {
        mini_map_wake: play::passage_minimap(report.minimap_on),
        new_area: NewArea::SameArea,
        dropped: Dropped::Nothing,
        doors_draw: play::passage_draws(report),
    }
}

fn hud_frame(
    state: &super::State,
    HudTurn {
        clock,
        supplies,
        hud,
        after:
            PostMoveHud {
                pose,
                unfitted_position: after_moves,
                energy,
                countdown_start,
            },
    }: HudTurn,
) -> Frame {
    let ItemButtons { select, cancel } = hud.buttons;
    Frame {
        count: clock.count,
        item_controls: ItemControlInputs {
            stock: hud.stock_at_start,
            moved_by: moved_by(state),
            controls: Controls {
                select,
                cancel,
                facing: state.samus.movement.pose.facing,
            },
        },
        mini_map: production_hud::mini_map(
            hud::MiniMapTurn::Runs,
            Pair {
                x: after_moves.x.pixel(),
                y: after_moves.y.pixel(),
            },
            state.passage.map_room,
            hud.map_collected,
        ),
        energy,
        supplies,
        click_context: ClickContext::Action(pose.action),
        countdown: CountdownInputs {
            runs: hud.countdown,
            start: countdown_start,
            finished: FinishedFrames(clock.finished_frames),
        },
    }
}

pub(in crate::production) const fn moved_by(state: &super::State) -> hud::MovedBy {
    production_hud::moved_by(state.elevator_lock().room_lock())
}

#[cfg(test)]
mod tests;
