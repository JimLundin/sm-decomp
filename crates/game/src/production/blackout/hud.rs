use super::Fault;
use crate::exact::tilemap::TileQueue;
use crate::intent::{OverlayRows, TileWrite};
use crate::production::hud::entries;
use crate::state::video::NmiBatch;
use enum_map::EnumMap;
use interface_hud::{
    Ammo, Ammunition, CancelButton, Controls, CountdownInputs, CountdownPicture, Dropped, Energy,
    FinishedFrames, FrameCount, FrameInputs, HerMap, HudPictures, MiniMapInputs, MovedBy, Reserve,
    Room, Rules, SelectButton, Status, Stock, StockAtStart,
};
use serde::{Deserialize, Serialize};
use types::Pair;
use types::ceres_blackout::{CountdownRuns, Mover, StatusBarInputs};
use types::supplies::{self, ReserveMode};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LockedHud {
    pub model: interface_hud::HudState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudContent {
    pub rules: Rules,
    pub pictures: HudPictures,
    pub map: HerMap,
    pub room: Room,
    pub map_collected: bool,
    pub stock: StockAtStart,
}

impl LockedHud {
    #[must_use]
    pub fn from_ordinary(
        model: &interface_hud::HudState,
        (pictures, map, room): (HudPictures, HerMap, Room),
        rules: Rules,
        frame: &crate::production::played::HudFrame,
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
                map_collected: frame.map_collected,
                stock: frame.stock_at_start,
            },
        )
    }

    pub(in crate::production) fn prepare(
        &mut self,
        content: &HudContent,
        bar: &StatusBarInputs,
        batch: &mut NmiBatch,
    ) -> Result<CountdownPicture, Fault> {
        if !bar.events.is_empty() {
            return Err(Fault::Hud);
        }
        let ordinary = &bar.ordinary;
        let status = Status {
            energy: Energy {
                now: bar.energy.get(),
                capacity: ordinary.capacity.get(),
            },
            reserve: Reserve {
                energy: ordinary.reserve.get(),
                mode: reserve_mode(ordinary.reserve_mode),
            },
            ammunition: ammunition(&ordinary.ammunition).ok_or(Fault::Hud)?,
        };
        let frame = FrameInputs {
            frame: FrameCount(bar.frame.0),
            stock_at_start: content.stock,
            moved_by: moved_by(bar.mover),
            controls: Controls {
                select: SelectButton::NotPressed,
                cancel: CancelButton::NotPressed,
                facing: crate::production::played::hud::facing(ordinary.facing),
            },
            mini_map: MiniMapInputs {
                runs: ordinary.mini_map_runs,
                turned_on: false,
                position: Pair {
                    x: ordinary.position.x.0,
                    y: ordinary.position.y.0,
                },
                room: content.room,
                map: &content.map,
                map_collected: content.map_collected,
            },
            mother_brain_falls: false,
            status,
            collected: None,
            muted_by: None,
            dropped_before_status_bar: Dropped::Nothing,
            dropped_after_status_bar: Dropped::Nothing,
            countdown: CountdownInputs {
                runs: runs(bar.countdown),
                start: None,
                finished: FinishedFrames(bar.finished.0),
            },
        };
        let out = self
            .model
            .frame_of_play(&content.rules, &content.pictures, &frame)
            .map_err(|_| Fault::Timer)?;
        if let Some(input) = crate::production::played::hud::unproduced(content.stock, &out) {
            return Err(Fault::HudInput(input));
        }
        if !out.events.is_empty() {
            return Err(Fault::Hud);
        }
        let cells = entries(&self.model).map_err(|_| Fault::Hud)?;
        TileQueue::new(batch).write(&TileWrite::Overlay(OverlayRows { row: 1, cells }));
        Ok(out.countdown.picture)
    }
}

pub(super) const fn moved_by(mover: Mover) -> MovedBy {
    match mover {
        Mover::Player => MovedBy::Player,
        Mover::StationElevator => MovedBy::Elevator,
    }
}

pub(super) const fn runs(countdown: CountdownRuns) -> interface_hud::CountdownRuns {
    match countdown {
        CountdownRuns::Counts => interface_hud::CountdownRuns::MaintainCountdown,
        CountdownRuns::OnlyShows => interface_hud::CountdownRuns::PresentationOnly,
    }
}

const fn reserve_mode(mode: ReserveMode) -> interface_hud::ReserveMode {
    match mode {
        ReserveMode::Automatic => interface_hud::ReserveMode::Auto,
        ReserveMode::Manual | ReserveMode::NoTank => interface_hud::ReserveMode::Manual,
    }
}

fn ammunition(supplies: &EnumMap<supplies::Ammo, supplies::Stock>) -> Option<Ammunition> {
    let stock = |kind| {
        let supplies::Stock { count, capacity } = supplies[kind];
        Stock { count, capacity }
    };
    Ammunition::new(enum_map::enum_map! {
        Ammo::Missiles => stock(supplies::Ammo::Missiles),
        Ammo::SuperMissiles => stock(supplies::Ammo::SuperMissiles),
        Ammo::PowerBombs => stock(supplies::Ammo::PowerBombs),
    })
}
