use super::Fault;
use crate::exact::encode::tiles;
use crate::production::hud::{ControlsTurn, Frame, FrameFault, entries, mini_map};
use crate::state::video::NmiBatch;
use hud::{
    CancelButton, ClickContext, Controls, CountdownInputs, CountdownPicture, FinishedFrames,
    FrameCount, HudPictures, ItemControlInputs, MovedBy, Room, Rules, SamusMap, SelectButton,
    StockAtStart,
};
use scenes::blackout::{CountdownRuns, LockedStatusBar, Mover, StatusBarFrames};
use serde::{Deserialize, Serialize};
use types::RoomLock;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LockedHud {
    pub model: hud::HudState,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct HudContent {
    pub rules: Rules,
    pub pictures: HudPictures,
    pub map: SamusMap,
    pub room: Room,
    pub map_collected: hud::AreaMap,
    pub stock: StockAtStart,
}

impl LockedHud {
    pub(in crate::production) fn prepare(
        &mut self,
        content: &HudContent,
        bar: &LockedStatusBar,
        batch: &mut NmiBatch,
    ) -> Result<CountdownPicture, Fault> {
        if !bar.events.is_empty() {
            return Err(Fault::Hud);
        }
        let out = ControlsTurn::Late(&mut self.model)
            .finish(
                hud::HudContent {
                    look: hud::HudLook {
                        rules: &content.rules,
                        pictures: &content.pictures,
                    },
                    map: &content.map,
                },
                hud_frame(content, bar),
            )
            .map_err(|fault| match fault {
                FrameFault::Countdown => Fault::Timer,
                FrameFault::Input(input) => Fault::HudInput(input),
            })?;
        if out.events.is_empty() {
            let cells = entries(&self.model).map_err(|_| Fault::Hud)?;
            tiles::queue_overlay(batch, 1, &cells);
            Ok(out.countdown.picture)
        } else {
            Err(Fault::Hud)
        }
    }
}

const fn hud_frame(content: &HudContent, bar: &LockedStatusBar) -> Frame {
    let ordinary = &bar.ordinary;
    let StatusBarFrames(frame_count) = bar.frame;
    Frame {
        count: FrameCount(frame_count),
        item_controls: ItemControlInputs {
            stock: content.stock,
            moved_by: moved_by(bar.mover),
            controls: Controls {
                select: SelectButton::NotPressed,
                cancel: CancelButton::NotPressed,
                facing: ordinary.facing,
            },
        },
        mini_map: mini_map(
            ordinary.mini_map_turn,
            ordinary.position,
            content.room,
            content.map_collected,
        ),
        energy: bar.energy,
        supplies: bar.supplies,
        click_context: ClickContext::Unrestricted,
        countdown: CountdownInputs {
            runs: runs(bar.countdown),
            start: None,
            finished: FinishedFrames(bar.finished.completed()),
        },
    }
}

pub(super) const fn moved_by(mover: Mover) -> MovedBy {
    let lock = match mover {
        Mover::Player => RoomLock::Open,
        Mover::StationElevator => RoomLock::Locked,
    };
    crate::production::hud::moved_by(lock)
}

pub(super) const fn runs(countdown: CountdownRuns) -> hud::CountdownRuns {
    match countdown {
        CountdownRuns::Counts => hud::CountdownRuns::MaintainCountdown,
        CountdownRuns::OnlyShows => hud::CountdownRuns::PresentationOnly,
    }
}
