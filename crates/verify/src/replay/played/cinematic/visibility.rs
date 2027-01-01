use super::super::background::{HEIGHT, TiledLayer, WIDTH};
use super::{Layer, Registers, SpritePicture, VideoWords, art, is_lit, oam_bytes};
use crate::replay::{
    data_failure,
    result::Outcome,
    sprites::{SpriteInk, SpriteRows},
};
use data::assets::art::BackgroundPriority;
use game::state::video::{
    CgramWord, ColourMath, ColourMathLayers, ColourMathSelect, DisplaySettings, Layers, Video,
    WindowSettings, Windows,
};
use oracle_record::FrameRecord;
use render::Colour;
use std::{collections::HashMap, ops::RangeInclusive};

const INTERLEAVE: u8 = 8;
const INTERLACED_OBJECTS: u8 = 2;
const BACKDROP: u8 = 0x20;

pub(super) fn check(record: &FrameRecord, video: &Video, cut: u64) -> Result<(), Outcome> {
    let native = crate::ppu::registers(&record.ppu);
    if !is_lit(&native) || (is_plain_display(&native) && is_plain_display(&video.committed)) {
        Ok(())
    } else {
        compare_shown(record, video, &native, cut)
    }
}

pub(in crate::replay::played) fn compare_shown(
    record: &FrameRecord,
    video: &Video,
    native: &Registers,
    cut: u64,
) -> Result<(), Outcome> {
    let recorded_scan = SpriteScan::read(native.settings);
    let produced_scan = SpriteScan::read(video.committed.settings);
    let passes =
        if recorded_scan == SpriteScan::Progressive && produced_scan == SpriteScan::Progressive {
            std::slice::from_ref(&SpriteRows::All)
        } else {
            &[SpriteRows::Even, SpriteRows::Odd]
        };
    for &parity in passes {
        let [expected, actual] = pass_pictures(
            record,
            video,
            native,
            [recorded_scan.rows(parity), produced_scan.rows(parity)],
        )?;
        if expected == actual {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "cinematic.visibility".into(),
            })
        }?;
    }
    Ok(())
}

fn pass_pictures(
    record: &FrameRecord,
    video: &Video,
    native: &Registers,
    [recorded_rows, produced_rows]: [SpriteRows; 2],
) -> Result<[Vec<[Colour; 2]>; 2], Outcome> {
    let palette = video.memory.cgram.map(|CgramWord(rgb)| rgb);
    let oam = oam_bytes(&video.memory.oam);
    let expected = picture(
        native,
        &record.oam,
        &VideoWords {
            vram: record.vram.clone(),
            palette: record.cgram.clone(),
        },
        recorded_rows,
    )?;
    let actual = picture(
        &video.committed,
        &oam,
        &VideoWords {
            vram: video.memory.vram.as_slice().to_vec(),
            palette: palette.to_vec(),
        },
        produced_rows,
    )?;
    Ok([expected, actual])
}

#[derive(PartialEq, Eq)]
enum SpriteScan {
    Progressive,
    Interlaced,
}

impl SpriteScan {
    const fn read(DisplaySettings(settings): DisplaySettings) -> Self {
        if settings & INTERLACED_OBJECTS == 0 {
            Self::Progressive
        } else {
            Self::Interlaced
        }
    }

    const fn rows(&self, parity: SpriteRows) -> SpriteRows {
        match self {
            Self::Progressive => SpriteRows::All,
            Self::Interlaced => parity,
        }
    }
}

fn is_plain_display(view: &Registers) -> bool {
    let DisplaySettings(settings) = view.settings;
    let ColourMathSelect(select) = view.colour_math.select;
    let ColourMathLayers(layers) = view.colour_math.layers;
    settings & (INTERLEAVE | INTERLACED_OBJECTS) == 0
        && view.main_window_mask.is_empty()
        && select & 0xc0 == 0
        && layers & 0x31 == 0
        && (!view.mode.is_mode7()
            || !view.main_screen.contains(Layer::Bg1)
            || (select & 1 == 0 && art::mosaic(view).get() == 1))
}

fn picture(
    view: &Registers,
    oam: &[u8],
    words: &VideoWords,
    rows: SpriteRows,
) -> Result<Vec<[Colour; 2]>, Outcome> {
    let scene = Scene {
        sprites: SpritePicture::scan(oam, view, rows)?
            .ink(&words.vram)?
            .into_iter()
            .map(|ink| ([usize::from(ink.x), usize::from(ink.y)], ink))
            .collect(),
        tiled: TiledLayer::from_screen(view, 0)?,
    };
    let lines = (0..HEIGHT)
        .map(|y| picture_line(view, &scene, y, words))
        .collect::<Result<Vec<Vec<[Colour; 2]>>, Outcome>>()?;
    Ok(lines.concat())
}

struct Scene {
    sprites: HashMap<[usize; 2], SpriteInk>,
    tiled: TiledLayer,
}

fn picture_line(
    view: &Registers,
    scene: &Scene,
    y: usize,
    words: &VideoWords,
) -> Result<Vec<[Colour; 2]>, Outcome> {
    let step = art::mosaic(view);
    let row = art::sample_origin(y, step).strict_add(1);
    let sampling = BackgroundSampling {
        tiled: scene.tiled,
        affine: art::PlaneRow::new(view, row)?,
    };
    let line = Line {
        view,
        scene,
        sampling,
        words,
        step,
        row,
        y,
    };
    (0..WIDTH).map(|x| line.pixel(x)).collect()
}

struct Line<'scene> {
    view: &'scene Registers,
    scene: &'scene Scene,
    sampling: BackgroundSampling,
    words: &'scene VideoWords,
    step: std::num::NonZeroUsize,
    row: usize,
    y: usize,
}

impl Line<'_> {
    fn pixel(&self, x: usize) -> Result<[Colour; 2], Outcome> {
        let Self {
            view,
            scene,
            sampling,
            words: VideoWords {
                vram,
                palette: cgram,
            },
            step,
            row,
            y,
        } = self;
        let plane = background(view, sampling, [art::sample_origin(x, *step), *row], vram)?;
        let object = scene.sprites.get(&[x, *y]).copied();
        Picture { plane, object }.colours(view, x, cgram)
    }
}

#[derive(Clone, Copy)]
struct BackgroundInk {
    priority: u8,
    slot: usize,
}

struct BackgroundSampling {
    tiled: TiledLayer,
    affine: art::PlaneRow,
}

fn background(
    view: &Registers,
    sampling: &BackgroundSampling,
    [x, y]: [usize; 2],
    page: &[u16],
) -> Result<Option<BackgroundInk>, Outcome> {
    if view.mode.is_mode7() {
        affine_background(sampling, x, page)
    } else {
        Ok(sampling
            .tiled
            .sample([x, y], page)?
            .map(|sample| BackgroundInk {
                priority: match sample.priority {
                    BackgroundPriority::Behind => 2,
                    BackgroundPriority::Front => 3,
                },
                slot: sample.slot,
            }))
    }
}

fn affine_background(
    sampling: &BackgroundSampling,
    x: usize,
    page: &[u16],
) -> Result<Option<BackgroundInk>, Outcome> {
    let Some(point) = sampling.affine.point(x) else {
        return Ok(None);
    };
    match art::affine_index(page, point)? {
        0 => Ok(None),
        slot => Ok(Some(BackgroundInk { priority: 1, slot })),
    }
}

struct Picture {
    plane: Option<BackgroundInk>,
    object: Option<SpriteInk>,
}

#[derive(Clone, Copy)]
struct Pixel {
    colour: Colour,
    blend: u8,
}

impl Picture {
    fn colours(
        &self,
        view: &Registers,
        column: usize,
        palette: &[u16],
    ) -> Result<[Colour; 2], Outcome> {
        let [x, ..] = column.to_le_bytes();
        let hidden = hidden_layers(view.windows, x);
        let get = |layers: Layers, mask: Layers| {
            let screen = ScreenLayers {
                layers,
                mask,
                hidden,
            };
            pixel(
                view,
                palette,
                self.plane.filter(|_| screen.is_shown(Layer::Bg1)),
                self.object.filter(|_| screen.is_shown(Layer::Objects)),
            )
        };
        let main = get(view.main_screen, view.main_window_mask)?;
        let sub = get(view.sub_screen, view.sub_window_mask)?;
        let shown = colour(view, main, sub, x);
        let DisplaySettings(settings) = view.settings;
        Ok(if settings & INTERLEAVE == 0 {
            [shown, shown]
        } else {
            [sub.colour, shown]
        })
    }
}

struct Ink {
    blend: u8,
    slot: usize,
}

impl Ink {
    const fn background(ink: &BackgroundInk) -> Self {
        Self {
            blend: 1,
            slot: ink.slot,
        }
    }

    const fn sprite(ink: &SpriteInk) -> Self {
        Self {
            blend: if ink.slot < 192 { 0 } else { 0x10 },
            slot: ink.slot,
        }
    }
}

fn pixel(
    view: &Registers,
    palette: &[u16],
    plane: Option<BackgroundInk>,
    object: Option<SpriteInk>,
) -> Result<Pixel, Outcome> {
    let Ink { blend, slot } = match (plane, object) {
        (Some(background), Some(ink)) => {
            if ink.priority < background.priority {
                Ink::background(&background)
            } else {
                Ink::sprite(&ink)
            }
        }
        (None, Some(ink)) => Ink::sprite(&ink),
        (Some(background), None) => Ink::background(&background),
        (None, None) => Ink {
            blend: BACKDROP,
            slot: 0,
        },
    };
    let ColourMathSelect(select) = view.colour_math.select;
    let colour = if blend == 1 && view.mode.is_mode7() && select & 1 != 0 {
        let ink = u16::try_from(slot).map_err(|_| data_failure(None, "Zebes direct colour"))?;
        Colour::from_channels([(ink & 7) << 2, (ink & 0x38) >> 1, (ink & 0xc0) >> 3])
    } else {
        palette
            .get(slot)
            .and_then(|rgb| Colour::new(rgb & 0x7fff))
            .ok_or_else(|| data_failure(None, "Zebes displayed colour"))?
    };
    Ok(Pixel { colour, blend })
}

fn colour(view: &Registers, main: Pixel, sub: Pixel, column: u8) -> Colour {
    let windows = view.windows;
    let [_, _, WindowSettings(selection)] = windows.select;
    let WindowSettings(object_logic) = windows.object_logic;
    let applies = |rule: u8| {
        let region = rule & 3;
        region == 3
            || (region != 0
                && is_masked(windows, column, selection >> 4, object_logic >> 2) == (region == 2))
    };
    let ColourMath {
        select: ColourMathSelect(select),
        layers: ColourMathLayers(layers),
        ..
    } = view.colour_math;
    let base = if applies(select >> 6) {
        Colour::BLACK
    } else {
        main.colour
    };
    if layers & main.blend == 0 || applies(select >> 4) {
        base
    } else {
        blended(base, sub, view.colour_math)
    }
}

fn blended(base: Colour, sub: Pixel, math: ColourMath) -> Colour {
    let ColourMath {
        select: ColourMathSelect(select),
        layers: ColourMathLayers(layers),
        fixed,
    } = math;
    let operand = Operand::read(select, sub);
    let channels = match operand {
        Operand::Screen(channels) => channels,
        Operand::Fixed | Operand::Backdrop => [fixed.red, fixed.green, fixed.blue].map(u16::from),
    };
    let shift = operand.shift(layers);
    let channel = |a: u16, b: u16| {
        let combined = if layers & 0x80 == 0 {
            a.saturating_add(b)
        } else {
            a.saturating_sub(b)
        };
        (combined >> shift).min(31)
    };
    let [red, green, blue] = base.channels();
    let [r, g, b] = channels;
    Colour::from_channels([channel(red, r), channel(green, g), channel(blue, b)])
}

#[derive(Clone, Copy)]
enum Operand {
    Screen([u16; 3]),
    Fixed,
    Backdrop,
}

impl Operand {
    const fn read(select: u8, sub: Pixel) -> Self {
        match (select & 2, sub.blend) {
            (0, _) => Self::Fixed,
            (_, BACKDROP) => Self::Backdrop,
            _ => Self::Screen(sub.colour.channels()),
        }
    }

    const fn shift(self, layers: u8) -> u32 {
        match (layers & 0x40, self) {
            (0, _) | (_, Self::Backdrop) => 0,
            _ => 1,
        }
    }
}

fn hidden_layers(w: Windows, x: u8) -> Layers {
    let [WindowSettings(bg), _, WindowSettings(sprites)] = w.select;
    let WindowSettings(background_logic) = w.background_logic;
    let WindowSettings(object_logic) = w.object_logic;
    let mut hidden = Layers::default();
    if is_masked(w, x, bg, background_logic) {
        hidden.insert(Layer::Bg1);
    }
    if is_masked(w, x, sprites, object_logic) {
        hidden.insert(Layer::Objects);
    }
    hidden
}

#[derive(Clone, Copy)]
struct ScreenLayers {
    layers: Layers,
    mask: Layers,
    hidden: Layers,
}

impl ScreenLayers {
    const fn is_shown(self, layer: Layer) -> bool {
        self.layers.contains(layer) && !(self.hidden.contains(layer) && self.mask.contains(layer))
    }
}

fn is_masked(windows: Windows, column: u8, select: u8, logic: u8) -> bool {
    let [left, right, other_left, other_right] = windows.edges;
    let first = Side::read(left..=right, column, select);
    let second = Side::read(other_left..=other_right, column, select >> 2);
    is_masked_by(select & 0x0a, logic & 3, first, second)
}

#[derive(Clone, Copy)]
enum Side {
    Inside,
    Outside,
}

impl Side {
    fn read(edges: RangeInclusive<u8>, column: u8, select: u8) -> Self {
        if edges.contains(&column) == (select & 1 == 0) {
            Self::Inside
        } else {
            Self::Outside
        }
    }
}

const fn is_masked_by(enabled: u8, logic: u8, first: Side, second: Side) -> bool {
    use Side::{Inside, Outside};
    matches!(
        (enabled, logic, first, second),
        (2, _, Inside, _)
            | (8, _, _, Inside)
            | (0x0a, 0, Inside, _)
            | (0x0a, 0, _, Inside)
            | (0x0a, 1 | 3, Inside, Inside)
            | (0x0a, 2, Inside, Outside)
            | (0x0a, 2, Outside, Inside)
            | (0x0a, 3, Outside, Outside)
    )
}

#[cfg(test)]
mod tests;
