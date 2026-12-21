use super::plane::{PlaneEdge, PublishedTransform, Transform};
use super::{compare::Observation, data_failure, result::Outcome};
use crate::source;
use core::num::Wrapping;
use data::level::{Block, Slope, cell};
use game::{
    content::loader::packed_slopes,
    production::shaft_entry::{Haze, Rotation, State, View},
    state::video::{BgMode, Layer, Layers, Mode7, Mode7Select, Registers},
};
use oracle_record::FrameRecord;
use rooms::landing_load::{Bg3Placement, TileSize};
use rooms::shaft_entry::state::{
    AffineView, DoorPlacement, HoldTurns, RoomView, RotationSample, RotationSeed, ScreenLines,
    ScreenMode, ViewSplit,
};
use types::Pair;
use types::ceres_shaft::ShaftView;
use types::room_cell::{Mark, ShapeNumber};

const HUD_LINES: ScreenLines = ScreenLines(31);
const CENTRE_SAMPLE: i16 = 34;

fn word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    source::WramWord {
        name: "shaft entry",
        offset,
    }
    .read(wram)
    .map_err(|_| data_failure(None, "shaft entry observation"))
}

fn active_program(wram: &[u8], positions: &[u16]) -> Result<Option<u16>, Outcome> {
    for slot in (0u16..12).step_by(2) {
        if word(wram, 0x18b4_u16.saturating_add(slot))? == 0 {
            continue;
        }
        let position = word(wram, 0x18cc_u16.saturating_add(slot))?;
        if positions.contains(&position) {
            return Ok(Some(position));
        }
    }
    Ok(None)
}

#[derive(Clone, Copy)]
struct Recorded {
    hud: BgMode,
    room: BgMode,
    split: ViewSplit,
    affine: AffineView,
    transform: Mode7,
    rotation: Rotation,
}

fn recorded(record: &FrameRecord) -> Result<Recorded, Outcome> {
    use rooms::shaft_entry::state::RotationDirection;

    let wram = &record.wram;
    let get = |at| word(wram, at);
    let sample = get(0x7e1)?;
    Ok(Recorded {
        hud: BgMode(get(0x55)?.to_le_bytes()[0]),
        room: BgMode(get(0x56)?.to_le_bytes()[0]),
        split: recorded_split(wram)?,
        affine: if get(0x783)? == 0 {
            AffineView::Off
        } else {
            AffineView::On
        },
        transform: Mode7 {
            select: Mode7Select(record.ppu.m7sel),
            matrix: [get(0x78)?, get(0x7a)?, get(0x7c)?, get(0x7e)?].map(u16::cast_signed),
            centre: [get(0x80)?, get(0x82)?].map(u16::cast_signed),
        },
        rotation: Rotation {
            sample: (sample & 0x7fff)
                .cast_signed()
                .saturating_sub(CENTRE_SAMPLE),
            reverse: if sample & 0x8000 == 0 {
                RotationDirection::Clockwise
            } else {
                RotationDirection::Counterclockwise
            },
            hold: get(0x7e3)?,
        },
    })
}

fn recorded_split(wram: &[u8]) -> Result<ViewSplit, Outcome> {
    Ok(if active_program(wram, &[0xd939, 0xd945])?.is_some() {
        ViewSplit::HudAbove(HUD_LINES)
    } else {
        ViewSplit::Unsplit
    })
}

pub(crate) fn observed(record: &FrameRecord) -> Result<State, Outcome> {
    observed_state(record, recorded(record)?)
}

fn observed_state(record: &FrameRecord, view: Recorded) -> Result<State, Outcome> {
    let wram = &record.wram;
    let get = |at| word(wram, at);
    let width = get(source::ROOM_WIDTH_IN_BLOCKS.offset)?;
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
    Ok(State {
        packed_slopes: tilemap::PackedSlopes(Vec::new()),
        placement,
        displayed: crate::ppu::registers(&record.ppu).mode7,
        haze: observed_haze(wram)?,
        view: View {
            hud: view.hud,
            select: view.transform.select,
            room: RoomView {
                mode: if view.room.is_mode7() {
                    ScreenMode::Affine
                } else {
                    ScreenMode::Tiled
                },
                affine: view.affine,
                transform: ShaftView {
                    pivot: Pair {
                        x: Wrapping(view.transform.centre[0].cast_unsigned()),
                        y: Wrapping(view.transform.centre[1].cast_unsigned()),
                    },
                    matrix: view.transform.matrix,
                },
                split: view.split,
                rotation: RotationSeed {
                    sample: if view.rotation.sample == 0 {
                        RotationSample::Centre
                    } else {
                        RotationSample::OffCentre
                    },
                    next: view.rotation.reverse,
                    hold: HoldTurns(view.rotation.hold),
                },
            },
            rotation: view.rotation,
        },
    })
}

fn observed_haze(wram: &[u8]) -> Result<Haze, Outcome> {
    Ok(
        if active_program(wram, &[0xdeeb, 0xdefa, 0xdefe])?.is_some() {
            Haze::Red
        } else if active_program(wram, &[0xded3, 0xdee2, 0xdee6])?.is_some() {
            Haze::Ordinary
        } else {
            Haze::Absent
        },
    )
}

pub(crate) fn haze_field(haze: Haze) -> Result<Observation, Outcome> {
    Observation::unframed("shaft-entry.haze", &haze)
}

pub(crate) fn expected_haze(record: &FrameRecord) -> Result<Observation, Outcome> {
    haze_field(observed_haze(&record.wram)?)
}

fn part(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("shaft-entry.{name}"),
        bytes,
    }
}

const DRAWN_LINES: u16 = 224;
const MODE_BITS: u8 = 0x07;
const THREE_TILED_BACKGROUNDS: u8 = BgMode::TILED.0 & MODE_BITS;
const BG3_FRONT: u8 = 0x08;
const BG1_LARGE_TILES: u8 = 0x10;
const BG2_LARGE_TILES: u8 = 0x20;
const BRIGHTNESS_BITS: u8 = 0x0f;

const PUBLISHED_HUD_MODE: u16 = 0x07eb;
const PUBLISHED_ROOM_MODE: u16 = 0x07ec;

const HUD_BACKGROUNDS: [(Layer, u8); 3] = [
    (Layer::Bg1, BG1_LARGE_TILES),
    (Layer::Bg2, BG2_LARGE_TILES),
    (Layer::Bg3, BG1_LARGE_TILES << 2),
];

pub(super) const fn small_tiled_room(mode: BgMode) -> bool {
    const DRAWING_BITS: u8 = MODE_BITS | BG1_LARGE_TILES | BG2_LARGE_TILES;
    mode.0 & DRAWING_BITS == THREE_TILED_BACKGROUNDS
}

#[derive(serde::Serialize)]
enum TiledFormat {
    FourPalettedBackgrounds,
    ThreePalettedBackgrounds,
    OffsetPalettedBackgrounds,
    FullColour,
    OffsetFullColour,
    HighResolution,
    OffsetHighResolution,
}

impl TiledFormat {
    const fn read(mode: BgMode) -> Option<Self> {
        match mode.0 & MODE_BITS {
            0 => Some(Self::FourPalettedBackgrounds),
            THREE_TILED_BACKGROUNDS => Some(Self::ThreePalettedBackgrounds),
            2 => Some(Self::OffsetPalettedBackgrounds),
            3 => Some(Self::FullColour),
            4 => Some(Self::OffsetFullColour),
            5 => Some(Self::HighResolution),
            6 => Some(Self::OffsetHighResolution),
            _ => None,
        }
    }
}

#[derive(serde::Serialize)]
enum Layout {
    Tiled {
        format: TiledFormat,
        tiles: [Option<TileSize>; HUD_BACKGROUNDS.len()],
        bg3_priority: Option<Bg3Placement>,
    },
    Affine,
}

#[derive(serde::Serialize)]
struct PictureLayout {
    hud: Option<Layout>,
    room: Option<Layout>,
}

#[derive(Clone, Copy)]
struct PictureModes {
    hud: BgMode,
    room: BgMode,
}

impl PictureModes {
    const fn bands(self, split: ViewSplit) -> [Option<BgMode>; 2] {
        let hud_lines = match split {
            ViewSplit::Unsplit => DRAWN_LINES,
            ViewSplit::HudAbove(ScreenLines(lines)) => lines,
        };
        [
            if hud_lines == 0 { None } else { Some(self.hud) },
            if hud_lines >= DRAWN_LINES {
                None
            } else {
                Some(self.room)
            },
        ]
    }
}

struct Aperture {
    main: Layers,
    sub: Layers,
}

impl Aperture {
    fn read(display: &Registers) -> Self {
        let visible = !display.is_forced_blank() && display.brightness.0 & BRIGHTNESS_BITS != 0;
        Self {
            main: if visible {
                display.main_screen
            } else {
                Layers::default()
            },
            sub: if visible {
                display.sub_screen
            } else {
                Layers::default()
            },
        }
    }

    fn reads_affine(&self, modes: PictureModes, split: ViewSplit) -> bool {
        self.shows(Layer::Bg1)
            && modes
                .bands(split)
                .into_iter()
                .flatten()
                .any(BgMode::is_mode7)
    }

    fn shows(&self, layer: Layer) -> bool {
        self.main.contains(layer) || self.sub.contains(layer)
    }

    fn layout(&self, mode: BgMode) -> Option<Layout> {
        if mode.is_mode7() && self.shows(Layer::Bg1) {
            return Some(Layout::Affine);
        }
        let format = TiledFormat::read(mode)?;
        let tiles = HUD_BACKGROUNDS.map(|(layer, large)| self.tile_size(mode, layer, large));
        if tiles.iter().all(Option::is_none) {
            return None;
        }
        let bg3_priority = match (
            matches!(format, TiledFormat::ThreePalettedBackgrounds)
                && [self.main, self.sub].into_iter().any(bg3_competes),
            mode.0 & BG3_FRONT == 0,
        ) {
            (true, true) => Some(Bg3Placement::Usual),
            (true, false) => Some(Bg3Placement::Front),
            (false, _) => None,
        };
        Some(Layout::Tiled {
            format,
            tiles,
            bg3_priority,
        })
    }

    fn tile_size(&self, mode: BgMode, layer: Layer, large: u8) -> Option<TileSize> {
        if !self.shows(layer) {
            return None;
        }
        Some(if mode.0 & large == 0 {
            TileSize::Small
        } else {
            TileSize::Large
        })
    }
}

fn bg3_competes(screen: Layers) -> bool {
    screen.contains(Layer::Bg3)
        && [Layer::Bg1, Layer::Bg2, Layer::Objects]
            .into_iter()
            .any(|layer| screen.contains(layer))
}

fn view_fields(
    (modes, split, affine): (PictureModes, ViewSplit, AffineView),
    prepared: Mode7,
    aperture: &Aperture,
) -> Result<[Observation; 4], Outcome> {
    let [hud, room] = modes
        .bands(split)
        .map(|mode| mode.and_then(|mode| aperture.layout(mode)));
    let transform = if affine.is_on() || aperture.reads_affine(modes, split) {
        Some(Transform::from_plane(prepared))
    } else {
        None
    };
    Ok([
        Observation::unframed("shaft-entry.room-form", &affine)?,
        Observation::unframed("shaft-entry.split", &split)?,
        Observation::unframed("shaft-entry.picture-layout", &PictureLayout { hud, room })?,
        Observation::unframed("shaft-entry.prepared-transform", &transform)?,
    ])
}

pub(crate) fn affine_publication(
    record: &FrameRecord,
    physical: &Registers,
) -> Result<(Observation, Observation), Outcome> {
    let native = crate::ppu::registers(&record.ppu);
    let wram = &record.wram;
    let modes = PictureModes {
        hud: BgMode(word(wram, PUBLISHED_HUD_MODE)?.to_le_bytes()[0]),
        room: BgMode(word(wram, PUBLISHED_ROOM_MODE)?.to_le_bytes()[0]),
    };
    let edge = if Aperture::read(&native).reads_affine(modes, recorded_split(wram)?) {
        Some(PlaneEdge::read(native.mode7))
    } else {
        None
    };
    let field = |plane| {
        let picture = edge.map(|edge| PublishedTransform::from_plane(plane, edge));
        Observation::unframed("shaft-entry.published-transform", &picture)
    };
    Ok((field(native.mode7)?, field(physical.mode7)?))
}

pub(crate) fn seeded(record: &FrameRecord) -> Result<State, Outcome> {
    let mut state = observed(record)?;
    let (width, cells) = recorded_cells(record)?;
    let level: Vec<_> = cells
        .map(|(word, mark)| Block::new(u16::from_le_bytes(word), mark))
        .collect();
    state.packed_slopes = packed_slopes(&level, width)
        .map_err(|_| data_failure(Some(record.index), "shaft packed slopes"))?;
    Ok(state)
}

fn recorded_cells(
    record: &FrameRecord,
) -> Result<(u16, impl Iterator<Item = ([u8; 2], u8)> + '_), Outcome> {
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
    Ok((
        width,
        words
            .as_chunks::<2>()
            .0
            .iter()
            .zip(marks)
            .map(|(&word, &mark)| (word, mark)),
    ))
}

fn grid(width: u16, cells: impl IntoIterator<Item = ([u8; 2], u8)>) -> Vec<u8> {
    let mut grid = width.to_le_bytes().to_vec();
    for (word, mark) in cells {
        grid.extend(word);
        grid.push(mark);
    }
    grid
}

fn live_grid(
    state: &State,
    cells: &tilemap::RoomCells,
    slopes: &tilemap::SlopeShapes,
) -> Result<Vec<u8>, Outcome> {
    let mut bytes = u16::from(cells.width()).to_le_bytes().to_vec();
    let width = u16::from(cells.width());
    for (index, cell) in (0_u16..).zip(cells.cells()) {
        let at = types::Cell {
            x: index.checked_rem(width).unwrap_or(0),
            y: index.checked_div(width).unwrap_or(0),
        };
        let source = state
            .packed_slopes
            .0
            .iter()
            .find(|slope| slope.at == at)
            .map(|slope| Slope::packed(slope.shape.0, slope.flip, slope.flag));
        verify_slope(slopes, &cell.mark, source)?;
        let mark = cell::packed_mark(&cell.mark, source)
            .ok_or_else(|| data_failure(None, "shaft cell mark"))?;
        bytes.extend(cell::word(cell.kind, cell.look).to_le_bytes());
        bytes.push(mark);
    }
    Ok(bytes)
}

fn verify_slope(
    slopes: &tilemap::SlopeShapes,
    mark: &Mark,
    source: Option<Slope>,
) -> Result<(), Outcome> {
    let Mark::Slope(live) = mark else {
        return Ok(());
    };
    let source = source.ok_or_else(|| data_failure(None, "shaft packed slope source"))?;
    let resolved = slopes
        .resolve(ShapeNumber(source.shape), source.flip(), source.bit5)
        .map_err(|_| data_failure(None, "shaft packed slope shape"))?;
    if *live != resolved {
        return Err(data_failure(None, "shaft packed slope geometry or flag"));
    }
    Ok(())
}

pub(crate) fn fields(
    state: &State,
    cells: &tilemap::RoomCells,
    slopes: &tilemap::SlopeShapes,
    aperture: &Registers,
) -> Result<Vec<Observation>, Outcome> {
    let view = state.view;
    let modes = PictureModes {
        hud: view.hud,
        room: view.mode(),
    };
    let mut fields = Vec::from(view_fields(
        (modes, view.room.split, view.room.affine),
        view.transform(),
        &Aperture::read(aperture),
    )?);
    fields.extend([
        Observation::unframed("shaft-entry.rotation", &view.rotation)?,
        part("cells", live_grid(state, cells, slopes)?),
        Observation::unframed("shaft-entry.placement", &state.placement)?,
        haze_field(state.haze)?,
    ]);
    Ok(fields)
}

pub(crate) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    let view = recorded(record)?;
    let modes = PictureModes {
        hud: view.hud,
        room: view.room,
    };
    let aperture = Aperture::read(&crate::ppu::registers(&record.ppu));
    let mut fields = Vec::from(view_fields(
        (modes, view.split, view.affine),
        view.transform,
        &aperture,
    )?);
    let state = observed_state(record, view)?;
    let (width, cells) = recorded_cells(record)?;
    fields.extend([
        Observation::unframed("shaft-entry.rotation", &state.view.rotation)?,
        part("cells", grid(width, cells)),
        Observation::unframed("shaft-entry.placement", &state.placement)?,
        haze_field(state.haze)?,
    ]);
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::room_cell::{CellKind, RoomCell, RoomMarkFlag, TerrainGeometry};

    #[test]
    fn shaft_grid_projection_checks_the_resolved_mark_even_after_a_seal() {
        use types::Quarter::{Open, Solid};
        let geometry = [[Solid, Open], [Open, Open]];
        let slopes =
            tilemap::SlopeShapes([(ShapeNumber(4), tilemap::SlopeShape::Square(geometry))].into());
        let source = Slope {
            shape: 4,
            bit5: types::room_cell::RoomMarkFlag::Set,
            x_flip: data::level::AxisFlip::Reversed,
            y_flip: data::level::AxisFlip::Normal,
        };
        let state = State {
            packed_slopes: tilemap::PackedSlopes(Vec::from([tilemap::PackedSlope {
                at: types::Cell { x: 0, y: 0 },
                shape: ShapeNumber(source.shape),
                flip: source.flip(),
                flag: source.bit5,
            }])),
            ..State::default()
        };
        let mark = slopes
            .resolve(ShapeNumber(4), source.flip(), RoomMarkFlag::Set)
            .unwrap();
        let original = RoomCell {
            kind: CellKind::Solid,
            look: types::Look::default(),
            mark: Mark::Slope(mark),
        };
        let admit = |cell| tilemap::RoomCells::new(1, Vec::from([cell])).unwrap();
        assert_eq!(
            live_grid(&state, &admit(original.clone()), &slopes).unwrap(),
            [1, 0, 0, 0x80, 0x64]
        );
        for changed in [
            types::room_cell::SlopeMark {
                flag: RoomMarkFlag::Clear,
                ..mark
            },
            types::room_cell::SlopeMark {
                geometry: TerrainGeometry::Quarters(geometry),
                ..mark
            },
        ] {
            assert!(
                live_grid(
                    &state,
                    &admit(RoomCell {
                        mark: Mark::Slope(changed),
                        ..original.clone()
                    }),
                    &slopes
                )
                .is_err()
            );
        }
    }
}

#[cfg(test)]
mod picture_tests;
