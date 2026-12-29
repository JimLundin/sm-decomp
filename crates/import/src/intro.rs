use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use core::num::Wrapping;
use data::assets::intro::{GridSize, Palette, Scene};
use enum_map::EnumMap;
use scenes::intro::state::IntroPaletteSlot;
use scenes::intro::state::{
    BabyScript, CaretScript, EyesScript, IntroPictures, Letter, PageScript, PictureName, Script,
    Shows, Signal, TextPlace,
};
use scenes::intro::{Dissolve, DissolveSets, IndexedColour, IntroContent};
use types::Pair;
use types::program::{At, Frames, Program, Step, StepIndex, Times};

const SPRITES: u8 = 0x8b;
const TEXT: u8 = 0x8c;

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
const EYES_STARING: u16 = 0xd613;
const CARET_BLINKING: u16 = 0xcc03;
const CARET_PICTURE: u16 = 0x8d68;

const FULL_COLOURS: u16 = 0xe3e9;
const CARET_COLOURS: u16 = 0xe5a9;
const CARET_COLOUR_COUNT: usize = 7;
const FIRST_CARET_COLOUR: u8 = 0xe0;
const CARET_HOME: [u16; 2] = [8, 0x18];

const TEXT_COLOURS: [core::ops::Range<u8>; 3] = text_bands(0..16);
const FRAMED_TEXT: [core::ops::Range<u8>; 3] = text_bands(0..20);

const fn text_bands(first: core::ops::Range<u8>) -> [core::ops::Range<u8>; 3] {
    [first, 48..64, 233..239]
}
const FIGHT_COLOURS: [core::ops::RangeInclusive<u8>; 4] =
    [20..=22, 112..=127, 192..=223, 240..=255];
const PICTURE_COLOURS: [core::ops::Range<u8>; 2] = [32..48, 224..233];

const MAX_STEPS: usize = 256;
const INSTRUCTION: u16 = 0x8000;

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
const DRAW_NOTHING: u16 = 0x8849;
const DRAW_LETTER: u16 = 0x884d;
const DRAW_BLOCK: u16 = 0x88fd;

const SET_COUNT: u16 = 0x94d6;
const COUNTDOWN_BRANCH: u16 = 0x94c3;
const START_PAGE_FOUR: u16 = 0xb346;
const START_PAGE_FIVE: u16 = 0xb34e;
const SPRITE_GO_TO: u16 = 0x94bc;
const NO_SPRITE: u16 = 0;

const FONT_FIRST: u16 = 0x2000;
const FONT: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,.':";
const EXCLAMATION_TILE: u16 = 0x202a;
const SPACE_TILE: u16 = 0x002f;

#[derive(Clone, Debug, PartialEq, Eq)]
struct AfterStep {
    pointer: u16,
    step: StepIndex,
}

struct ListLocations {
    start: u16,
    after: Vec<AfterStep>,
}

impl ListLocations {
    fn with_script<S>(&self, script: S) -> ListPlaces<S> {
        ListPlaces {
            script,
            start: self.start,
            after: self.after.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPlaces<S> {
    script: S,
    start: u16,
    after: Vec<AfterStep>,
}

impl<S> ListPlaces<S> {
    #[must_use]
    pub const fn script(&self) -> S
    where
        S: Copy,
    {
        self.script
    }

    #[must_use]
    pub fn step_at(&self, pointer: u16) -> Option<At> {
        if pointer == self.start {
            Some(At::Before(StepIndex(0)))
        } else {
            self.after
                .iter()
                .find(|row| row.pointer == pointer)
                .map(|row| At::On(row.step))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    pub pages: [ListPlaces<PageScript>; 6],
    pub eyes: [ListPlaces<EyesScript>; 2],
    pub baby: ListPlaces<BabyScript>,
    pub delivery: ListPlaces<BabyScript>,
    pub caret: [ListPlaces<CaretScript>; 2],
}

struct ImportedList {
    script: Script,
    places: ListLocations,
}

struct Lists {
    one: ImportedList,
    two: ImportedList,
    three: ImportedList,
    four: ImportedList,
    five: ImportedList,
    six: ImportedList,
    eyes_blinking: ImportedList,
    eyes_staring: ImportedList,
    baby: ImportedList,
    delivery: ImportedList,
    caret_steady: ImportedList,
    caret_blinking: ImportedList,
}

fn lists(rom: Lorom<'_>) -> Result<Lists, Refused> {
    let read = Reader::new(rom, "intro");
    let object = |name, bank, object, list| {
        let record_reader = read.record(name);
        let header = record_reader.advance(Place::new(SPRITES, object), LIST_AT)?;
        let start = Place::new(bank, record_reader.word(header)?);
        script(record_reader, start, list)
    };
    let one = object("intro page one", TEXT, PAGE_ONE, List::Text)?;
    let two = object("intro page two", TEXT, PAGE_TWO, List::Text)?;
    let three = object("intro page three", TEXT, PAGE_THREE, List::Text)?;
    let four = object("intro page four", TEXT, PAGE_FOUR, List::Text)?;
    let five = object("intro page five", TEXT, PAGE_FIVE, List::Text)?;
    let six = object("intro page six", TEXT, PAGE_SIX, List::Text)?;
    let eyes_blinking = object("intro eyes blinking", TEXT, EYES, List::Text)?;
    let staring = read.record("intro eyes staring");
    let eyes_staring = script(staring, Place::new(TEXT, EYES_STARING), List::Text)?;
    let baby = object("intro baby", SPRITES, BABY, List::Sprite)?;
    let delivery = object("intro delivery", SPRITES, DELIVERY, List::Sprite)?;
    let caret_steady = object("intro caret steady", SPRITES, CARET, List::Sprite)?;
    let blinking = read.record("intro caret blinking");
    let caret_blinking = script(blinking, Place::new(SPRITES, CARET_BLINKING), List::Sprite)?;
    Ok(Lists {
        one,
        two,
        three,
        four,
        five,
        six,
        eyes_blinking,
        eyes_staring,
        baby,
        delivery,
        caret_steady,
        caret_blinking,
    })
}

impl Lists {
    fn places(&self) -> Places {
        Places {
            pages: [
                self.one.places.with_script(PageScript::One),
                self.two.places.with_script(PageScript::Two),
                self.three.places.with_script(PageScript::Three),
                self.four.places.with_script(PageScript::Four),
                self.five.places.with_script(PageScript::Five),
                self.six.places.with_script(PageScript::Six),
            ],
            eyes: [
                self.eyes_blinking.places.with_script(EyesScript::Blinking),
                self.eyes_staring.places.with_script(EyesScript::Staring),
            ],
            baby: self.baby.places.with_script(BabyScript::Examination),
            delivery: self.delivery.places.with_script(BabyScript::Delivery),
            caret: [
                self.caret_steady.places.with_script(CaretScript::Steady),
                self.caret_blinking
                    .places
                    .with_script(CaretScript::Blinking),
            ],
        }
    }
}

pub fn list_places(rom: Lorom<'_>) -> Result<Places, Refused> {
    lists(rom).map(|lists| lists.places())
}

pub fn import(rom: Lorom<'_>) -> Result<Scene, Refused> {
    import_with_places(rom).map(|placed| placed.scene)
}

pub(crate) struct PlacedScene {
    pub(crate) scene: Scene,
    pub(crate) places: Places,
}

pub(crate) fn import_with_places(rom: Lorom<'_>) -> Result<PlacedScene, Refused> {
    let lists = lists(rom)?;
    let places = lists.places();
    let SceneArt {
        full,
        caret_colours,
        caret_figure,
    } = scene_art(rom)?;
    let [x, y] = CARET_HOME;
    let scene = IntroContent {
        pages: EnumMap::from_array([
            lists.one.script,
            lists.two.script,
            lists.three.script,
            lists.four.script,
            lists.five.script,
            lists.six.script,
        ]),
        eyes: EnumMap::from_array([lists.eyes_blinking.script, lists.eyes_staring.script]),
        baby: EnumMap::from_array([lists.delivery.script, lists.baby.script]),
        caret: EnumMap::from_array([lists.caret_steady.script, lists.caret_blinking.script]),
        full,
        sets: dissolve_sets(),
        text: slots(&TEXT_COLOURS),
        caret_colours,
        caret_home: Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        },
    };
    Ok(PlacedScene {
        scene: Scene {
            scene,
            art: caret_figure,
        },
        places,
    })
}

struct SceneArt {
    full: Palette,
    caret_colours: Vec<IndexedColour>,
    caret_figure: data::spritemap::SpriteFigure,
}

fn scene_art(rom: Lorom<'_>) -> Result<SceneArt, Refused> {
    let read = Reader::new(rom, "intro full palette");
    let full = Palette(read.colours(Place::new(TEXT, FULL_COLOURS))?);
    let caret_colours = (FIRST_CARET_COLOUR..=u8::MAX)
        .zip(
            read.record("intro caret colours")
                .colours::<CARET_COLOUR_COUNT>(Place::new(TEXT, CARET_COLOURS))?,
        )
        .map(|(index, colour)| IndexedColour { index, colour })
        .collect();
    let caret = read.record("intro caret figure");
    let caret_figure = caret
        .spritemap(Place::new(TEXT, CARET_PICTURE))?
        .figure()
        .ok_or_else(|| caret.refused(Why::Layout))?;
    Ok(SceneArt {
        full,
        caret_colours,
        caret_figure,
    })
}

fn slots(ranges: &[core::ops::Range<u8>]) -> Vec<IntroPaletteSlot> {
    ranges
        .iter()
        .flat_map(Clone::clone)
        .map(IntroPaletteSlot)
        .collect()
}

fn fight_slots() -> Vec<IntroPaletteSlot> {
    FIGHT_COLOURS
        .into_iter()
        .flatten()
        .map(IntroPaletteSlot)
        .collect()
}

fn dissolve_sets() -> EnumMap<Dissolve, DissolveSets> {
    EnumMap::from_fn(dissolve_set)
}

fn dissolve_set(dissolve: Dissolve) -> DissolveSets {
    match dissolve {
        Dissolve::IntoFight => DissolveSets {
            dims: slots(&FRAMED_TEXT),
            brightens: fight_slots(),
        },
        Dissolve::OutOfFight => DissolveSets {
            dims: fight_slots(),
            brightens: slots(&TEXT_COLOURS),
        },
        Dissolve::ToScene => DissolveSets {
            dims: slots(&FRAMED_TEXT),
            brightens: slots(&PICTURE_COLOURS),
        },
        Dissolve::ToText => DissolveSets {
            dims: slots(&PICTURE_COLOURS),
            brightens: slots(&TEXT_COLOURS),
        },
    }
}

#[derive(Clone, Copy)]
struct RoomSource {
    start: Place,
    grid: GridSize,
    stored_rows: u16,
}

pub fn room_cells(rom: Lorom<'_>) -> Result<data::assets::intro::RoomCells, Refused> {
    let load = |record, source| stored_room(rom, record, source);
    Ok(data::assets::intro::RoomCells {
        fight: load(
            "intro fight room",
            RoomSource {
                start: Place::new(TEXT, 0xbec3),
                grid: GridSize {
                    columns: 16,
                    rows: 16,
                },
                stored_rows: 14,
            },
        )?,
        discovery: load(
            "intro discovery room",
            RoomSource {
                start: Place::new(TEXT, 0xc083),
                grid: GridSize {
                    columns: 32,
                    rows: 16,
                },
                stored_rows: 12,
            },
        )?,
    })
}

fn stored_room(
    rom: Lorom<'_>,
    record: &str,
    source: RoomSource,
) -> Result<data::assets::intro::IntroRoom, Refused> {
    let read = Reader::new(rom, record);
    let count = usize::from(source.grid.columns).saturating_mul(usize::from(source.stored_rows));
    let cells = (0..count)
        .map(|index| room_block(read, source.start, index))
        .collect::<Result<Vec<data::level::Block>, Refused>>()?;
    room(record, source.grid, cells)
}

fn room_block(read: Reader<'_>, start: Place, index: usize) -> Result<data::level::Block, Refused> {
    read.word(read.advance(start, index.saturating_mul(2))?)
        .map(|word| data::level::Block::new(word, 0))
}

fn room(
    record: &str,
    size: GridSize,
    cells: Vec<data::level::Block>,
) -> Result<data::assets::intro::IntroRoom, Refused> {
    let room = data::assets::intro::IntroRoom { size, cells };
    if room.has_fitting_grid() {
        Ok(room)
    } else {
        Err(Refused::new(record, Why::Layout))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Text,
    Sprite,
}

struct Instruction {
    list: List,
    opcode: u16,
}

struct DecodedStep {
    step: Option<Step<IntroPictures>>,
    bytes: usize,
}

impl DecodedStep {
    const fn skip(bytes: usize) -> Self {
        Self { step: None, bytes }
    }

    const fn signal(signal: Signal) -> Self {
        Self::emit(Step::Signal(signal), 2)
    }

    const fn emit(step: Step<IntroPictures>, bytes: usize) -> Self {
        Self {
            step: Some(step),
            bytes,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Reading,
    Complete,
    Unfinished,
}

struct ScriptWalk {
    list: List,
    start: Place,
    here: Place,
    steps: Vec<Step<IntroPictures>>,
    after: Vec<AfterStep>,
    control: ScriptControl,
    progress: Progress,
}

impl ScriptWalk {
    fn turn(&mut self, read: Reader<'_>) -> Option<Result<(), Refused>> {
        if self.progress == Progress::Reading && self.steps.len() < MAX_STEPS {
            Some(self.take_turn(read))
        } else {
            None
        }
    }

    fn take_turn(&mut self, read: Reader<'_>) -> Result<(), Refused> {
        let first = read.word(self.here)?;
        let DecodedStep { step, bytes } = self.decode(read, first)?;
        self.check_goto(read, step.as_ref())?;
        match step {
            Some(current @ (Step::End | Step::Goto(_))) => {
                self.record(current);
                self.end();
            }
            Some(current) => {
                self.record(current);
                self.here = read.advance(self.here, bytes)?;
            }
            None => self.here = read.advance(self.here, bytes)?,
        }
        Ok(())
    }

    fn record(&mut self, current: Step<IntroPictures>) {
        self.control.addresses.push(self.here.offset);
        self.steps.push(current);
    }

    fn decode(&mut self, read: Reader<'_>, first: u16) -> Result<DecodedStep, Refused> {
        let instruction = Instruction {
            list: self.list,
            opcode: first,
        };
        if first & INSTRUCTION == 0 {
            self.show(read, first)
        } else {
            self.control.step(read, self.here, instruction)
        }
    }

    const fn end(&mut self) {
        self.progress = match self.control.count {
            None => Progress::Complete,
            Some(_) => Progress::Unfinished,
        };
    }

    fn show(&mut self, read: Reader<'_>, first: u16) -> Result<DecodedStep, Refused> {
        let hold = Frames::new(first).ok_or_else(|| read.refused(Why::Range))?;
        let length = match self.list {
            List::Text => 6,
            List::Sprite => 4,
        };
        let shows = match self.list {
            List::Text => text_drawing(read, self.here)?,
            List::Sprite => sprite_picture(read, self.here)?,
        };
        let step = Step::Show { shows, hold };
        self.after.push(AfterStep {
            pointer: read.advance(self.here, length)?.offset,
            step: StepIndex(self.steps.len()),
        });
        Ok(DecodedStep::emit(step, length))
    }

    fn check_goto(
        &self,
        read: Reader<'_>,
        step: Option<&Step<IntroPictures>>,
    ) -> Result<(), Refused> {
        let Some(&Step::Goto(to)) = step else {
            return Ok(());
        };
        if has_loop_hold(&self.steps, to) {
            Ok(())
        } else {
            Err(read.refused(Why::Layout))
        }
    }

    fn finish(self, read: Reader<'_>) -> Result<ImportedList, Refused> {
        match self.progress {
            Progress::Complete => Ok(ImportedList {
                script: Program(self.steps),
                places: ListLocations {
                    start: self.start.offset,
                    after: self.after,
                },
            }),
            Progress::Reading | Progress::Unfinished => Err(read.refused(Why::Layout)),
        }
    }
}

fn script(read: Reader<'_>, start: Place, list: List) -> Result<ImportedList, Refused> {
    let mut walk = ScriptWalk {
        list,
        start,
        here: start,
        steps: Vec::new(),
        after: Vec::new(),
        control: ScriptControl::default(),
        progress: Progress::Reading,
    };
    std::iter::repeat(())
        .scan(&mut walk, |state, ()| state.turn(read))
        .collect::<Result<(), Refused>>()?;
    walk.finish(read)
}

#[derive(Default)]
struct ScriptControl {
    addresses: Vec<u16>,
    count: Option<LoopCount>,
}

struct LoopCount {
    set_at: u16,
    times: Times,
}

impl ScriptControl {
    fn index_of(&self, read: Reader<'_>, target: u16) -> Result<StepIndex, Refused> {
        self.addresses
            .iter()
            .position(|&address| address == target)
            .map(StepIndex)
            .ok_or_else(|| read.refused(Why::Layout))
    }

    fn set_count(&mut self, read: Reader<'_>, here: Place) -> Result<(), Refused> {
        let times = Times::new(read.word(read.advance(here, 2)?)?)
            .ok_or_else(|| read.refused(Why::Range))?;
        match self.count {
            Some(_) => Err(read.refused(Why::Layout)),
            None => {
                self.count = Some(LoopCount {
                    set_at: here.offset,
                    times,
                });
                Ok(())
            }
        }
    }

    fn step(
        &mut self,
        read: Reader<'_>,
        here: Place,
        Instruction { list, opcode }: Instruction,
    ) -> Result<DecodedStep, Refused> {
        match list {
            List::Text => self.text_step(read, here, opcode),
            List::Sprite => self.sprite_step(read, here, opcode),
        }
    }

    fn text_step(
        &self,
        read: Reader<'_>,
        here: Place,
        opcode: u16,
    ) -> Result<DecodedStep, Refused> {
        match opcode {
            PAGE_ONE_BEGINS | PAGE_TWO_BEGINS | PAGE_THREE_BEGINS | PAGE_FOUR_BEGINS
            | JAPANESE_PAGE_FIVE | JAPANESE_PAGE_SIX => Ok(DecodedStep::skip(2)),
            PAGE_THREE_ENDS => Ok(DecodedStep::signal(Signal::WaitForDelivery)),
            PAGE_FOUR_ENDS => Ok(DecodedStep::signal(Signal::WaitForExamination)),
            PAGE_TWO_ENDS => Ok(DecodedStep::signal(Signal::WaitForDiscovery)),
            PAGE_ONE_ENDS => Ok(DecodedStep::signal(Signal::WaitForPressThenFight)),
            CARET_TO_BLINK => Ok(DecodedStep::signal(Signal::CaretBlinks)),
            WAIT_FOR_PRESS => Ok(DecodedStep::signal(Signal::WaitForPress)),
            FINISH => Ok(DecodedStep::signal(Signal::Finish)),
            DELETE => Ok(DecodedStep::emit(Step::End, 2)),
            TEXT_GO_TO => self.goto(read, here),
            _ => Err(read.refused(Why::Unknown)),
        }
    }

    fn sprite_step(
        &mut self,
        read: Reader<'_>,
        here: Place,
        opcode: u16,
    ) -> Result<DecodedStep, Refused> {
        match opcode {
            SPRITE_GO_TO => self.goto(read, here),
            SET_COUNT => self.set_count(read, here).map(|()| DecodedStep::skip(4)),
            COUNTDOWN_BRANCH => self.countdown(read, here),
            START_PAGE_FOUR => Ok(DecodedStep::signal(Signal::PageFour)),
            START_PAGE_FIVE => Ok(DecodedStep::signal(Signal::PageFive)),
            _ => Err(read.refused(Why::Unknown)),
        }
    }

    fn goto(&self, read: Reader<'_>, here: Place) -> Result<DecodedStep, Refused> {
        let to = self.index_of(read, read.word(read.advance(here, 2)?)?)?;
        Ok(DecodedStep::emit(Step::Goto(to), 4))
    }

    fn countdown(&mut self, read: Reader<'_>, here: Place) -> Result<DecodedStep, Refused> {
        let target = read.word(read.advance(here, 2)?)?;
        let times = match self.count.take() {
            Some(LoopCount { set_at, times }) if set_at < target => Ok(times),
            _ => Err(read.refused(Why::Layout)),
        }?;
        let from = self.index_of(read, target)?;
        Ok(DecodedStep::emit(Step::Repeat { from, times }, 4))
    }
}

fn has_loop_hold(steps: &[Step<IntroPictures>], StepIndex(to): StepIndex) -> bool {
    steps
        .iter()
        .enumerate()
        .skip(to)
        .any(|(at, step)| is_show(step) || is_repeated_show(steps, at, step))
}

const fn is_show(step: &Step<IntroPictures>) -> bool {
    matches!(step, Step::Show { .. })
}

fn is_repeated_show(steps: &[Step<IntroPictures>], at: usize, step: &Step<IntroPictures>) -> bool {
    matches!(step, Step::Repeat { from, times } if times.get() > 1 && steps
        .get(from.0..at)
        .into_iter()
        .flatten()
        .any(is_show))
}

fn text_drawing(read: Reader<'_>, step: Place) -> Result<Shows, Refused> {
    let [column, row] = read.word(read.advance(step, 2)?)?.to_le_bytes();
    let drawing = Place::new(TEXT, read.word(read.advance(step, 4)?)?);
    match read.word(drawing)? {
        DRAW_NOTHING => Ok(Shows::Nothing),
        DRAW_LETTER => Ok(Shows::Text(Letter {
            glyph: glyph(read.word(read.advance(drawing, 4)?)?)
                .ok_or_else(|| read.refused(Why::Unknown))?,
            at: TextPlace {
                column: column.into(),
                row: row.into(),
            },
        })),
        DRAW_BLOCK => {
            let picture = match drawing.offset {
                0xd781 => Some("EyesOpen"),
                0xd791 => Some("EyesHalfOpen"),
                0xd7a1 => Some("EyesClosed"),
                0xd7b1 => Some("EyesStaring"),
                _ => None,
            };
            picture
                .map(|name| Shows::Image(PictureName(name.into())))
                .ok_or_else(|| read.refused(Why::Unknown))
        }
        _ => Err(read.refused(Why::Unknown)),
    }
}

fn sprite_picture(read: Reader<'_>, step: Place) -> Result<Shows, Refused> {
    let pointer = read.word(read.advance(step, 2)?)?;
    if pointer == NO_SPRITE {
        Ok(Shows::Nothing)
    } else {
        let picture = match pointer {
            0x8cf3 => Some("DeliveryFirst"),
            0x8d13 => Some("DeliverySecond"),
            0x8d33 => Some("DeliveryThird"),
            0x8d53 => Some("BabyFirst"),
            0x8d5a => Some("BabySecond"),
            0x8d61 => Some("BabyThird"),
            CARET_PICTURE => Some("Caret"),
            _ => None,
        };
        picture
            .map(|name| Shows::Image(PictureName(name.into())))
            .ok_or_else(|| read.refused(Why::Unknown))
    }
}

fn glyph(tile: u16) -> Option<char> {
    match tile {
        SPACE_TILE => Some(' '),
        EXCLAMATION_TILE => Some('!'),
        _ => FONT.chars().nth(usize::from(tile.checked_sub(FONT_FIRST)?)),
    }
}

#[cfg(test)]
mod tests;
