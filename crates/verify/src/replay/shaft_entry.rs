//! Static shaft setup, read independently from the passage, the room grid and the display.

use super::{compare::Observation, data_failure, result::Outcome};
use crate::source;
use canonical::model::Model;
use core::num::Wrapping;
use data::level::Block;
use game::{
    production::shaft_entry::{Haze, Rotation, State, View},
    state::video::{BgMode, Mode7, Mode7Select},
};
use oracle_record::FrameRecord;
use types::Pair;
use types::ceres_shaft::ShaftView;
use types::shaft_entry::{
    AffineView, DoorPlacement, HoldTurns, RoomView, RotationDirection, RotationSample,
    RotationSeed, ScreenLines, ScreenMode, ViewSplit,
};

/// The room's split under the HUD, in lines.
const HUD_LINES: u8 = 31;
/// The rotation table's centred sample.
const CENTRE_SAMPLE: i16 = 34;

fn word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    source::WramWord {
        name: "shaft entry",
        offset,
    }
    .read(wram)
    .map_err(|_| data_failure(None, "shaft entry observation"))
}

fn program(wram: &[u8], positions: &[u16]) -> Result<bool, Outcome> {
    for slot in (0u16..12).step_by(2) {
        if word(wram, 0x18b4_u16.saturating_add(slot))? != 0
            && positions.contains(&word(wram, 0x18cc_u16.saturating_add(slot))?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The view's registers and requests as the record holds them.
struct Recorded {
    hud: BgMode,
    room: BgMode,
    split: bool,
    affine: bool,
    transform: Mode7,
    rotation: Rotation,
}

fn recorded(record: &FrameRecord) -> Result<Recorded, Outcome> {
    let wram = &record.wram;
    let get = |at| word(wram, at);
    let sample = get(0x7e1)?;
    Ok(Recorded {
        hud: BgMode(get(0x55)?.to_le_bytes()[0]),
        room: BgMode(get(0x56)?.to_le_bytes()[0]),
        split: program(wram, &[0xd939, 0xd945])?,
        affine: get(0x783)? != 0,
        transform: Mode7 {
            select: Mode7Select(record.ppu.m7sel),
            matrix: [get(0x78)?, get(0x7a)?, get(0x7c)?, get(0x7e)?].map(u16::cast_signed),
            centre: [get(0x80)?, get(0x82)?].map(u16::cast_signed),
        },
        rotation: Rotation {
            sample: (sample & 0x7fff)
                .cast_signed()
                .saturating_sub(CENTRE_SAMPLE),
            reverse: sample & 0x8000 != 0,
            hold: get(0x7e3)?,
        },
    })
}

/// The independently recorded room, mirror and pending setup at one cut.
pub(super) fn observed(record: &FrameRecord) -> Result<State, Outcome> {
    let wram = &record.wram;
    let get = |at| word(wram, at);
    let width = get(source::ROOM_WIDTH_IN_BLOCKS.offset)?;
    let height = get(source::ROOM_HEIGHT_IN_BLOCKS.offset)?;
    let length = usize::from(width).saturating_mul(usize::from(height));
    let words = source::LEVEL_DATA
        .read(wram)
        .ok()
        .and_then(|bytes| bytes.get(..length.saturating_mul(2)))
        .ok_or_else(|| data_failure(Some(record.index), "shaft level words"))?;
    let marks = source::BTS
        .read(wram)
        .ok()
        .and_then(|bytes| bytes.get(..length))
        .ok_or_else(|| data_failure(Some(record.index), "shaft level marks"))?;
    let cells = words
        .as_chunks::<2>()
        .0
        .iter()
        .zip(marks)
        .map(|(word, mark)| Block::new(u16::from_le_bytes(*word), *mark))
        .collect();
    let view = recorded(record)?;
    let placement = if get(0x1c85)? == 0xba48 {
        let index = get(0x1cd5)? / 2;
        DoorPlacement::Pending(Pair {
            x: index
                .checked_rem(width)
                .ok_or_else(|| data_failure(None, "shaft placement width"))?,
            y: index
                .checked_div(width)
                .ok_or_else(|| data_failure(None, "shaft placement width"))?,
        })
    } else {
        DoorPlacement::Absent
    };
    let [scale_x, shear_x, shear_y, scale_y, centre_x, centre_y] = record.ppu.m7;
    Ok(State {
        width,
        cells,
        placement: Model(placement),
        displayed: Mode7 {
            select: Mode7Select(record.ppu.m7sel),
            matrix: [scale_x, shear_x, shear_y, scale_y],
            centre: [centre_x, centre_y],
        },
        haze: if program(wram, &[0xdeeb, 0xdefa, 0xdefe])? {
            Haze::Red
        } else if program(wram, &[0xded3, 0xdee2, 0xdee6])? {
            Haze::Ordinary
        } else {
            Haze::Absent
        },
        view: View {
            hud: view.hud,
            select: view.transform.select,
            room: Model(RoomView {
                mode: if view.room.is_mode7() {
                    ScreenMode::Affine
                } else {
                    ScreenMode::Tiled
                },
                affine: if view.affine {
                    AffineView::Enabled
                } else {
                    AffineView::Disabled
                },
                transform: ShaftView {
                    pivot: Pair {
                        x: Wrapping(view.transform.centre[0].cast_unsigned()),
                        y: Wrapping(view.transform.centre[1].cast_unsigned()),
                    },
                    matrix: view.transform.matrix,
                },
                split: if view.split {
                    ViewSplit::HudAbove(ScreenLines(HUD_LINES.into()))
                } else {
                    ViewSplit::Unsplit
                },
                rotation: RotationSeed {
                    sample: if view.rotation.sample == 0 {
                        RotationSample::Centre
                    } else {
                        RotationSample::OffCentre
                    },
                    next: if view.rotation.reverse {
                        RotationDirection::Counterclockwise
                    } else {
                        RotationDirection::Clockwise
                    },
                    hold: HoldTurns(view.rotation.hold),
                },
            }),
            rotation: view.rotation,
        },
    })
}

fn part(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("shaft-entry.{name}"),
        bytes,
    }
}

fn view_bytes(hud: BgMode, room: BgMode, lines: u8, affine: bool, transform: &Mode7) -> Vec<u8> {
    let mut software = vec![hud.0, room.0, lines, u8::from(affine)];
    software.extend(canonical::to_bytes(transform));
    software
}

fn grid(width: u16, cells: &[Block]) -> Vec<u8> {
    let mut grid = width.to_le_bytes().to_vec();
    for block in cells {
        grid.extend(block.word().to_le_bytes());
        grid.push(block.kind.bts());
    }
    grid
}

const fn placement(placement: DoorPlacement) -> Option<[u16; 2]> {
    match placement {
        DoorPlacement::Absent => None,
        DoorPlacement::Pending(at) => Some([at.x, at.y]),
    }
}

/// The room's view, cells, placement and haze as production holds them.
pub(super) fn fields(state: &State) -> Vec<Observation> {
    let view = state.view;
    vec![
        part(
            "view",
            view_bytes(
                view.hud,
                view.mode(),
                match view.room.0.split {
                    ViewSplit::HudAbove(ScreenLines(lines)) => {
                        u8::try_from(lines).unwrap_or(u8::MAX)
                    }
                    ViewSplit::Unsplit => 0,
                },
                view.affine(),
                &view.transform(),
            ),
        ),
        part("affine-registers", canonical::to_bytes(&state.displayed)),
        part("rotation", canonical::to_bytes(&view.rotation)),
        part("cells", grid(state.width, &state.cells)),
        part(
            "placement",
            canonical::to_bytes(&placement(state.placement.0)),
        ),
        part("haze", canonical::to_bytes(&state.haze)),
    ]
}

/// The same fields as the record holds them.
pub(super) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    let state = observed(record)?;
    let view = recorded(record)?;
    Ok(vec![
        part(
            "view",
            view_bytes(
                view.hud,
                view.room,
                if view.split { HUD_LINES } else { 0 },
                view.affine,
                &view.transform,
            ),
        ),
        part("affine-registers", canonical::to_bytes(&state.displayed)),
        part("rotation", canonical::to_bytes(&view.rotation)),
        part("cells", grid(state.width, &state.cells)),
        part(
            "placement",
            canonical::to_bytes(&placement(state.placement.0)),
        ),
        part("haze", canonical::to_bytes(&state.haze)),
    ])
}
