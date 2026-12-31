use super::plane::{PlaneEdge, PublishedTransform, Transform};
use super::{compare::Observation, data_failure, result::Outcome};
use crate::replay::{BG1_LARGE_TILES, BackgroundMode, MODE_BITS};
use crate::source;
use core::num::Wrapping;
use data::level::{Block, Slope, cell};
use game::{
    content::loader::packed_slopes,
    production::shaft_entry::{Haze, Rotation, State, View},
    state::video::{BgMode, Brightness, Layer, Layers, Mode7, Mode7Select, Registers},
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
    (0u16..12)
        .step_by(2)
        .map(|slot| program_at(wram, slot, positions))
        .find_map(Result::transpose)
        .transpose()
}

fn program_at(wram: &[u8], slot: u16, positions: &[u16]) -> Result<Option<u16>, Outcome> {
    if word(wram, 0x18b4_u16.saturating_add(slot))? == 0 {
        Ok(None)
    } else {
        let position = word(wram, 0x18cc_u16.saturating_add(slot))?;
        Ok(Some(position).filter(|found| positions.contains(found)))
    }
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
        hud: BgMode(low_byte(get(0x55)?)),
        room: BgMode(low_byte(get(0x56)?)),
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

const fn low_byte(value: u16) -> u8 {
    let [low, _] = value.to_le_bytes();
    low
}

fn recorded_split(wram: &[u8]) -> Result<ViewSplit, Outcome> {
    Ok(match active_program(wram, &[0xd939, 0xd945])? {
        Some(_) => ViewSplit::HudAbove(HUD_LINES),
        None => ViewSplit::Unsplit,
    })
}

pub(crate) fn observed(record: &FrameRecord) -> Result<State, Outcome> {
    observed_state(record, recorded(record)?)
}

fn observed_placement(wram: &[u8]) -> Result<DoorPlacement, Outcome> {
    let get = |at| word(wram, at);
    let width = get(source::ROOM_BLOCK_WIDTH.offset)?;
    Ok(if get(0x1c85)? == 0xba48 {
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
    })
}

const fn rotation_sample(sample: i16) -> RotationSample {
    if sample == 0 {
        RotationSample::Centre
    } else {
        RotationSample::OffCentre
    }
}

fn observed_state(record: &FrameRecord, view: Recorded) -> Result<State, Outcome> {
    let wram = &record.wram;
    let placement = observed_placement(wram)?;
    let displayed = crate::ppu::registers(&record.ppu).mode7;
    Ok(State {
        packed_slopes: tilemap::PackedSlopes(Vec::new()),
        placement,
        displayed: shaft_view(displayed),
        haze: observed_haze(wram)?,
        view: View {
            hud: view.hud,
            room: RoomView {
                mode: if view.room.is_mode7() {
                    ScreenMode::Affine
                } else {
                    ScreenMode::Tiled
                },
                affine: view.affine,
                transform: shaft_view(view.transform),
                split: view.split,
                rotation: RotationSeed {
                    sample: rotation_sample(view.rotation.sample),
                    next: view.rotation.reverse,
                    hold: HoldTurns(view.rotation.hold),
                },
            },
            rotation: view.rotation,
        },
    })
}

fn shaft_view(plane: Mode7) -> ShaftView {
    let [x, y] = plane.centre.map(i16::cast_unsigned);
    ShaftView {
        pivot: Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        },
        matrix: plane.matrix,
    }
}

fn observed_haze(wram: &[u8]) -> Result<Haze, Outcome> {
    match active_program(wram, &[0xdeeb, 0xdefa, 0xdefe])? {
        Some(_) => Ok(Haze::Red),
        None => match active_program(wram, &[0xded3, 0xdee2, 0xdee6])? {
            Some(_) => Ok(Haze::Ordinary),
            None => Ok(Haze::Absent),
        },
    }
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
const THREE_TILED_BACKGROUNDS: u8 = BackgroundMode::read(BgMode::TILED).code();
const BG2_LARGE_TILES: u8 = 0x20;
const BRIGHTNESS_BITS: u8 = 0x0f;

const PUBLISHED_HUD_MODE: u16 = 0x07eb;
const PUBLISHED_ROOM_MODE: u16 = 0x07ec;

struct HudBackground {
    layer: Layer,
    large_tiles: u8,
}

const HUD_LAYERS: usize = 3;

const HUD_BACKGROUNDS: [HudBackground; HUD_LAYERS] = [
    HudBackground {
        layer: Layer::Bg1,
        large_tiles: BG1_LARGE_TILES,
    },
    HudBackground {
        layer: Layer::Bg2,
        large_tiles: BG2_LARGE_TILES,
    },
    HudBackground {
        layer: Layer::Bg3,
        large_tiles: BG1_LARGE_TILES << 2,
    },
];

pub(super) const fn is_small_tiled(BgMode(mode): BgMode) -> bool {
    const DRAWING_BITS: u8 = MODE_BITS | BG1_LARGE_TILES | BG2_LARGE_TILES;
    mode & DRAWING_BITS == THREE_TILED_BACKGROUNDS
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
        match BackgroundMode::read(mode).code() {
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
        tiles: [Option<TileSize>; HUD_LAYERS],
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
        if Self::is_lit(display) {
            Self {
                main: display.main_screen,
                sub: display.sub_screen,
            }
        } else {
            Self {
                main: Layers::default(),
                sub: Layers::default(),
            }
        }
    }

    const fn is_lit(display: &Registers) -> bool {
        let Brightness(brightness) = display.brightness;
        !display.is_forced_blank() && brightness & BRIGHTNESS_BITS != 0
    }

    fn should_read_affine(&self, modes: PictureModes, split: ViewSplit) -> bool {
        self.has_layer(Layer::Bg1)
            && modes
                .bands(split)
                .into_iter()
                .flatten()
                .any(BgMode::is_mode7)
    }

    const fn has_layer(&self, layer: Layer) -> bool {
        self.main.contains(layer) || self.sub.contains(layer)
    }

    fn layout(&self, mode: BgMode) -> Option<Layout> {
        if mode.is_mode7() && self.has_layer(Layer::Bg1) {
            Some(Layout::Affine)
        } else {
            self.tiled_layout(mode)
        }
    }

    fn tiled_layout(&self, mode: BgMode) -> Option<Layout> {
        let format = TiledFormat::read(mode)?;
        let tiles = HUD_BACKGROUNDS.map(|background| self.tile_size(mode, background));
        if tiles.iter().all(Option::is_none) {
            None
        } else {
            let bg3_priority = self.bg3_priority(&format, mode);
            Some(Layout::Tiled {
                format,
                tiles,
                bg3_priority,
            })
        }
    }

    fn bg3_priority(&self, format: &TiledFormat, mode: BgMode) -> Option<Bg3Placement> {
        if self.has_competing_bg3(format) {
            Some(bg3_placement(mode))
        } else {
            None
        }
    }

    fn has_competing_bg3(&self, format: &TiledFormat) -> bool {
        matches!(format, TiledFormat::ThreePalettedBackgrounds)
            && [self.main, self.sub].into_iter().any(is_bg3_competing)
    }

    const fn tile_size(
        &self,
        mode: BgMode,
        HudBackground { layer, large_tiles }: HudBackground,
    ) -> Option<TileSize> {
        if self.has_layer(layer) {
            Some(tile_size_of(mode, large_tiles))
        } else {
            None
        }
    }
}

const fn tile_size_of(BgMode(mode): BgMode, large_tiles: u8) -> TileSize {
    if mode & large_tiles == 0 {
        TileSize::Small
    } else {
        TileSize::Large
    }
}

const fn bg3_placement(mode: BgMode) -> Bg3Placement {
    if BackgroundMode::read(mode).has_usual_bg3() {
        Bg3Placement::Usual
    } else {
        Bg3Placement::Front
    }
}

fn is_bg3_competing(screen: Layers) -> bool {
    screen.contains(Layer::Bg3)
        && [Layer::Bg1, Layer::Bg2, Layer::Objects]
            .into_iter()
            .any(|layer| screen.contains(layer))
}

struct PictureView {
    modes: PictureModes,
    split: ViewSplit,
    affine: AffineView,
}

fn view_fields(
    PictureView {
        modes,
        split,
        affine,
    }: PictureView,
    prepared: Mode7,
    aperture: &Aperture,
) -> Result<[Observation; 4], Outcome> {
    let [hud, room] = modes
        .bands(split)
        .map(|mode| mode.and_then(|selected| aperture.layout(selected)));
    let transform = if affine.is_on() || aperture.should_read_affine(modes, split) {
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
) -> Result<crate::replay::compare::ObservationLanes<Observation>, Outcome> {
    let native = crate::ppu::registers(&record.ppu);
    let wram = &record.wram;
    let modes = PictureModes {
        hud: BgMode(low_byte(word(wram, PUBLISHED_HUD_MODE)?)),
        room: BgMode(low_byte(word(wram, PUBLISHED_ROOM_MODE)?)),
    };
    let edge = if Aperture::read(&native).should_read_affine(modes, recorded_split(wram)?) {
        Some(PlaneEdge::read(native.mode7))
    } else {
        None
    };
    let field = |plane| {
        let picture = edge.map(|boundary| PublishedTransform::from_plane(plane, boundary));
        Observation::unframed("shaft-entry.published-transform", &picture)
    };
    Ok(crate::replay::compare::ObservationLanes {
        expected: field(native.mode7)?,
        actual: field(physical.mode7)?,
    })
}

pub(crate) fn seeded(record: &FrameRecord) -> Result<State, Outcome> {
    let state = observed(record)?;
    let RecordedCells { width, cells } = recorded_cells(record)?;
    let level: Vec<Block> = cells
        .iter()
        .map(|&RecordedCell { word, mark }| Block::new(u16::from_le_bytes(word), mark))
        .collect();
    let slopes = packed_slopes(&level, width)
        .map_err(|_| data_failure(Some(record.index), "shaft packed slopes"))?;
    Ok(State {
        packed_slopes: slopes,
        ..state
    })
}

struct RecordedCell {
    word: [u8; 2],
    mark: u8,
}

struct RecordedCells {
    width: u16,
    cells: Vec<RecordedCell>,
}

fn recorded_cells(record: &FrameRecord) -> Result<RecordedCells, Outcome> {
    let wram = &record.wram;
    let get = |at| word(wram, at);
    let width = get(source::ROOM_BLOCK_WIDTH.offset)?;
    let height = get(source::ROOM_BLOCK_HEIGHT.offset)?;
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
    let (chunks, _) = words.as_chunks::<2>();
    Ok(RecordedCells {
        width,
        cells: Vec::from_iter(
            chunks
                .iter()
                .zip(marks)
                .map(|(&word, &mark)| RecordedCell { word, mark }),
        ),
    })
}

fn grid(RecordedCells { width, cells }: &RecordedCells) -> Vec<u8> {
    Vec::from_iter(width.to_le_bytes().into_iter().chain(cells.iter().flat_map(
        |&RecordedCell {
             word: [low, high],
             mark,
         }| [low, high, mark],
    )))
}

fn live_grid(
    state: &State,
    cells: &tilemap::RoomCells,
    slopes: &tilemap::SlopeShapes,
) -> Result<Vec<u8>, Outcome> {
    let packed = cells
        .iter_cells()
        .map(|placed| live_cell(state, slopes, placed.at, placed.cell))
        .collect::<Result<Vec<[u8; 3]>, Outcome>>()?;
    Ok(Vec::from_iter(
        u16::from(cells.width())
            .to_le_bytes()
            .into_iter()
            .chain(packed.into_iter().flatten()),
    ))
}

fn live_cell(
    state: &State,
    slopes: &tilemap::SlopeShapes,
    at: types::Cell,
    cell: &types::room_cell::RoomCell,
) -> Result<[u8; 3], Outcome> {
    let tilemap::PackedSlopes(packed_slopes) = &state.packed_slopes;
    let source = packed_slopes.iter().find(|slope| slope.at == at).map(
        |&tilemap::PackedSlope {
             shape: ShapeNumber(shape),
             flip,
             flag,
             ..
         }| Slope::packed(shape, flip, flag),
    );
    verify_slope(slopes, &cell.mark, source)?;
    let mark = cell::packed_mark(&cell.mark, source)
        .ok_or_else(|| data_failure(None, "shaft cell mark"))?;
    let [low, high] = cell::word(cell.kind, cell.look).to_le_bytes();
    Ok([low, high, mark])
}

fn verify_slope(
    slopes: &tilemap::SlopeShapes,
    mark: &Mark,
    source: Option<Slope>,
) -> Result<(), Outcome> {
    let Mark::Slope(live) = mark else {
        return Ok(());
    };
    let picture_source = source.ok_or_else(|| data_failure(None, "shaft packed slope source"))?;
    let resolved = slopes
        .resolve(
            ShapeNumber(picture_source.shape),
            picture_source.flip(),
            picture_source.bit5,
        )
        .map_err(|_| data_failure(None, "shaft packed slope shape"))?;
    if live == &resolved {
        Ok(())
    } else {
        Err(data_failure(None, "shaft packed slope geometry or flag"))
    }
}

pub(crate) fn fields(
    state: &State,
    cells: &tilemap::RoomCells,
    slopes: &tilemap::SlopeShapes,
    aperture: &Registers,
) -> Result<Vec<Observation>, Outcome> {
    let view = state.view;
    let picture = PictureView {
        modes: PictureModes {
            hud: view.hud,
            room: view.mode(),
        },
        split: view.room.split,
        affine: view.room.affine,
    };
    let prepared = view.room.transform;
    let plane = Mode7 {
        matrix: prepared.matrix,
        centre: [prepared.pivot.x.0, prepared.pivot.y.0].map(u16::cast_signed),
        ..Mode7::default()
    };
    let fields = view_fields(picture, plane, &Aperture::read(aperture))?;
    Ok(fields
        .into_iter()
        .chain([
            Observation::unframed("shaft-entry.rotation", &view.rotation)?,
            part("cells", live_grid(state, cells, slopes)?),
            Observation::unframed("shaft-entry.placement", &state.placement)?,
            haze_field(state.haze)?,
        ])
        .collect())
}

pub(crate) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    let view = recorded(record)?;
    let picture = PictureView {
        modes: PictureModes {
            hud: view.hud,
            room: view.room,
        },
        split: view.split,
        affine: view.affine,
    };
    let aperture = Aperture::read(&crate::ppu::registers(&record.ppu));
    let fields = view_fields(picture, view.transform, &aperture)?;
    let state = observed_state(record, view)?;
    let cells = recorded_cells(record)?;
    Ok(fields
        .into_iter()
        .chain([
            Observation::unframed("shaft-entry.rotation", &state.view.rotation)?,
            part("cells", grid(&cells)),
            Observation::unframed("shaft-entry.placement", &state.placement)?,
            haze_field(state.haze)?,
        ])
        .collect())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod picture_tests;
