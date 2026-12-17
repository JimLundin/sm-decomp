use std::path::Path;

use ::hud::{
    Ammo, CancelButton, ClickContext, Controls, CountdownInputs, Dropped, FrameCount, FrameInputs,
    MiniMapInputs, MovedBy, Room, SelectButton, StockAtStart,
};
use enum_map::EnumMap;
use serde::Deserialize;
use types::supplies::{Reserve, ReserveMode, Stock, Supplies};
use types::{Facing, Pair, WholeEnergy};

use super::tests::WramTape;
use crate::replay::index::Window;
use crate::replay::{data_failure, hud, index::FixtureFile, result::Outcome};

#[derive(Deserialize)]
struct Opportunity {
    end_cut: u64,
    frame_count: u8,
    controls: TapeControls,
    map: MapPremises,
    status: TapeStatus,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Switching {
    Available,
    Unavailable,
}

impl From<bool> for Switching {
    fn from(allowed: bool) -> Self {
        if allowed {
            Self::Available
        } else {
            Self::Unavailable
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Possession {
    Owned,
    Missing,
}

impl From<bool> for Possession {
    fn from(owned: bool) -> Self {
        if owned { Self::Owned } else { Self::Missing }
    }
}

#[derive(Deserialize)]
struct TapeControls {
    select: Select,
    cancel: Cancel,
    can_switch: Switching,
    grapple_beam: Possession,
    x_ray_scope: Possession,
}

#[derive(Clone, Copy, Deserialize)]
enum Select {
    NotPressed,
    Pressed,
}

#[derive(Clone, Copy, Deserialize)]
enum Cancel {
    NotPressed,
    Pressed,
    Held,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum MiniMapRefresh {
    Enabled,
    Held,
}

impl From<bool> for MiniMapRefresh {
    fn from(enabled: bool) -> Self {
        if enabled { Self::Enabled } else { Self::Held }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Event {
    Occurred,
    Quiet,
}

impl From<bool> for Event {
    fn from(occurred: bool) -> Self {
        if occurred {
            Self::Occurred
        } else {
            Self::Quiet
        }
    }
}

#[derive(Deserialize)]
struct MapPremises {
    runs: MiniMapRefresh,
    #[serde(flatten)]
    events: MapEvents,
    room_cell: [i32; 2],
    room_blocks: [u16; 2],
    area: u8,
    position: [u16; 2],
    map_collected: Possession,
}

#[derive(Deserialize)]
struct MapEvents {
    turned_on: Event,
    mother_brain_falls: Event,
}

#[derive(Deserialize)]
struct TapeStatus {
    energy_capacity: u16,
    reserve_mode: Refill,
    reserve_energy: u16,
    missiles: [u16; 2],
    super_missiles: [u16; 2],
    power_bombs: [u16; 2],
    muted_by: Absent,
    collected: Absent,
    dropped_before: Drop,
    dropped_after: Drop,
}

#[derive(Clone, Copy, Deserialize)]
enum Refill {
    Auto,
    Manual,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum Drop {
    Nothing,
    Selection,
    OneShotItemAlone,
}

#[derive(Deserialize)]
enum Absent {
    None,
}

#[derive(Clone, Copy)]
pub(crate) struct Origin<'a> {
    pub pin: &'a str,
    pub wram: &'a [u8],
}

pub(crate) fn load(
    file: &FixtureFile,
    native: &Path,
    window: &Window<'_>,
    origin: Origin<'_>,
) -> Result<Vec<FrameInputs>, Outcome> {
    let Origin {
        pin: origin_pin,
        wram: origin_wram,
    } = origin;
    let source: WramTape<Opportunity> = file.read(native)?;
    let opportunities = source.frames(window, origin_pin, |entry| entry.end_cut)?;
    let mut countdown = CountdownInputs {
        runs: hud::countdown_runs(origin_wram, origin_wram)?,
        start: None,
        finished: hud::finished_frames(origin_wram)?,
    };
    let mut counts = hud::stock_at_start(origin_wram)?.counts;
    let origin = hud::status(origin_wram)?;
    let mut frames = Vec::with_capacity(opportunities.len());
    for observed in opportunities {
        let frame = inputs(observed, counts, countdown, origin)?;
        counts = EnumMap::from_fn(|ammo| frame.supplies.ammunition[ammo].count);
        countdown.finished.0 = countdown.finished.0.wrapping_add(1);
        frames.push(frame);
    }
    Ok(frames)
}

fn inputs(
    observed: Opportunity,
    counts_at_start: EnumMap<Ammo, u16>,
    countdown: CountdownInputs,
    (energy, origin): (WholeEnergy, Supplies),
) -> Result<FrameInputs, Outcome> {
    let Opportunity {
        end_cut,
        frame_count,
        controls,
        map,
        status,
    } = observed;
    let TapeStatus {
        energy_capacity,
        reserve_mode,
        reserve_energy,
        missiles,
        super_missiles,
        power_bombs,
        muted_by: Absent::None,
        collected: Absent::None,
        dropped_before,
        dropped_after,
    } = status;
    if data::room::Area::try_from(map.area) != Ok(data::room::Area::Ceres) {
        return Err(data_failure(
            Some(end_cut),
            "Health tail HUD frame premises",
        ));
    }
    if controls.can_switch != Switching::Available {
        return Err(data_failure(Some(end_cut), "Health tail HUD who moves her"));
    }
    let stock = |[count, capacity]: [u16; 2]| Stock { count, capacity };
    let whole = |count| {
        WholeEnergy::new(count).ok_or_else(|| data_failure(Some(end_cut), "Health tail HUD energy"))
    };
    let pair = |[x, y]: [u16; 2]| Pair { x, y };
    let [x, y] = map.room_cell;
    Ok(FrameInputs {
        frame: FrameCount(frame_count),
        stock_at_start: StockAtStart {
            counts: counts_at_start,
            equipped: enum_map::enum_map! { types::Item::GrappleBeam => controls.grapple_beam == Possession::Owned, types::Item::XRayScope => controls.x_ray_scope == Possession::Owned, _ => false },
        },
        moved_by: MovedBy::Player,
        controls: Controls {
            select: match controls.select {
                Select::NotPressed => SelectButton::NotPressed,
                Select::Pressed => SelectButton::Pressed,
            },
            cancel: match controls.cancel {
                Cancel::NotPressed => CancelButton::NotPressed,
                Cancel::Pressed => CancelButton::Pressed,
                Cancel::Held => CancelButton::Held,
            },
            facing: Facing::Left,
        },
        mini_map: MiniMapInputs {
            runs: (map.runs == MiniMapRefresh::Enabled).into(),
            turned_on: (map.events.turned_on == Event::Occurred).into(),
            position: pair(map.position),
            room: Room {
                cell: Pair { x, y },
                blocks: pair(map.room_blocks),
            },
            map_collected: (map.map_collected == Possession::Owned).into(),
        },
        energy,
        supplies: Supplies {
            energy_capacity: whole(energy_capacity)?,
            reserve: Reserve {
                energy: whole(reserve_energy)?,
                capacity: origin.reserve.capacity,
                mode: match reserve_mode {
                    Refill::Auto => ReserveMode::Automatic,
                    Refill::Manual => ReserveMode::Manual,
                },
            },
            ammunition: enum_map::enum_map! {
                Ammo::Missiles => stock(missiles),
                Ammo::SuperMissiles => stock(super_missiles),
                Ammo::PowerBombs => stock(power_bombs),
            },
        },
        mother_brain_falls: (map.events.mother_brain_falls == Event::Occurred).into(),
        collected: None,
        click_context: ClickContext::Unrestricted,
        dropped_before_status_bar: dropped(dropped_before),
        dropped_after_status_bar: dropped(dropped_after),
        countdown,
    })
}

const fn dropped(drop: Drop) -> Dropped {
    match drop {
        Drop::Nothing => Dropped::Nothing,
        Drop::Selection => Dropped::Selection,
        Drop::OneShotItemAlone => Dropped::OneShotItemAlone,
    }
}
