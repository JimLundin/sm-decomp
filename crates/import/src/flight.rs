use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use crate::zebes::ENGINE;
use data::assets::art::Cell;
use data::assets::flight::{
    Art, CeresFlight, Drift, Drifter, Keystroke, LabelPlace, PlaneAngle, PlaneZoom, RushSpeed,
    Scene, SceneSetup, SceneTurn, SpriteColourRows, SpriteLooks, SpritePlacement, SpriteSet,
    SpriteWrap, TypedLetter, VortexLook, WholePlace,
};
use data::assets::zebes::ColourEffectRef;
use data::spritemap::{SpriteFigure, Spritemap};
use enum_map::EnumMap;
use std::collections::BTreeMap;
use types::program::clip::Clip;
use types::program::{Frames, Program, Step, StepIndex};

const NAVIGATION: ColourEffectRef = ColourEffectRef(5);
const CODE: u8 = 0x8b;
const LABEL: u8 = 0x8c;

const LOAD: u8 = 0xa9;
const ADD: [u8; 2] = [0x18, 0x69];
const SUBTRACT: [u8; 2] = [0x38, 0xe9];
const MASK: u8 = 0x29;
const WRAP_MASK: u16 = 0x01ff;
const STORE: u8 = 0x9d;

const SETUP_ORIGIN: [u16; 2] = [0xbd82, 0xbd8a];
const SETUP_PLANE: [u16; 2] = [0xbd92, 0xbd98];
const SETUP_ANGLE: u16 = 0xbd9e;
const SETUP_ZOOM: u16 = 0xbda4;
const STARS_SPEED: u16 = 0xbe83;
const STARS_PLACE: [u16; 2] = [0xbe89, 0xbe8f];

const TURN_PLANE: [u16; 2] = [0xbe29, 0xbe2f];
const TURN_ANGLE: u16 = 0xbe35;

struct Placed {
    place: [u16; 2],
    drift: u16,
}

const fn placed(kind: Drifter) -> Placed {
    match kind {
        Drifter::LargeAsteroids => Placed {
            place: [0xbf22, 0xbf28],
            drift: 0xbf38,
        },
        Drifter::Station => Placed {
            place: [0xbf4c, 0xbf52],
            drift: 0xbf62,
        },
        Drifter::SmallAsteroids => Placed {
            place: [0xbf76, 0xbf7c],
            drift: 0xbf8c,
        },
        Drifter::DistantStars => Placed {
            place: [0xbea2, 0xbea8],
            drift: 0xbfc9,
        },
    }
}

const VORTEX_PLACE: [u16; 2] = [0xbfb3, 0xbfb9];
const VORTEX_DRIFT: u16 = 0xbfc9;
const VORTEX_LIST: u16 = 0xcc57;
const GOTO: u16 = 0x94bc;
const WRAP_AT: usize = 13;

const LABEL_OBJECT: u16 = 0xcf69;
const LIST_AT: usize = 4;
const SKIP_IF_ENGLISH: u16 = 0xc096;
const FINISH: u16 = 0xc0a2;
const STEP: usize = 6;
const MAX_STEPS: usize = 64;
const DRAW_TILES: u16 = 0x88b7;
const DRAW_NOTHING: u16 = 0x8849;

#[must_use]
pub const fn letter(word: u16) -> Option<char> {
    let data::assets::art::TileRef(tile) = crate::art::cell(word).tile;
    match tile {
        0x1ed => Some('S'),
        0x1ee => Some('P'),
        0x1ef => Some('A'),
        0x1f7 => Some('C'),
        0x1f8 => Some('E'),
        0x1f9 => Some('O'),
        0x1fa => Some('L'),
        0x1fb => Some('N'),
        0x1b9 => Some('Y'),
        _ => None,
    }
}

fn drifter_placement(read: Reader<'_>, kind: Drifter) -> Result<Option<SpritePlacement>, Refused> {
    let placed = placed(kind);
    let name = format!("Ceres flight {kind:?}");
    placement(read.record(&name), placed.place, placed.drift).map(Some)
}

fn picture(rom: Lorom<'_>, letters: LetterCells) -> Result<Art, Refused> {
    use crate::explosion::{space_sprites, sprite_sheet, station_palette};
    use crate::zebes::{EffectEntry, effect_content, engine_accent, light_program};

    let read = Reader::new(rom, "Ceres flight picture");
    let accent = read.operand(RomAddress::new(CODE, 0xbe65), 0xa0)?;
    let light = read.operand(RomAddress::new(CODE, 0xbe6c), 0xa0)?;
    Ok(Art {
        letters,
        sprite_tiles: sprite_sheet(read, &space_sprites(read)?)?,
        palette: station_palette(read)?,
        effects: effect_content(Vec::from([
            EffectEntry {
                reference: ENGINE,
                effect: engine_accent(read.record("Ceres engine accent"), accent)?,
            },
            EffectEntry {
                reference: NAVIGATION,
                effect: light_program(read.record("Ceres navigation light"), light)?,
            },
        ])),
    })
}

pub fn import(rom: Lorom<'_>) -> Result<Scene, Refused> {
    read_scene(rom, &mut LetterCells::new())
}

pub(crate) fn content(rom: Lorom<'_>) -> Result<CeresFlight, Refused> {
    let mut letters = LetterCells::new();
    let scene = read_scene(rom, &mut letters)?;
    Ok(CeresFlight {
        scene,
        art: picture(rom, letters)?,
    })
}

type LetterCells = BTreeMap<char, Cell>;

fn read_scene(rom: Lorom<'_>, letters: &mut LetterCells) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "Ceres flight setup");
    let origin = place(read, SETUP_ORIGIN)?;
    let zoom = PlaneZoom::new(load(read, SETUP_ZOOM)?).ok_or_else(|| read.refused(Why::Range))?;
    let setup = SceneSetup {
        angle: angle(read, SETUP_ANGLE)?,
        zoom,
        plane: place(read, SETUP_PLANE)?,
        stars: place(read, STARS_PLACE)?,
        speed: RushSpeed(load(read, STARS_SPEED)?.cast_signed()),
    };
    let turn_reader = read.record("Ceres flight turn");
    let turn_angle = angle(turn_reader, TURN_ANGLE)?;
    let turn_plane = place(turn_reader, TURN_PLANE)?;
    let vortex_place = Some(placement(
        turn_reader.record("Ceres flight vortex"),
        VORTEX_PLACE,
        VORTEX_DRIFT,
    )?);
    let turn = SceneTurn {
        engine_accent: ENGINE,
        navigation_light: NAVIGATION,
        angle: turn_angle,
        plane: turn_plane,
        sprites: EnumMap::try_from_fn(|kind| drifter_placement(turn_reader, kind))?,
        vortex: vortex_place,
    };
    let pictures = sprite_pictures(rom)?;
    Ok(Scene {
        origin,
        setup,
        turn,
        label: label(turn_reader.record("Ceres flight label"), letters)?,
        vortex: vortex(turn_reader.record("Ceres flight vortex program"))?,
        looks: looks(turn_reader.record("Ceres flight drawings"), &pictures)?,
        colours: colours(&pictures),
    })
}

fn placement(read: Reader<'_>, at: [u16; 2], routine: u16) -> Result<SpritePlacement, Refused> {
    Ok(SpritePlacement {
        place: place(read, at)?,
        drift: drift(read, routine)?,
        wrap: wrap(read, routine)?,
    })
}

struct SpriteArt {
    map: Spritemap,
    colours: SpriteSet,
}

struct SpritePictures {
    rushing: SpriteArt,
    large_asteroids: SpriteArt,
    station: SpriteArt,
    small_asteroids: SpriteArt,
    vortex: SpriteArt,
    distant_stars: SpriteArt,
    alternate_vortex: Spritemap,
}

impl SpritePictures {
    const fn drifting(&self, kind: Drifter) -> &SpriteArt {
        match kind {
            Drifter::Station => &self.station,
            Drifter::SmallAsteroids => &self.small_asteroids,
            Drifter::LargeAsteroids => &self.large_asteroids,
            Drifter::DistantStars => &self.distant_stars,
        }
    }

    const fn vortex_look(&self, look: VortexLook) -> &Spritemap {
        match look {
            VortexLook::First => &self.vortex.map,
            VortexLook::Second => &self.alternate_vortex,
        }
    }
}

fn look(read: Reader<'_>, map: &Spritemap) -> Result<SpriteFigure, Refused> {
    map.figure().ok_or_else(|| read.refused(Why::Layout))
}

fn looks(read: Reader<'_>, pictures: &SpritePictures) -> Result<SpriteLooks, Refused> {
    let drifting = EnumMap::try_from_fn(|kind| look(read, &pictures.drifting(kind).map))?;
    let vortex = EnumMap::try_from_fn(|shown| look(read, pictures.vortex_look(shown)))?;
    Ok(SpriteLooks {
        rushing_stars: look(read, &pictures.rushing.map)?,
        drifting,
        vortex,
    })
}

fn colours(pictures: &SpritePictures) -> SpriteColourRows {
    SpriteColourRows {
        rushing_stars: pictures.rushing.colours,
        drifting: EnumMap::from_fn(|kind| pictures.drifting(kind).colours),
        vortex: pictures.vortex.colours,
    }
}

fn load_map(reader: Reader<'_>, list: u16, offset: usize) -> Result<Spritemap, Refused> {
    let pointer = reader.word(reader.advance(RomAddress::new(CODE, list), offset)?)?;
    let map = reader.spritemap(RomAddress::new(LABEL, pointer))?;
    if map.entries.is_empty() || map.entries.len() > 128 {
        Err(reader.refused(Why::Layout))
    } else {
        Ok(map)
    }
}

fn art(
    read: Reader<'_>,
    record: &str,
    list: u16,
    palette_address: u16,
) -> Result<SpriteArt, Refused> {
    let record_reader = read.record(record);
    let bits = load(record_reader, palette_address)?;
    let [_, high] = bits.to_le_bytes();
    if bits & !0x0e00 != 0 {
        Err(record_reader.refused(Why::Layout))
    } else {
        Ok(SpriteArt {
            map: load_map(record_reader, list, 2)?,
            colours: SpriteSet::new(high >> 1).ok_or_else(|| record_reader.refused(Why::Layout))?,
        })
    }
}

fn sprite_pictures(rom: Lorom<'_>) -> Result<SpritePictures, Refused> {
    let read = Reader::new(rom, "Ceres flight drawings");
    Ok(SpritePictures {
        rushing: art(read, "Ceres flight rushing", 0xcda3, 0xbe95)?,
        large_asteroids: art(read, "Ceres flight large asteroids", 0xce4b, 0xbf2e)?,
        station: art(read, "Ceres flight station", 0xcc47, 0xbf58)?,
        small_asteroids: art(read, "Ceres flight small asteroids", 0xcc4f, 0xbf82)?,
        vortex: art(read, "Ceres flight vortex", VORTEX_LIST, 0xbfbf)?,
        distant_stars: art(read, "Ceres flight distant stars", 0xcda3, 0xbeae)?,
        alternate_vortex: load_map(read.record("Ceres flight alternate vortex"), VORTEX_LIST, 6)?,
    })
}

fn vortex(read: Reader<'_>) -> Result<Program<Clip<VortexLook>>, Refused> {
    let first = RomAddress::new(CODE, VORTEX_LIST);
    let second = read.advance(first, 4)?;
    let back = read.advance(second, 4)?;
    if read.word(back)? != GOTO || read.word(read.advance(back, 2)?)? != VORTEX_LIST {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let hold = |at| {
        let word = read.word(at)?;
        if word & 0x8000 != 0 {
            Err(read.refused(Why::Layout))
        } else {
            Frames::new(word).ok_or_else(|| read.refused(Why::Range))
        }
    };
    Ok(Program(Vec::from([
        Step::Show {
            shows: VortexLook::First,
            hold: hold(first)?,
        },
        Step::Show {
            shows: VortexLook::Second,
            hold: hold(second)?,
        },
        Step::Goto(StepIndex(0)),
    ])))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LabelEnd {
    Reading,
    Finished,
}

struct LabelWalk<'a> {
    letters: &'a mut LetterCells,
    at: RomAddress,
    steps: Vec<Step<types::program::clip::Clip<Keystroke>>>,
    end: LabelEnd,
}

impl LabelWalk<'_> {
    fn turn(&mut self, read: Reader<'_>) -> Option<Result<(), Refused>> {
        if self.end == LabelEnd::Reading && self.steps.len() < MAX_STEPS {
            Some(self.take_turn(read))
        } else {
            None
        }
    }

    fn take_turn(&mut self, read: Reader<'_>) -> Result<(), Refused> {
        match read.word(self.at)? {
            FINISH => {
                self.steps.push(Step::End);
                self.end = LabelEnd::Finished;
                Ok(())
            }
            SKIP_IF_ENGLISH => {
                self.at = read.advance(self.at, 2 + STEP)?;
                Ok(())
            }
            hold @ 0..=0x7fff => self.show(read, hold),
            _ => Err(read.refused(Why::Unknown)),
        }
    }

    fn show(&mut self, read: Reader<'_>, hold: u16) -> Result<(), Refused> {
        let at = self.at;
        self.steps.push(Step::Show {
            shows: keystroke(
                read,
                self.letters,
                read.word(read.advance(at, 2)?)?,
                read.word(read.advance(at, 4)?)?,
            )?,
            hold: Frames::new(hold).ok_or_else(|| read.refused(Why::Range))?,
        });
        self.at = read.advance(at, STEP)?;
        Ok(())
    }

    fn finish(self, read: Reader<'_>) -> Result<Program<Clip<Keystroke>>, Refused> {
        match self.end {
            LabelEnd::Finished => Ok(Program(self.steps)),
            LabelEnd::Reading => Err(read.refused(Why::Layout)),
        }
    }
}

fn label(read: Reader<'_>, letters: &mut LetterCells) -> Result<Program<Clip<Keystroke>>, Refused> {
    let mut walk = LabelWalk {
        letters,
        at: RomAddress::new(
            LABEL,
            read.word(read.advance(RomAddress::new(CODE, LABEL_OBJECT), LIST_AT)?)?,
        ),
        steps: Vec::new(),
        end: LabelEnd::Reading,
    };
    std::iter::repeat(())
        .scan(&mut walk, |state, ()| state.turn(read))
        .collect::<Result<(), Refused>>()?;
    walk.finish(read)
}

fn keystroke(
    read: Reader<'_>,
    letters: &mut LetterCells,
    place: u16,
    drawing: u16,
) -> Result<Keystroke, Refused> {
    let drawing_place = RomAddress::new(LABEL, drawing);
    match read.word(drawing_place)? {
        DRAW_NOTHING => Ok(Keystroke::Pause),
        DRAW_TILES => typed_letter(read, letters, place, drawing_place),
        _ => Err(read.refused(Why::Unknown)),
    }
}

fn typed_letter(
    read: Reader<'_>,
    letters: &mut LetterCells,
    place: u16,
    drawing_place: RomAddress,
) -> Result<Keystroke, Refused> {
    if read.word(read.advance(drawing_place, 2)?)? == 0x0101 {
        let word = read.word(read.advance(drawing_place, 4)?)?;
        let letter = letter(word).ok_or_else(|| read.refused(Why::Unknown))?;
        bind_letter(read, letters, letter, crate::art::cell(word))?;
        let [column, row] = place.to_le_bytes();
        Ok(Keystroke::Letter(TypedLetter {
            letter,
            place: LabelPlace {
                column: column.into(),
                row: row.into(),
            },
        }))
    } else {
        Err(read.refused(Why::Unknown))
    }
}

fn bind_letter(
    read: Reader<'_>,
    letters: &mut LetterCells,
    letter: char,
    cell: Cell,
) -> Result<(), Refused> {
    if matches!(letters.insert(letter,cell),Some(prior) if prior!=cell) {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }
}

fn load(read: Reader<'_>, offset: u16) -> Result<u16, Refused> {
    read.operand(RomAddress::new(CODE, offset), LOAD)
}

fn angle(read: Reader<'_>, offset: u16) -> Result<PlaneAngle, Refused> {
    let [low, _] = load(read, offset)?.to_le_bytes();
    Ok(PlaneAngle(low))
}

fn place(read: Reader<'_>, [x, y]: [u16; 2]) -> Result<WholePlace, Refused> {
    Ok(WholePlace {
        x: load(read, x)?.cast_signed(),
        y: load(read, y)?.cast_signed(),
    })
}

fn drift(read: Reader<'_>, offset: u16) -> Result<Drift, Refused> {
    let place = RomAddress::new(CODE, offset);
    let code = read.array::<2>(place)?;
    let step = i32::from(read.word(read.advance(place, 2)?)?);
    match code {
        ADD => Ok(Drift(step)),
        SUBTRACT => Ok(Drift(step.saturating_neg())),
        _ => Err(read.refused(Why::Unknown)),
    }
}

fn wrap(read: Reader<'_>, offset: u16) -> Result<SpriteWrap, Refused> {
    let after = read.advance(RomAddress::new(CODE, offset), WRAP_AT)?;
    match read.byte(after)? {
        MASK => masked_wrap(read, after),
        STORE => Ok(SpriteWrap::RunsOn),
        _ => Err(read.refused(Why::Unknown)),
    }
}

fn masked_wrap(read: Reader<'_>, after: RomAddress) -> Result<SpriteWrap, Refused> {
    if read.word(read.advance(after, 1)?)? == WRAP_MASK {
        Ok(SpriteWrap::Wraps)
    } else {
        Err(read.refused(Why::Unknown))
    }
}

#[cfg(test)]
mod tests;
