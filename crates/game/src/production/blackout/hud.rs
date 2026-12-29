use super::Fault;
use crate::exact::encode::tiles;
use crate::production::hud::entries;
use crate::state::video::NmiBatch;
use core::num::Wrapping;
use hud::{
    CancelButton, ClickContext, Controls, CountdownInputs, CountdownPicture, Dropped,
    FinishedFrames, FrameCount, FrameInputs, HerMap, HudPictures, MiniMapInputs, MovedBy, Room,
    Rules, SelectButton, StockAtStart,
};
use scenes::blackout::{CountdownRuns, LockedStatusBar, Mover, StatusBarFrames};
use serde::{Deserialize, Serialize};
use types::Pair;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LockedHud {
    pub model: hud::HudState,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct HudContent {
    pub rules: Rules,
    pub pictures: HudPictures,
    pub map: HerMap,
    pub room: Room,
    pub map_collected: hud::AreaMap,
    pub stock: StockAtStart,
}

impl LockedHud {
    #[must_use]
    pub fn from_ordinary(
        model: &hud::HudState,
        (pictures, map, room): (HudPictures, HerMap, Room),
        rules: Rules,
        (stock, map_collected): (StockAtStart, hud::AreaMap),
    ) -> (Self, HudContent) {
        (
            Self {
                model: model.clone(),
            },
            HudContent {
                rules,
                pictures,
                map,
                room,
                map_collected,
                stock,
            },
        )
    }

    pub(in crate::production) fn prepare(
        &mut self,
        content: &HudContent,
        bar: &LockedStatusBar,
        batch: &mut NmiBatch,
    ) -> Result<CountdownPicture, Fault> {
        if bar.events.is_empty() {
            self.prepare_frame(content, &frame_inputs(content, bar), batch)
        } else {
            Err(Fault::Hud)
        }
    }

    fn prepare_frame(
        &mut self,
        content: &HudContent,
        frame: &FrameInputs,
        batch: &mut NmiBatch,
    ) -> Result<CountdownPicture, Fault> {
        let out = self
            .model
            .frame_of_play(
                hud::HudContent {
                    look: hud::HudLook {
                        rules: &content.rules,
                        pictures: &content.pictures,
                    },
                    map: &content.map,
                },
                frame,
            )
            .map_err(|_| Fault::Timer)?;
        if let Some(input) = crate::production::played::hud::unproduced(content.stock, &out) {
            return Err(Fault::HudInput(input));
        }
        if out.events.is_empty() {
            let cells = entries(&self.model).map_err(|_| Fault::Hud)?;
            tiles::queue_overlay(batch, 1, &cells);
            Ok(out.countdown.picture)
        } else {
            Err(Fault::Hud)
        }
    }
}

const fn frame_inputs(content: &HudContent, bar: &LockedStatusBar) -> FrameInputs {
    let ordinary = &bar.ordinary;
    let StatusBarFrames(frame_count) = bar.frame;
    let Wrapping(x) = ordinary.position.x;
    let Wrapping(y) = ordinary.position.y;
    FrameInputs {
        frame: FrameCount(frame_count),
        stock_at_start: content.stock,
        moved_by: moved_by(bar.mover),
        controls: Controls {
            select: SelectButton::NotPressed,
            cancel: CancelButton::NotPressed,
            facing: ordinary.facing,
        },
        mini_map: MiniMapInputs {
            runs: ordinary.mini_map_turn,
            turned_on: hud::MiniMapWake::Unchanged,
            position: Pair { x, y },
            room: content.room,
            map_collected: content.map_collected,
        },
        mother_brain_falls: hud::MotherBrainFall::NoFall,
        energy: bar.energy,
        supplies: bar.supplies,
        collected: None,
        click_context: ClickContext::Unrestricted,
        dropped_before_status_bar: Dropped::Nothing,
        dropped_after_status_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: runs(bar.countdown),
            start: None,
            finished: FinishedFrames(bar.finished.completed()),
        },
    }
}

pub(super) const fn moved_by(mover: Mover) -> MovedBy {
    match mover {
        Mover::Player => MovedBy::Player,
        Mover::StationElevator => MovedBy::Elevator,
    }
}

pub(super) const fn runs(countdown: CountdownRuns) -> hud::CountdownRuns {
    match countdown {
        CountdownRuns::Counts => hud::CountdownRuns::MaintainCountdown,
        CountdownRuns::OnlyShows => hud::CountdownRuns::PresentationOnly,
    }
}
