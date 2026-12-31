use crate::art::{Depth, sheet};
use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use core::num::{NonZeroU8, Wrapping};
use data::assets::art::{AffineTileIndex, TileSheet};
use data::assets::explosion::{
    ArtSet, AsteroidContent, BackdropContent, BurstGroup, BurstShow, BurstTrack, DrawingReference,
    ExplosionScene, MapDrawing, Pair, Palette, PictureColours, SkyContent, SpacePalette,
    SpriteDrawing, SpriteSet, Station, StationFlashStyle, StationMap,
};
use data::assets::zebes::ColourEffectRef;
use enum_map::EnumMap;
use types::program::{Frames, Program, Step, StepIndex, Times};

const SCENE: u8 = 0x8b;
const ART_BANK: u8 = 0x8c;

fn scene_lda(read: Reader<'_>, at: u16) -> Result<u16, Refused> {
    read.operand(RomAddress::new(SCENE, at), 0xa9)
}

fn scene_word(read: Reader<'_>, at: u16) -> Result<u16, Refused> {
    read.word(RomAddress::new(SCENE, at))
}

fn colour_group(read: Reader<'_>, name: &str, value: u16) -> Result<PictureColours, Refused> {
    if value & !0x0e00 != 0 {
        Err(read.refused(Why::Layout))
    } else {
        let row = u8::try_from(value >> 9)
            .ok()
            .and_then(SpriteSet::new)
            .ok_or_else(|| read.refused(Why::Layout))?;
        Ok(PictureColours {
            name: name.into(),
            row,
        })
    }
}

#[derive(Clone, Copy)]
struct AsteroidSource {
    init: u16,
    speed: u16,
    list: u16,
}

struct Drawings<'a> {
    read: Reader<'a>,
    sheet: SheetBuilder,
}

impl Drawings<'_> {
    fn drawing(&mut self, name: String, pointer: u16) -> Result<SpriteDrawing, Refused> {
        let read = self.read.record(&name);
        let id = self
            .sheet
            .drawing(read, RomAddress::new(ART_BANK, pointer))?;
        let drawing = self
            .sheet
            .get(id)
            .ok_or_else(|| read.refused(Why::Unknown))?;
        let figure = drawing.figure().ok_or_else(|| read.refused(Why::Layout))?;
        Ok(SpriteDrawing {
            reference: DrawingReference(name),
            figure,
        })
    }

    fn asteroid(&mut self, name: &str, source: AsteroidSource) -> Result<AsteroidContent, Refused> {
        let AsteroidSource { init, speed, list } = source;
        let read = self.read.record(name);
        let init_place = RomAddress::new(SCENE, init);
        let list_place = RomAddress::new(SCENE, list);
        Ok(AsteroidContent {
            start: Pair {
                x: read.operand(init_place, 0xa9)?.cast_signed(),
                y: read
                    .operand(read.advance(init_place, 6)?, 0xa9)?
                    .cast_signed(),
            },
            speed: Wrapping(u32::from(
                read.operand(RomAddress::new(SCENE, speed), 0x69)?,
            )),
            drawing: self.drawing(name.to_owned(), read.word(read.advance(list_place, 2)?)?)?,
        })
    }
}

enum BurstPasses {
    Once,
    Repeat(NonZeroU8),
}

impl BurstPasses {
    const fn count(&self) -> u8 {
        match self {
            Self::Once => 1,
            Self::Repeat(passes) => passes.get(),
        }
    }
}

struct BurstHead {
    first: RomAddress,
    passes: BurstPasses,
}

impl BurstHead {
    fn read(read: Reader<'_>, at: RomAddress) -> Result<Self, Refused> {
        if read.word(at)? == 0x94d6 {
            let first = read.advance(at, 4)?;
            let passes = positive(read, read.word(read.advance(at, 2)?)?)?;
            Ok(Self {
                first,
                passes: BurstPasses::Repeat(passes),
            })
        } else {
            Ok(Self {
                first: at,
                passes: BurstPasses::Once,
            })
        }
    }
}

struct TrackFrame {
    step: Step<types::program::clip::Clip<BurstShow>>,
    hold: NonZeroU8,
}

fn next_frame(
    read: Reader<'_>,
    list: &mut FrameList,
) -> Option<Result<crate::frames::Frame, Refused>> {
    match list.entry(read) {
        Ok(Entry::Frame(frame)) => Some(Ok(frame)),
        Ok(Entry::Control(_)) => None,
        Err(error) => Some(Err(error)),
    }
}

fn shown_frame(
    art: &mut Drawings<'_>,
    name: &str,
    index: usize,
    entry: Result<crate::frames::Frame, Refused>,
) -> Result<TrackFrame, Refused> {
    let record = format!("station burst track {name}");
    let read = art.read.record(&record);
    let frame = entry?;
    let hold = positive(read, frame.hold)?;
    let look = match frame.picture.offset {
        0 => BurstShow::Blank,
        offset => BurstShow::Drawing(art.drawing(format!("{name}-{index}"), offset)?),
    };
    let step = Step::Show {
        shows: look,
        hold: Frames::new(u16::from(hold.get())).ok_or_else(|| read.refused(Why::Range))?,
    };
    if index >= 128 {
        Err(read.refused(Why::Range))
    } else {
        Ok(TrackFrame { step, hold })
    }
}

fn track(
    art: &mut Drawings<'_>,
    name: &str,
    list: u16,
    colours: &PictureColours,
) -> Result<BurstTrack, Refused> {
    let record = format!("station burst track {name}");
    let read = art.read.record(&record);
    let head = BurstHead::read(read, RomAddress::new(SCENE, list))?;
    let mut frames = FrameList::new(head.first, 0, ART_BANK);
    let shown = std::iter::repeat(())
        .scan(&mut frames, |cursor, ()| next_frame(read, cursor))
        .enumerate()
        .map(|(index, frame)| shown_frame(art, name, index, frame))
        .collect::<Result<Vec<TrackFrame>, Refused>>()?;
    let duration = shown
        .iter()
        .map(|frame| u32::from(frame.hold.get()))
        .fold(0u32, u32::saturating_add);
    let location = track_end(read, &head, frames.place())?;
    if shown.is_empty()
        || duration.saturating_mul(u32::from(head.passes.count())) > 32_767
        || read.word(location)? != 0x9438
    {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let closing = closing_steps(read, &head.passes)?;
    let steps = shown
        .into_iter()
        .map(|frame| frame.step)
        .chain(closing)
        .collect();
    BurstTrack::new(Program(steps), colours.clone()).map_err(|_| read.refused(Why::Layout))
}

fn track_end(
    read: Reader<'_>,
    head: &BurstHead,
    location: RomAddress,
) -> Result<RomAddress, Refused> {
    match &head.passes {
        BurstPasses::Once => Ok(location),
        BurstPasses::Repeat(_) => {
            if read.word(location)? != 0x94c3
                || read.word(read.advance(location, 2)?)? != head.first.offset
            {
                Err(read.refused(Why::Layout))
            } else {
                read.advance(location, 4)
            }
        }
    }
}

fn closing_steps(
    read: Reader<'_>,
    passes: &BurstPasses,
) -> Result<Vec<Step<types::program::clip::Clip<BurstShow>>>, Refused> {
    match passes {
        BurstPasses::Repeat(count) => Ok(Vec::from([
            Step::Repeat {
                from: StepIndex(0),
                times: Times::new(u16::from(count.get()))
                    .ok_or_else(|| read.refused(Why::Range))?,
            },
            Step::End,
        ])),
        BurstPasses::Once => Ok(Vec::from([Step::End])),
    }
}

fn positive(read: Reader<'_>, word: u16) -> Result<NonZeroU8, Refused> {
    u8::try_from(word)
        .ok()
        .and_then(NonZeroU8::new)
        .ok_or_else(|| read.refused(Why::Layout))
}

fn sky(
    read: Reader<'_>,
    art: &mut Drawings<'_>,
    sky_colours: PictureColours,
) -> Result<SkyContent, Refused> {
    let backdrop = BackdropContent {
        place: Pair {
            x: scene_lda(read, 0xbfa5)?.cast_signed(),
            y: scene_lda(read, 0xbfb9)?.cast_signed(),
        },
        drawings: EnumMap::from_array([
            art.drawing("space-first".into(), scene_word(read, 0xcc5d)?)?,
            art.drawing("space-second".into(), scene_word(read, 0xcc59)?)?,
        ]),
    };
    let large = art.asteroid(
        "large-asteroids",
        AsteroidSource {
            init: 0xbf22,
            speed: 0xbf39,
            list: 0xcc3f,
        },
    )?;
    let small = art.asteroid(
        "small-asteroids",
        AsteroidSource {
            init: 0xbf76,
            speed: 0xbf8d,
            list: 0xcc4f,
        },
    )?;
    Ok(SkyContent {
        asteroids: EnumMap::from_array([large, small]),
        backdrop,
        palette: sky_colours,
    })
}

fn burst_tracks(
    art: &mut Drawings<'_>,
    burst_colours: &PictureColours,
) -> Result<EnumMap<BurstGroup, BurstTrack>, Refused> {
    let final_track = track(art, "final", 0xce1b, burst_colours)?;
    let first_track = track(art, "first", 0xccdb, burst_colours)?;
    let middle_track = track(art, "middle", 0xccf5, burst_colours)?;
    let last_track = track(art, "last", 0xcd1b, burst_colours)?;
    Ok(EnumMap::from_array([
        final_track,
        first_track,
        middle_track,
        last_track,
    ]))
}

fn explosion_scene(
    read: Reader<'_>,
    light: ColourEffectRef,
    sky: SkyContent,
    tracks: EnumMap<BurstGroup, BurstTrack>,
) -> Result<ExplosionScene, Refused> {
    Ok(ExplosionScene {
        art: ArtSet("station".into()),
        space_palette: SpacePalette("navigation".into()),
        navigation_light: light,
        flash_style: StationFlashStyle("station".into()),
        ship_front: MapDrawing("ship-front".into()),
        empty_drawing: MapDrawing("empty".into()),
        pivot: Pair {
            x: scene_lda(read, 0xc23a)?.cast_signed(),
            y: scene_lda(read, 0xc242)?.cast_signed(),
        },
        sky,
        tracks,
    })
}

fn drawings(read: Reader<'_>) -> Drawings<'_> {
    Drawings {
        read,
        sheet: SheetBuilder::default(),
    }
}

pub(crate) fn station_palette(read: Reader<'_>) -> Result<Palette, Refused> {
    Ok(Palette(
        read.record("station palette")
            .colours(RomAddress::new(ART_BANK, 0xe5e9))?,
    ))
}

fn plane_sheet(read: Reader<'_>) -> Result<TileSheet, Refused> {
    let plane_bytes = read.decompressed(RomAddress::new(0x95, 0xa82f))?;
    plane_bytes
        .get(..0x4000)
        .and_then(|bytes| sheet(bytes, Depth::Eight))
        .ok_or_else(|| read.refused(Why::Layout))
}

pub(crate) fn sprite_sheet(read: Reader<'_>, sprite_tiles: &[u8]) -> Result<TileSheet, Refused> {
    if sprite_tiles.len() == 0x4000 {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    sheet(sprite_tiles, Depth::Four).ok_or_else(|| read.refused(Why::Layout))
}

pub(crate) fn space_sprites(read: Reader<'_>) -> Result<Vec<u8>, Refused> {
    let mut sprite_tiles = read.decompressed(RomAddress::new(0x96, 0xd10a))?;
    sprite_tiles.truncate(0x4000);
    Ok(sprite_tiles)
}

fn sprite_bytes(read: Reader<'_>) -> Result<Vec<u8>, Refused> {
    let mut sprite_tiles = space_sprites(read)?;
    let common = read.bytes(RomAddress::new(0x9a, 0xd200), 0x1a00)?;
    sprite_tiles
        .get_mut(..common.len())
        .ok_or_else(|| read.refused(Why::Layout))?
        .copy_from_slice(common);
    Ok(sprite_tiles)
}

pub fn import(rom: Lorom<'_>) -> Result<Station, Refused> {
    let read = Reader::new(rom, "station explosion");
    let mut art = drawings(read);
    let sky_colours = colour_group(read, "sky", scene_lda(read, 0xbfbf)?)?;
    let burst_colours = colour_group(read, "bursts", scene_lda(read, 0xc464)?)?;
    let sky = sky(read, &mut art, sky_colours)?;
    let tracks = burst_tracks(&mut art, &burst_colours)?;
    let light = crate::zebes::navigation_light(rom)?;
    let scene = explosion_scene(read, light.reference, sky, tracks)?;
    let maps = read.decompressed(RomAddress::new(0x96, 0xfe69))?;
    let region = |range: std::ops::Range<usize>| {
        maps.get(range)
            .map(|cells| cells.iter().copied().map(AffineTileIndex).collect())
            .ok_or_else(|| read.refused(Why::Layout))
    };
    let station_map = StationMap {
        drawing: region(0x600..0xc00)?,
        outside: AffineTileIndex(read.byte(RomAddress::new(0x8b, 0xc1b8))?),
    };
    let sprite_tiles = sprite_bytes(read)?;
    let plane_tiles = plane_sheet(read)?;
    let sheet_tiles = sprite_sheet(read, &sprite_tiles)?;
    let palette = station_palette(read)?;
    Ok(Station {
        scene,
        art: data::assets::explosion::Art {
            station_map,
            ship_front: region(0..0x300)?,
            empty_map: region(0xc00..0xf00)?,
            plane_tiles,
            sprite_tiles: sheet_tiles,
            palette,
            effects: crate::zebes::effect_content(Vec::from([light])),
        },
    })
}
