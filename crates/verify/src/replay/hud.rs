use super::{compare::Observation, data_failure, result::Outcome};
use enum_map::EnumMap;
use game::production::hud::TilemapFault;
use hud::{
    Ammo, BegunCountdown, CancelButton, ColourSet, Countdown, CountdownAge, CountdownPlace,
    CountdownRuns, Flip, FrameCount, HudGrid, HudState, ItemButtons, Look, MapCellSet,
    MiniMapPower, Pair, Picture, Place, Room, SamusMap, SelectButton, Selectable, Selection, Shown,
    StockAtStart, Tile,
};
use types::Facing;
#[cfg(test)]
use types::WholeEnergy;
#[cfg(test)]
use types::supplies::{Reserve, ReserveMode, Stock, Supplies};

pub(crate) fn map(screens: &data::assets::Screens, wram: &[u8]) -> Result<SamusMap, Outcome> {
    let number =
        u8::try_from(word(wram, 0x079f)?).map_err(|_| data_failure(None, "HUD area width"))?;
    let area = data::room::Area::try_from(number).map_err(|_| data_failure(None, "HUD area"))?;
    let region = types::Area::try_from(area).map_err(|_| data_failure(None, "HUD mapped area"))?;
    Ok(game::content::area_map(&screens.maps, region))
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
fn place(x: u16, y: u16) -> Place {
    Pair {
        x: i32::from(x),
        y: i32::from(y),
    }
}
fn look(value: u16) -> Result<Look, Outcome> {
    Ok(Look {
        picture: Picture::new(value & 0x03ff).ok_or_else(|| data_failure(None, "HUD picture"))?,
        flip: match value & 0xc000 {
            0 => Flip::None,
            0x4000 => Flip::Across,
            0x8000 => Flip::Down,
            _ => Flip::Both,
        },
    })
}
fn item(value: u16) -> Result<Option<Selectable>, Outcome> {
    match value {
        0 => Ok(None),
        1 => Ok(Some(Selectable::Ammo(Ammo::Missiles))),
        2 => Ok(Some(Selectable::Ammo(Ammo::SuperMissiles))),
        3 => Ok(Some(Selectable::Ammo(Ammo::PowerBombs))),
        4 => Ok(Some(Selectable::GrappleBeam)),
        5 => Ok(Some(Selectable::XRayScope)),
        _ => Err(data_failure(None, "HUD item code")),
    }
}
fn bitmap(wram: &[u8]) -> Result<MapCellSet, Outcome> {
    let bytes = crate::source::MAP_TILES_EXPLORED
        .read(wram)
        .map_err(|_| data_failure(None, "HUD explored bitmap"))?;
    let indexed = bytes.iter().enumerate().map(|(position, &byte)| {
        u16::try_from(position)
            .map(|index| ExploredByte { index, byte })
            .map_err(|_| data_failure(None, "HUD explored bitmap index"))
    });
    let explored = indexed.collect::<Result<Vec<ExploredByte>, Outcome>>()?;
    Ok(explored.iter().flat_map(ExploredByte::places).collect())
}

#[derive(Clone, Copy)]
struct ExploredByte {
    index: u16,
    byte: u8,
}

impl ExploredByte {
    fn places(&self) -> impl Iterator<Item = Place> {
        let Self { index, byte } = *self;
        (0..8)
            .filter(move |&bit| byte & (0x80 >> bit) != 0)
            .map(move |bit| {
                place(
                    (index / 128)
                        .saturating_mul(32)
                        .saturating_add((index % 4).saturating_mul(8))
                        .saturating_add(bit),
                    (index % 128) / 4,
                )
            })
    }
}

const COUNTDOWN_STATUS: usize = 0x0943;
const COUNTDOWN_HUNDREDTHS: usize = 0x0945;
const COUNTDOWN_SECONDS: usize = 0x0946;
const COUNTDOWN_MINUTES: usize = 0x0947;
const COUNTDOWN_X: usize = 0x0948;
const COUNTDOWN_Y: usize = 0x094a;
#[cfg(test)]
const FINISHED_FRAMES: usize = 0x05b6;
const SLIDING_AGE: u8 = 96;

fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "HUD record byte"))
}

const fn decimal(value: u8) -> Option<u8> {
    let tens = value >> 4;
    let units = value & 0x0f;
    if tens > 9 || units > 9 {
        None
    } else {
        Some(tens.saturating_mul(10).saturating_add(units))
    }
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

struct CountdownOrigin {
    age: u8,
    x: u16,
}

impl CountdownOrigin {
    fn decode(status: u8, x: u16) -> Result<Self, Outcome> {
        match status {
            1 | 2 => Err(countdown_unsupported("start not yet taken")),
            3 | 4 => Ok(Self {
                age: low_byte(x),
                x: x & 0xff00,
            }),
            5 | 6 => Ok(Self {
                age: SLIDING_AGE,
                x,
            }),
            _ => Err(data_failure(None, "HUD countdown status")),
        }
    }
}

pub(crate) fn countdown_origin(wram: &[u8]) -> Result<Countdown, Outcome> {
    let status = byte(wram, COUNTDOWN_STATUS)?;
    if status == 0 {
        Ok(Countdown::Dormant)
    } else {
        let x = word(wram, COUNTDOWN_X)?;
        let y = word(wram, COUNTDOWN_Y)?;
        let CountdownOrigin { age, x: position } = CountdownOrigin::decode(status, x)?;
        let bad = || data_failure(None, "HUD countdown age or place");
        Ok(Countdown::Begun(BegunCountdown {
            time_left: time_left(wram)?,
            age: CountdownAge::new(age).ok_or_else(bad)?,
            place: CountdownPlace::new(Pair { x: position, y }).ok_or_else(bad)?,
        }))
    }
}

#[cfg(test)]
pub(crate) fn expected_countdown_start(
    start: &[u8],
    end: &[u8],
) -> Result<Option<hud::StartTime>, Outcome> {
    if byte(start, COUNTDOWN_STATUS)? != 0 || byte(end, COUNTDOWN_STATUS)? == 0 {
        Ok(None)
    } else {
        whole_second_start(end).map(Some)
    }
}

#[cfg(test)]
fn whole_second_start(end: &[u8]) -> Result<hud::StartTime, Outcome> {
    if digits(end, COUNTDOWN_HUNDREDTHS)? == 0 {
        hud::StartTime::new(
            digits(end, COUNTDOWN_MINUTES)?,
            digits(end, COUNTDOWN_SECONDS)?,
        )
        .ok_or_else(|| countdown_unsupported("time past its seconds"))
    } else {
        Err(countdown_unsupported("start past whole seconds"))
    }
}

#[cfg(test)]
pub(crate) fn finished_frames(start: &[u8]) -> Result<hud::FinishedFrames, Outcome> {
    Ok(hud::FinishedFrames(word(start, FINISHED_FRAMES)?))
}

fn mini_map_power(wram: &[u8]) -> Result<MiniMapPower, Outcome> {
    Ok(match word(wram, 0x05f7)? {
        0 => MiniMapPower::On,
        _ => MiniMapPower::Off,
    })
}

fn hud_tile(wram: &[u8], cell: u16) -> Result<Tile, Outcome> {
    let value = word(wram, 0xc608_usize.saturating_add(usize::from(cell) * 2))?;
    if value & 0x2000 == 0 {
        Err(data_failure(None, "HUD priority"))
    } else {
        let colours = ColourSet::new(
            u8::try_from((value >> 10) & 7).map_err(|_| data_failure(None, "HUD colours"))?,
        )
        .ok_or_else(|| data_failure(None, "HUD colours"))?;
        Ok(Tile::new(look(value)?, colours))
    }
}

fn selection(
    selected: Option<Selectable>,
    one_shot: Option<Selectable>,
) -> Result<Selection, Outcome> {
    match (selected, one_shot) {
        (None, None) => Ok(Selection::None),
        (Some(i), None) => Ok(Selection::Item(i)),
        (Some(i), Some(j)) if i == j => Ok(Selection::OneShot(i)),
        _ => Err(data_failure(None, "HUD one-shot relation")),
    }
}

pub(crate) fn decode_state(wram: &[u8]) -> Result<HudState, Outcome> {
    let first = word(wram, 0xc608)?;
    let mut grid = HudGrid::filled(Tile::new(
        look(first)?,
        ColourSet::new(0).ok_or_else(|| data_failure(None, "HUD colours"))?,
    ));
    for cell in 0_u16..96 {
        grid.set(place(cell % 32, cell / 32), hud_tile(wram, cell)?);
    }
    let selection = selection(item(word(wram, 0x09d2)?)?, item(word(wram, 0x0a04)?)?)?;
    Ok(HudState {
        countdown: countdown_origin(wram)?,
        grid,
        selection,
        explored: bitmap(wram)?,
        mini_map: mini_map_power(wram)?,
        shown: Shown {
            energy: word(wram, 0x0a06)?,
            ammo: EnumMap::try_from_fn(|ammo| match ammo {
                Ammo::Missiles => word(wram, 0x0a08),
                Ammo::SuperMissiles => word(wram, 0x0a0a),
                Ammo::PowerBombs => word(wram, 0x0a0c),
            })?,
            highlighted: item(word(wram, 0x0a0e)?)?,
        },
    })
}

pub(crate) fn stock_at_start(start: &[u8]) -> Result<StockAtStart, Outcome> {
    let equipment = word(start, 0x09a2)?;
    let mut equipped = types::Set::default();
    if equipment & 0x4000 != 0 {
        equipped.insert(types::Item::GrappleBeam);
    }
    if equipment & 0x8000 != 0 {
        equipped.insert(types::Item::XRayScope);
    }
    Ok(StockAtStart {
        counts: EnumMap::try_from_fn(|ammo| match ammo {
            Ammo::Missiles => word(start, 0x09c6),
            Ammo::SuperMissiles => word(start, 0x09ca),
            Ammo::PowerBombs => word(start, 0x09ce),
        })?,
        equipped,
    })
}

#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct HudStatus {
    pub energy: WholeEnergy,
    pub supplies: Supplies,
}

#[cfg(test)]
fn stock(end: &[u8], at: usize) -> Result<Stock, Outcome> {
    Ok(Stock {
        count: word(end, at)?,
        capacity: word(end, at.saturating_add(2))?,
    })
}

#[cfg(test)]
pub(crate) fn status(end: &[u8]) -> Result<HudStatus, Outcome> {
    let whole = |at: usize| {
        WholeEnergy::new(word(end, at)?).ok_or_else(|| data_failure(None, "HUD energy range"))
    };
    Ok(HudStatus {
        energy: whole(0x09c2)?,
        supplies: Supplies {
            energy_capacity: whole(0x09c4)?,
            reserve: Reserve {
                energy: whole(0x09d6)?,
                capacity: whole(0x09d4)?,
                mode: reserve_mode(word(end, 0x09c0)?)?,
            },
            ammunition: EnumMap::try_from_fn(|ammo| match ammo {
                Ammo::Missiles => stock(end, 0x09c6),
                Ammo::SuperMissiles => stock(end, 0x09ca),
                Ammo::PowerBombs => stock(end, 0x09ce),
            })?,
        },
    })
}

#[cfg(test)]
fn reserve_mode(raw: u16) -> Result<ReserveMode, Outcome> {
    match raw {
        0 => Ok(ReserveMode::NoTank),
        1 => Ok(ReserveMode::Automatic),
        2 => Ok(ReserveMode::Manual),
        _ => Err(data_failure(None, "HUD reserve mode")),
    }
}

pub(crate) fn map_collection(wram: &[u8]) -> Result<hud::AreaMap, Outcome> {
    Ok(if word(wram, 0x0789)? == 0 {
        hud::AreaMap::Uncollected
    } else {
        hud::AreaMap::Collected
    })
}

pub(crate) fn facing(start: &[u8]) -> Result<Facing, Outcome> {
    if matches!(word(start, 0x0a1c)?, 0 | 0x9b) {
        Ok(Facing::Screen)
    } else {
        match low_byte(word(start, 0x0a1e)?) {
            4 => Ok(Facing::Left),
            8 => Ok(Facing::Right),
            _ => Err(data_failure(None, "HUD facing")),
        }
    }
}

#[cfg(test)]
pub(crate) fn countdown_runs(start: &[u8], end: &[u8]) -> Result<CountdownRuns, Outcome> {
    if word(start, 0x0998)? != 8 || word(end, 0x0998)? != 8 {
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "HUD countdown choice outside main gameplay".to_owned(),
        })
    } else {
        Ok(MAIN_GAMEPLAY_COUNTDOWN)
    }
}

pub(crate) const MAIN_GAMEPLAY_COUNTDOWN: CountdownRuns = CountdownRuns::MaintainCountdown;

pub(crate) fn frame_count(start: &[u8]) -> Result<FrameCount, Outcome> {
    Ok(FrameCount(low_byte(word(start, 0x05b5)?)))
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

    pub(crate) const fn buttons(self, pressed: u16, held: u16) -> ItemButtons {
        let select = if pressed & self.select != 0 {
            SelectButton::Pressed
        } else {
            SelectButton::NotPressed
        };
        let cancel = if pressed & self.cancel != 0 {
            CancelButton::Pressed
        } else {
            self.held_cancel(held)
        };
        ItemButtons { select, cancel }
    }

    const fn held_cancel(self, held: u16) -> CancelButton {
        if held & self.cancel != 0 {
            CancelButton::Held
        } else {
            CancelButton::NotPressed
        }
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

enum Counter {
    Energy,
    Missiles,
    Supers,
    Bombs,
}

impl Counter {
    const ALL: [Self; 4] = [Self::Energy, Self::Missiles, Self::Supers, Self::Bombs];

    const fn address(&self) -> usize {
        match self {
            Self::Energy => 0x0a06,
            Self::Missiles => 0x0a08,
            Self::Supers => 0x0a0a,
            Self::Bombs => 0x0a0c,
        }
    }

    fn shown(&self, state: &Shown) -> u16 {
        match self {
            Self::Energy => state.energy,
            Self::Missiles => state.ammo[Ammo::Missiles],
            Self::Supers => state.ammo[Ammo::SuperMissiles],
            Self::Bombs => state.ammo[Ammo::PowerBombs],
        }
    }

    fn observed(&self, value: u16) -> Observation {
        let field = match self {
            Self::Energy => "hud.energy",
            Self::Missiles => "hud.missiles",
            Self::Supers => "hud.supers",
            Self::Bombs => "hud.bombs",
        };
        Observation::quantity(field, i64::from(value))
    }
}

pub(crate) fn native_fields(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let raw = [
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
    ];
    let counters = Counter::ALL
        .into_iter()
        .map(|counter| word(wram, counter.address()).map(|value| counter.observed(value)))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    let selections = selection_fields(
        item(word(wram, 0x0a0e)?)?,
        item(word(wram, 0x09d2)?)?,
        item(word(wram, 0x0a04)?)?,
    )?;
    let map_off = Observation::encoded("hud.map-off", &mini_map_power(wram)?)?;
    Ok(raw
        .into_iter()
        .chain(counters)
        .chain(selections)
        .chain([map_off])
        .collect())
}
fn selection_fields(
    highlighted: Option<Selectable>,
    selected: Option<Selectable>,
    one_shot: Option<Selectable>,
) -> Result<[Observation; 3], Outcome> {
    Ok([
        Observation::encoded("hud.highlighted", &highlighted)?,
        Observation::encoded("hud.selected", &selected)?,
        Observation::encoded("hud.one-shot", &one_shot)?,
    ])
}

fn explored_byte(state: &HudState, index: u16) -> u8 {
    (0..8)
        .filter(|&bit| is_explored(state, index, bit))
        .fold(0_u8, |byte, bit| byte | (0x80 >> bit))
}

fn is_explored(state: &HudState, index: u16, bit: u16) -> bool {
    state.explored.has_place(place(
        (index / 128)
            .saturating_mul(32)
            .saturating_add((index % 4).saturating_mul(8))
            .saturating_add(bit),
        (index % 128) / 4,
    ))
}

const fn low_byte(word: u16) -> u8 {
    let [low, _] = word.to_le_bytes();
    low
}

pub(crate) fn explored_bitmap(state: &HudState) -> Vec<u8> {
    (0_u16..256)
        .map(|index| explored_byte(state, index))
        .collect()
}

pub(crate) fn tilemap(state: &HudState) -> Result<Vec<u8>, TilemapFault> {
    Ok(game::production::hud::entries(state)?
        .into_iter()
        .flat_map(|entry| game::exact::art::cell_word(entry).to_le_bytes())
        .collect())
}

pub(crate) fn state_fields(state: &HudState) -> Result<Vec<Observation>, Outcome> {
    let tiles = tilemap(state).map_err(|_| data_failure(None, "HUD complete tilemap"))?;
    let layout = [
        Observation {
            field: "hud.grid".to_owned(),
            bytes: tiles,
        },
        Observation {
            field: "hud.explored".to_owned(),
            bytes: explored_bitmap(state),
        },
    ];
    let stock = Counter::ALL.map(|counter| counter.observed(counter.shown(&state.shown)));
    let selection = selection_fields(
        state.shown.highlighted,
        state.selection.item(),
        state.selection.one_shot(),
    )?;
    let map = Observation::encoded("hud.map-off", &state.mini_map)?;
    Ok(layout
        .into_iter()
        .chain(stock)
        .chain(selection)
        .chain([map])
        .collect())
}

#[cfg(test)]
pub(crate) struct DrawnCountdown {
    pub(crate) batch: game::state::video::NmiBatch,
    pub(crate) pieces: usize,
}

#[cfg(test)]
pub(crate) fn countdown_drawn(
    figures: &data::assets::countdown::Figures,
    clock: hud::BegunCountdown,
) -> Option<DrawnCountdown> {
    let picture = hud::CountdownPicture::Shown {
        place: clock.place.whole_pixels(),
        time: clock.time_left,
    };
    let mut batch = game::state::video::NmiBatch::default();
    let contribution = picture
        .sprite_contribution(
            || game::production::hud::countdown_art(figures),
            render::sprite::SpriteFrameInputs {
                rules: render::budget::Rules::REFERENCE,
                sets: &data::assets::actors::BASE_COLOURS,
            },
            batch.sprites.used(),
        )
        .ok()?;
    let hud::CountdownContribution::Placed(placed) = contribution else {
        return None;
    };
    batch.write_sprite_group(&placed, 0..0).ok()?;
    Some(DrawnCountdown {
        batch,
        pieces: placed.writes.len(),
    })
}

#[cfg(test)]
mod tests;
