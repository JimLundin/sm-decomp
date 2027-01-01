use super::{Check, span, words};
use crate::replay::CartridgePages;
use data::assets::Content;
use data::assets::explosion::Station;
use data::assets::ridley_warning::{Art, SheetPatch};
use data::assets::zebes::Zebes;
use game::exact::{
    art,
    encode::{colours, tiles},
};
use game::production::played::room_video::RoomVideo;
use game::state::video::{CgramWord, NmiBatch, Oam, OamEntry, Video};
use import::{reader::Reader, rom::Lorom};
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer};
use scenes::explosion::MapRegion;
use types::Pair;

const AFFINE_PAGE: usize = 0x4000;
const SPRITES: std::ops::Range<usize> = 0x6000..0x8000;
const SHIP_MAP: std::ops::Range<usize> = 0..0x300;
const LOWER_MAP: std::ops::Range<usize> = 0x300..0x600;

pub(super) fn compare(check: &mut Check, rom: Lorom<'_>, content: &Content) {
    standard(check, rom, content);
    ceres_flight(check, rom, content);
    let scenes = &content.scenes;
    let mut departure = Departure {
        video: Video::default(),
        expected: CartridgePages::read(Reader::new(rom, "departure art sources")),
    };
    departure.station(check, rom, &scenes.explosion);
    departure.zebes(check, rom, &scenes.zebes);
    check.palette.bytes(
        "Intro colours",
        words(&colours::palette(&scenes.intro.scene.full).map(|CgramWord(word)| word)),
        span(rom, 0x8c, 0xe3e9, 0x200),
    );
    descriptors(
        check,
        rom,
        &SpriteSource {
            pointer: 0x8d68,
            name: "Intro caret".to_owned(),
        },
        &scenes.intro.art,
    );
    warning(check, rom, &content.ceres.warning);
}

fn ceres_flight(check: &mut Check, rom: Lorom<'_>, content: &Content) {
    let read = Reader::new(rom, "Ceres flight art sources");
    let sprites = read
        .decompressed(import::reader::RomAddress::new(0x96, 0xd10a))
        .unwrap();
    let flight = &content.scenes.flight.art;
    station_letters(check, rom, flight);
    check.planar_4.bytes(
        "Ceres flight sprites",
        art::planar_4bpp(&flight.sprite_tiles),
        sprites.get(..0x4000).unwrap(),
    );
    check.palette.bytes(
        "Ceres flight colours",
        words(&colours::palette(&flight.palette).map(|CgramWord(word)| word)),
        span(rom, 0x8c, 0xe5e9, 0x200),
    );
    let turn = &content.scenes.flight.scene.turn;
    let engine = flight.effects.get(&turn.engine_accent).unwrap();
    let light = flight.effects.get(&turn.navigation_light).unwrap();
    let later = &content.scenes.zebes;
    let station = later.art.effects.get(&later.art.navigation_light).unwrap();
    assert_ne!(turn.navigation_light, later.art.navigation_light);
    assert_ne!(turn.engine_accent, turn.navigation_light);
    assert_eq!(engine.first_colour(), 95);
    assert_eq!(light.first_colour(), 237);
    assert_eq!(station.first_colour(), 109);
    assert_eq!(light.program(), station.program());
    assert_eq!(
        Some(engine),
        later.art.effects.get(&later.scene.engine_accent)
    );
}

fn station_letters(check: &mut Check, rom: Lorom<'_>, art: &data::assets::flight::Art) {
    let mut at = 0xd62d_u16;
    for letter in "SPACECOLONY".chars() {
        let pointer = span(rom, 0x8c, at, 2).try_into().unwrap();
        let drawing = u16::from_le_bytes(pointer);
        at = at.strict_add(6);
        let cell = *art.letters.get(&letter).expect("station letter");
        check.tilemap_word.bytes(
            "Ceres station letter",
            words(&[art::cell_word(cell)]),
            span(rom, 0x8c, drawing.strict_add(4), 2),
        );
    }
}

fn standard(check: &mut Check, rom: Lorom<'_>, content: &Content) {
    let standard = &content.ceres.graphics.standard;
    let background = span(rom, 0x9a, 0xb200, 0x2000);
    check.planar_2.bytes(
        "standard BG3",
        words(&art::planar_2bpp(&standard.background.0).unwrap()),
        background,
    );
    let mut view = RoomVideo::default();
    view.standard_graphics(standard).unwrap();
    check.planar_2.bytes(
        "standard BG3 installed",
        words(view.standard_bg3().unwrap()),
        background.get(..0x1000).expect("standard BG3 page"),
    );
    view.finish_standard_objects(&standard.sprites).unwrap();
    check.planar_4.bytes(
        "standard objects",
        words(
            view.video
                .memory
                .vram
                .as_slice()
                .get(0x6000..0x7700)
                .expect("standard object page"),
        ),
        span(rom, 0x9a, 0xd200, 0x2e00),
    );
}

enum AffineLane {
    Map,
    Pixels,
}

impl AffineLane {
    fn bytes(&self, words: &[u16]) -> Vec<u8> {
        let bytes = words.iter().copied().map(u16::to_le_bytes);
        match self {
            Self::Map => bytes.map(|[map, _]| map).collect(),
            Self::Pixels => bytes.map(|[_, pixels]| pixels).collect(),
        }
    }
}

struct Departure {
    expected: CartridgePages,
    video: Video,
}

impl Departure {
    fn station(&mut self, check: &mut Check, rom: Lorom<'_>, station: &Station) {
        let expected = &self.expected;
        let video = &mut self.video;
        tiles::station_pages(
            video,
            &station.art.station_map,
            &station.art.plane_tiles,
            &station.art.sprite_tiles,
        )
        .unwrap();
        let [map, pixels, sprites] = &expected.station;
        let vram = video.memory.vram.as_slice();
        let affine_page = vram.get(..AFFINE_PAGE).expect("affine page");
        check.affine_map.bytes(
            "station map",
            AffineLane::Map.bytes(affine_page),
            &map.bytes,
        );
        check.affine_pixels.bytes(
            "station tiles",
            AffineLane::Pixels.bytes(affine_page),
            &pixels.bytes,
        );
        check.planar_4.bytes(
            "station sprites",
            words(vram.get(SPRITES).expect("sprite page")),
            &sprites.bytes,
        );
        check.palette.bytes(
            "station colours",
            words(&colours::palette(&station.art.palette).map(|CgramWord(word)| word)),
            span(rom, 0x8c, 0xe5e9, 0x200),
        );

        self.station_flash(check, station);
    }

    fn station_flash(&mut self, check: &mut Check, station: &Station) {
        let expected = &self.expected;
        let video = &mut self.video;
        let [_, pixels, _] = &expected.station;
        let [ship, empty] = &expected.flash;
        tiles::station_drawing(video, MapRegion::Upper, &station.art.ship_front).unwrap();
        tiles::station_drawing(video, MapRegion::Lower, &station.art.empty_map).unwrap();
        let video_vram = video.memory.vram.as_slice();
        check.affine_map.bytes(
            "station draw ship",
            AffineLane::Map.bytes(video_vram.get(SHIP_MAP).expect("ship map")),
            &ship.bytes,
        );
        check.affine_map.bytes(
            "station draw blank lower map",
            AffineLane::Map.bytes(video_vram.get(LOWER_MAP).expect("lower map")),
            &empty.bytes,
        );
        check.affine_pixels.bytes(
            "station redraw preserves pixels",
            AffineLane::Pixels.bytes(video_vram.get(..AFFINE_PAGE).expect("affine page")),
            &pixels.bytes,
        );
    }

    fn zebes(&mut self, check: &mut Check, rom: Lorom<'_>, zebes: &Zebes) {
        let expected = &self.expected;
        let video = &mut self.video;
        let [ship, pixels, flat, graphics] = &expected.zebes;
        tiles::zebes_pages(video, &zebes.art).unwrap();
        let vram = video.memory.vram.as_slice();
        check.affine_map.bytes(
            "Zebes ship map",
            AffineLane::Map.bytes(vram.get(SHIP_MAP).expect("ship map")),
            &ship.bytes,
        );
        check.tilemap_word.bytes(
            "Zebes flat map",
            words(vram.get(0x5c00..0x6000).expect("flat map")),
            &flat.bytes,
        );
        check.planar_4.bytes(
            "Zebes tiles",
            words(vram.get(SPRITES).expect("sprite page")),
            &graphics.bytes,
        );
        check.affine_pixels.bytes(
            "Zebes map upload preserves pixels",
            AffineLane::Pixels.bytes(vram.get(..AFFINE_PAGE).expect("affine page")),
            &pixels.bytes,
        );

        zebes_pictures(check, rom, zebes);
    }
}

fn zebes_pictures(check: &mut Check, rom: Lorom<'_>, zebes: &Zebes) {
    let original_references = &ZEBES_PICTURE_SOURCES;
    assert_eq!(zebes.art.pictures.len(), original_references.len());
    for (
        data::assets::zebes::PictureBinding {
            picture: reference,
            map: drawing,
        },
        &OriginalZebesPicture {
            id,
            pointer: original,
        },
    ) in zebes.art.pictures.iter().zip(original_references)
    {
        assert_eq!(reference.0, id, "{} Zebes picture id", check.path);
        let pointer =
            u16::from_le_bytes(span(rom, 0x8b, original, 2).first_chunk().copied().unwrap());
        descriptors(
            check,
            rom,
            &SpriteSource {
                pointer,
                name: format!("Zebes spritemap {id}"),
            },
            &drawing.wrapping_figure().unwrap(),
        );
    }
}

struct OriginalZebesPicture {
    id: u16,
    pointer: u16,
}

const ZEBES_PICTURE_SOURCES: [OriginalZebesPicture; 7] = [
    OriginalZebesPicture {
        id: 1,
        pointer: 0xccad,
    },
    OriginalZebesPicture {
        id: 2,
        pointer: 0xcd85,
    },
    OriginalZebesPicture {
        id: 3,
        pointer: 0xcd8d,
    },
    OriginalZebesPicture {
        id: 4,
        pointer: 0xcd95,
    },
    OriginalZebesPicture {
        id: 5,
        pointer: 0xcd9d,
    },
    OriginalZebesPicture {
        id: 6,
        pointer: 0xccc3,
    },
    OriginalZebesPicture {
        id: 7,
        pointer: 0xccd7,
    },
];

struct SpriteSource {
    pointer: u16,
    name: String,
}

fn figure_batch(figure: &SpriteFigure) -> NmiBatch {
    let mut batch = NmiBatch::default();
    batch
        .append_sprite_request(
            &data::assets::actors::BASE_COLOURS,
            &SpriteDrawRequest::unclipped(
                SpriteLayer::SceneObjects,
                figure.clone(),
                Pair { x: 0, y: 0 },
                render::budget::Placing::Wrapping,
            ),
        )
        .unwrap();
    batch
}

fn descriptors(check: &mut Check, rom: Lorom<'_>, sprites: &SpriteSource, figure: &SpriteFigure) {
    let pointer = sprites.pointer;
    let name = sprites.name.as_str();
    let batch = figure_batch(figure);
    let count = u16::from_le_bytes(span(rom, 0x8c, pointer, 2).first_chunk().copied().unwrap());
    let source = span(
        rom,
        0x8c,
        pointer.wrapping_add(2),
        usize::from(count).saturating_mul(5),
    );
    let (chunks, _) = source.as_chunks::<5>();
    let expected: Vec<u8> = chunks.iter().copied().flat_map(descriptor_entry).collect();
    let render::budget::SlotsUsed(used_slots) = batch.sprites.used;
    let slots = usize::from(used_slots);
    assert_eq!(
        slots,
        usize::from(count),
        "{} {name} OAM slot count",
        check.path
    );
    let actual = batch
        .oam
        .low
        .get(..slots)
        .expect("used OAM slots")
        .iter()
        .enumerate()
        .flat_map(|(slot, &entry)| used_entry(&batch.oam, slot, entry))
        .collect();
    check.sprite_descriptor.bytes(name, actual, &expected);
}

const fn descriptor_entry([x, x_size, y, tile, attributes]: [u8; 5]) -> [u8; 5] {
    [x, y, tile, attributes, (x_size & 1) | ((x_size >> 6) & 2)]
}

fn used_entry(oam: &Oam, slot: usize, entry: OamEntry) -> [u8; 5] {
    let settings = oam.high.get(slot / 4).copied().expect("used high OAM byte");
    let high = (settings >> ((slot % 4).saturating_mul(2))) & 3;
    [entry.x, entry.y, entry.tile, entry.attributes, high]
}

struct Transfer {
    start: usize,
    bytes: Vec<u8>,
}

fn warning_transfer(rom: Lorom<'_>, pointer: u16) -> Transfer {
    let &[
        count_lo,
        count_hi,
        source_lo,
        source_hi,
        bank,
        start_lo,
        start_hi,
    ] = span(rom, 0xa6, pointer, 7).first_chunk().unwrap();
    Transfer {
        start: usize::from(u16::from_le_bytes([start_lo, start_hi])),
        bytes: span(
            rom,
            bank,
            u16::from_le_bytes([source_lo, source_hi]),
            usize::from(u16::from_le_bytes([count_lo, count_hi])),
        )
        .to_vec(),
    }
}

enum WarningSheets {
    Sprites,
    Foreground,
}

impl WarningSheets {
    const fn origin(&self) -> u16 {
        match self {
            Self::Sprites => 0xc4cb,
            Self::Foreground => 0xc4fe,
        }
    }
}

fn warning(check: &mut Check, rom: Lorom<'_>, warning: &Art) {
    let mut video = Video::default();
    let vram = video.memory.vram.as_mut_slice();
    for (index, patch) in warning.sprites.iter().enumerate() {
        check_sheet(
            check,
            rom,
            vram,
            WarningSheet {
                series: WarningSheets::Sprites,
                index,
                patch,
            },
        );
    }
    for (index, item) in warning.foreground.iter().enumerate() {
        check_sheet(
            check,
            rom,
            vram,
            WarningSheet {
                series: WarningSheets::Foreground,
                index,
                patch: &item.patch,
            },
        );
    }
    warning_heading(check, rom, vram, warning);
}

struct WarningSheet<'art> {
    series: WarningSheets,
    index: usize,
    patch: &'art SheetPatch,
}

fn check_sheet(
    check: &mut Check,
    rom: Lorom<'_>,
    vram: &mut [u16],
    WarningSheet {
        series,
        index,
        patch,
    }: WarningSheet,
) {
    let name = match series {
        WarningSheets::Sprites => "warning sprites",
        WarningSheets::Foreground => "warning foreground",
    };
    let id = u16::try_from(index).unwrap();
    let address = series.origin().wrapping_add(u16::wrapping_mul(id, 7));
    let transfer = warning_transfer(rom, address);
    let written = tiles::warning_sheet(vram, patch).unwrap();
    assert_eq!(
        written.start, transfer.start,
        "{} {name} {id} destination",
        check.path
    );
    check.planar_4.bytes(
        &format!("{name} {id}"),
        words(vram.get(written).expect("written span")),
        &transfer.bytes,
    );
}

fn warning_heading(check: &mut Check, rom: Lorom<'_>, vram: &mut [u16], warning: &Art) {
    let transfer = warning_transfer(rom, 0xc15d);
    let written = tiles::warning_line(vram, &warning.heading).unwrap();
    assert_eq!(
        written.start, transfer.start,
        "{} warning heading destination",
        check.path
    );
    check.tilemap_word.bytes(
        "warning heading",
        words(vram.get(written).expect("written span")),
        &transfer.bytes,
    );
}
