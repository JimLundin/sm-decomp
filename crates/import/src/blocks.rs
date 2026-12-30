use data::blocks::{
    Family, Flip, Look, Mark, MetAs, OtherMetAs, Pair, Picture, Reaction, ReactionId, Reactions,
    Script, Tables,
};
use enum_map::EnumMap;
use serde_big_array::Array;
use tilemap::block_program::{
    Becomes, Blocks, Direction, OwnStep, PatternCell, PatternLine, content_frames,
};
use types::program::{Frames, Program, Step};
use types::room_cell::{Inside, ReactsTo, StandInWay};

use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;

const PLM_BANK: u8 = 0x84;
const COLLISION_BANK: u8 = 0x94;

const TYPE_SHIFT: u16 = 12;
const COLUMN: u16 = 0x8000;
const AREA_TABLE: u8 = 0x80;
const DRAW_END: u16 = 0;
const INSTRUCTION: u16 = 0x8000;

mod op {
    pub(crate) const GO_TO: u16 = 0x8724;
    pub(crate) const REGROW: [u16; 2] = [0x8b17, 0x8b05];
    pub(crate) const END: u16 = 0x86bc;
}

const NOTHING: [u16; 5] = [0xb62f, 0xb633, 0xb653, 0xb657, 0xb65b];
const INSIDE_NOTHING: [u16; 4] = [0xb62f, 0xb653, 0xb657, 0xb65b];
const SCROLL_TOUCH: u16 = 0xb6ff;
const NO_FAMILY: Mark = Mark::Other(OtherMetAs::NoFamily);

struct Setup {
    family: Family,
    whole_look: Option<u16>,
    first_wait: Option<u16>,
}

const CRUMBLE: Setup = Setup {
    family: Family::Crumble,
    whole_look: Some(0xce4d),
    first_wait: Some(0xce5b),
};
const SPEED: Setup = Setup {
    family: Family::Speed,
    whole_look: Some(0xce29),
    first_wait: None,
};
const BOMB_HIT: Setup = Setup {
    family: Family::Bomb,
    whole_look: Some(0xceff),
    first_wait: None,
};
const SHOT_REGROWS: Setup = Setup {
    family: Family::Shot,
    whole_look: Some(0xce76),
    first_wait: None,
};
const SHOT: Setup = Setup {
    family: Family::Shot,
    whole_look: None,
    first_wait: None,
};
const POWER_BOMB: Setup = Setup {
    family: Family::PowerBomb,
    whole_look: Some(0xcf53),
    first_wait: None,
};
const SUPER_MISSILE: Setup = Setup {
    family: Family::SuperMissile,
    whole_look: Some(0xcf8c),
    first_wait: None,
};

struct Entry {
    name: &'static str,
    setup: Setup,
    plm: u16,
    revealed: Revealed,
    touched: Option<u16>,
}

#[derive(Clone, Copy)]
enum Revealed {
    None,
    Plm(u16),
    List(u16),
}

const REVEAL_1X1: u16 = 0xcffc;
const REVEAL_2X1: u16 = 0xd000;
const REVEAL_1X2: u16 = 0xd004;
const REVEAL_2X2: u16 = 0xd008;
const REVEAL_SPEED: u16 = 0xd024;
const REVEAL_POWER_BOMB: u16 = 0xc91c;
const REVEAL_SUPER: u16 = 0xc922;

const BOMB_HIT_AFTER: u16 = 0x20;

const ENTRIES: &[Entry] = &[
    Entry {
        name: "crumble-1x1-regrows",
        setup: CRUMBLE,
        plm: 0xd044,
        revealed: Revealed::Plm(REVEAL_1X1),
        touched: None,
    },
    Entry {
        name: "crumble-2x1-regrows",
        setup: CRUMBLE,
        plm: 0xd048,
        revealed: Revealed::Plm(REVEAL_2X1),
        touched: None,
    },
    Entry {
        name: "crumble-1x2-regrows",
        setup: CRUMBLE,
        plm: 0xd04c,
        revealed: Revealed::Plm(REVEAL_1X2),
        touched: None,
    },
    Entry {
        name: "crumble-2x2-regrows",
        setup: CRUMBLE,
        plm: 0xd050,
        revealed: Revealed::Plm(REVEAL_2X2),
        touched: None,
    },
    Entry {
        name: "crumble-1x1",
        setup: CRUMBLE,
        plm: 0xd054,
        revealed: Revealed::Plm(REVEAL_1X1),
        touched: None,
    },
    Entry {
        name: "crumble-2x1",
        setup: CRUMBLE,
        plm: 0xd058,
        revealed: Revealed::Plm(REVEAL_2X1),
        touched: None,
    },
    Entry {
        name: "crumble-1x2",
        setup: CRUMBLE,
        plm: 0xd05c,
        revealed: Revealed::Plm(REVEAL_1X2),
        touched: None,
    },
    Entry {
        name: "crumble-2x2",
        setup: CRUMBLE,
        plm: 0xd060,
        revealed: Revealed::Plm(REVEAL_2X2),
        touched: None,
    },
    Entry {
        name: "speed-regrows-slow",
        setup: SPEED,
        plm: 0xd030,
        revealed: Revealed::Plm(REVEAL_SPEED),
        touched: None,
    },
    Entry {
        name: "speed-slow",
        setup: SPEED,
        plm: 0xd034,
        revealed: Revealed::Plm(REVEAL_SPEED),
        touched: None,
    },
    Entry {
        name: "speed-regrows",
        setup: SPEED,
        plm: 0xd038,
        revealed: Revealed::Plm(REVEAL_SPEED),
        touched: None,
    },
    Entry {
        name: "speed-regrows-b",
        setup: SPEED,
        plm: 0xd03c,
        revealed: Revealed::Plm(REVEAL_SPEED),
        touched: None,
    },
    Entry {
        name: "speed",
        setup: SPEED,
        plm: 0xd040,
        revealed: Revealed::Plm(REVEAL_SPEED),
        touched: None,
    },
    Entry {
        name: "shot-1x1-regrows",
        setup: SHOT_REGROWS,
        plm: 0xd064,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-2x1-regrows",
        setup: SHOT_REGROWS,
        plm: 0xd068,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-1x2-regrows",
        setup: SHOT_REGROWS,
        plm: 0xd06c,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-2x2-regrows",
        setup: SHOT_REGROWS,
        plm: 0xd070,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-1x1",
        setup: SHOT,
        plm: 0xd074,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-2x1",
        setup: SHOT,
        plm: 0xd078,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-1x2",
        setup: SHOT,
        plm: 0xd07c,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "shot-2x2",
        setup: SHOT,
        plm: 0xd080,
        revealed: Revealed::None,
        touched: None,
    },
    Entry {
        name: "power-bomb-regrows",
        setup: POWER_BOMB,
        plm: 0xd084,
        revealed: Revealed::List(REVEAL_POWER_BOMB),
        touched: None,
    },
    Entry {
        name: "power-bomb",
        setup: POWER_BOMB,
        plm: 0xd088,
        revealed: Revealed::List(REVEAL_POWER_BOMB),
        touched: None,
    },
    Entry {
        name: "super-regrows",
        setup: SUPER_MISSILE,
        plm: 0xd08c,
        revealed: Revealed::List(REVEAL_SUPER),
        touched: None,
    },
    Entry {
        name: "super",
        setup: SUPER_MISSILE,
        plm: 0xd090,
        revealed: Revealed::List(REVEAL_SUPER),
        touched: None,
    },
    Entry {
        name: "bomb-1x1-regrows",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd098, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd098),
    },
    Entry {
        name: "bomb-2x1-regrows",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd09c, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd09c),
    },
    Entry {
        name: "bomb-1x2-regrows",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd0a0, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd0a0),
    },
    Entry {
        name: "bomb-2x2-regrows",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd0a4, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd0a4),
    },
    Entry {
        name: "bomb-1x1",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd0a8, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd0a8),
    },
    Entry {
        name: "bomb-2x1",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd0ac, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd0ac),
    },
    Entry {
        name: "bomb-1x2",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd0b0, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd0b0),
    },
    Entry {
        name: "bomb-2x2",
        setup: BOMB_HIT,
        plm: types::bounded::add_words(0xd0b4, BOMB_HIT_AFTER)
            .value
            .get(),
        revealed: Revealed::None,
        touched: Some(0xd0b4),
    },
];

mod table {
    pub(crate) const SPECIAL: u16 = 0x9139;
    pub(crate) const SPECIAL_AREAS: u16 = 0x92e9;
    pub(crate) const SPECIAL_BOMBED: u16 = 0x9da4;
    pub(crate) const SPECIAL_BOMBED_AREAS: u16 = 0x9e44;
    pub(crate) const SHOOTABLE: u16 = 0x9ea6;
    pub(crate) const SHOOTABLE_AREAS: u16 = 0x9fc6;
    pub(crate) const BOMBABLE: u16 = 0x936b;
    pub(crate) const BOMBABLE_ENTRIES: u8 = 0x10;
    pub(crate) const INSIDE_AREAS: u16 = 0x9b06;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    Script(ReactionId, Script),
    RevealedOfMark,
    Hold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PlmReaction {
    plm: u16,
    runs: Runs,
}

impl core::fmt::Debug for PlmReaction {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_tuple("")
            .field(&self.plm)
            .field(&self.runs)
            .finish()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    plms: Vec<PlmReaction>,
    positions: Vec<[Vec<Vec<u16>>; 3]>,
}

impl Places {
    #[must_use]
    pub fn runs(&self, plm: u16) -> Option<Runs> {
        self.plms
            .iter()
            .find(|entry| entry.plm == plm)
            .map(|entry| entry.runs)
    }

    #[must_use]
    pub fn plm_of(&self, id: ReactionId, script: Script) -> Option<u16> {
        self.plms
            .iter()
            .find(|entry| entry.runs == Runs::Script(id, script))
            .map(|entry| entry.plm)
    }

    #[must_use]
    pub fn step_at(&self, id: ReactionId, script: Script, position: u16) -> Option<usize> {
        let steps = self.script_positions(id, script)?;
        steps.iter().position(|leading| leading.contains(&position))
    }

    #[must_use]
    pub fn position_of(&self, id: ReactionId, script: Script, step: usize) -> Option<u16> {
        self.script_positions(id, script)?
            .get(step)?
            .last()
            .copied()
    }

    fn script_positions(
        &self,
        ReactionId(index): ReactionId,
        script: Script,
    ) -> Option<&Vec<Vec<u16>>> {
        let [broken, revealed, touched] = self.positions.get(usize::from(index))?;
        Some(match script {
            Script::Broken => broken,
            Script::Revealed => revealed,
            Script::Touched => touched,
        })
    }

    fn mark_of(&self, plm: u16, family: MetAs) -> Option<Mark> {
        if NOTHING.contains(&plm) {
            Some(Mark::Nothing(family))
        } else {
            match self.runs(plm)? {
                Runs::Script(id, Script::Broken | Script::Touched) => Some(Mark::Reaction(id)),
                Runs::Script(_, Script::Revealed) | Runs::RevealedOfMark | Runs::Hold => None,
            }
        }
    }
}

const AREAS: usize = 8;

fn look(word: u16) -> Option<Look> {
    data::level::cell::look(data::level::Tile::from_word(word))
}

fn whole_look(word: u16) -> Option<Picture> {
    look(word)
        .filter(|look| look.flip == Flip::None)
        .map(|look| look.picture)
}

struct PatternCursor {
    offset: Pair<i16>,
    at: u16,
}

const fn word_after(at: u16) -> u16 {
    let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(at, 2);
    value.get()
}

impl PatternCursor {
    const fn place(&self) -> RomAddress {
        RomAddress::new(PLM_BANK, self.at)
    }

    const fn step_word(&mut self) {
        self.at = word_after(self.at);
    }

    fn followed(self, next: u16) -> Self {
        let [x, y] = next.to_le_bytes();
        Self {
            offset: Pair {
                x: i16::from(x.cast_signed()),
                y: i16::from(y.cast_signed()),
            },
            at: word_after(self.at),
        }
    }

    fn cell(&mut self, read: Reader<'_>) -> Result<PatternCell, Refused> {
        let block = read.word(self.place())?;
        let cell = pattern_cell(block).ok_or_else(|| read.refused(Why::Unknown))?;
        self.step_word();
        Ok(cell)
    }

    fn line(&mut self, read: Reader<'_>) -> Result<PatternLine, Refused> {
        let header = read.word(self.place())?;
        let direction = if header & COLUMN == 0 {
            Direction::Across
        } else {
            Direction::Down
        };
        let [count, _] = header.to_le_bytes();
        if count == 0 {
            Err(read.refused(Why::Layout))
        } else {
            Ok(())
        }?;
        self.step_word();
        let cells = (0..count)
            .map(|_| self.cell(read))
            .collect::<Result<Vec<PatternCell>, Refused>>()?;
        Ok(PatternLine {
            offset: self.offset,
            direction,
            cells,
        })
    }
}

const fn becomes(block: u16) -> Option<Becomes> {
    match block >> TYPE_SHIFT {
        0x0 => Some(Becomes::Air),
        0xb => Some(Becomes::Block(ReactsTo::Touches)),
        0xc => Some(Becomes::Block(ReactsTo::Shots)),
        0xf => Some(Becomes::Block(ReactsTo::Bombs)),
        0x5 => Some(Becomes::StandIn(StandInWay::Across)),
        0xd => Some(Becomes::StandIn(StandInWay::Down)),
        _ => None,
    }
}

fn pattern_cell(block: u16) -> Option<PatternCell> {
    Some(PatternCell {
        becomes: becomes(block)?,
        look: look(block)?,
    })
}

struct PatternWalk {
    cursor: Option<PatternCursor>,
}

impl PatternWalk {
    fn next_line(&mut self, read: Reader<'_>) -> Result<Option<PatternLine>, Refused> {
        match self.cursor.take() {
            Some(cursor) => self.line_at(cursor, read).map(Some),
            None => Ok(None),
        }
    }

    fn line_at(
        &mut self,
        mut cursor: PatternCursor,
        read: Reader<'_>,
    ) -> Result<PatternLine, Refused> {
        let line = cursor.line(read)?;
        let next = read.word(cursor.place())?;
        self.cursor = if next == DRAW_END {
            None
        } else {
            Some(cursor.followed(next))
        };
        Ok(line)
    }
}

fn pattern(read: Reader<'_>, at: u16) -> Result<Vec<PatternLine>, Refused> {
    let walk = PatternWalk {
        cursor: Some(PatternCursor {
            offset: Pair { x: 0, y: 0 },
            at,
        }),
    };
    std::iter::repeat(())
        .scan(walk, |state, ()| state.next_line(read).transpose())
        .collect()
}

fn first_wait(read: Reader<'_>, source: Option<u16>) -> Result<Frames, Refused> {
    match source {
        Some(at) => content_frames(read.word(RomAddress::new(PLM_BANK, at))?)
            .ok_or_else(|| read.refused(Why::Range)),
        None => Ok(Frames::ONE),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ImportedScript {
    positions: Vec<Vec<u16>>,
    program: Program<Blocks>,
}

impl ImportedScript {
    const EMPTY: Self = Self {
        program: Program(Vec::new()),
        positions: Vec::new(),
    };
}

enum Instruction {
    Jump(u16),
    Advance { step: Step<Blocks>, bytes: u16 },
    End,
}

fn read_next_word(read: Reader<'_>, location: RomAddress) -> Result<u16, Refused> {
    let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(location.offset, 2);
    read.word(RomAddress::new(location.bank, value.get()))
}

impl Instruction {
    fn read(read: Reader<'_>, location: RomAddress) -> Result<Self, Refused> {
        let word = read.word(location)?;
        match word {
            op::GO_TO => read_next_word(read, location).map(Self::Jump),
            _ => Self::after_jump(read, location, word),
        }
    }

    fn after_jump(read: Reader<'_>, location: RomAddress, word: u16) -> Result<Self, Refused> {
        match crate::audio::block_offer(read, location, word)? {
            Some(offer) => Ok(Self::Advance {
                step: Step::Signal(offer),
                bytes: 3,
            }),
            None => Self::after_signal(read, location, word),
        }
    }

    fn after_signal(read: Reader<'_>, location: RomAddress, word: u16) -> Result<Self, Refused> {
        if op::REGROW.contains(&word) {
            Ok(Self::Advance {
                step: Step::Family(OwnStep::Regrow),
                bytes: 2,
            })
        } else {
            Self::after_regrow(read, location, word)
        }
    }

    fn after_regrow(read: Reader<'_>, location: RomAddress, word: u16) -> Result<Self, Refused> {
        match word {
            op::END => Ok(Self::End),
            0..INSTRUCTION => Self::show(read, location, word),
            _ => Err(read.refused(Why::Unknown)),
        }
    }

    fn show(read: Reader<'_>, location: RomAddress, word: u16) -> Result<Self, Refused> {
        let hold = content_frames(word).ok_or_else(|| read.refused(Why::Range))?;
        let draw = read_next_word(read, location)?;
        Ok(Self::Advance {
            step: Step::Show {
                shows: pattern(read, draw)?,
                hold,
            },
            bytes: 4,
        })
    }
}

struct ScriptWalk {
    seen: Vec<u16>,
    leading: Vec<u16>,
    result: ImportedScript,
    cursor: Option<u16>,
}

impl ScriptWalk {
    const fn start(cursor: u16) -> Self {
        Self {
            seen: Vec::new(),
            leading: Vec::new(),
            result: ImportedScript::EMPTY,
            cursor: Some(cursor),
        }
    }

    fn turn(&mut self, read: Reader<'_>) -> Option<Result<(), Refused>> {
        self.cursor.map(|cursor| self.take_turn(cursor, read))
    }

    fn take_turn(&mut self, cursor: u16, read: Reader<'_>) -> Result<(), Refused> {
        self.instruction(cursor, read)
            .map(|instruction| self.on(cursor, instruction))
    }

    fn instruction(&mut self, cursor: u16, read: Reader<'_>) -> Result<Instruction, Refused> {
        if self.seen.contains(&cursor) {
            Err(read.refused(Why::Layout))
        } else {
            self.seen.push(cursor);
            self.leading.push(cursor);
            Instruction::read(read, RomAddress::new(PLM_BANK, cursor))
        }
    }

    fn on(&mut self, cursor: u16, instruction: Instruction) {
        match instruction {
            Instruction::Jump(destination) => self.cursor = Some(destination),
            Instruction::Advance { step, bytes } => self.advance(cursor, step, bytes),
            Instruction::End => self.finish(),
        }
    }

    fn append(&mut self, step: Step<Blocks>) {
        let ImportedScript {
            positions,
            program: Program(steps),
        } = &mut self.result;
        steps.push(step);
        positions.push(core::mem::take(&mut self.leading));
    }

    fn advance(&mut self, cursor: u16, step: Step<Blocks>, bytes: u16) {
        self.append(step);
        let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(cursor, bytes);
        self.cursor = Some(value.get());
    }

    fn finish(&mut self) {
        self.append(Step::End);
        self.cursor = None;
    }
}

fn script(read: Reader<'_>, at: u16) -> Result<ImportedScript, Refused> {
    let mut walk = ScriptWalk::start(at);
    std::iter::repeat(())
        .scan(&mut walk, |state, ()| state.turn(read))
        .collect::<Result<(), Refused>>()?;
    Ok(walk.result)
}

fn list(read: Reader<'_>, plm: u16) -> Result<u16, Refused> {
    read_next_word(read, RomAddress::new(PLM_BANK, plm))
}

#[derive(Clone, Copy)]
struct BtsTable {
    address: u16,
    entries: u8,
}

const BTS_KEY_COUNT: usize = 1usize.strict_shl(u8::BITS);

fn by_bts(
    read: Reader<'_>,
    common: BtsTable,
    areas: BtsTable,
    area: u16,
) -> Result<[Option<u16>; BTS_KEY_COUNT], Refused> {
    let area_table = read.word(RomAddress::new(
        COLLISION_BANK,
        areas.address.wrapping_add(area.wrapping_mul(2)),
    ))?;
    let area_source = BtsTable {
        address: area_table,
        entries: areas.entries,
    };
    let plms = (0..=u8::MAX)
        .map(|bts| bts_plm(read, common, area_source, bts))
        .collect::<Result<Vec<Option<u16>>, Refused>>()?;
    plms.try_into().map_err(|_| read.refused(Why::Range))
}

fn bts_plm(
    read: Reader<'_>,
    common: BtsTable,
    area_source: BtsTable,
    bts: u8,
) -> Result<Option<u16>, Refused> {
    let table = if bts & AREA_TABLE == 0 {
        common
    } else {
        area_source
    };
    let index = bts & !AREA_TABLE;
    if index < table.entries {
        read.word(RomAddress::new(
            COLLISION_BANK,
            table.address.wrapping_add(u16::from(index).wrapping_mul(2)),
        ))
        .map(Some)
    } else {
        Ok(None)
    }
}

struct AreaTables {
    special: [Option<Mark>; BTS_KEY_COUNT],
    special_bombed: [OtherMetAs; BTS_KEY_COUNT],
    shootable: [Option<Mark>; BTS_KEY_COUNT],
    inside: [Inside; BTS_KEY_COUNT],
}

impl AreaTables {
    fn read(read: Reader<'_>, places: &Places, area: u16) -> Result<Self, Refused> {
        Ok(Self {
            special: special(read, places, area)?,
            special_bombed: special_bombed(read, area)?,
            shootable: shootable(read, places, area)?,
            inside: inside(read, area)?,
        })
    }
}

fn special(
    read: Reader<'_>,
    places: &Places,
    area: u16,
) -> Result<[Option<Mark>; BTS_KEY_COUNT], Refused> {
    let special = by_bts(
        read,
        BtsTable {
            address: table::SPECIAL,
            entries: 0x50,
        },
        BtsTable {
            address: table::SPECIAL_AREAS,
            entries: 0x10,
        },
        area,
    )?;
    Ok(special.map(|plm| plm.and_then(|entry| special_mark(places, entry))))
}

fn special_mark(places: &Places, entry: u16) -> Option<Mark> {
    match entry {
        SCROLL_TOUCH => Some(Mark::Scroll),
        _ => places.mark_of(entry, MetAs::Crumble),
    }
}

fn special_bombed(read: Reader<'_>, area: u16) -> Result<[OtherMetAs; BTS_KEY_COUNT], Refused> {
    let bombed = by_bts(
        read,
        BtsTable {
            address: table::SPECIAL_BOMBED,
            entries: 0x50,
        },
        BtsTable {
            address: table::SPECIAL_BOMBED_AREAS,
            entries: 0x08,
        },
        area,
    )?;
    Ok(bombed.map(bombed_family))
}

fn bombed_family(plm: Option<u16>) -> OtherMetAs {
    match plm {
        Some(kind) => bombed_kind(kind),
        None => OtherMetAs::NoFamily,
    }
}

fn bombed_kind(kind: u16) -> OtherMetAs {
    if NOTHING.contains(&kind) {
        OtherMetAs::Crumble
    } else {
        OtherMetAs::NoFamily
    }
}

fn shootable(
    read: Reader<'_>,
    places: &Places,
    area: u16,
) -> Result<[Option<Mark>; BTS_KEY_COUNT], Refused> {
    let shootable = by_bts(
        read,
        BtsTable {
            address: table::SHOOTABLE,
            entries: 0x50,
        },
        BtsTable {
            address: table::SHOOTABLE_AREAS,
            entries: 0x08,
        },
        area,
    )?;
    Ok(shootable.map(|plm| plm.and_then(|entry| places.mark_of(entry, MetAs::Shot))))
}

fn inside(read: Reader<'_>, area: u16) -> Result<[Inside; BTS_KEY_COUNT], Refused> {
    let inside = by_bts(
        read,
        BtsTable {
            address: 0,
            entries: 0,
        },
        BtsTable {
            address: table::INSIDE_AREAS,
            entries: 0x10,
        },
        area,
    )?;
    Ok(inside.map(inside_place))
}

fn inside_place(plm: Option<u16>) -> Inside {
    match plm {
        Some(kind) => inside_kind(kind),
        None => Inside::HoldsNoPlace,
    }
}

fn inside_kind(kind: u16) -> Inside {
    if INSIDE_NOTHING.contains(&kind) {
        Inside::HoldsPlace
    } else {
        Inside::HoldsNoPlace
    }
}

fn bombable(read: Reader<'_>, places: &Places, index: u16) -> Result<Mark, Refused> {
    let plm = read.word(RomAddress::new(
        COLLISION_BANK,
        table::BOMBABLE.wrapping_add(index.wrapping_mul(2)),
    ))?;
    Ok(places.mark_of(plm, MetAs::Bomb).unwrap_or(NO_FAMILY))
}

fn resolve_tables(read: Reader<'_>, places: &Places) -> Result<Tables, Refused> {
    let areas = (0_u16..)
        .take(AREAS)
        .map(|area| AreaTables::read(read, places, area))
        .collect::<Result<Vec<AreaTables>, Refused>>()?;
    let bombable = (0..u16::from(table::BOMBABLE_ENTRIES))
        .map(|index| bombable(read, places, index))
        .collect::<Result<Vec<Mark>, Refused>>()?;
    Ok(Tables {
        special: areas.iter().map(|area| Array(area.special)).collect(),
        special_bombed: areas
            .iter()
            .map(|area| Array(area.special_bombed))
            .collect(),
        shootable: areas.iter().map(|area| Array(area.shootable)).collect(),
        inside: areas.iter().map(|area| Array(area.inside)).collect(),
        bombable,
    })
}

pub struct PlacedReactions {
    pub reactions: Reactions,
    pub places: Places,
}

pub fn load(rom: Lorom<'_>) -> Result<Reactions, Refused> {
    load_with_places(rom).map(|placed| placed.reactions)
}

pub fn load_with_places(rom: Lorom<'_>) -> Result<PlacedReactions, Refused> {
    let plms = Places {
        plms: plm_reactions(),
        positions: Vec::new(),
    };
    let tables = resolve_tables(Reader::new(rom, "block collision tables"), &plms)?;
    let loaded = ENTRIES
        .iter()
        .map(|entry| load_entry(rom, entry))
        .collect::<Result<Vec<LoadedEntry>, Refused>>()?;
    let positions = loaded.iter().map(|entry| entry.positions.clone()).collect();
    let all = loaded.into_iter().map(|entry| entry.reaction).collect();
    Ok(PlacedReactions {
        reactions: Reactions::new(all, tables),
        places: Places {
            plms: plms.plms,
            positions,
        },
    })
}

fn plm_reactions() -> Vec<PlmReaction> {
    let scripted = ENTRIES
        .iter()
        .zip(0..=u16::MAX)
        .flat_map(|(entry, index)| entry_plms(entry, ReactionId(index)));
    let revealed = [REVEAL_1X1, REVEAL_2X1, REVEAL_1X2, REVEAL_2X2, REVEAL_SPEED]
        .into_iter()
        .map(|plm| PlmReaction {
            plm,
            runs: Runs::RevealedOfMark,
        });
    let held = NOTHING
        .into_iter()
        .chain([SCROLL_TOUCH])
        .map(|plm| PlmReaction {
            plm,
            runs: Runs::Hold,
        });
    scripted.chain(revealed).chain(held).collect()
}

fn entry_plms(entry: &Entry, id: ReactionId) -> Vec<PlmReaction> {
    entry
        .touched
        .map(|plm| PlmReaction {
            plm,
            runs: Runs::Script(id, Script::Touched),
        })
        .into_iter()
        .chain([PlmReaction {
            plm: entry.plm,
            runs: Runs::Script(id, Script::Broken),
        }])
        .collect()
}

struct LoadedEntry {
    reaction: Reaction,
    positions: [Vec<Vec<u16>>; 3],
}

struct EntryScripts {
    broken: ImportedScript,
    touched: ImportedScript,
    revealed: ImportedScript,
}

impl EntryScripts {
    fn read(read: Reader<'_>, entry: &Entry) -> Result<Self, Refused> {
        let read_script = |kind, plm| {
            let name = format!("{} {kind}", entry.name);
            let record_reader = read.record(&name);
            script(record_reader, list(record_reader, plm)?)
        };
        let broken = read_script("broken", entry.plm)?;
        let touched = match entry.touched {
            Some(plm) => read_script("touched", plm)?,
            None => ImportedScript::EMPTY,
        };
        let revealed = match entry.revealed {
            Revealed::None => ImportedScript::EMPTY,
            Revealed::Plm(plm) => read_script("revealed", plm)?,
            Revealed::List(at) => {
                let name = format!("{} revealed", entry.name);
                script(read.record(&name), at)?
            }
        };
        Ok(Self {
            broken,
            touched,
            revealed,
        })
    }
}

fn entry_whole_look(read: Reader<'_>, entry: &Entry) -> Result<Option<Picture>, Refused> {
    match entry.setup.whole_look {
        Some(at) => Some(
            whole_look(read.word(RomAddress::new(PLM_BANK, at))?)
                .ok_or_else(|| read.refused(Why::Layout)),
        )
        .transpose(),
        None => Ok(None),
    }
}

fn load_entry(rom: Lorom<'_>, entry: &Entry) -> Result<LoadedEntry, Refused> {
    let read = Reader::new(rom, entry.name);
    let EntryScripts {
        broken,
        touched,
        revealed,
    } = EntryScripts::read(read, entry)?;
    if entry.setup.family == Family::Bomb
        && !matches!(broken.program.0.first(), Some(Step::Signal(_)))
    {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let whole_look = entry_whole_look(read, entry)?;
    let rows = tilemap::block_program::Reaction {
        family: entry.setup.family,
        whole_look,
        first_wait: first_wait(read, entry.setup.first_wait)?,
        scripts: EnumMap::from_array([broken.program, revealed.program, touched.program]),
    };
    if whole_look.is_none()
        && [Script::Broken, Script::Revealed, Script::Touched]
            .into_iter()
            .any(|script| rows.has_regrow_step(script))
    {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let admitted = rows.admit([]).map_err(|_| read.refused(Why::Range))?;
    Ok(LoadedEntry {
        reaction: Reaction {
            name: entry.name.to_owned(),
            rows: admitted,
        },
        positions: [broken.positions, revealed.positions, touched.positions],
    })
}

#[cfg(test)]
mod tests;
