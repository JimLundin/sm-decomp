//! The importer of the intro's scenes: the only code that knows where the original keeps the
//! pages, Samus's eyes, the baby, the caret and the last scene's colours.
//!
//! Each picture script is read from the original's instruction list for it, which the importer
//! turns into steps: a list holding an instruction the intro doesn't use is refused rather than
//! read. Apart from the scene, `list_places` gives where each step's list stands in the original
//! once the step has begun, which only the verifier reads.

use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::intro::{
    BACKED_CELLS, Cue, DissolveSets, GridSize, Palette, Picture, Scene, Shows, Step, StepAt,
    TextPlace,
};

/// The banks of the sprite objects (the baby, the caret) and of the text objects (the pages,
/// the eyes), each holding its objects' lists and drawings.
const SPRITES: u8 = 0x8b;
const TEXT: u8 = 0x8c;

/// The objects whose headers name their lists, `LIST_AT` bytes in.
const PAGE_ONE: u16 = 0xcf3f;
const PAGE_TWO: u16 = 0xcf45;
const PAGE_THREE: u16 = 0xcf4b;
const PAGE_FOUR: u16 = 0xcf51;
const PAGE_FIVE: u16 = 0xcf57;
const PAGE_SIX: u16 = 0xcf5d;
const EYES: u16 = 0xcf63;
const BABY: u16 = 0xce67;
const DELIVERY: u16 = 0xce61;
const CARET: u16 = 0xce6d;
const LIST_AT: usize = 4;
/// The lists the scene switches to: the eyes' from page 6, the caret's while a page waits.
const EYES_STARING: u16 = 0xd613;
const CARET_BLINKING: u16 = 0xcc03;

/// The scene's colours at their full, and the caret's, with the index of its first.
const FULL_COLOURS: u16 = 0xe3e9;
const CARET_COLOURS: u16 = 0xe5a9;
const CARET_COLOUR_COUNT: usize = 7;
const FIRST_CARET_COLOUR: u8 = 0xe0;
/// The caret's home, px.
const CARET_HOME: [u16; 2] = [8, 0x18];

/// The dissolves' colours by index range: to the scene, the text's colours dim and the
/// picture's brighten; to the text the other way, with BG palette 1's first four left lit.
const TEXT_COLOURS: [core::ops::Range<u8>; 3] = [0..16, 48..64, 233..239];
const TEXT_AND_FRAME: [core::ops::Range<u8>; 3] = [0..20, 48..64, 233..239];
const FIGHT_COLOURS: [core::ops::RangeInclusive<u8>; 4] =
    [20..=22, 112..=127, 192..=223, 240..=255];
const PICTURE_COLOURS: [core::ops::Range<u8>; 2] = [32..48, 224..233];

/// The most steps a script may have before its list counts as unended.
const MAX_STEPS: usize = 256;
/// An instruction's mark: its word has the top bit set.
const INSTRUCTION: u16 = 0x8000;

/// The text objects' instructions.
const PAGE_ONE_BEGINS: u16 = 0xae43;
const PAGE_ONE_ENDS: u16 = 0xae5b;
const PAGE_TWO_BEGINS: u16 = 0xae79;
const PAGE_TWO_ENDS: u16 = 0xae91;
const PAGE_THREE_BEGINS: u16 = 0xb074;
const PAGE_THREE_ENDS: u16 = 0xb08c;
const PAGE_FOUR_BEGINS: u16 = 0xb0b3;
const PAGE_FOUR_ENDS: u16 = 0xb0cb;
const JAPANESE_PAGE_FIVE: u16 = 0xb19b;
const JAPANESE_PAGE_SIX: u16 = 0xb228;
const CARET_TO_BLINK: u16 = 0xadd4;
const WAIT_FOR_PRESS: u16 = 0xb1b3;
const FINISH: u16 = 0xb240;
const DELETE: u16 = 0x9698;
const TEXT_GO_TO: u16 = 0x971e;
/// A text step's drawings: nothing, a letter, or a block of tiles (the eyes).
const DRAW_NOTHING: u16 = 0x8849;
const DRAW_LETTER: u16 = 0x884d;
const DRAW_BLOCK: u16 = 0x88fd;
const EYES_DRAWINGS: [(u16, Picture); 4] = [
    (0xd781, Picture::EyesOpen),
    (0xd791, Picture::EyesHalfOpen),
    (0xd7a1, Picture::EyesClosed),
    (0xd7b1, Picture::EyesStaring),
];

/// The sprite objects' instructions.
const SET_COUNT: u16 = 0x94d6;
const COUNT_DOWN_AND_GO_TO: u16 = 0x94c3;
const START_PAGE_FOUR: u16 = 0xb346;
const START_PAGE_FIVE: u16 = 0xb34e;
const SPRITE_GO_TO: u16 = 0x94bc;
/// A sprite step's pictures; a step drawing none shows nothing.
const NO_SPRITE: u16 = 0;
const SPRITE_PICTURES: [(u16, Picture); 7] = [
    (0x8cf3, Picture::DeliveryFirst),
    (0x8d13, Picture::DeliverySecond),
    (0x8d33, Picture::DeliveryThird),
    (0x8d53, Picture::BabyFirst),
    (0x8d5a, Picture::BabySecond),
    (0x8d61, Picture::BabyThird),
    (0x8d68, Picture::Caret),
];

/// The letters' font: tile `FONT_FIRST + n` is the `n`th of `FONT`, and `SPACE_TILE` a space.
const FONT_FIRST: u16 = 0x2000;
const FONT: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,.':";
const EXCLAMATION_TILE: u16 = 0x202a;
const SPACE_TILE: u16 = 0x002f;

/// Where a script's list stands in the original: at its start, and after each step that shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPlaces {
    start: u16,
    after: Vec<(u16, usize)>,
}

impl ListPlaces {
    /// The step a list standing at `pointer` is at, if it is one of this script's.
    #[must_use]
    pub fn step_at(&self, pointer: u16) -> Option<StepAt> {
        if pointer == self.start {
            return Some(StepAt::Start);
        }
        self.after
            .iter()
            .find(|(after, _)| *after == pointer)
            .map(|&(_, step)| StepAt::Step(step))
    }
}

/// Where each of the scene's scripts' lists stands in the original.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// The scripts for pages 1, 2, 5 and 6.
    pub pages: [ListPlaces; 6],
    /// The eyes' blinking and staring.
    pub eyes: [ListPlaces; 2],
    /// The baby's.
    pub baby: ListPlaces,
    /// The delivery baby.
    pub delivery: ListPlaces,
    /// The caret's steady and blinking.
    pub caret: [ListPlaces; 2],
}

/// The scene's scripts in import order: pages 1, 2, 5 and 6, blinking and staring eyes,
/// the baby, and the steady and blinking caret.
fn lists(rom: Lorom<'_>) -> Result<[(Vec<Step>, ListPlaces); 12], Refused> {
    let read = Reader::new(rom, "intro");
    let object = |name, bank, object, list| {
        let read = read.record(name);
        let header = read.advance(Place::new(SPRITES, object), LIST_AT)?;
        let start = Place::new(bank, read.word(header)?);
        script(read, start, list)
    };
    Ok([
        object("intro page one", TEXT, PAGE_ONE, List::Text)?,
        object("intro page two", TEXT, PAGE_TWO, List::Text)?,
        object("intro page three", TEXT, PAGE_THREE, List::Text)?,
        object("intro page four", TEXT, PAGE_FOUR, List::Text)?,
        object("intro page five", TEXT, PAGE_FIVE, List::Text)?,
        object("intro page six", TEXT, PAGE_SIX, List::Text)?,
        object("intro eyes blinking", TEXT, EYES, List::Text)?,
        script(
            read.record("intro eyes staring"),
            Place::new(TEXT, EYES_STARING),
            List::Text,
        )?,
        object("intro baby", SPRITES, BABY, List::Sprite)?,
        object("intro delivery", SPRITES, DELIVERY, List::Sprite)?,
        object("intro caret steady", SPRITES, CARET, List::Sprite)?,
        script(
            read.record("intro caret blinking"),
            Place::new(SPRITES, CARET_BLINKING),
            List::Sprite,
        )?,
    ])
}

/// Where the scene's scripts' lists stand in the original, for the verifier to read a record's
/// script steps by.
///
/// # Errors
/// As [`import`]'s, for the lists.
pub fn list_places(rom: Lorom<'_>) -> Result<Places, Refused> {
    let [
        page_one,
        page_two,
        page_three,
        page_four,
        page_five,
        page_six,
        blinking,
        staring,
        baby,
        delivery,
        steady,
        caret_blinking,
    ] = lists(rom)?.map(|(_, places)| places);
    Ok(Places {
        pages: [
            page_one, page_two, page_three, page_four, page_five, page_six,
        ],
        eyes: [blinking, staring],
        baby,
        delivery,
        caret: [steady, caret_blinking],
    })
}

/// The intro's scenes, with the pages in English.
///
/// # Errors
/// A list, drawing or colour outside the image, an instruction or a drawing the intro doesn't
/// use, a list that loops forward or runs on, and a colour over 15 bits.
pub fn import(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let [
        page_one,
        page_two,
        page_three,
        page_four,
        page_five,
        page_six,
        eyes_blinking,
        eyes_staring,
        baby,
        delivery,
        caret_steady,
        caret_blinking,
    ] = lists(rom)?.map(|(steps, _)| steps);
    let read = Reader::new(rom, "intro full palette");
    let full = Palette(read.colours(Place::new(TEXT, FULL_COLOURS))?);
    let caret_colours = (FIRST_CARET_COLOUR..)
        .zip(
            read.record("intro caret colours")
                .colours::<CARET_COLOUR_COUNT>(Place::new(TEXT, CARET_COLOURS))?,
        )
        .collect();
    let indices = |ranges: &[core::ops::Range<u8>]| -> Vec<u8> {
        ranges.iter().flat_map(Clone::clone).collect()
    };
    let fight: Vec<_> = FIGHT_COLOURS.iter().flat_map(Clone::clone).collect();
    let scene = Scene {
        page_one,
        page_two,
        page_three,
        page_four,
        page_five,
        page_six,
        eyes_blinking,
        eyes_staring,
        baby,
        delivery,
        caret_steady,
        caret_blinking,
        full,
        into_fight: DissolveSets {
            dims: indices(&TEXT_AND_FRAME),
            brightens: fight.clone(),
        },
        out_of_fight: DissolveSets {
            dims: fight,
            brightens: indices(&TEXT_COLOURS),
        },
        to_scene: DissolveSets {
            dims: indices(&TEXT_AND_FRAME),
            brightens: indices(&PICTURE_COLOURS),
        },
        to_text: DissolveSets {
            dims: indices(&PICTURE_COLOURS),
            brightens: indices(&TEXT_COLOURS),
        },
        text: indices(&TEXT_COLOURS),
        caret_colours,
        caret_home: CARET_HOME,
    };
    Ok(scene)
}

/// Read the collision content of the two playable rooms: each grid's size and its loaded cells.
///
/// The fight's grid keeps the 16 by 16 shape the opening set, and loads 14 rows; the discovery
/// sets 32 by 16 and loads 12 rows.
///
/// # Errors
/// The room words must be present in the cartridge, and each load must have the shape
/// `room` checks.
pub fn room_cells(rom: Lorom<'_>) -> Result<data::assets::intro::RoomCells, Refused> {
    let load = |record, offset, columns: u16, rows: u16, loaded_rows: u16| {
        let read = Reader::new(rom, record);
        let count = usize::from(columns).saturating_mul(usize::from(loaded_rows));
        let cells = (0..count)
            .map(|index| {
                read.word(read.advance(Place::new(TEXT, offset), index.saturating_mul(2))?)
                    .map(|word| data::level::Block::new(word, 0))
            })
            .collect::<Result<Vec<_>, _>>()?;
        room(record, GridSize { columns, rows }, cells)
    };
    Ok(data::assets::intro::RoomCells {
        fight: load("intro fight room", 0xbec3, 16, 16, 14)?,
        discovery: load("intro discovery room", 0xc083, 32, 16, 12)?,
    })
}

/// A room's content, if its loaded cells fit its grid.
///
/// They must be whole rows of the grid's width, no more rows than its height and no more cells
/// than the backed cells.
fn room(
    record: &str,
    size: GridSize,
    cells: Vec<data::level::Block>,
) -> Result<data::assets::intro::IntroRoom, Refused> {
    let columns = usize::from(size.columns);
    let whole_rows = columns != 0 && cells.len().is_multiple_of(columns);
    let within_grid = cells.len() <= columns.saturating_mul(usize::from(size.rows));
    if !whole_rows || !within_grid || cells.len() > BACKED_CELLS {
        return Err(Refused::new(record, Why::Layout));
    }
    Ok(data::assets::intro::IntroRoom { size, cells })
}

/// The two kinds of list: a text object's, whose steps carry a place and a drawing, and a sprite
/// object's, whose steps carry a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Text,
    Sprite,
}

/// A list's steps from `start` to its end or its last go to, and where it stands after each
/// step that shows.
fn script(read: Reader<'_>, start: Place, list: List) -> Result<(Vec<Step>, ListPlaces), Refused> {
    let mut steps = Vec::new();
    let mut addresses = Vec::new();
    let mut after = Vec::new();
    let mut count: Option<(u16, u16)> = None;
    let mut here = start;
    let index_of = |addresses: &[u16], target: u16| -> Result<usize, Refused> {
        addresses
            .iter()
            .position(|&address| address == target)
            .ok_or_else(|| read.refused(Why::Layout))
    };
    while steps.len() < MAX_STEPS {
        let first = read.word(here)?;
        let (step, length) = if first & INSTRUCTION == 0 {
            let length = match list {
                List::Text => 6,
                List::Sprite => 4,
            };
            let shows = match list {
                List::Text => text_drawing(read, here)?,
                List::Sprite => sprite_picture(read, here)?,
            };
            let step = Step::Show { shows, hold: first };
            after.push((read.advance(here, length)?.offset, steps.len()));
            (Some(step), length)
        } else {
            match (list, first) {
                // Page 1's first instruction turns the click off, which placing a page does.
                (
                    List::Text,
                    PAGE_ONE_BEGINS | PAGE_TWO_BEGINS | PAGE_THREE_BEGINS | PAGE_FOUR_BEGINS
                    | JAPANESE_PAGE_FIVE | JAPANESE_PAGE_SIX,
                ) => (None, 2),
                (List::Text, PAGE_THREE_ENDS) => (Some(Step::Cue(Cue::WaitForDelivery)), 2),
                (List::Text, PAGE_FOUR_ENDS) => (Some(Step::Cue(Cue::WaitForExamination)), 2),
                (List::Text, PAGE_TWO_ENDS) => (Some(Step::Cue(Cue::WaitForDiscovery)), 2),
                (List::Text, PAGE_ONE_ENDS) => (Some(Step::Cue(Cue::WaitForPressThenFight)), 2),
                (List::Text, CARET_TO_BLINK) => (Some(Step::Cue(Cue::CaretBlinks)), 2),
                (List::Text, WAIT_FOR_PRESS) => (Some(Step::Cue(Cue::WaitForPress)), 2),
                (List::Text, FINISH) => (Some(Step::Cue(Cue::Finish)), 2),
                (List::Text, DELETE) => (Some(Step::End), 2),
                (List::Text, TEXT_GO_TO) | (List::Sprite, SPRITE_GO_TO) => {
                    let to = index_of(&addresses, read.word(read.advance(here, 2)?)?)?;
                    (Some(Step::Back(to)), 4)
                }
                (List::Sprite, SET_COUNT) => {
                    count = Some((here.offset, read.word(read.advance(here, 2)?)?));
                    (None, 4)
                }
                (List::Sprite, COUNT_DOWN_AND_GO_TO) => {
                    let target = read.word(read.advance(here, 2)?)?;
                    // The count must be set ahead of the stretch it counts, once.
                    let times = match count {
                        Some((set_at, times)) if set_at < target => times,
                        _ => return Err(read.refused(Why::Layout)),
                    };
                    let from = index_of(&addresses, target)?;
                    (Some(Step::Repeat { from, times }), 4)
                }
                (List::Sprite, START_PAGE_FOUR) => (Some(Step::Cue(Cue::PageFour)), 2),
                (List::Sprite, START_PAGE_FIVE) => (Some(Step::Cue(Cue::PageFive)), 2),
                _ => return Err(read.refused(Why::Unknown)),
            }
        };
        let ends = matches!(step, Some(Step::End | Step::Back(_)));
        if let Some(step) = step {
            addresses.push(here.offset);
            steps.push(step);
        }
        if ends {
            let places = ListPlaces {
                start: start.offset,
                after,
            };
            return Ok((steps, places));
        }
        here = read.advance(here, length)?;
    }
    Err(read.refused(Why::Layout))
}

/// What a text step at `step` shows: nothing, a letter at the step's place, or the eyes.
fn text_drawing(read: Reader<'_>, step: Place) -> Result<Shows, Refused> {
    let [column, row] = read.word(read.advance(step, 2)?)?.to_le_bytes();
    let drawing = Place::new(TEXT, read.word(read.advance(step, 4)?)?);
    match read.word(drawing)? {
        DRAW_NOTHING => Ok(Shows::Nothing),
        DRAW_LETTER => Ok(Shows::Letter {
            glyph: glyph(read.word(read.advance(drawing, 4)?)?)
                .ok_or_else(|| read.refused(Why::Unknown))?,
            at: TextPlace {
                column: column.into(),
                row: row.into(),
            },
        }),
        DRAW_BLOCK => EYES_DRAWINGS
            .iter()
            .find(|(of, _)| *of == drawing.offset)
            .map(|&(_, picture)| Shows::Picture(picture))
            .ok_or_else(|| read.refused(Why::Unknown)),
        _ => Err(read.refused(Why::Unknown)),
    }
}

/// What a sprite step at `step` shows: nothing, or one of the scene's sprite pictures.
fn sprite_picture(read: Reader<'_>, step: Place) -> Result<Shows, Refused> {
    let picture = read.word(read.advance(step, 2)?)?;
    if picture == NO_SPRITE {
        return Ok(Shows::Nothing);
    }
    SPRITE_PICTURES
        .iter()
        .find(|(of, _)| *of == picture)
        .map(|&(_, picture)| Shows::Picture(picture))
        .ok_or_else(|| read.refused(Why::Unknown))
}

/// The letter a tile of the font shows.
fn glyph(tile: u16) -> Option<char> {
    match tile {
        SPACE_TILE => Some(' '),
        EXCLAMATION_TILE => Some('!'),
        _ => FONT.chars().nth(usize::from(tile.checked_sub(FONT_FIRST)?)),
    }
}

// ROM sources for the data above, kept out of the public docs (the original's bank addresses):
// bank $8B log. The text objects `$8B:CF3F` (page 1, whose list begins with `$AE43`, the click
// turn off and the Japanese page, and ends with `$AE5B`, the caret blinking and the wait for the
// fight's press), `$8B:CF57` (page 5), `$CF5D` (page 6) and `$CF63` (Samus
// blinking), whose lists are in bank 8C; `$8B:B4BC` switches the eyes to `$8C:D613` on page 6.
// The sprite objects `$8B:CE67` (the baby being examined) and `$CE6D` (the caret); `$8B:ADD4`
// sets the caret to `$CC03`, and `$8B:ADEE` places it at (8, 18h). A text step is (timer,
// column, row, drawing); a drawing is `$8B:8849` (nothing), `$884D` with a font tile, or
// `$88FD` with a block of tiles (the eyes, `$8C:D781`..`$D7B1`). A sprite step is (timer,
// spritemap), `$8B:94D6` setting the count that `$94C3` counts down and goes to, `$B34E`
// starting page 5 and `$94BC` going to. The colours: `$8B:B3A1` loads `$8C:E3E9` and clears
// BG palettes 0, 3 and sprite palette 6 colours 9-Eh; `$8B:B2D2` dims BG palettes 0, 1 (0-3),
// 3 and sprite palette 6 (9-Eh) and brightens BG palette 2 and sprite palette 6 (0-8);
// `$8B:B458` the reverse, BG palette 0 without BG palette 1's, and then sets sprite palette 6
// colours 0-6 to `$8C:E5A9`.

#[cfg(test)]
mod tests;
