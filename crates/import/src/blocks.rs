use data::blocks::{
    Family, Flip, Look, Mark, MetAs, OtherMetAs, Pair, Picture, Reaction, ReactionId, Reactions,
    Script, Tables,
};
use enum_map::EnumMap;
use tilemap::block_program::{
    Becomes, Blocks, Direction, OwnStep, PatternCell, PatternLine, content_frames,
};
use types::program::{Frames, Program, Step};
use types::room_cell::{Inside, ReactsTo, StandInWay};

use crate::reader::{Place, Reader, Refused, Why};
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

const fn entry(name: &'static str, setup: Setup, plm: u16, revealed: Revealed) -> Entry {
    Entry {
        name,
        setup,
        plm,
        revealed,
        touched: None,
    }
}

const fn bomb(name: &'static str, touch: u16) -> Entry {
    Entry {
        name,
        setup: BOMB_HIT,
        plm: types::bounded::add_words(touch, BOMB_HIT_AFTER).value.get(),
        revealed: Revealed::None,
        touched: Some(touch),
    }
}

const ENTRIES: [Entry; 33] = [
    entry(
        "crumble-1x1-regrows",
        CRUMBLE,
        0xd044,
        Revealed::Plm(REVEAL_1X1),
    ),
    entry(
        "crumble-2x1-regrows",
        CRUMBLE,
        0xd048,
        Revealed::Plm(REVEAL_2X1),
    ),
    entry(
        "crumble-1x2-regrows",
        CRUMBLE,
        0xd04c,
        Revealed::Plm(REVEAL_1X2),
    ),
    entry(
        "crumble-2x2-regrows",
        CRUMBLE,
        0xd050,
        Revealed::Plm(REVEAL_2X2),
    ),
    entry("crumble-1x1", CRUMBLE, 0xd054, Revealed::Plm(REVEAL_1X1)),
    entry("crumble-2x1", CRUMBLE, 0xd058, Revealed::Plm(REVEAL_2X1)),
    entry("crumble-1x2", CRUMBLE, 0xd05c, Revealed::Plm(REVEAL_1X2)),
    entry("crumble-2x2", CRUMBLE, 0xd060, Revealed::Plm(REVEAL_2X2)),
    entry(
        "speed-regrows-slow",
        SPEED,
        0xd030,
        Revealed::Plm(REVEAL_SPEED),
    ),
    entry("speed-slow", SPEED, 0xd034, Revealed::Plm(REVEAL_SPEED)),
    entry("speed-regrows", SPEED, 0xd038, Revealed::Plm(REVEAL_SPEED)),
    entry(
        "speed-regrows-b",
        SPEED,
        0xd03c,
        Revealed::Plm(REVEAL_SPEED),
    ),
    entry("speed", SPEED, 0xd040, Revealed::Plm(REVEAL_SPEED)),
    entry("shot-1x1-regrows", SHOT_REGROWS, 0xd064, Revealed::None),
    entry("shot-2x1-regrows", SHOT_REGROWS, 0xd068, Revealed::None),
    entry("shot-1x2-regrows", SHOT_REGROWS, 0xd06c, Revealed::None),
    entry("shot-2x2-regrows", SHOT_REGROWS, 0xd070, Revealed::None),
    entry("shot-1x1", SHOT, 0xd074, Revealed::None),
    entry("shot-2x1", SHOT, 0xd078, Revealed::None),
    entry("shot-1x2", SHOT, 0xd07c, Revealed::None),
    entry("shot-2x2", SHOT, 0xd080, Revealed::None),
    entry(
        "power-bomb-regrows",
        POWER_BOMB,
        0xd084,
        Revealed::List(REVEAL_POWER_BOMB),
    ),
    entry(
        "power-bomb",
        POWER_BOMB,
        0xd088,
        Revealed::List(REVEAL_POWER_BOMB),
    ),
    entry(
        "super-regrows",
        SUPER_MISSILE,
        0xd08c,
        Revealed::List(REVEAL_SUPER),
    ),
    entry("super", SUPER_MISSILE, 0xd090, Revealed::List(REVEAL_SUPER)),
    bomb("bomb-1x1-regrows", 0xd098),
    bomb("bomb-2x1-regrows", 0xd09c),
    bomb("bomb-1x2-regrows", 0xd0a0),
    bomb("bomb-2x2-regrows", 0xd0a4),
    bomb("bomb-1x1", 0xd0a8),
    bomb("bomb-2x1", 0xd0ac),
    bomb("bomb-1x2", 0xd0b0),
    bomb("bomb-2x2", 0xd0b4),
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

    fn script_positions(&self, id: ReactionId, script: Script) -> Option<&Vec<Vec<u16>>> {
        let [broken, revealed, touched] = self.positions.get(usize::from(id.0))?;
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

impl PatternCursor {
    const fn place(&self) -> Place {
        Place::new(PLM_BANK, self.at)
    }

    const fn step_word(&mut self) {
        let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(self.at, 2);
        self.at = value.get();
    }

    fn follow(&mut self, next: u16) {
        let [x, y] = next.to_le_bytes();
        self.offset = Pair {
            x: i16::from(x.cast_signed()),
            y: i16::from(y.cast_signed()),
        };
        self.step_word();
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
        let mut cells = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let block = read.word(self.place())?;
            cells.push(pattern_cell(block).ok_or_else(|| read.refused(Why::Unknown))?);
            self.step_word();
        }
        Ok(PatternLine {
            offset: self.offset,
            direction,
            cells,
        })
    }
}

fn pattern_cell(block: u16) -> Option<PatternCell> {
    let becomes = match block >> TYPE_SHIFT {
        0x0 => Becomes::Air,
        0xb => Becomes::Block(ReactsTo::Touches),
        0xc => Becomes::Block(ReactsTo::Shots),
        0xf => Becomes::Block(ReactsTo::Bombs),
        0x5 => Becomes::StandIn(StandInWay::Across),
        0xd => Becomes::StandIn(StandInWay::Down),
        _ => return None,
    };
    Some(PatternCell {
        becomes,
        look: look(block)?,
    })
}

fn pattern(read: Reader<'_>, at: u16) -> Result<Vec<PatternLine>, Refused> {
    let mut lines = Vec::new();
    let mut cursor = PatternCursor {
        offset: Pair { x: 0, y: 0 },
        at,
    };
    loop {
        lines.push(cursor.line(read)?);
        let next = read.word(cursor.place())?;
        if next == DRAW_END {
            return Ok(lines);
        }
        cursor.follow(next);
    }
}

fn first_wait(read: Reader<'_>, source: Option<u16>) -> Result<Frames, Refused> {
    match source {
        Some(at) => content_frames(read.word(Place::new(PLM_BANK, at))?)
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

fn read_next_word(read: Reader<'_>, location: Place) -> Result<u16, Refused> {
    let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(location.offset, 2);
    read.word(Place::new(location.bank, value.get()))
}

impl Instruction {
    fn read(read: Reader<'_>, location: Place) -> Result<Self, Refused> {
        let word = read.word(location)?;
        if word == op::GO_TO {
            read_next_word(read, location).map(Self::Jump)
        } else if let Some(offer) = crate::audio::block_offer(read, location, word)? {
            Ok(Self::Advance {
                step: Step::Signal(offer),
                bytes: 3,
            })
        } else if op::REGROW.contains(&word) {
            Ok(Self::Advance {
                step: Step::Family(OwnStep::Regrow),
                bytes: 2,
            })
        } else if word == op::END {
            Ok(Self::End)
        } else if word < INSTRUCTION {
            let hold = content_frames(word).ok_or_else(|| read.refused(Why::Range))?;
            let draw = read_next_word(read, location)?;
            Ok(Self::Advance {
                step: Step::Show {
                    shows: pattern(read, draw)?,
                    hold,
                },
                bytes: 4,
            })
        } else {
            Err(read.refused(Why::Unknown))
        }
    }
}

struct ScriptWalk {
    seen: Vec<u16>,
    leading: Vec<u16>,
    result: ImportedScript,
    cursor: u16,
}

impl ScriptWalk {
    const fn start(cursor: u16) -> Self {
        Self {
            seen: Vec::new(),
            leading: Vec::new(),
            result: ImportedScript::EMPTY,
            cursor,
        }
    }

    fn instruction(&mut self, read: Reader<'_>) -> Result<Instruction, Refused> {
        let cursor = self.cursor;
        if self.seen.contains(&cursor) {
            Err(read.refused(Why::Layout))
        } else {
            self.seen.push(cursor);
            self.leading.push(cursor);
            Instruction::read(read, Place::new(PLM_BANK, cursor))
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

    fn advance(&mut self, step: Step<Blocks>, bytes: u16) {
        self.append(step);
        let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(self.cursor, bytes);
        self.cursor = value.get();
    }

    const fn jump(&mut self, destination: u16) {
        self.cursor = destination;
    }

    fn finish(mut self) -> ImportedScript {
        self.append(Step::End);
        self.result
    }
}

fn script(read: Reader<'_>, at: u16) -> Result<ImportedScript, Refused> {
    let mut walk = ScriptWalk::start(at);
    loop {
        match walk.instruction(read)? {
            Instruction::Jump(destination) => walk.jump(destination),
            Instruction::Advance { step, bytes } => walk.advance(step, bytes),
            Instruction::End => return Ok(walk.finish()),
        }
    }
}

fn list(read: Reader<'_>, plm: u16) -> Result<u16, Refused> {
    read_next_word(read, Place::new(PLM_BANK, plm))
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
    let mut plms = std::array::repeat(None);
    let area_table = read.word(Place::new(
        COLLISION_BANK,
        areas.address.wrapping_add(area.wrapping_mul(2)),
    ))?;
    let area_source = BtsTable {
        address: area_table,
        entries: areas.entries,
    };
    for (position, plm) in plms.iter_mut().enumerate() {
        let bts = u8::try_from(position).map_err(|_| read.refused(Why::Range))?;
        let table = if bts & AREA_TABLE == 0 {
            common
        } else {
            area_source
        };
        let index = bts & !AREA_TABLE;
        if index < table.entries {
            *plm = Some(read.word(Place::new(
                COLLISION_BANK,
                table.address.wrapping_add(u16::from(index).wrapping_mul(2)),
            ))?);
        }
    }
    Ok(plms)
}

fn resolve_tables(read: Reader<'_>, places: &Places) -> Result<Tables, Refused> {
    let mut tables = Tables::default();
    for area in (0_u16..).take(AREAS) {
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
        tables.special.push(special.map(|plm| {
            plm.and_then(|entry| match entry {
                SCROLL_TOUCH => Some(Mark::Scroll),
                _ => places.mark_of(entry, MetAs::Crumble),
            })
        }));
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
        tables.special_bombed.push(bombed.map(|plm| match plm {
            Some(kind) if NOTHING.contains(&kind) => OtherMetAs::Crumble,
            _ => OtherMetAs::NoFamily,
        }));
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
        tables
            .shootable
            .push(shootable.map(|plm| plm.and_then(|entry| places.mark_of(entry, MetAs::Shot))));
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
        tables.inside.push(inside.map(|plm| match plm {
            Some(kind) if INSIDE_NOTHING.contains(&kind) => Inside::HoldsPlace,
            _ => Inside::HoldsNoPlace,
        }));
    }
    for index in 0..u16::from(table::BOMBABLE_ENTRIES) {
        let plm = read.word(Place::new(
            COLLISION_BANK,
            table::BOMBABLE.wrapping_add(index.wrapping_mul(2)),
        ))?;
        tables.bombable.push(
            places
                .mark_of(plm, MetAs::Bomb)
                .unwrap_or(Mark::Other(OtherMetAs::NoFamily)),
        );
    }
    Ok(tables)
}

pub struct PlacedReactions {
    pub reactions: Reactions,
    pub places: Places,
}

pub fn load(rom: Lorom<'_>) -> Result<Reactions, Refused> {
    load_with_places(rom).map(|placed| placed.reactions)
}

pub fn load_with_places(rom: Lorom<'_>) -> Result<PlacedReactions, Refused> {
    let mut places = Places::default();
    for (entry, index) in ENTRIES.iter().zip(0..=u16::MAX) {
        let id = ReactionId(index);
        if let Some(plm) = entry.touched {
            places.plms.push(PlmReaction {
                plm,
                runs: Runs::Script(id, Script::Touched),
            });
        }
        places.plms.push(PlmReaction {
            plm: entry.plm,
            runs: Runs::Script(id, Script::Broken),
        });
    }
    places.plms.extend(
        [REVEAL_1X1, REVEAL_2X1, REVEAL_1X2, REVEAL_2X2, REVEAL_SPEED]
            .into_iter()
            .map(|plm| PlmReaction {
                plm,
                runs: Runs::RevealedOfMark,
            })
            .chain(
                NOTHING
                    .into_iter()
                    .chain([SCROLL_TOUCH])
                    .map(|plm| PlmReaction {
                        plm,
                        runs: Runs::Hold,
                    }),
            ),
    );
    let tables = resolve_tables(Reader::new(rom, "block collision tables"), &places)?;
    let mut all = Vec::with_capacity(ENTRIES.len());
    for entry in &ENTRIES {
        let read = Reader::new(rom, entry.name);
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
        if entry.setup.family == Family::Bomb
            && !matches!(broken.program.0.first(), Some(Step::Signal(_)))
        {
            Err(read.refused(Why::Layout))
        } else {
            Ok(())
        }?;
        let whole_look = match entry.setup.whole_look {
            Some(at) => Some(
                whole_look(read.word(Place::new(PLM_BANK, at))?)
                    .ok_or_else(|| read.refused(Why::Layout))?,
            ),
            None => None,
        };
        let mut scripts = EnumMap::from_fn(|_| Program(Vec::new()));
        scripts[Script::Broken] = broken.program;
        scripts[Script::Revealed] = revealed.program;
        scripts[Script::Touched] = touched.program;
        let rows = tilemap::block_program::Reaction {
            family: entry.setup.family,
            whole_look,
            first_wait: first_wait(read, entry.setup.first_wait)?,
            scripts,
        };
        if whole_look.is_none()
            && [Script::Broken, Script::Revealed, Script::Touched]
                .into_iter()
                .any(|script| rows.regrows(script))
        {
            Err(read.refused(Why::Layout))
        } else {
            Ok(())
        }?;
        let admitted = rows.admit([]).map_err(|_| read.refused(Why::Range))?;
        all.push(Reaction {
            name: entry.name.to_owned(),
            rows: admitted,
        });
        places
            .positions
            .push([broken.positions, revealed.positions, touched.positions]);
    }
    Ok(PlacedReactions {
        reactions: Reactions::new(all, tables),
        places,
    })
}

#[cfg(test)]
mod tests;
