use super::super::background::{HEIGHT, TiledLayer, WIDTH};
use crate::replay::{data_failure, result::Outcome, sprites};
use game::state::video::{Layer, OAM_SPRITES, Registers};
use oracle_record::FrameRecord;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::replay::played) enum Sample {
    #[default]
    Unused,
    Fetched,
}

type Shown = [Sample; render::PALETTE_SLOTS];

const HUD_LINES: usize = 31;

pub(in crate::replay::played) fn shown(record: &FrameRecord) -> Result<Shown, Outcome> {
    let display = crate::ppu::registers(&record.ppu);
    if super::super::cinematic::lit(&display) {
        lit(record, &display).map(Samples::into_shown)
    } else {
        Ok(std::array::repeat(Sample::Unused))
    }
}

fn lit(record: &FrameRecord, display: &Registers) -> Result<Samples, Outcome> {
    let mut seen = Samples::backdrop();
    let rows = match record.wram.get(0x07ec) {
        Some(mode) if mode & 7 == 7 => HUD_LINES,
        _ => HEIGHT,
    };
    for band in background_bands(rows) {
        if display.main_screen.contains(band.layer)
            || (band.layer == Layer::Bg3 && display.sub_screen.contains(band.layer))
        {
            background(record, display, band, &mut seen)?;
        }
    }
    if display.main_screen.contains(Layer::Objects) {
        let picture = sprites::SpritePicture::published(&record.oam, display)?;
        for tile in picture.tiles(0..OAM_SPRITES) {
            object(record, &tile, &mut seen)?;
        }
    }
    Ok(seen)
}

struct Samples {
    shown: Shown,
}

impl Samples {
    fn backdrop() -> Self {
        let mut samples = Self {
            shown: std::array::repeat(Sample::Unused),
        };
        samples.fetch(0);
        samples
    }

    fn fetch(&mut self, slot: usize) {
        if let Some(fetched) = self.shown.get_mut(slot..=slot) {
            fetched.fill(Sample::Fetched);
        }
    }

    const fn into_shown(self) -> Shown {
        self.shown
    }
}

fn object(
    record: &FrameRecord,
    tile: &sprites::SpriteTile,
    seen: &mut Samples,
) -> Result<(), Outcome> {
    let art = sprites::read_tile(&record.vram, tile.address)?;
    let start = tile.palette_start();
    for index in tile.pixels(&art).filter(|&index| index != 0) {
        seen.fetch(start.strict_add(usize::from(index)));
    }
    Ok(())
}

struct BackgroundBand {
    index: usize,
    layer: Layer,
    rows: usize,
}

const fn background_bands(rows: usize) -> [BackgroundBand; 3] {
    [
        BackgroundBand {
            index: 0,
            layer: Layer::Bg1,
            rows,
        },
        BackgroundBand {
            index: 1,
            layer: Layer::Bg2,
            rows,
        },
        BackgroundBand {
            index: 2,
            layer: Layer::Bg3,
            rows: HUD_LINES,
        },
    ]
}

fn background(
    record: &FrameRecord,
    display: &Registers,
    BackgroundBand { index, rows, .. }: BackgroundBand,
    seen: &mut Samples,
) -> Result<(), Outcome> {
    let plane = TiledLayer::from_screen(display, index)?;
    let coords = (1..=rows).flat_map(|line| (0..WIDTH).map(move |column| [column, line]));
    for point in coords {
        if let Some(sample) = plane.sample(point, &record.vram)? {
            let slot = Some(sample.slot)
                .filter(|&slot| slot < render::PALETTE_SLOTS)
                .ok_or_else(|| data_failure(Some(record.index), "room colour"))?;
            seen.fetch(slot);
        }
    }
    Ok(())
}

pub(in crate::replay::played) fn rgb(
    shown: &[Sample],
    colours: impl IntoIterator<Item = u16>,
) -> impl Iterator<Item = u16> {
    colours
        .into_iter()
        .zip(shown.iter().copied())
        .filter(|&(_, sample)| sample == Sample::Fetched)
        .map(|(colour, _)| colour & 0x7fff)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn held_room_colours_compare_light_from_fetched_slots() -> Result<(), Outcome> {
    use super::super::{open_rows, read_lock, tests::sources};
    use game::state::video::CgramWord;

    let sources = sources();
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, "chain-any-0006-E0B5")?;
    for cut in [1618, 1690] {
        let record = rows.record(cut)?;
        let recorded: &[u16; render::PALETTE_SLOTS] = record
            .cgram
            .as_ref()
            .try_into()
            .expect("a recorded palette holds every slot");
        let original = recorded.map(CgramWord);
        let check = |published: &[CgramWord; render::PALETTE_SLOTS]| {
            super::compare_publication(&record, published, cut)
        };
        check(&original)?;
        let seen = shown(&record)?;
        let (spare, _) = seen
            .iter()
            .enumerate()
            .find(|&(slot, &sample)| sample == Sample::Unused && slot > 128 && slot % 16 != 0)
            .unwrap();
        let spare_changed = flipped(&original, spare, 1);
        check(&spare_changed)?;
        let Some((slot, _)) = seen
            .iter()
            .enumerate()
            .skip(1)
            .find(|&(_, &sample)| sample == Sample::Fetched)
        else {
            assert_eq!(cut, 1690);
            continue;
        };
        let unlit = flipped(&spare_changed, slot, 0x8000);
        check(&unlit)?;
        let recoloured = flipped(&unlit, slot, 1);
        assert_eq!(
            check(&recoloured),
            Err(Outcome::Difference {
                cut,
                field: "doors.colours.published".into()
            })
        );
    }
    Ok(())
}

#[cfg(test)]
fn flipped(
    words: &[game::state::video::CgramWord; render::PALETTE_SLOTS],
    slot: usize,
    bits: u16,
) -> [game::state::video::CgramWord; render::PALETTE_SLOTS] {
    use game::state::video::CgramWord;
    let flipped: Vec<CgramWord> = words
        .iter()
        .enumerate()
        .map(|(at, &CgramWord(word))| CgramWord(word ^ if at == slot { bits } else { 0 }))
        .collect();
    flipped
        .as_slice()
        .try_into()
        .expect("a palette keeps every slot")
}
