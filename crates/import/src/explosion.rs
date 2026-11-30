use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use core::num::{NonZeroU8, Wrapping};
use data::assets::explosion::{
    ArtSet, AsteroidContent, AsteroidField, BackdropContent, BackdropFrame, BurstGroup, BurstShow,
    BurstTrack, ColumnOffset, DrawingReference, ExplosionScene, MapDrawing, Pair, Palette,
    PictureColours, PieceOffset, SkyContent, SpacePalette, SpriteDrawing, Station,
    StationFlashStyle,
};
use data::assets::zebes::EffectContent;
use data::spritemap::Spritemap;
use enum_map::enum_map;
use types::program::{Frames, Program, Step, StepIndex, Times};

const SCENE: u8 = 0x8b;
const ART_BANK: u8 = 0x8c;

fn colour_group(read: Reader<'_>, value: u16) -> Result<u8, Refused> {
    if value & !0x0e00 != 0 {
        return Err(read.refused(Why::Layout));
    }
    u8::try_from(value >> 9).map_err(|_| read.refused(Why::Layout))
}

struct Drawings<'a> {
    read: Reader<'a>,
    sheet: SheetBuilder<'a>,
    pictures: Vec<(DrawingReference, Spritemap)>,
}

impl Drawings<'_> {
    fn drawing(&mut self, name: String, pointer: u16) -> Result<SpriteDrawing, Refused> {
        let read = self.read.record(&name);
        let id = self
            .sheet
            .drawing(Place::new(ART_BANK, pointer), read.name())?;
        let drawing = self
            .sheet
            .get(id)
            .ok_or_else(|| read.refused(Why::Unknown))?;
        let pieces = drawing
            .entries
            .iter()
            .map(|entry| {
                Ok(PieceOffset {
                    column: ColumnOffset::new(entry.x).ok_or_else(|| read.refused(Why::Layout))?,
                    row: entry.y.cast_signed(),
                })
            })
            .collect::<Result<_, Refused>>()?;
        let reference = DrawingReference(name);
        self.pictures.push((reference.clone(), drawing.clone()));
        Ok(SpriteDrawing { reference, pieces })
    }

    fn asteroid(
        &mut self,
        name: &str,
        init: u16,
        speed: u16,
        list: u16,
    ) -> Result<AsteroidContent, Refused> {
        let read = self.read.record(name);
        let init = Place::new(SCENE, init);
        let list = Place::new(SCENE, list);
        Ok(AsteroidContent {
            start: Pair {
                x: read.operand(init, 0xa9)?.cast_signed(),
                y: read.operand(read.advance(init, 6)?, 0xa9)?.cast_signed(),
            },
            speed: Wrapping(u32::from(read.operand(Place::new(SCENE, speed), 0x69)?)),
            drawing: self.drawing(name.to_owned(), read.word(read.advance(list, 2)?)?)?,
        })
    }

    fn track(&mut self, name: &str, list: u16) -> Result<BurstTrack, Refused> {
        let record = format!("station burst track {name}");
        let read = self.read.record(&record);
        let list = Place::new(SCENE, list);
        let mut at = list;
        let repeats = read.word(at)? == 0x94d6;
        let passes = if repeats {
            at = read.advance(at, 4)?;
            positive(read, read.word(read.advance(list, 2)?)?)?
        } else {
            NonZeroU8::MIN
        };
        let mut steps = Vec::new();
        let first = at;
        let mut duration = 0u32;
        let mut list = FrameList::new(read, at, 0, ART_BANK);
        while let Entry::Frame(frame) = list.entry()? {
            let frames = positive(read, frame.hold)?;
            duration = duration.saturating_add(u32::from(frames.get()));
            let look = if frame.picture.offset == 0 {
                BurstShow::Blank
            } else {
                BurstShow::Drawing(
                    self.drawing(format!("{name}-{}", steps.len()), frame.picture.offset)?,
                )
            };
            steps.push(Step::Show {
                shows: look,
                hold: Frames::new(u16::from(frames.get()))
                    .ok_or_else(|| read.refused(Why::Range))?,
            });
            if steps.len() > 128 {
                return Err(read.refused(Why::Range));
            }
        }
        let mut at = list.place();
        if repeats {
            if read.word(at)? != 0x94c3 || read.word(read.advance(at, 2)?)? != first.offset {
                return Err(read.refused(Why::Layout));
            }
            at = read.advance(at, 4)?;
        }
        if steps.is_empty()
            || duration.saturating_mul(u32::from(passes.get())) > 32_767
            || read.word(at)? != 0x9438
        {
            return Err(read.refused(Why::Layout));
        }
        if repeats {
            steps.push(Step::Repeat {
                from: StepIndex(0),
                times: Times::new(u16::from(passes.get()))
                    .ok_or_else(|| read.refused(Why::Range))?,
            });
        }
        steps.push(Step::End);
        Ok(BurstTrack {
            program: Program(steps),
            palette: PictureColours("bursts".into()),
        })
    }
}

fn positive(read: Reader<'_>, word: u16) -> Result<NonZeroU8, Refused> {
    u8::try_from(word)
        .ok()
        .and_then(NonZeroU8::new)
        .ok_or_else(|| read.refused(Why::Layout))
}

pub fn import(rom: Lorom<'_>) -> Result<Station, Refused> {
    let read = Reader::new(rom, "station explosion");
    let mut art = Drawings {
        read,
        sheet: SheetBuilder::new(read),
        pictures: Vec::new(),
    };
    let backdrop = BackdropContent {
        place: Pair {
            x: read.operand(Place::new(SCENE, 0xbfa5), 0xa9)?.cast_signed(),
            y: read.operand(Place::new(SCENE, 0xbfb9), 0xa9)?.cast_signed(),
        },
        drawings: enum_map! {
            BackdropFrame::First => art.drawing("space-first".into(), read.word(Place::new(SCENE, 0xcc5d))?)?,
            BackdropFrame::Second => art.drawing("space-second".into(), read.word(Place::new(SCENE, 0xcc59))?)?,
        },
    };
    let sky = SkyContent {
        asteroids: enum_map! {AsteroidField::Large => art.asteroid("large-asteroids", 0xbf22, 0xbf39, 0xcc3f)?, AsteroidField::Small => art.asteroid("small-asteroids", 0xbf76, 0xbf8d, 0xcc4f)?},
        backdrop,
        palette: PictureColours("sky".into()),
    };
    let tracks = enum_map! {
        BurstGroup::First => art.track("first",0xccdb)?,
        BurstGroup::Middle => art.track("middle",0xccf5)?,
        BurstGroup::Last => art.track("last",0xcd1b)?,
        BurstGroup::Final => art.track("final",0xce1b)?,
    };
    let (light, navigation) = crate::zebes::navigation_light(rom)?;
    let scene = ExplosionScene {
        art: ArtSet("station".into()),
        space_palette: SpacePalette("navigation".into()),
        navigation_light: light,
        flash_style: StationFlashStyle("station".into()),
        ship_front: MapDrawing("ship-front".into()),
        empty_drawing: MapDrawing("empty".into()),
        pivot: Pair {
            x: read.operand(Place::new(SCENE, 0xc23a), 0xa9)?.cast_signed(),
            y: read.operand(Place::new(SCENE, 0xc242), 0xa9)?.cast_signed(),
        },
        sky,
        tracks,
    };
    let maps = read.decompressed(Place::new(0x96, 0xfe69))?;
    let region = |range| {
        maps.get(range)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| read.refused(Why::Layout))
    };
    let mut station_map = region(0x600..0xc00)?;
    let empty = read
        .bytes(Place::new(0x8b, 0xc1b8), 1)?
        .first()
        .copied()
        .ok_or_else(|| read.refused(Why::Layout))?;
    station_map.resize(0x4000, empty);
    let mut sprite_tiles = read.decompressed(Place::new(0x96, 0xd10a))?;
    sprite_tiles.truncate(0x4000);
    let common = read.bytes(Place::new(0x9a, 0xd200), 0x1a00)?;
    sprite_tiles
        .get_mut(..common.len())
        .ok_or_else(|| read.refused(Why::Layout))?
        .copy_from_slice(common);
    let plane_tiles = read
        .decompressed(Place::new(0x95, 0xa82f))?
        .get(..0x4000)
        .ok_or_else(|| read.refused(Why::Layout))?
        .to_vec();
    if sprite_tiles.len() != 0x4000 {
        return Err(read.refused(Why::Layout));
    }
    let palette = Palette(
        read.record("station palette")
            .colours(Place::new(ART_BANK, 0xe5e9))?,
    );
    Ok(Station {
        scene,
        station_map,
        ship_front: region(0..0x300)?,
        ship_back: region(0x300..0x600)?,
        empty_map: region(0xc00..0xf00)?,
        plane_tiles,
        sprite_tiles,
        drawings: art.pictures,
        colours: vec![
            (
                PictureColours("sky".into()),
                colour_group(read, read.operand(Place::new(SCENE, 0xbfbf), 0xa9)?)?,
            ),
            (
                PictureColours("bursts".into()),
                colour_group(read, read.operand(Place::new(SCENE, 0xc464), 0xa9)?)?,
            ),
        ],
        palette,
        effects: EffectContent::from([(light, navigation)]),
    })
}
