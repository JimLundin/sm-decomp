use super::super::background::{HEIGHT, TiledLayer, WIDTH};
use super::{Layer, Registers, SpritePicture, VideoWords, is_lit, oam_bytes};
use crate::replay::{data_failure, result::Outcome};
use data::assets::art::TILE_SIDE;
use game::state::video::{CgramWord, OAM_SPRITES, Video};
use oracle_record::FrameRecord;

const RGB: u16 = 0x7fff;

struct ComparedVideoWords {
    original: VideoWords,
    produced: VideoWords,
}

pub(super) fn check(
    record: &FrameRecord,
    native: &Registers,
    video: &Video,
    cut: u64,
) -> Result<(), Outcome> {
    if is_lit(native) {
        compare_lit(record, native, video, cut)
    } else {
        Ok(())
    }
}

fn compare_lit(
    record: &FrameRecord,
    native: &Registers,
    video: &Video,
    cut: u64,
) -> Result<(), Outcome> {
    let palette = video.memory.cgram.map(|CgramWord(word)| word);
    let words = ComparedVideoWords {
        original: VideoWords {
            vram: record.vram.clone(),
            palette: record.cgram.clone(),
        },
        produced: VideoWords {
            vram: video.memory.vram.as_slice().to_vec(),
            palette: palette.to_vec(),
        },
    };
    compare_backdrop(&words, cut)?;
    if native.main_screen.contains(Layer::Bg1) {
        if native.mode.is_mode7() {
            compare_affine(native, &words, cut)?;
        } else {
            compare_tiles(native, &video.committed, &words, cut)?;
        }
    }
    if native.main_screen.contains(Layer::Objects)
        && !(native.objects == game::state::video::ObjectSelect(3)
            && native.objects == video.committed.objects
            && words.original.vram.get(0x6000..) == words.produced.vram.get(0x6000..)
            && words.original.palette.get(128..) == words.produced.palette.get(128..))
    {
        let pictures = [
            SpritePicture::published(&record.oam, native)?,
            SpritePicture::published(&oam_bytes(&video.memory.oam), &video.committed)?,
        ];
        compare_sprites(&pictures, &words, cut)?;
    }
    Ok(())
}

fn compare_backdrop(words: &ComparedVideoWords, cut: u64) -> Result<(), Outcome> {
    if rgb(&words.original.palette, 0)? == rgb(&words.produced.palette, 0)? {
        Ok(())
    } else {
        Err(cinematic_difference(cut, "backdrop"))
    }
}

fn compare_sprites(
    [expected, actual]: &[SpritePicture; 2],
    words: &ComparedVideoWords,
    cut: u64,
) -> Result<(), Outcome> {
    let all = 0..OAM_SPRITES;
    if expected.drawing(all.clone(), &words.original.vram)?
        == actual.drawing(all.clone(), &words.produced.vram)?
    {
        Ok(())
    } else {
        Err(cinematic_difference(cut, "sprite-art"))
    }?;
    if expected.colours(all.clone(), &words.original.vram, &words.original.palette)?
        == actual.colours(all, &words.produced.vram, &words.produced.palette)?
    {
        Ok(())
    } else {
        Err(cinematic_difference(cut, "sprite-colours"))
    }
}

fn cinematic_difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: format!("cinematic.{field}"),
    }
}

fn rgb(palette: &[u16], index: usize) -> Result<u16, Outcome> {
    palette
        .get(index)
        .map(|colour| colour & RGB)
        .ok_or_else(|| data_failure(None, "departure colour"))
}

fn background_difference(cut: u64) -> Outcome {
    Outcome::Difference {
        cut,
        field: "cinematic.background".into(),
    }
}

fn compare_affine(native: &Registers, words: &ComparedVideoWords, cut: u64) -> Result<(), Outcome> {
    if words.original.vram.get(..0x4000) != words.produced.vram.get(..0x4000)
        || words.original.palette != words.produced.palette
    {
        for line in 1..=HEIGHT {
            let row = PlaneRow::new(native, line)?;
            compare_row(&row, words, cut)?;
        }
    }
    Ok(())
}

fn compare_row(row: &PlaneRow, words: &ComparedVideoWords, cut: u64) -> Result<(), Outcome> {
    for point in (0..WIDTH).filter_map(|column| row.point(column)) {
        let expected = affine_index(&words.original.vram, point)?;
        let actual = affine_index(&words.produced.vram, point)?;
        compare_colours(words, expected, actual, cut)?;
    }
    Ok(())
}

fn compare_colours(
    words: &ComparedVideoWords,
    expected: usize,
    actual: usize,
    cut: u64,
) -> Result<(), Outcome> {
    if rgb(&words.original.palette, expected)? == rgb(&words.produced.palette, actual)? {
        Ok(())
    } else {
        Err(background_difference(cut))
    }
}

pub(in crate::replay::played) struct PlaneRow {
    origin: [i32; 2],
    step: [i32; 2],
}

impl PlaneRow {
    pub(in crate::replay::played) fn new(view: &Registers, line: usize) -> Result<Self, Outcome> {
        let [scroll, ..] = view.scroll;
        let signed = |v: u16| i32::from((v << 6).cast_signed() >> 6);
        let [centre_x, centre_y] = view.mode7.centre.map(i32::from);
        let offsets = [
            signed(scroll.x).strict_sub(centre_x),
            signed(scroll.y).strict_sub(centre_y),
        ];
        Self::with_offsets(view, line, offsets)
    }

    pub(in crate::replay::played) fn with_offsets(
        view: &Registers,
        line: usize,
        [dx, dy]: [i32; 2],
    ) -> Result<Self, Outcome> {
        let [centre_x, centre_y] = view.mode7.centre.map(i32::from);
        let [a, b, c, d] = view.mode7.matrix.map(i32::from);
        let scanline = i32::try_from(line).map_err(|_| data_failure(None, "affine scanline"))?;
        let start = |across: i32, down: i32, centre: i32| {
            (across.strict_mul(dx) & !63)
                .strict_add(down.strict_mul(dy) & !63)
                .strict_add(down.strict_mul(scanline) & !63)
                .strict_add(centre << 8)
        };
        Ok(Self {
            origin: [start(a, b, centre_x), start(c, d, centre_y)],
            step: [a, c],
        })
    }

    #[cfg(test)]
    pub(in crate::replay::played) fn repeating_point(&self, column: u8) -> [usize; 2] {
        let [x, y] = self.origin;
        let [a, c] = self.step;
        let wrap = |start: i32, step: i32| {
            let at = start.strict_add(i32::from(column).strict_mul(step)) >> 8;
            usize::try_from(at.rem_euclid(1024)).expect("wrapped affine point")
        };
        [wrap(x, a), wrap(y, c)]
    }

    pub(in crate::replay::played) fn point(&self, column: usize) -> Option<[usize; 2]> {
        let offset = i32::try_from(column).ok()?;
        let coordinate = |start: i32, step: i32| {
            let at = start.strict_add(offset.strict_mul(step)) >> 8;
            usize::try_from(at).ok().filter(|&n| n < 1024)
        };
        let [x, y] = self.origin;
        let [a, c] = self.step;
        Some([coordinate(x, a)?, coordinate(y, c)?])
    }
}

pub(in crate::replay::played) struct AffineSample {
    pub(in crate::replay::played) cell: usize,
    pub(in crate::replay::played) index: u8,
}

impl AffineSample {
    pub(in crate::replay::played) fn fetch(
        page: &[u16],
        width: usize,
        [x, y]: [usize; 2],
    ) -> Option<Self> {
        const TILE_WORDS: usize = TILE_SIDE.strict_mul(TILE_SIDE);
        let cell = (y / TILE_SIDE).strict_mul(width).strict_add(x / TILE_SIDE);
        let [tile, _] = page.get(cell)?.to_le_bytes();
        let pixel = usize::from(tile)
            .strict_mul(TILE_WORDS)
            .strict_add((y % TILE_SIDE).strict_mul(TILE_SIDE))
            .strict_add(x % TILE_SIDE);
        let [_, index] = page.get(pixel)?.to_le_bytes();
        Some(Self { cell, index })
    }
}

pub(super) fn affine_index(page: &[u16], point: [usize; 2]) -> Result<usize, Outcome> {
    let bad = || data_failure(None, "departure plane drawing");
    let sample = AffineSample::fetch(page, 128, point).ok_or_else(bad)?;
    Ok(usize::from(sample.index))
}

fn compare_tiles(
    native: &Registers,
    issued: &Registers,
    words: &ComparedVideoWords,
    cut: u64,
) -> Result<(), Outcome> {
    if mosaic(native) == mosaic(issued)
        && native.tilemaps.first() == issued.tilemaps.first()
        && native.tile_bases.first() == issued.tile_bases.first()
        && words.original.vram == words.produced.vram
        && words.original.palette.get(..128) == words.produced.palette.get(..128)
    {
        Ok(())
    } else {
        compare_samples(native, issued, words, cut)
    }
}

fn compare_samples(
    native: &Registers,
    issued: &Registers,
    words: &ComparedVideoWords,
    cut: u64,
) -> Result<(), Outcome> {
    let expected_step = mosaic(native);
    let actual_step = mosaic(issued);
    let step = if expected_step == actual_step {
        expected_step.get()
    } else {
        1
    };
    let front = TiledLayer::from_screen(native, 0)?;
    let game = TiledLayer::from_screen(issued, 0)?;
    let samples = (1..=HEIGHT)
        .step_by(step)
        .flat_map(|y| (0..WIDTH).step_by(step).map(move |x| [x, y]));
    for [x, y] in samples {
        let point = |size| {
            [
                sample_origin(x, size),
                sample_origin(y.strict_sub(1), size).strict_add(1),
            ]
        };
        let expected = front
            .sample(point(expected_step), &words.original.vram)?
            .map(|sample| sample.slot)
            .unwrap_or_default();
        let actual = game
            .sample(point(actual_step), &words.produced.vram)?
            .map(|sample| sample.slot)
            .unwrap_or_default();
        compare_colours(words, expected, actual, cut)?;
    }
    Ok(())
}

pub(super) fn mosaic(view: &Registers) -> std::num::NonZeroUsize {
    use std::num::NonZeroUsize;
    let game::state::video::Mosaic(bits) = view.mosaic;
    if bits & 1 == 0 {
        NonZeroUsize::MIN
    } else {
        NonZeroUsize::MIN.saturating_add(usize::from(bits >> 4))
    }
}

pub(super) fn sample_origin(position: usize, size: std::num::NonZeroUsize) -> usize {
    position.strict_sub(position % size)
}
