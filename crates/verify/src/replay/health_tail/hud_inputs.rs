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
    fn origin(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            countdown: CountdownInputs {
                runs: hud::countdown_runs(wram, wram)?,
                start: None,
                finished: hud::finished_frames(wram)?,
            },
            counts: hud::stock_at_start(wram)?.counts,
        })
    }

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
    schedule(&source, window, origin_pin)?;
    let empty = HudTape {
        cursor: HudCursor::origin(origin_wram)?,
        frames: Vec::with_capacity(source.opportunity.len()),
    };
    let initial = hud::status(origin_wram)?;
    let HudTape { frames, .. } = source
        .opportunity
        .into_iter()
        .try_fold(empty, |tape, observed| tape.read(observed, initial))?;
    Ok(frames)
}

fn schedule(source: &HudOperands, window: &Window<'_>, origin_pin: &str) -> Result<(), Outcome> {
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
        Ok(())
    }
}

struct HudTape {
    cursor: HudCursor,
    frames: Vec<FrameInputs>,
}

impl HudTape {
    fn read(mut self, observed: Opportunity, initial: hud::HudStatus) -> Result<Self, Outcome> {
        let frame = inputs(observed, self.cursor.counts, self.cursor.countdown, initial)?;
        let cursor = self.cursor.after(frame.supplies.ammunition);
        self.frames.push(frame);
        Ok(Self {
            cursor,
            frames: self.frames,
        })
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
    premises(&map, &controls, end_cut)?;
    Ok(FrameInputs {
        frame: FrameCount(frame_count),
        stock_at_start: StockAtStart {
            counts: counts_at_start,
            equipped: equipped(&controls),
        },
        moved_by: MovedBy::Player,
        controls: buttons(&controls),
        mini_map: mini_map(&map),
        energy,
        supplies: supplies(&status, origin.reserve.capacity, end_cut)?,
        mother_brain_falls: map.mother_brain_falls,
        collected: None,
        click_context: ClickContext::Unrestricted,
        dropped_before_status_bar: dropped(status.dropped_before),
        dropped_after_status_bar: dropped(status.dropped_after),
        countdown,
    })
}

fn premises(map: &MapPremises, controls: &TapeControls, end_cut: u64) -> Result<(), Outcome> {
    if data::room::Area::try_from(map.area) == Ok(data::room::Area::Ceres) {
        mover(controls, end_cut)
    } else {
        Err(data_failure(
            Some(end_cut),
            "Health tail HUD frame premises",
        ))
    }
}

fn mover(controls: &TapeControls, end_cut: u64) -> Result<(), Outcome> {
    if controls.item_switch == ItemSwitchEligibility::CanSwitch {
        Ok(())
    } else {
        Err(data_failure(Some(end_cut), "Health tail HUD who moves her"))
    }
}

fn equipped(controls: &TapeControls) -> types::Set<types::Item> {
    [
        owned(controls.grapple_beam, types::Item::GrappleBeam),
        owned(controls.x_ray_scope, types::Item::XRayScope),
    ]
    .into_iter()
    .flatten()
    .collect()
}

const fn buttons(controls: &TapeControls) -> Controls {
    Controls {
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
    }
}

const fn owned(possession: Possession, item: types::Item) -> Option<types::Item> {
    match possession {
        Possession::Owned => Some(item),
        Possession::Missing => None,
    }
}

const fn stock([count, capacity]: [u16; 2]) -> Stock {
    Stock { count, capacity }
}

const fn pair([x, y]: [u16; 2]) -> Pair<u16> {
    Pair { x, y }
}

fn mini_map(map: &MapPremises) -> MiniMapInputs {
    let [x, y] = map.room_cell;
    MiniMapInputs {
        runs: map.runs,
        turned_on: map.turned_on,
        position: pair(map.position),
        room: Room {
            cell: Pair { x, y },
            blocks: pair(map.room_blocks),
        },
        map_collected: map.map_collected,
    }
}

fn supplies(
    status: &TapeStatus,
    reserve_capacity: WholeEnergy,
    end_cut: u64,
) -> Result<Supplies, Outcome> {
    let TapeStatus {
        muted_by: Absent::None,
        collected: Absent::None,
        ..
    } = status;
    let whole = |count| {
        WholeEnergy::new(count).ok_or_else(|| data_failure(Some(end_cut), "Health tail HUD energy"))
    };
    Ok(Supplies {
        energy_capacity: whole(status.energy_capacity)?,
        reserve: Reserve {
            energy: whole(status.reserve_energy)?,
            capacity: reserve_capacity,
            mode: match status.reserve_mode {
                Refill::Auto => ReserveMode::Automatic,
                Refill::Manual => ReserveMode::Manual,
            },
        },
        ammunition: EnumMap::from_array([
            stock(status.missiles),
            stock(status.super_missiles),
            stock(status.power_bombs),
        ]),
    })
}

const fn dropped(drop: Drop) -> Dropped {
    match drop {
        Drop::Nothing => Dropped::Nothing,
        Drop::Selection => Dropped::Selection,
        Drop::OneShotItemAlone => Dropped::OneShotItemAlone,
    }
}
