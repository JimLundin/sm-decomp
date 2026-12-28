use super::platform::{Controller, RoomLoadLeft};
use crate::replay::compare::Observation;
use crate::replay::hud;
use crate::replay::result::Outcome;
use crate::source;
use ::hud::{Countdown, CountdownExpiry};
use game::production::played;

#[derive(Clone)]
pub(crate) struct Held {
    bindings: hud::Bindings,
    stock_at_start: ::hud::StockAtStart,
    map_collected: ::hud::AreaMap,
}

pub(crate) fn held(seed: &[u8]) -> Result<Held, Outcome> {
    Ok(Held {
        bindings: hud::bindings(seed)?,
        stock_at_start: hud::stock_at_start(seed)?,
        map_collected: hud::map_collection(seed)?,
    })
}

pub(crate) fn fresh(bindings: hud::Bindings) -> Held {
    Held {
        bindings,
        stock_at_start: ::hud::StockAtStart {
            counts: enum_map::EnumMap::default(),
            equipped: types::Set::default(),
        },
        map_collected: ::hud::AreaMap::Uncollected,
    }
}

pub(crate) const fn frame(held: &Held, controller: Controller) -> played::HudFrame {
    played::HudFrame {
        buttons: held.bindings.buttons(controller.pressed, controller.held),
        stock_at_start: held.stock_at_start,
        map_collected: held.map_collected,
        countdown: hud::MAIN_GAMEPLAY_COUNTDOWN,
    }
}

const TIME_UP: u16 = 0x23;
const EXPIRY_FIELD: &str = "hud.countdown.expiry";

struct CountdownReading {
    timer: rooms::doors::PassageTimer,
    hundredths: u32,
    age_frames: u8,
    subpixels: ::hud::Pair<u16>,
}

pub(crate) fn countdown(countdown: Countdown) -> Result<Vec<Observation>, Outcome> {
    use rooms::doors::PassageTimer;
    let reading = match countdown {
        Countdown::Dormant => CountdownReading {
            timer: PassageTimer::Dormant,
            hundredths: 0,
            age_frames: 0,
            subpixels: ::hud::Pair { x: 0, y: 0 },
        },
        Countdown::Begun(begun) => CountdownReading {
            timer: PassageTimer::Running,
            hundredths: begun.time_left.hundredths(),
            age_frames: begun.age.frames(),
            subpixels: begun.place.subpixels(),
        },
    };
    Ok(Vec::from([
        Observation::encoded("hud.countdown.begun", &reading.timer)?,
        Observation::quantity("hud.countdown.time", i64::from(reading.hundredths)),
        Observation::quantity("hud.countdown.age", i64::from(reading.age_frames)),
        Observation::quantity("hud.countdown.x", i64::from(reading.subpixels.x)),
        Observation::quantity("hud.countdown.y", i64::from(reading.subpixels.y)),
    ]))
}

pub(crate) fn expiry_expected(wram: &[u8]) -> Result<Observation, Outcome> {
    let state = super::word(wram, source::GAME_STATE)?;
    let expiry = if state == TIME_UP {
        CountdownExpiry::Expired
    } else {
        CountdownExpiry::NoExpiry
    };
    Observation::encoded(EXPIRY_FIELD, &expiry)
}

pub(crate) fn expiry_actual(answer: CountdownExpiry) -> Result<Observation, Outcome> {
    Observation::encoded(EXPIRY_FIELD, &answer)
}

const MAP: [&str; 2] = ["hud.map-window", "hud.map-off"];

pub(crate) fn settled(fields: Vec<Observation>, load: Option<RoomLoadLeft>) -> Vec<Observation> {
    let mut parts = parts(fields);
    if load.is_some() {
        parts.retain(|field| !MAP.contains(&field.field.as_str()));
    }
    parts
}

const MAP_WINDOW: core::ops::RangeInclusive<usize> = 26..=30;
const HUD_COLUMNS: usize = 32;

pub(crate) fn parts(fields: Vec<Observation>) -> Vec<Observation> {
    fields.into_iter().flat_map(part).collect()
}

fn part(field: Observation) -> Vec<Observation> {
    if field.field == "hud.grid" {
        let (chunks, _) = field.bytes.as_chunks::<2>();
        Vec::from(grid_observations(chunks))
    } else {
        Vec::from([field])
    }
}

fn is_map_column(index: usize) -> bool {
    MAP_WINDOW.contains(&(index % HUD_COLUMNS))
}

fn grid_observations(cells: &[[u8; 2]]) -> [Observation; 2] {
    [
        Observation {
            field: "hud.map-window".into(),
            bytes: cells
                .iter()
                .enumerate()
                .filter(|&(index, _)| is_map_column(index))
                .flat_map(|(_, &cell)| cell)
                .collect(),
        },
        Observation {
            field: "hud.status-bar".into(),
            bytes: cells
                .iter()
                .enumerate()
                .filter(|&(index, _)| !is_map_column(index))
                .flat_map(|(_, &cell)| cell)
                .collect(),
        },
    ]
}
