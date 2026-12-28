use std::path::Path;

use ::hud::{
    Ammo, AreaMap, CancelButton, ClickContext, Controls, CountdownInputs, Dropped, FinishedFrames,
    FrameCount, FrameInputs, MiniMapInputs, MiniMapTurn, MiniMapWake, MotherBrainFall, MovedBy,
    Room, SelectButton, StockAtStart,
};
use enum_map::EnumMap;
use serde::Deserialize;
use types::item_controls::ItemSwitchEligibility;
use types::supplies::{Reserve, ReserveMode, Stock, Supplies};
use types::{Facing, Pair, WholeEnergy};

use crate::replay::index::Window;
use crate::replay::{data_failure, hud, index::FixtureFile, result::Outcome};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HudOperands {
    format: String,
    row: String,
    initial_cut: u64,
    initial_wram_sha256: String,
    opportunity: Vec<Opportunity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    end_cut: u64,
    frame_count: u8,
    controls: TapeControls,
    map: MapPremises,
    status: TapeStatus,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum Possession {
    Owned,
    Missing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TapeControls {
    select: Select,
    cancel: Cancel,
    item_switch: ItemSwitchEligibility,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapPremises {
    runs: MiniMapTurn,
    turned_on: MiniMapWake,
    mother_brain_falls: MotherBrainFall,
    room_cell: [i32; 2],
    room_blocks: [u16; 2],
    area: u8,
    position: [u16; 2],
    map_collected: AreaMap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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

struct HudCursor {
    countdown: CountdownInputs,
    counts: EnumMap<Ammo, u16>,
}

impl HudCursor {
    fn after(self, ammunition: EnumMap<Ammo, Stock>) -> Self {
        let counts = ammunition.map(stock_count);
        let CountdownInputs {
            runs,
            start,
            finished: FinishedFrames(finished),
        } = self.countdown;
        Self {
            countdown: CountdownInputs {
                runs,
                start,
                finished: FinishedFrames(types::bounded::add_words(finished, 1).value.get()),
            },
            counts,
        }
    }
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
    let source: HudOperands = file.read(native)?;
    if source.format != "ceres-health-hud-operands-v2"
        || source.row != window.row
        || source.initial_cut != window.origin
        || source.initial_wram_sha256 != origin_pin
        || source
            .opportunity
            .iter()
            .map(|entry| entry.end_cut)
            .ne(window.cuts.clone())
    {
        Err(data_failure(
            Some(window.origin),
            "Health HUD origin or schedule",
        ))
    } else {
        let opportunities = source.opportunity;
        let mut cursor = HudCursor {
            countdown: CountdownInputs {
                runs: hud::countdown_runs(origin_wram, origin_wram)?,
                start: None,
                finished: hud::finished_frames(origin_wram)?,
            },
            counts: hud::stock_at_start(origin_wram)?.counts,
        };
        let initial = hud::status(origin_wram)?;
        let mut frames = Vec::with_capacity(opportunities.len());
        for observed in opportunities {
            let frame = inputs(observed, cursor.counts, cursor.countdown, initial)?;
            cursor = cursor.after(frame.supplies.ammunition);
            frames.push(frame);
        }
        Ok(frames)
    }
}

const fn stock_count(_: Ammo, stock: Stock) -> u16 {
    stock.count
}

fn inputs(
    observed: Opportunity,
    counts_at_start: EnumMap<Ammo, u16>,
    countdown: CountdownInputs,
    hud::HudStatus {
        energy,
        supplies: origin,
    }: hud::HudStatus,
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
    if controls.item_switch != ItemSwitchEligibility::CanSwitch {
        return Err(data_failure(Some(end_cut), "Health tail HUD who moves her"));
    }
    let stock = |[count, capacity]: [u16; 2]| Stock { count, capacity };
    let whole = |count| {
        WholeEnergy::new(count).ok_or_else(|| data_failure(Some(end_cut), "Health tail HUD energy"))
    };
    let pair = |[x, y]: [u16; 2]| Pair { x, y };
    let [x, y] = map.room_cell;
    let mut equipped = types::Set::default();
    if controls.grapple_beam == Possession::Owned {
        equipped.insert(types::Item::GrappleBeam);
    }
    if controls.x_ray_scope == Possession::Owned {
        equipped.insert(types::Item::XRayScope);
    }
    Ok(FrameInputs {
        frame: FrameCount(frame_count),
        stock_at_start: StockAtStart {
            counts: counts_at_start,
            equipped,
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
            runs: map.runs,
            turned_on: map.turned_on,
            position: pair(map.position),
            room: Room {
                cell: Pair { x, y },
                blocks: pair(map.room_blocks),
            },
            map_collected: map.map_collected,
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
        mother_brain_falls: map.mother_brain_falls,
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
