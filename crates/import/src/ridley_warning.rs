use crate::art::{Depth, cell, sheet};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use actors::warning::text::{
    PositionedGlyph, WarningEnglishCell, WarningEnglishProgram, WarningStroke, WarningSubtitle,
    WarningTerminalRest,
};
use data::assets::art::{Cell, Colour, PaletteRow, TileRef};
use data::assets::ridley_warning::{
    Art, ForegroundArt, ForegroundPatch, Letter, Line, Place, SheetPatch,
};
use types::Pair;
use types::bounded::add_words;
use types::program::{Frames, Program, Step, clip};

const BANK: u8 = 0xa6;
const SPRITE_LIST: u16 = 0xc4cb;
const FOREGROUND_LIST: u16 = 0xc4fe;
const HEADING: u16 = 0xc15d;
const SUBTITLE_DELAY: u16 = 0xc0dd;
const SUBTITLE_LIST: u16 = 0xc3b8;
const GLOW: u16 = 0xc1df;
const GLOW_SETS: usize = 16;
const ENGLISH: u16 = 0xc450;
const TRANSFER_BYTES: u16 = 7;
const ENGLISH_TIMING: u16 = 1;
const ENGLISH_PLACE: u16 = 13;
const FOREGROUND_MAP: u16 = 0x5000;
const SPRITE_BASE: u16 = 0x6000;
const FOREGROUND_BASE: u16 = 0x6000;
const VRAM_WORDS: u16 = 0x8000;
const TILE_WORDS: u16 = 16;
const MAP_WIDTH: u16 = 32;

struct Transfers<T> {
    values: Vec<T>,
    offset: u16,
}

impl<T> Transfers<T> {
    fn with(mut self, value: T) -> Self {
        self.values.push(value);
        Self {
            offset: add_words(self.offset, TRANSFER_BYTES).value.get(),
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TransferShape {
    destination: u16,
    bytes: u16,
}

const SPRITES: [TransferShape; 7] = [
    TransferShape {
        destination: 0x7e00,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x7f00,
        bytes: 0x120,
    },
    TransferShape {
        destination: 0x7820,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x7920,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x7a20,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x7b20,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x7c20,
        bytes: 0x100,
    },
];
const FOREGROUND: [TransferShape; 8] = [
    TransferShape {
        destination: 0x1820,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x1920,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x1a20,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x1b20,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x1c20,
        bytes: 0x100,
    },
    TransferShape {
        destination: 0x0d00,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x0e00,
        bytes: 0x200,
    },
    TransferShape {
        destination: 0x0f00,
        bytes: 0x200,
    },
];
const SUBTITLE: [TransferShape; 4] = [
    TransferShape {
        destination: 0x528a,
        bytes: 24,
    },
    TransferShape {
        destination: 0x52aa,
        bytes: 24,
    },
    TransferShape {
        destination: 0x52ca,
        bytes: 22,
    },
    TransferShape {
        destination: 0x52ea,
        bytes: 22,
    },
];

struct EnglishLetters {
    letters: Vec<Letter>,
    cursor: u16,
}

impl EnglishLetters {
    fn read_row(
        mut self,
        read: Reader<'_>,
        EnglishRow { destination, count }: EnglishRow,
    ) -> Result<Self, Refused> {
        if read.word(RomAddress::new(BANK, self.cursor))? != ENGLISH_PLACE
            || read.word(RomAddress::new(BANK, add_words(self.cursor, 2).value.get()))?
                != destination
        {
            Err(read.refused(Why::Layout))
        } else {
            Ok(())
        }?;
        let start = add_words(self.cursor, 4).value.get();
        let letters = read.bytes(RomAddress::new(BANK, start), usize::from(count))?;
        for (index, &letter) in letters.iter().enumerate() {
            let column = u16::try_from(index).map_err(|_| read.refused(Why::Layout))?;
            let glyph = english_glyph(read, letter)?;
            self.letters.push(Letter {
                place: place(add_words(destination, column).value.get())
                    .ok_or_else(|| read.refused(Why::Layout))?,
                glyph,
            });
        }
        Ok(Self {
            cursor: add_words(start, count).value.get(),
            ..self
        })
    }
}

struct EnglishRow {
    destination: u16,
    count: u16,
}

const ENGLISH_ROWS: [EnglishRow; 3] = [
    EnglishRow {
        destination: 0x5105,
        count: 22,
    },
    EnglishRow {
        destination: 0x5145,
        count: 18,
    },
    EnglishRow {
        destination: 0x5185,
        count: 18,
    },
];

struct EnglishScript {
    letters: Vec<Letter>,
    rest: u16,
}

struct SheetWindow {
    base: u16,
    capacity: u16,
}

const SPRITE_TILES: SheetWindow = SheetWindow {
    base: SPRITE_BASE,
    capacity: 512,
};
const FOREGROUND_TILES: SheetWindow = SheetWindow {
    base: FOREGROUND_BASE,
    capacity: 1024,
};

pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres warning sprite transfers");
    let sprites = sprites(read)?;
    let transfer_reader = read.record("Ceres warning foreground transfers");
    let foreground = foreground(transfer_reader)?;
    check_shared(transfer_reader, &sprites, &foreground)?;
    let heading_reader = transfer_reader.record("Ceres warning heading");
    let heading = heading(heading_reader)?;
    let subtitle_reader = heading_reader.record("Ceres warning subtitle");
    let subtitle = subtitle(subtitle_reader)?;
    let english_reader = subtitle_reader.record("Ceres warning English text");
    let EnglishScript { letters, rest } = english(english_reader)?;
    let cells: Vec<Cell> = heading
        .cells
        .iter()
        .copied()
        .chain(subtitle.iter().flat_map(|row| row.cells.iter().copied()))
        .chain(letters.iter().filter_map(|slot| slot.glyph))
        .collect();
    check_lettering(
        subtitle_reader.record("Ceres warning lettering"),
        &cells,
        &sprites,
        &foreground,
    )?;
    let translated = translated(subtitle_reader, &subtitle)?;
    let english = program(english_reader, letters, rest)?;
    let glow = glow(subtitle_reader.record("Ceres warning glow"))?;
    Ok(Art {
        sprites,
        foreground,
        heading,
        subtitle: translated,
        english,
        glow,
    })
}

fn sprites(read: Reader<'_>) -> Result<[SheetPatch; 7], Refused> {
    transfer_list(read, SPRITE_LIST, SPRITES, sprite_patch)
}

fn sprite_patch(read: Reader<'_>, dest: u16, bytes: &[u8]) -> Result<SheetPatch, Refused> {
    patch(read, dest, bytes, SPRITE_TILES)
}

fn foreground(read: Reader<'_>) -> Result<[ForegroundPatch; 8], Refused> {
    transfer_list(read, FOREGROUND_LIST, FOREGROUND, foreground_patch)
}

fn subtitle(read: Reader<'_>) -> Result<[Line; 4], Refused> {
    transfer_list(read, SUBTITLE_LIST, SUBTITLE, subtitle_caption)
}

fn subtitle_caption(read: Reader<'_>, dest: u16, bytes: &[u8]) -> Result<Line, Refused> {
    caption(read, dest, bytes, PaletteRow(7))
}

fn translated(read: Reader<'_>, subtitle: &[Line]) -> Result<WarningSubtitle, Refused> {
    let delay = read.operand(RomAddress::new(BANK, SUBTITLE_DELAY), 0xa9)?;
    let duration = Frames::new(delay).ok_or_else(|| read.refused(Why::Range))?;
    Ok(WarningSubtitle::new(duration, captions(read, subtitle)?))
}

fn check_shared(
    read: Reader<'_>,
    sprites: &[SheetPatch],
    foreground: &[ForegroundPatch],
) -> Result<(), Refused> {
    if sprites
        .iter()
        .skip(2)
        .map(|sprite| &sprite.tiles)
        .zip(foreground.iter().map(|front| &front.patch.tiles))
        .all(|(sprite, front)| sprite == front)
    {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn heading(read: Reader<'_>) -> Result<Line, Refused> {
    let shape = TransferShape {
        destination: 0x50cb,
        bytes: 18,
    };
    caption(
        read,
        shape.destination,
        transfer_bytes(read, HEADING, shape)?,
        PaletteRow(6),
    )
}

fn glow(read: Reader<'_>) -> Result<[[Colour; 3]; GLOW_SETS], Refused> {
    read.records::<6>(RomAddress::new(BANK, GLOW), GLOW_SETS)?
        .iter()
        .map(|words| crate::art::colours(words).ok_or_else(|| read.refused(Why::Range)))
        .collect::<Result<Vec<[Colour; 3]>, Refused>>()?
        .try_into()
        .map_err(|_| read.refused(Why::Layout))
}

fn check_lettering(
    read: Reader<'_>,
    cells: &[Cell],
    sprites: &[SheetPatch],
    foreground: &[ForegroundPatch],
) -> Result<(), Refused> {
    let batches: Vec<&SheetPatch> = sprites
        .iter()
        .chain(foreground.iter().map(|batch| &batch.patch))
        .collect();
    if cells.iter().all(|&cell| is_loaded(&batches, cell)) {
        Ok(())
    } else {
        Err(read.refused(Why::Unknown))
    }
}

fn is_loaded(batches: &[&SheetPatch], cell: Cell) -> bool {
    batches.iter().any(|batch| has_tile(batch, cell))
}

fn has_tile(batch: &SheetPatch, cell: Cell) -> bool {
    matches!(
        cell.tile.0.checked_sub(batch.first.0),
        Some(offset) if usize::from(offset) < batch.tiles.0.len()
    )
}

fn captions(read: Reader<'_>, subtitle: &[Line]) -> Result<Vec<PositionedGlyph>, Refused> {
    subtitle
        .iter()
        .flat_map(|line| line_glyphs(read, line))
        .collect()
}

fn line_glyphs(read: Reader<'_>, line: &Line) -> Vec<Result<PositionedGlyph, Refused>> {
    line.cells
        .iter()
        .enumerate()
        .map(|(offset, &glyph)| caption_glyph(read, line.first, offset, glyph))
        .collect()
}

fn caption_glyph(
    read: Reader<'_>,
    first: Place,
    offset: usize,
    glyph: Cell,
) -> Result<PositionedGlyph, Refused> {
    let start = position(first);
    let step = u16::try_from(offset).map_err(|_| read.refused(Why::Range))?;
    Ok(PositionedGlyph {
        cell: Pair {
            x: start.x.saturating_add(step),
            y: start.y,
        },
        glyph: glyph.look().ok_or_else(|| read.refused(Why::Range))?,
    })
}

fn transfer_list<T, const N: usize>(
    read: Reader<'_>,
    first: u16,
    shape: [TransferShape; N],
    convert: impl Fn(Reader<'_>, u16, &[u8]) -> Result<T, Refused>,
) -> Result<[T; N], Refused> {
    let Transfers { values, offset } = shape.into_iter().try_fold(
        Transfers {
            values: Vec::with_capacity(N),
            offset: first,
        },
        |transfers, expected| {
            transfer_bytes(read, transfers.offset, expected)
                .and_then(|bytes| convert(read, expected.destination, bytes))
                .map(|value| transfers.with(value))
        },
    )?;
    if read.word(RomAddress::new(BANK, offset))? != 0 {
        Err(read.refused(Why::Layout))
    } else {
        values.try_into().map_err(|_| read.refused(Why::Layout))
    }
}

fn transfer_bytes(read: Reader<'_>, offset: u16, shape: TransferShape) -> Result<&[u8], Refused> {
    let [
        size_lo,
        size_hi,
        source_lo,
        source_hi,
        page,
        dest_lo,
        dest_hi,
    ] = read.array(RomAddress::new(BANK, offset))?;
    let size = u16::from_le_bytes([size_lo, size_hi]);
    let dest = u16::from_le_bytes([dest_lo, dest_hi]);
    if (TransferShape {
        destination: dest,
        bytes: size,
    }) == shape
    {
        let source = RomAddress::new(page, u16::from_le_bytes([source_lo, source_hi]));
        read.bytes(source, usize::from(size))
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn foreground_patch(read: Reader<'_>, dest: u16, bytes: &[u8]) -> Result<ForegroundPatch, Refused> {
    let art = if dest < 0x1000 {
        ForegroundArt::Doors
    } else {
        ForegroundArt::Lettering
    };
    Ok(ForegroundPatch {
        art,
        patch: patch(read, dest, bytes, FOREGROUND_TILES)?,
    })
}

fn patch(
    read: Reader<'_>,
    dest: u16,
    bytes: &[u8],
    SheetWindow { base, capacity }: SheetWindow,
) -> Result<SheetPatch, Refused> {
    let words = dest.wrapping_sub(base) & VRAM_WORDS.wrapping_sub(1);
    if words.is_multiple_of(TILE_WORDS) {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    let first = words / TILE_WORDS;
    let tiles = sheet(bytes, Depth::Four).ok_or_else(|| read.refused(Why::Layout))?;
    if tiles.as_slice().len() > usize::from(capacity.saturating_sub(first)) {
        Err(read.refused(Why::Layout))
    } else {
        Ok(SheetPatch {
            first: TileRef(first),
            tiles,
        })
    }
}

fn place(dest: u16) -> Option<Place> {
    let offset = dest.checked_sub(FOREGROUND_MAP)?;
    if offset >= MAP_WIDTH * MAP_WIDTH {
        None
    } else {
        let [column, _] = (offset % MAP_WIDTH).to_le_bytes();
        let [row, _] = (offset / MAP_WIDTH).to_le_bytes();
        Some(Place { column, row })
    }
}

fn is_front_in(cell: Cell, palette: PaletteRow) -> bool {
    cell.priority == data::assets::art::BackgroundPriority::Front && cell.palette == palette
}

fn caption(
    read: Reader<'_>,
    dest: u16,
    bytes: &[u8],
    palette: PaletteRow,
) -> Result<Line, Refused> {
    let first = place(dest).ok_or_else(|| read.refused(Why::Layout))?;
    let words = crate::reader::complete_records(bytes).ok_or_else(|| read.refused(Why::Layout))?;
    if words.len() > usize::from(MAP_WIDTH.saturating_sub(u16::from(first.column))) {
        Err(read.refused(Why::Layout))
    } else {
        let cells: Vec<Cell> = words
            .iter()
            .map(|&word| cell(u16::from_le_bytes(word)))
            .collect();
        if cells.iter().all(|&cell| is_front_in(cell, palette)) {
            Ok(Line { first, cells })
        } else {
            Err(read.refused(Why::Layout))
        }
    }
}

fn english(read: Reader<'_>) -> Result<EnglishScript, Refused> {
    let rest = read.word(RomAddress::new(BANK, add_words(ENGLISH, 2).value.get()))?;
    if read.word(RomAddress::new(BANK, ENGLISH))? != ENGLISH_TIMING || rest != 2 {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let EnglishLetters {
        letters: slots,
        cursor,
    } = ENGLISH_ROWS.into_iter().try_fold(
        EnglishLetters {
            letters: Vec::new(),
            cursor: add_words(ENGLISH, 4).value.get(),
        },
        |letters, row| letters.read_row(read, row),
    )?;
    if read.word(RomAddress::new(BANK, cursor))? == 0 {
        Ok(EnglishScript {
            letters: slots,
            rest,
        })
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn position(place: Place) -> Pair<u16> {
    Pair {
        x: u16::from(place.column),
        y: u16::from(place.row),
    }
}

fn program(
    read: Reader<'_>,
    letters: Vec<Letter>,
    rest: u16,
) -> Result<WarningEnglishProgram, Refused> {
    let bad = || read.refused(Why::Range);
    let terminal_rest = WarningTerminalRest::new(rest).ok_or_else(bad)?;
    let pace = Frames::new(rest.checked_add(1).ok_or_else(bad)?).ok_or_else(bad)?;
    let mut cells = EnglishCells {
        strokes: [WarningStroke::Silent, WarningStroke::Offered]
            .into_iter()
            .cycle(),
        hold: Frames::ONE,
        pace,
    };
    let steps = letters
        .into_iter()
        .map(|letter| cells.cell(read, letter))
        .chain([Ok(Step::End)])
        .collect::<Result<Vec<Step<clip::Clip<WarningEnglishCell>>>, Refused>>()?;
    Ok(WarningEnglishProgram {
        cells: Program(steps),
        terminal_rest,
    })
}

struct EnglishCells {
    strokes: std::iter::Cycle<std::array::IntoIter<WarningStroke, 2>>,
    hold: Frames,
    pace: Frames,
}

impl EnglishCells {
    fn cell(
        &mut self,
        read: Reader<'_>,
        letter: Letter,
    ) -> Result<Step<clip::Clip<WarningEnglishCell>>, Refused> {
        let bad = || read.refused(Why::Range);
        let cell = position(letter.place);
        let show = match letter.glyph {
            Some(tile) => {
                let glyph = PositionedGlyph {
                    cell,
                    glyph: tile.look().ok_or_else(bad)?,
                };
                let stroke = self.strokes.next().ok_or_else(bad)?;
                WarningEnglishCell::Letter { glyph, stroke }
            }
            None => WarningEnglishCell::Blank(cell),
        };
        let step = clip::show(show, self.hold);
        self.hold = self.pace;
        Ok(step)
    }
}

fn english_glyph(read: Reader<'_>, letter: u8) -> Result<Option<Cell>, Refused> {
    match letter {
        b' ' => Ok(None),
        b'A'..=b'Z' => Ok(Some(cell(
            0x3582u16.wrapping_add(u16::from(letter.wrapping_sub(b'A'))),
        ))),
        _ => Err(read.refused(Why::Layout)),
    }
}

#[cfg(test)]
mod tests;
