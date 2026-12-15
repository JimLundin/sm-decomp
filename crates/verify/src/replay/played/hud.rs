use super::platform::{Controller, RoomLoadLeft};
use crate::replay::compare::Observation;
use crate::replay::hud;
use crate::replay::result::Outcome;
use crate::source;
use ::hud::{Countdown, CountdownExpiry, StartTime};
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
        map_collected: hud::map_collected(seed)?.into(),
    })
}

pub(crate) fn fresh(bindings: hud::Bindings) -> Held {
    Held {
        bindings,
        stock_at_start: ::hud::StockAtStart {
            counts: enum_map::EnumMap::default(),
            equipped: types::Set::default(),
        },
        map_collected: false.into(),
    }
}

pub(crate) fn video_observations(vram: &[u16]) -> Result<[Observation; 2], Outcome> {
    const TOP: usize = 0x5800;
    const LOWER: usize = TOP + 32;
    const END: usize = LOWER + 96;
    let words = |range: core::ops::Range<usize>| {
        vram.get(range)
            .map(|words| words.iter().flat_map(|word| word.to_le_bytes()).collect())
            .ok_or_else(|| crate::replay::data_failure(None, "played HUD VRAM"))
    };
    Ok([
        Observation {
            field: "hud.upper-row".into(),
            bytes: words(TOP..LOWER)?,
        },
        Observation {
            field: "hud.video-grid".into(),
            bytes: words(LOWER..END)?,
        },
    ])
}

pub(crate) const fn frame(
    held: &Held,
    controller: Controller,
    countdown_starts: Option<StartTime>,
) -> played::HudFrame {
    played::HudFrame {
        buttons: held.bindings.buttons(controller.pressed, controller.held),
        stock_at_start: held.stock_at_start,
        map_collected: held.map_collected,
        countdown: hud::MAIN_GAMEPLAY_COUNTDOWN,
        countdown_starts,
    }
}

const TIME_UP: u16 = 0x23;

pub(crate) fn countdown(countdown: Countdown) -> Vec<Observation> {
    let (begun, time, age, place) = match countdown {
        Countdown::Dormant => (false, 0, 0, ::hud::Pair { x: 0, y: 0 }),
        Countdown::Begun(begun) => (
            true,
            begun.time_left.hundredths(),
            begun.age.frames(),
            begun.place.subpixels(),
        ),
    };
    Vec::from([
        Observation::quantity("hud.countdown.begun", i64::from(begun)),
        Observation::quantity("hud.countdown.time", i64::from(time)),
        Observation::quantity("hud.countdown.age", i64::from(age)),
        Observation::quantity("hud.countdown.x", i64::from(place.x)),
        Observation::quantity("hud.countdown.y", i64::from(place.y)),
    ])
}

pub(crate) fn expiry_expected(wram: &[u8]) -> Result<Observation, Outcome> {
    let state = super::word(wram, source::GAME_STATE)?;
    let answer = if state == TIME_UP {
        CountdownExpiry::Expired
    } else {
        CountdownExpiry::NoExpiry
    };
    Ok(expiry_actual(answer))
}

pub(crate) fn expiry_actual(answer: CountdownExpiry) -> Observation {
    Observation::quantity(
        "hud.countdown.expiry",
        i64::from(answer == CountdownExpiry::Expired),
    )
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
    let mut parts = Vec::with_capacity(fields.len().saturating_add(1));
    for field in fields {
        if field.field != "hud.grid" {
            parts.push(field);
            continue;
        }
        let (window, bar): (Vec<_>, Vec<_>) = field
            .bytes
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .partition(|(cell, _)| MAP_WINDOW.contains(&(cell % HUD_COLUMNS)));
        let bytes =
            |cells: Vec<(usize, &[u8; 2])>| cells.into_iter().flat_map(|(_, cell)| *cell).collect();
        parts.push(Observation {
            field: "hud.map-window".into(),
            bytes: bytes(window),
        });
        parts.push(Observation {
            field: "hud.status-bar".into(),
            bytes: bytes(bar),
        });
    }
    parts
}
