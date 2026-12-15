use super::{compare::Observation, data_failure, result::Outcome};
use enum_map::enum_map;
use game::production::hud::TilemapFault;
use hud::{
    Ammo, BegunCountdown, CancelButton, ColourSet, Countdown, CountdownAge, CountdownInputs,
    CountdownPlace, CountdownRuns, Flip, FrameCount, HerMap, HudGrid, HudPictures, HudState, Icons,
    Look, MapCellSet, MapPictures, MiniMapPower, MovedBy, Mute, Pair, Picture, Place, Room,
    SelectButton, Selectable, Selection, Shown, StockAtStart, Tile,
};
use std::path::Path;
use types::supplies::{Reserve, ReserveMode, Stock, Supplies};
use types::{Facing, WholeEnergy};

#[derive(Clone)]
pub struct Content {
    pub pictures: HudPictures,
    maps: Vec<(data::room::Area, HerMap)>,
}
impl Content {
    pub fn load(path: &Path) -> Result<Self, Outcome> {
        Self::from_screens(&super::cartridge::load(path)?.screens)
    }

    pub(crate) fn from_screens(screens: &data::assets::Screens) -> Result<Self, Outcome> {
        let p = screens.hud;
        let [super_missiles, power_bombs, grapple_beam, x_ray_scope] = p.icons.other;
        let pictures = HudPictures {
            blank: p.blank,
            digits: p.digits,
            full_tank: p.full_tank,
            empty_tank: p.empty_tank,
            reserve_sign: p.reserve_sign,
            icons: Icons {
                missiles: p.icons.missiles,
                super_missiles,
                power_bombs,
                grapple_beam,
                x_ray_scope,
            },
            map_blank: p.map_blank,
            diagonal: p.diagonal,
        };
        let maps = screens
            .maps
            .0
            .iter()
            .map(|map| Ok((map.area, imported_map(map)?)))
            .collect::<Result<_, Outcome>>()?;
        Ok(Self { pictures, maps })
    }
    pub(crate) fn map(&self, wram: &[u8]) -> Result<&HerMap, Outcome> {
        let area =
            u8::try_from(word(wram, 0x079f)?).map_err(|_| data_failure(None, "HUD area width"))?;
        self.map_area(area)
    }

    pub(crate) fn map_area(&self, area: u8) -> Result<&HerMap, Outcome> {
        self.map_of(data::room::Area::try_from(area).map_err(|_| data_failure(None, "HUD area"))?)
    }

    fn map_of(&self, area: data::room::Area) -> Result<&HerMap, Outcome> {
        self.maps
            .iter()
            .find(|(each, _)| *each == area)
            .map(|(_, map)| map)
            .ok_or_else(|| data_failure(None, "HUD mapped area"))
    }

    pub(crate) fn map_in(&self, area: types::Area) -> Result<&HerMap, Outcome> {
        self.maps
            .iter()
            .find(|(each, _)| types::Area::try_from(*each) == Ok(area))
            .map(|(_, map)| map)
            .ok_or_else(|| data_failure(None, "HUD mapped area"))
    }
}
fn imported_map(map: &data::map::AreaMap) -> Result<HerMap, Outcome> {
    let mut pictures = MapPictures::default();
    for (x, y) in (0_usize..32).flat_map(|y| (0_usize..66).map(move |x| (x, y))) {
        let index = (x / 32)
            .saturating_mul(0x400)
            .saturating_add(y.saturating_mul(32))
            .saturating_add(x % 32);
        let value = if index < 0x800 {
            map.tiles.get(index)
        } else {
            map.beyond.get(index.saturating_sub(0x800))
        }
        .ok_or_else(|| data_failure(None, "HUD imported map cell"))?;
        pictures.set(place(x, y), look(*value)?);
    }
    let mut charted = MapCellSet::default();
    for (y, row) in map.station.0.iter().enumerate() {
        for x in 0..64 {
            charted.set(place(x, y), (row & (1_u64 << x)) != 0);
        }
    }
    Ok(HerMap { pictures, charted })
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    let bytes = wram
        .get(at..at.saturating_add(2))
        .ok_or_else(|| data_failure(None, "HUD record word"))?;
    Ok(u16::from_le_bytes(
        bytes
            .try_into()
            .map_err(|_| data_failure(None, "HUD record word"))?,
    ))
}
fn place(x: usize, y: usize) -> Place {
    Pair {
        x: i32::try_from(x).unwrap_or(i32::MAX),
        y: i32::try_from(y).unwrap_or(i32::MAX),
    }
}
fn look(value: u16) -> Result<Look, Outcome> {
    Ok(Look {
        picture: Picture::new(value & 0x03ff).ok_or_else(|| data_failure(None, "HUD picture"))?,
        flip: match (value & 0x4000 != 0, value & 0x8000 != 0) {
            (false, false) => Flip::None,
            (true, false) => Flip::Across,
            (false, true) => Flip::Down,
            (true, true) => Flip::Both,
        },
    })
}
fn item(value: u16) -> Result<Option<Selectable>, Outcome> {
    Ok(match value {
        0 => None,
        1 => Some(Selectable::Ammo(Ammo::Missiles)),
        2 => Some(Selectable::Ammo(Ammo::SuperMissiles)),
        3 => Some(Selectable::Ammo(Ammo::PowerBombs)),
        4 => Some(Selectable::GrappleBeam),
        5 => Some(Selectable::XRayScope),
        _ => return Err(data_failure(None, "HUD item code")),
    })
}
fn bitmap(wram: &[u8]) -> Result<MapCellSet, Outcome> {
    let bytes = crate::source::MAP_TILES_EXPLORED
        .read(wram)
        .map_err(|_| data_failure(None, "HUD explored bitmap"))?;
    let mut set = MapCellSet::default();
    for (index, byte) in bytes.iter().enumerate() {
        for bit in 0..8 {
            set.set(
                place(
                    (index / 128)
                        .saturating_mul(32)
                        .saturating_add((index % 4).saturating_mul(8))
                        .saturating_add(bit),
                    (index % 128) / 4,
                ),
                (byte & (0x80 >> bit)) != 0,
            );
        }
    }
    Ok(set)
}

const COUNTDOWN_STATUS: usize = 0x0943;
const COUNTDOWN_HUNDREDTHS: usize = 0x0945;
const COUNTDOWN_SECONDS: usize = 0x0946;
const COUNTDOWN_MINUTES: usize = 0x0947;
const COUNTDOWN_X: usize = 0x0948;
const COUNTDOWN_Y: usize = 0x094a;
const FINISHED_FRAMES: usize = 0x05b6;
const SLIDING_AGE: u8 = 96;

fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "HUD record byte"))
}

const fn decimal(value: u8) -> Option<u8> {
    let (tens, units) = (value >> 4, value & 0x0f);
    if tens > 9 || units > 9 {
        return None;
    }
    Some(tens.saturating_mul(10).saturating_add(units))
}

fn countdown_unsupported(what: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: format!("HUD countdown {what}"),
    }
}

fn digits(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    decimal(byte(wram, at)?).ok_or_else(|| countdown_unsupported("time not decimal"))
}

fn time_left(wram: &[u8]) -> Result<hud::TimeLeft, Outcome> {
    hud::TimeLeft::new(
        digits(wram, COUNTDOWN_MINUTES)?,
        digits(wram, COUNTDOWN_SECONDS)?,
        digits(wram, COUNTDOWN_HUNDREDTHS)?,
    )
    .ok_or_else(|| countdown_unsupported("time past its seconds"))
}

pub fn countdown_origin(wram: &[u8]) -> Result<Countdown, Outcome> {
    let status = byte(wram, COUNTDOWN_STATUS)?;
    if status == 0 {
        return Ok(Countdown::Dormant);
    }
    let x = word(wram, COUNTDOWN_X)?;
    let y = word(wram, COUNTDOWN_Y)?;
    let (age, x) = match status {
        1 | 2 => return Err(countdown_unsupported("start not yet taken")),
        3 | 4 => (x.to_le_bytes()[0], x & 0xff00),
        5 | 6 => (SLIDING_AGE, x),
        _ => return Err(data_failure(None, "HUD countdown status")),
    };
    let bad = || data_failure(None, "HUD countdown age or place");
    Ok(Countdown::Begun(BegunCountdown {
        time_left: time_left(wram)?,
        age: CountdownAge::new(age).ok_or_else(bad)?,
        place: CountdownPlace::new(Pair { x, y }).ok_or_else(bad)?,
    }))
}

pub(crate) fn countdown_start(start: &[u8], end: &[u8]) -> Result<Option<hud::StartTime>, Outcome> {
    if byte(start, COUNTDOWN_STATUS)? != 0 || byte(end, COUNTDOWN_STATUS)? == 0 {
        return Ok(None);
    }
    if digits(end, COUNTDOWN_HUNDREDTHS)? != 0 {
        return Err(countdown_unsupported("start past whole seconds"));
    }
    hud::StartTime::new(
        digits(end, COUNTDOWN_MINUTES)?,
        digits(end, COUNTDOWN_SECONDS)?,
    )
    .map(Some)
    .ok_or_else(|| countdown_unsupported("time past its seconds"))
}

pub(crate) fn finished_frames(start: &[u8]) -> Result<hud::FinishedFrames, Outcome> {
    Ok(hud::FinishedFrames(word(start, FINISHED_FRAMES)?))
}

pub(crate) fn countdown_inputs(start: &[u8], end: &[u8]) -> Result<CountdownInputs, Outcome> {
    Ok(CountdownInputs {
        runs: countdown_runs(start, end)?,
        start: countdown_start(start, end)?,
        finished: finished_frames(start)?,
    })
}

pub fn decode_state(wram: &[u8]) -> Result<HudState, Outcome> {
    let first = word(wram, 0xc608)?;
    let mut grid = HudGrid::filled(Tile::new(
        look(first)?,
        ColourSet::new(0).ok_or_else(|| data_failure(None, "HUD colours"))?,
    ));
    for cell in 0_usize..96 {
        let value = word(wram, 0xc608_usize.saturating_add(cell.saturating_mul(2)))?;
        if value & 0x2000 == 0 {
            return Err(data_failure(None, "HUD priority"));
        }
        let colours = ColourSet::new(
            u8::try_from((value >> 10) & 7).map_err(|_| data_failure(None, "HUD colours"))?,
        )
        .ok_or_else(|| data_failure(None, "HUD colours"))?;
        grid.set(
            place(cell % 32, cell / 32),
            Tile::new(look(value)?, colours),
        );
    }
    let selected = item(word(wram, 0x09d2)?)?;
    let one_shot = item(word(wram, 0x0a04)?)?;
    let selection = match (selected, one_shot) {
        (None, None) => Selection::None,
        (Some(i), None) => Selection::Item(i),
        (Some(i), Some(j)) if i == j => Selection::OneShot(i),
        _ => return Err(data_failure(None, "HUD one-shot relation")),
    };
    Ok(HudState {
        countdown: countdown_origin(wram)?,
        grid,
        selection,
        explored: bitmap(wram)?,
        mini_map: if word(wram, 0x05f7)? == 0 {
            MiniMapPower::On
        } else {
            MiniMapPower::Off
        },
        shown: Shown {
            energy: word(wram, 0x0a06)?,
            ammo: enum_map! {
            Ammo::Missiles => word(wram, 0x0a08)?, Ammo::SuperMissiles => word(wram, 0x0a0a)?,
            Ammo::PowerBombs => word(wram, 0x0a0c)?, },
            highlighted: item(word(wram, 0x0a0e)?)?,
        },
    })
}

pub(crate) fn stock_at_start(start: &[u8]) -> Result<StockAtStart, Outcome> {
    let equipment = word(start, 0x09a2)?;
    Ok(StockAtStart {
        counts: enum_map! {
            Ammo::Missiles => word(start, 0x09c6)?,
            Ammo::SuperMissiles => word(start, 0x09ca)?,
            Ammo::PowerBombs => word(start, 0x09ce)?,
        },
        equipped: enum_map::enum_map! { types::Item::GrappleBeam => equipment & 0x4000 != 0, types::Item::XRayScope => equipment & 0x8000 != 0, _ => false },
    })
}

pub(crate) fn status(end: &[u8]) -> Result<(WholeEnergy, Supplies), Outcome> {
    let whole = |at: usize| {
        WholeEnergy::new(word(end, at)?).ok_or_else(|| data_failure(None, "HUD energy range"))
    };
    let stock = |at: usize| {
        Ok::<_, Outcome>(Stock {
            count: word(end, at)?,
            capacity: word(end, at.saturating_add(2))?,
        })
    };
    Ok((
        whole(0x09c2)?,
        Supplies {
            energy_capacity: whole(0x09c4)?,
            reserve: Reserve {
                energy: whole(0x09d6)?,
                capacity: whole(0x09d4)?,
                mode: match word(end, 0x09c0)? {
                    0 => ReserveMode::NoTank,
                    1 => ReserveMode::Automatic,
                    2 => ReserveMode::Manual,
                    _ => return Err(data_failure(None, "HUD reserve mode")),
                },
            },
            ammunition: enum_map! {
                Ammo::Missiles => stock(0x09c6)?,
                Ammo::SuperMissiles => stock(0x09ca)?,
                Ammo::PowerBombs => stock(0x09ce)?,
            },
        },
    ))
}

pub(crate) fn time_stopped(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(word(wram, 0x0a78)? != 0)
}

pub(crate) fn map_collected(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(word(wram, 0x0789)? != 0)
}

pub(crate) fn muted_by(end: &[u8]) -> Result<Option<Mute>, Outcome> {
    Ok(if time_stopped(end)? {
        Some(Mute::TimeStopped)
    } else if word(end, 0x0d32)? != 0xc4f0 {
        Some(Mute::Grapple)
    } else {
        match word(end, 0x0a1e)?.to_le_bytes()[1] {
            3 => Some(Mute::SpinJump),
            0x14 => Some(Mute::WallJump),
            _ => None,
        }
    })
}

pub(crate) fn moved_by(start: &[u8]) -> Result<MovedBy, Outcome> {
    Ok(match (word(start, 0x0998)?, word(start, 0x0a42)?) {
        (_, 0xe695) => MovedBy::Player,
        (_, 0xe6c9) => MovedBy::Demo,
        (0x20 | 0x21, 0xe713) => MovedBy::Elevator,
        _ => MovedBy::SomeoneElse,
    })
}

pub(crate) fn position(start: &[u8]) -> Result<Pair<u16>, Outcome> {
    Ok(Pair {
        x: word(start, 0x0af6)?,
        y: word(start, 0x0afa)?,
    })
}

pub(crate) fn facing(start: &[u8]) -> Result<Facing, Outcome> {
    if matches!(word(start, 0x0a1c)?, 0 | 0x9b) {
        return Ok(Facing::Screen);
    }
    match word(start, 0x0a1e)?.to_le_bytes()[0] {
        4 => Ok(Facing::Left),
        8 => Ok(Facing::Right),
        _ => Err(data_failure(None, "HUD facing")),
    }
}

pub(crate) fn countdown_runs(start: &[u8], end: &[u8]) -> Result<CountdownRuns, Outcome> {
    if word(start, 0x0998)? != 8 || word(end, 0x0998)? != 8 {
        return Err(Outcome::Unsupported {
            cut: None,
            dependency: "HUD countdown choice outside main gameplay".to_owned(),
        });
    }
    Ok(MAIN_GAMEPLAY_COUNTDOWN)
}

pub(crate) const MAIN_GAMEPLAY_COUNTDOWN: CountdownRuns = CountdownRuns::MaintainCountdown;

pub(crate) fn frame_count(start: &[u8]) -> Result<FrameCount, Outcome> {
    Ok(FrameCount(word(start, 0x05b5)?.to_le_bytes()[0]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Bindings {
    select: u16,
    cancel: u16,
}

impl Bindings {
    pub(crate) const fn new(select: u16, cancel: u16) -> Self {
        Self { select, cancel }
    }

    pub(crate) const fn buttons(self, pressed: u16, held: u16) -> (SelectButton, CancelButton) {
        let select = if pressed & self.select != 0 {
            SelectButton::Pressed
        } else {
            SelectButton::NotPressed
        };
        let cancel = if pressed & self.cancel != 0 {
            CancelButton::Pressed
        } else if held & self.cancel != 0 {
            CancelButton::Held
        } else {
            CancelButton::NotPressed
        };
        (select, cancel)
    }
}

pub(crate) fn bindings(start: &[u8]) -> Result<Bindings, Outcome> {
    Ok(Bindings::new(word(start, 0x09ba)?, word(start, 0x09b8)?))
}

pub(crate) fn room_from_words([x, y]: [u16; 2], [width, height]: [u16; 2]) -> Room {
    Room {
        cell: Pair {
            x: i32::from(x),
            y: i32::from(y).saturating_add(1),
        },
        blocks: Pair {
            x: width,
            y: height,
        },
    }
}

pub fn expected(wram: &[u8], _content: &Content) -> Result<Vec<Observation>, Outcome> {
    native_fields(wram)
}

pub(crate) fn native_fields(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::from([
        Observation {
            field: "hud.grid".to_owned(),
            bytes: crate::source::HUD_TILEMAP
                .read(wram)
                .map_err(|_| data_failure(None, "HUD raw tiles"))?
                .to_vec(),
        },
        Observation {
            field: "hud.explored".to_owned(),
            bytes: crate::source::MAP_TILES_EXPLORED
                .read(wram)
                .map_err(|_| data_failure(None, "HUD raw explored"))?
                .to_vec(),
        },
    ]);
    let counters = [
        ("energy", 0x0a06),
        ("missiles", 0x0a08),
        ("supers", 0x0a0a),
        ("bombs", 0x0a0c),
        ("highlighted", 0x0a0e),
        ("selected", 0x09d2),
        ("one-shot", 0x0a04),
    ];
    fields.extend(
        counters
            .into_iter()
            .map(|(name, at)| {
                Ok(Observation::quantity(
                    format!("hud.{name}"),
                    i64::from(word(wram, at)?),
                ))
            })
            .collect::<Result<Vec<_>, Outcome>>()?,
    );
    fields.push(Observation::quantity(
        "hud.map-off",
        i64::from(word(wram, 0x05f7)? != 0),
    ));
    Ok(fields)
}
const fn item_code(item: Option<Selectable>) -> u16 {
    match item {
        None => 0,
        Some(Selectable::Ammo(Ammo::Missiles)) => 1,
        Some(Selectable::Ammo(Ammo::SuperMissiles)) => 2,
        Some(Selectable::Ammo(Ammo::PowerBombs)) => 3,
        Some(Selectable::GrappleBeam) => 4,
        Some(Selectable::XRayScope) => 5,
    }
}
pub(crate) fn explored_bitmap(state: &HudState) -> Vec<u8> {
    let mut explored = Vec::new();
    for index in 0_usize..256 {
        let byte = (0..8).fold(0_u8, |byte, bit| {
            (byte << 1)
                | u8::from(
                    state.explored.contains(place(
                        (index / 128)
                            .saturating_mul(32)
                            .saturating_add((index % 4).saturating_mul(8))
                            .saturating_add(bit),
                        (index % 128) / 4,
                    )),
                )
        });
        explored.push(byte);
    }
    explored
}

pub fn initial(state: &HudState, _content: &Content) -> Result<Vec<Observation>, Outcome> {
    state_fields(state)
}

pub(crate) fn tilemap(state: &HudState) -> Result<Vec<u8>, TilemapFault> {
    Ok(game::production::hud::entries(state)?
        .into_iter()
        .flat_map(|entry| game::exact::art::cell_word(entry).to_le_bytes())
        .collect())
}

pub(crate) fn state_fields(state: &HudState) -> Result<Vec<Observation>, Outcome> {
    let tiles = tilemap(state).map_err(|_| data_failure(None, "HUD complete tilemap"))?;
    let mut fields = Vec::from([
        Observation {
            field: "hud.grid".to_owned(),
            bytes: tiles,
        },
        Observation {
            field: "hud.explored".to_owned(),
            bytes: explored_bitmap(state),
        },
    ]);
    fields.extend(
        [
            ("energy", state.shown.energy),
            ("missiles", state.shown.ammo[Ammo::Missiles]),
            ("supers", state.shown.ammo[Ammo::SuperMissiles]),
            ("bombs", state.shown.ammo[Ammo::PowerBombs]),
            ("highlighted", item_code(state.shown.highlighted)),
            ("selected", item_code(state.selection.item())),
            ("one-shot", item_code(state.selection.one_shot())),
        ]
        .map(|(name, value)| Observation::quantity(format!("hud.{name}"), i64::from(value))),
    );
    fields.push(Observation::quantity(
        "hud.map-off",
        i64::from(state.mini_map == MiniMapPower::Off),
    ));
    Ok(fields)
}

pub(crate) fn countdown_drawn(
    figures: &data::assets::countdown::Figures,
    clock: hud::BegunCountdown,
) -> Option<(game::state::video::NmiBatch, usize)> {
    let (draw, sprites) = game::production::hud::CountdownFigures::new(figures)
        .ok()?
        .sprites(hud::CountdownPicture::Shown {
            place: clock.place.whole_pixels(),
            time: clock.time_left,
        })?;
    let mut batch = game::state::video::NmiBatch::default();
    batch.draw_counted(draw, &sprites).ok()?;
    Some((batch, sprites.pieces.len()))
}

#[cfg(test)]
mod tests;
