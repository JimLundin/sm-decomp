//! Reads reacting-block scripts and the collision tables that assign their room marks.

use data::blocks::{
    Becomes, Family, Flip, Look, Mark, MetAs, OtherMetAs, Pair, PatternCell, Picture, Reaction,
    ReactionId, Reactions, Script, Sound, Step, Tables,
};

use crate::rom::{AddressError, Lorom, RomAddress};

/// Why the importer refuses the reactions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A read outside the image.
    Address(AddressError),
    /// A list holds an instruction the format has no step for.
    Instruction(RomAddress),
    /// A draw writes a block type the format has no pattern cell for.
    Pattern(RomAddress),
    /// A list runs back on itself.
    Loop(RomAddress),
    /// A show of 0 frames, or more than 32,767.
    ShowFrames(RomAddress),
    /// A whole look with a flip, which the spec's whole look (a picture) can't hold.
    FlippedWholeLook(RomAddress),
    /// A bomb block's `broken` script that doesn't begin with a sound, which a bomb's start
    /// skips three bytes of (LEGACY).
    BombWithoutSound(&'static str),
}

impl From<AddressError> for Refused {
    fn from(error: AddressError) -> Self {
        Self::Address(error)
    }
}

/// The PLMs' bank.
const PLM_BANK: u8 = 0x84;
/// The block collision tables' bank.
const COLLISION_BANK: u8 = 0x94;

/// A cell's ten bits of picture, then its two flips, then its block type.
const PICTURE: u16 = 0x03ff;
const FLIP_ACROSS: u16 = 0x0400;
const FLIP_DOWN: u16 = 0x0800;
const TYPE_SHIFT: u16 = 12;
/// A draw instruction's header: bit 15 a column, else a row; the low byte its count.
const COLUMN: u16 = 0x8000;
/// A BTS's high bit: the area's table rather than the common one.
const AREA_TABLE: u8 = 0x80;
/// The word that ends a draw instruction.
const DRAW_END: u16 = 0;
/// A word below this in a list is a draw's frames.
const INSTRUCTION: u16 = 0x8000;
/// The most frames a show may wait: the spec allows 1 to 32,767.
const MOST_FRAMES: u16 = 0x7fff;
/// A spawn's first wait (`$84:84C5`): one frame, unless the setup sets another.
const SPAWN_WAIT: u16 = 1;

/// Instructions of the lists (bank $84 log).
mod op {
    // Go to (`$84:8724`).
    pub const GO_TO: u16 = 0x8724;
    // Draw the PLM's block, its respawn block written back (`$84:8B17`, `$84:8B05`).
    pub const REGROW: [u16; 2] = [0x8b17, 0x8b05];
    // Delete (`$84:86BC`).
    pub const END: u16 = 0x86bc;
    // Queue a sound: its library and queue limit (`$84:8C07`.., `$84:8C7C`).
    pub const SOUNDS: [(u16, u8, u16); 5] = [
        (0x8c07, 1, 6),
        (0x8c10, 2, 6),
        (0x8c19, 3, 6),
        (0x8c46, 2, 3),
        (0x8c7c, 2, 1),
    ];
}

/// The PLMs that react to nothing and only hold their place until the next pass (`$84:B62F`,
/// `$B633`, `$B653`..`$B65B`).
const NOTHING: [u16; 5] = [0xb62f, 0xb633, 0xb653, 0xb657, 0xb65b];
/// The PLMs a cell she is inside holds a place with (`$94:9B16`'s area tables).
const INSIDE_NOTHING: [u16; 4] = [0xb62f, 0xb653, 0xb657, 0xb65b];
/// The scroll block touch PLM (`$84:B6FF`).
const SCROLL_TOUCH: u16 = 0xb6ff;

/// The setups that start this part's reactions, with their family, where the whole look is
/// in their code (the operand of the `ORA` that builds the respawn block) and where a first
/// wait other than a spawn's is (`LDA #n` before the timer's store).
struct Setup {
    family: Family,
    whole_look: Option<u16>,
    first_wait: Option<u16>,
}

/// The crumble blocks' setup (`$84:CE37`).
const CRUMBLE: Setup = Setup {
    family: Family::Crumble,
    whole_look: Some(0xce4d),
    first_wait: Some(0xce5b),
};
/// The speed blocks' (`$84:CDEA`).
const SPEED: Setup = Setup {
    family: Family::Speed,
    whole_look: Some(0xce29),
    first_wait: None,
};
/// The bomb blocks' hit setup (`$84:CEDA`), whose whole look its touched setup's (`$84:CE83`)
/// shares.
const BOMB_HIT: Setup = Setup {
    family: Family::Bomb,
    whole_look: Some(0xceff),
    first_wait: None,
};
/// The shot blocks that grow back (`$84:CE6B`) and those that keep their look (`$84:B3C1`).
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
/// The power bomb blocks' (`$84:CF2E`) and the super missile blocks' (`$84:CF67`).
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

/// Each reaction: its name, its setup, the PLM that runs its `broken` script, and where its
/// `revealed` and `touched` scripts come from.
struct Entry {
    name: &'static str,
    setup: Setup,
    plm: u16,
    revealed: Revealed,
    /// A bomb block's: the PLM its touch spawns, whose list is its `touched` script; its
    /// `broken` script is then the hit's, `plm`.
    touched: Option<u16>,
}

/// Where a reaction's `revealed` script is.
#[derive(Clone, Copy)]
enum Revealed {
    /// It has none.
    None,
    /// The list of this bombed special block PLM, by its shape.
    Plm(u16),
    /// This list.
    List(u16),
}

/// Each bombed special block's PLM, by the shape it reveals.
const REVEAL_1X1: u16 = 0xcffc;
const REVEAL_2X1: u16 = 0xd000;
const REVEAL_1X2: u16 = 0xd004;
const REVEAL_2X2: u16 = 0xd008;
const REVEAL_SPEED: u16 = 0xd024;
/// The power bomb blocks' and the super missile blocks' revealed lists (`$84:C91C`, `$C922`).
const REVEAL_POWER_BOMB: u16 = 0xc91c;
const REVEAL_SUPER: u16 = 0xc922;

/// A bomb block's hit PLM lies this far past its touch PLM (`$94:A012` against `$94:936B`).
const BOMB_HIT_AFTER: u16 = 0x20;

/// A reaction entry.
const fn entry(name: &'static str, setup: Setup, plm: u16, revealed: Revealed) -> Entry {
    Entry {
        name,
        setup,
        plm,
        revealed,
        touched: None,
    }
}

/// A bomb block's entry: its touch PLM, and its hit PLM past it.
const fn bomb(name: &'static str, touch: u16) -> Entry {
    Entry {
        name,
        setup: BOMB_HIT,
        plm: touch.wrapping_add(BOMB_HIT_AFTER),
        revealed: Revealed::None,
        touched: Some(touch),
    }
}

/// This part's reactions, by their PLMs.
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

/// The block collision tables (bank $94 log): the PLM each class of cell spawns, by its BTS
/// below 80h, and the area tables' pointers for the BTS from 80h.
mod table {
    // Special cells' touch (`$94:9139`) and its area tables (`$94:92E9`).
    pub const SPECIAL: u16 = 0x9139;
    pub const SPECIAL_AREAS: u16 = 0x92e9;
    // Special blocks' blast (`$94:9DA4`) and its area tables (`$94:9E44`).
    pub const SPECIAL_BOMBED: u16 = 0x9da4;
    pub const SPECIAL_BOMBED_AREAS: u16 = 0x9e44;
    // Shootable cells' (`$94:9EA6`) and their area tables (`$94:9FC6`).
    pub const SHOOTABLE: u16 = 0x9ea6;
    pub const SHOOTABLE_AREAS: u16 = 0x9fc6;
    // Bombable cells' touch (`$94:936B`), 16 entries.
    pub const BOMBABLE: u16 = 0x936b;
    pub const BOMBABLE_ENTRIES: u8 = 0x10;
    // Special air's inside area tables (`$94:9B06`).
    pub const INSIDE_AREAS: u16 = 0x9b06;
}

/// Which script of which reaction a PLM runs, for the record decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// This reaction's script.
    Script(ReactionId, Script),
    /// The `revealed` script of the reaction the cell's mark names (the bombed special blocks
    /// name only a shape).
    RevealedOfMark,
    /// A hold until the next pass: a touch of a scroll cell or of a cell marked `Nothing`.
    Hold,
}

/// Cartridge locations for the verification record decoder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// Which script each PLM runs.
    plms: Vec<(u16, Runs)>,
    /// For each script, the instruction and go-tos that lead to each step, in step order.
    positions: Vec<[Vec<Vec<u16>>; 3]>,
}

impl Places {
    /// What the PLM `plm` runs, if it is one of this part's.
    #[must_use]
    pub fn runs(&self, plm: u16) -> Option<Runs> {
        self.plms
            .iter()
            .find_map(|&(known, runs)| (known == plm).then_some(runs))
    }

    /// The PLM that runs `script` of reaction `id`: the PLM a place holding it has.
    #[must_use]
    pub fn plm_of(&self, id: ReactionId, script: Script) -> Option<u16> {
        self.plms
            .iter()
            .find_map(|&(plm, runs)| (runs == Runs::Script(id, script)).then_some(plm))
    }

    /// The step of `script` of reaction `id` a place whose list is at `position` runs next.
    #[must_use]
    pub fn step_at(&self, id: ReactionId, script: Script, position: u16) -> Option<usize> {
        let steps = self.script_positions(id, script)?;
        steps.iter().position(|leading| leading.contains(&position))
    }

    /// The list position of step `step` of `script` of reaction `id`: where a place that runs
    /// it next holds its list.
    #[must_use]
    pub fn position_of(&self, id: ReactionId, script: Script, step: usize) -> Option<u16> {
        self.script_positions(id, script)?
            .get(step)?
            .last()
            .copied()
    }

    fn script_positions(&self, id: ReactionId, script: Script) -> Option<&Vec<Vec<u16>>> {
        let scripts = self.positions.get(usize::from(id.0))?;
        Some(match script {
            Script::Broken => &scripts[0],
            Script::Revealed => &scripts[1],
            Script::Touched => &scripts[2],
        })
    }

    fn mark_of(&self, plm: u16, family: MetAs) -> Option<Mark> {
        if NOTHING.contains(&plm) {
            return Some(Mark::Nothing(family));
        }
        match self.runs(plm)? {
            Runs::Script(id, Script::Broken | Script::Touched) => Some(Mark::Reaction(id)),
            Runs::Script(_, Script::Revealed) | Runs::RevealedOfMark | Runs::Hold => None,
        }
    }
}

/// The areas the tables have a row for, the debug area last.
const AREAS: usize = 8;

/// A word of bank `bank` at `offset`.
fn word(rom: Lorom<'_>, bank: u8, offset: u16) -> Result<u16, Refused> {
    let bytes = rom.read(RomAddress::new(bank, offset), 2)?;
    match *bytes {
        [low, high] => Ok(u16::from_le_bytes([low, high])),
        _ => Err(Refused::Address(AddressError::PastEnd(RomAddress::new(
            bank, offset,
        )))),
    }
}

/// A byte of bank `bank` at `offset`.
fn byte(rom: Lorom<'_>, bank: u8, offset: u16) -> Result<u8, Refused> {
    let bytes = rom.read(RomAddress::new(bank, offset), 1)?;
    bytes
        .first()
        .copied()
        .ok_or_else(|| Refused::Address(AddressError::PastEnd(RomAddress::new(bank, offset))))
}

/// The look of a cell's word: its ten bits of picture, which always name one, and its flips.
fn look(word: u16) -> Option<Look> {
    let flip = match (word & FLIP_ACROSS != 0, word & FLIP_DOWN != 0) {
        (false, false) => Flip::None,
        (true, false) => Flip::Across,
        (false, true) => Flip::Down,
        (true, true) => Flip::Both,
    };
    Some(Look {
        picture: Picture::new(word & PICTURE)?,
        flip,
    })
}

/// The whole look of a setup's respawn word: its picture, which no setup flips.
fn whole_look(word: u16) -> Option<Picture> {
    look(word)
        .filter(|look| look.flip == Flip::None)
        .map(|look| look.picture)
}

/// The draw instruction at `at` (`$84:861E`): rows and columns of cells, each a block word
/// whose type says what the cell becomes.
fn pattern(rom: Lorom<'_>, at: u16) -> Result<Vec<PatternCell>, Refused> {
    let mut cells = Vec::new();
    let mut origin = Pair { x: 0_i16, y: 0_i16 };
    let mut cursor = at;
    loop {
        let header = word(rom, PLM_BANK, cursor)?;
        let column = header & COLUMN != 0;
        let [count, _] = header.to_le_bytes();
        cursor = cursor.wrapping_add(2);
        for index in 0..i16::from(count) {
            let block = word(rom, PLM_BANK, cursor)?;
            let becomes = match block >> TYPE_SHIFT {
                0x0 => Becomes::Air,
                0xb | 0xc | 0xf => Becomes::Block,
                0x5 => Becomes::StandInAcross,
                0xd => Becomes::StandInDown,
                _ => return Err(Refused::Pattern(RomAddress::new(PLM_BANK, cursor))),
            };
            let offset = if column {
                Pair {
                    x: origin.x,
                    y: origin.y.wrapping_add(index),
                }
            } else {
                Pair {
                    x: origin.x.wrapping_add(index),
                    y: origin.y,
                }
            };
            let look =
                look(block).ok_or_else(|| Refused::Pattern(RomAddress::new(PLM_BANK, cursor)))?;
            cells.push(PatternCell {
                offset,
                becomes,
                look,
            });
            cursor = cursor.wrapping_add(2);
        }
        if word(rom, PLM_BANK, cursor)? == DRAW_END {
            return Ok(cells);
        }
        let [x, y] = word(rom, PLM_BANK, cursor)?.to_le_bytes();
        origin = Pair {
            x: i16::from(i8::from_le_bytes([x])),
            y: i16::from(i8::from_le_bytes([y])),
        };
        cursor = cursor.wrapping_add(2);
    }
}

/// The script of the list at `at`, its go-tos followed, with each step's list positions.
fn script(rom: Lorom<'_>, at: u16) -> Result<(Vec<Step>, Vec<Vec<u16>>), Refused> {
    let mut steps = Vec::new();
    let mut positions = Vec::new();
    let mut leading = Vec::new();
    let mut seen = Vec::new();
    let mut cursor = at;
    loop {
        let place = RomAddress::new(PLM_BANK, cursor);
        if seen.contains(&cursor) {
            return Err(Refused::Loop(place));
        }
        seen.push(cursor);
        leading.push(cursor);
        let instruction = word(rom, PLM_BANK, cursor)?;
        let (step, length) = if instruction == op::GO_TO {
            cursor = word(rom, PLM_BANK, cursor.wrapping_add(2))?;
            continue;
        } else if let Some(&(_, library, queue_limit)) = op::SOUNDS
            .iter()
            .find(|&&(sound, _, _)| sound == instruction)
        {
            let number = byte(rom, PLM_BANK, cursor.wrapping_add(2))?;
            let sound = Sound {
                library,
                number,
                queue_limit,
            };
            (Step::Sound(sound), 3)
        } else if op::REGROW.contains(&instruction) {
            (Step::Regrow, 2)
        } else if instruction == op::END {
            (Step::End, 2)
        } else if instruction < INSTRUCTION {
            if !(1..=MOST_FRAMES).contains(&instruction) {
                return Err(Refused::ShowFrames(place));
            }
            let draw = word(rom, PLM_BANK, cursor.wrapping_add(2))?;
            let step = Step::Show {
                pattern: pattern(rom, draw)?,
                frames: instruction,
            };
            (step, 4)
        } else {
            return Err(Refused::Instruction(place));
        };
        let end = step == Step::End;
        steps.push(step);
        positions.push(core::mem::take(&mut leading));
        if end {
            return Ok((steps, positions));
        }
        cursor = cursor.wrapping_add(length);
    }
}

/// A PLM's instruction list: its header's second word.
fn list(rom: Lorom<'_>, plm: u16) -> Result<u16, Refused> {
    word(rom, PLM_BANK, plm.wrapping_add(2))
}

/// A table of PLMs by BTS: the common table for BTS below 80h (`common` entries), the area's
/// for 80h on (`per_area` entries).
fn by_bts(
    rom: Lorom<'_>,
    common: (u16, u8),
    areas: u16,
    per_area: u8,
    area: u16,
) -> Result<[Option<u16>; 256], Refused> {
    let mut plms = [None; 256];
    let area_table = word(
        rom,
        COLLISION_BANK,
        areas.wrapping_add(area.wrapping_mul(2)),
    )?;
    for (bts, plm) in (0_u8..=255).zip(plms.iter_mut()) {
        let (table, index, entries) = if bts & AREA_TABLE == 0 {
            (common.0, bts, common.1)
        } else {
            (area_table, bts & !AREA_TABLE, per_area)
        };
        if index < entries {
            *plm = Some(word(
                rom,
                COLLISION_BANK,
                table.wrapping_add(u16::from(index).wrapping_mul(2)),
            )?);
        }
    }
    Ok(plms)
}

/// Resolves the assigned entries to the marks the room loader uses.
fn resolve_tables(rom: Lorom<'_>, places: &Places) -> Result<Tables, Refused> {
    let mut tables = Tables::default();
    for area in (0_u16..).take(AREAS) {
        let special = by_bts(
            rom,
            (table::SPECIAL, 0x50),
            table::SPECIAL_AREAS,
            0x10,
            area,
        )?;
        tables.special.push(special.map(|plm| {
            plm.and_then(|plm| {
                if plm == SCROLL_TOUCH {
                    Some(Mark::Scroll)
                } else {
                    places.mark_of(plm, MetAs::Crumble)
                }
            })
        }));
        let bombed = by_bts(
            rom,
            (table::SPECIAL_BOMBED, 0x50),
            table::SPECIAL_BOMBED_AREAS,
            0x08,
            area,
        )?;
        tables
            .special_bombed
            .push(bombed.map(|plm| plm.is_some_and(|plm| NOTHING.contains(&plm))));
        let shootable = by_bts(
            rom,
            (table::SHOOTABLE, 0x50),
            table::SHOOTABLE_AREAS,
            0x08,
            area,
        )?;
        tables
            .shootable
            .push(shootable.map(|plm| plm.and_then(|plm| places.mark_of(plm, MetAs::Shot))));
        let inside = by_bts(rom, (0, 0), table::INSIDE_AREAS, 0x10, area)?;
        tables
            .inside
            .push(inside.map(|plm| plm.is_some_and(|plm| INSIDE_NOTHING.contains(&plm))));
    }
    for index in 0..u16::from(table::BOMBABLE_ENTRIES) {
        let plm = word(
            rom,
            COLLISION_BANK,
            table::BOMBABLE.wrapping_add(index.wrapping_mul(2)),
        )?;
        tables.bombable.push(
            places
                .mark_of(plm, MetAs::Bomb)
                .unwrap_or(Mark::Other(OtherMetAs::NoFamily)),
        );
    }
    Ok(tables)
}

/// The reactions and collision tables of the image.
///
/// # Errors
///
/// [`Refused`] for a list or table outside the image or a reaction the format cannot hold.
pub fn load(rom: Lorom<'_>) -> Result<Reactions, Refused> {
    load_with_places(rom).map(|(reactions, _)| reactions)
}

/// The reactions and collision tables, with the PLM and instruction locations for verification.
///
/// # Errors
///
/// [`Refused`] for a list or a table outside the image, or a reaction the format can't
/// hold.
pub fn load_with_places(rom: Lorom<'_>) -> Result<(Reactions, Places), Refused> {
    let mut places = Places::default();
    for (entry, index) in ENTRIES.iter().zip(0_u16..) {
        let id = ReactionId(index);
        if let Some(plm) = entry.touched {
            places.plms.push((plm, Runs::Script(id, Script::Touched)));
        }
        places
            .plms
            .push((entry.plm, Runs::Script(id, Script::Broken)));
    }
    for plm in [REVEAL_1X1, REVEAL_2X1, REVEAL_1X2, REVEAL_2X2, REVEAL_SPEED] {
        places.plms.push((plm, Runs::RevealedOfMark));
    }
    for plm in NOTHING.into_iter().chain([SCROLL_TOUCH]) {
        places.plms.push((plm, Runs::Hold));
    }
    let tables = resolve_tables(rom, &places)?;
    let mut all = Vec::with_capacity(ENTRIES.len());
    for entry in &ENTRIES {
        let (broken, broken_at) = script(rom, list(rom, entry.plm)?)?;
        let (touched, touched_at) = match entry.touched {
            Some(plm) => script(rom, list(rom, plm)?)?,
            None => (Vec::new(), Vec::new()),
        };
        let (revealed, revealed_at) = match entry.revealed {
            Revealed::None => (Vec::new(), Vec::new()),
            Revealed::Plm(plm) => script(rom, list(rom, plm)?)?,
            Revealed::List(at) => script(rom, at)?,
        };
        if entry.setup.family == Family::Bomb && !matches!(broken.first(), Some(Step::Sound(_))) {
            return Err(Refused::BombWithoutSound(entry.name));
        }
        let whole_look = match entry.setup.whole_look {
            Some(at) => Some(
                whole_look(word(rom, PLM_BANK, at)?)
                    .ok_or_else(|| Refused::FlippedWholeLook(RomAddress::new(PLM_BANK, at)))?,
            ),
            None => None,
        };
        let first_wait = match entry.setup.first_wait {
            Some(at) => word(rom, PLM_BANK, at)?,
            None => SPAWN_WAIT,
        };
        all.push(Reaction {
            name: entry.name,
            family: entry.setup.family,
            whole_look,
            first_wait,
            broken,
            touched,
            revealed,
        });
        places.positions.push([broken_at, revealed_at, touched_at]);
    }
    Ok((Reactions::new(all, tables), places))
}

#[cfg(test)]
mod tests;

// ROM sources (bank $84 and $94 logs): the setups `$84:CE37` (crumble, the first wait at
// `$84:CE5A`), `$84:CDEA` (speed), `$84:CE83` and `$84:CEDA` (bomb), `$84:CE6B` and `$84:B3C1`
// (shot), `$84:CF2E` (power bomb), `$84:CF67` (super missile); each builds its respawn block as
// `[block] & F000h | tile` (`$84:CE49`, `$84:CE25`, `$84:CEFB`, `$84:CE72`,
// `$84:CF4F`, `$84:CF88`), whose `ORA` operand is the whole look. The bombed special blocks
// `$84:CFFC`..`$84:D008` and `$84:D024`, the revealed lists `$84:C91C` and `$84:C922`.
