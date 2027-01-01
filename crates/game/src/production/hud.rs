use core::num::Wrapping;
use data::assets::art::{BackgroundPriority, Cell, PaletteRow};
use data::assets::countdown::Figures;
use enum_map::EnumMap;
use hud::{
    AreaMap, ClickContext, CountdownArt, CountdownInputs, Dropped, FrameCount, FrameInputs,
    FrameOutputs, Grid, HudContent, HudState, ItemControlInputs, MiniMapInputs, MiniMapTurn,
    MiniMapWake, MotherBrainFall, MovedBy, Place, PlayFrame, Room, Selection, StockAtStart,
};
use types::supplies::Supplies;
use types::{Pair, Px, RoomLock, WholeEnergy};

pub(super) struct Frame {
    pub count: FrameCount,
    pub item_controls: ItemControlInputs,
    pub mini_map: MiniMapInputs,
    pub energy: WholeEnergy,
    pub supplies: Supplies,
    pub click_context: ClickContext,
    pub countdown: CountdownInputs,
}

impl Frame {
    pub(super) const fn inputs(self) -> FrameInputs {
        FrameInputs {
            frame: self.count,
            stock_at_start: self.item_controls.stock,
            moved_by: self.item_controls.moved_by,
            controls: self.item_controls.controls,
            mini_map: self.mini_map,
            mother_brain_falls: MotherBrainFall::NoFall,
            energy: self.energy,
            supplies: self.supplies,
            collected: None,
            click_context: self.click_context,
            dropped_before_bar: Dropped::Nothing,
            dropped_after_bar: Dropped::Nothing,
            countdown: self.countdown,
        }
    }
}

pub(super) const fn mini_map(
    runs: MiniMapTurn,
    position: Pair<Px>,
    room: Room,
    map_collected: AreaMap,
) -> MiniMapInputs {
    let Wrapping(x) = position.x;
    let Wrapping(y) = position.y;
    MiniMapInputs {
        runs,
        turned_on: MiniMapWake::Unchanged,
        position: Pair { x, y },
        room,
        map_collected,
    }
}

pub(super) const fn moved_by(lock: RoomLock) -> MovedBy {
    match lock {
        RoomLock::Open => MovedBy::Player,
        RoomLock::Locked => MovedBy::Elevator,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnproducedInput {
    Drop,
    GrappleBeam,
}

pub(super) enum FrameFault {
    Countdown,
    Input(UnproducedInput),
}

pub(super) enum ControlsTurn<'a> {
    Late(&'a mut HudState),
    Early(PlayFrame<'a>),
}

impl ControlsTurn<'_> {
    pub(super) fn finish(
        self,
        content: HudContent<'_>,
        frame: Frame,
    ) -> Result<FrameOutputs, FrameFault> {
        let inputs = frame.inputs();
        let outputs = match self {
            Self::Late(state) => state.frame_of_play(content, &inputs),
            Self::Early(turn) => turn.finish(content, (&inputs).into()),
        }
        .map_err(|_| FrameFault::Countdown)?;
        require_produced(inputs.stock_at_start, outputs)
    }
}

fn require_produced(
    stock: StockAtStart,
    outputs: FrameOutputs,
) -> Result<FrameOutputs, FrameFault> {
    match outputs.selection_after_controls {
        Selection::Item(_) | Selection::OneShot(_) => Err(FrameFault::Input(UnproducedInput::Drop)),
        Selection::None if stock.has(hud::Selectable::GrappleBeam) => {
            Err(FrameFault::Input(UnproducedInput::GrappleBeam))
        }
        Selection::None => Ok(outputs),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilemapFault {
    MissingCell,
}

const HUD_OVERLAY_COLUMNS: usize = 32;
const HUD_OVERLAY_ROWS: usize = 3;

pub fn entries(state: &HudState) -> Result<Vec<Cell>, TilemapFault> {
    let grid: &Grid<hud::Tile, HUD_OVERLAY_COLUMNS, HUD_OVERLAY_ROWS> = &state.grid;
    let row = |y| {
        (0_i32..)
            .take(HUD_OVERLAY_COLUMNS)
            .map(move |x| Place { x, y })
    };
    (0_i32..)
        .take(HUD_OVERLAY_ROWS)
        .flat_map(row)
        .map(|place| grid.get(place).map(entry).ok_or(TilemapFault::MissingCell))
        .collect()
}

#[must_use]
pub const fn entry(tile: hud::Tile) -> Cell {
    Cell::from_look(
        tile.look,
        PaletteRow(tile.colours.number()),
        BackgroundPriority::Front,
    )
}

pub fn countdown_art(figures: &Figures) -> Result<CountdownArt, CountdownFault> {
    let time = figures
        .frame
        .wrapping_figure()
        .ok_or(CountdownFault::Pieces)?;
    let digits =
        EnumMap::<hud::Digit, &data::spritemap::Spritemap>::from_array(figures.digits.each_ref())
            .try_map(digit_figure)?;
    Ok(CountdownArt { time, digits })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownFault {
    Pieces,
}

fn digit_figure(
    _: hud::Digit,
    digit: &data::spritemap::Spritemap,
) -> Result<render::sprite::SpriteFigure, CountdownFault> {
    digit.wrapping_figure().ok_or(CountdownFault::Pieces)
}
