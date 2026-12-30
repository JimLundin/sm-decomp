use super::{Check, span, words};
use std::collections::HashSet;

use data::assets::{
    Content,
    samus::{TilesId, palettes::SamusPalettes},
};
use data::dma::GraphicsRef;
use game::exact::art::planar_4bpp;
use game::state::video::Video;
use import::rom::Lorom;
use render::ROW_COLOURS;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Span {
    address: GraphicsRef,
    bytes: usize,
}

impl Span {
    fn expected(self, image: Lorom<'_>) -> &[u8] {
        span(image, self.address.bank, self.address.offset, self.bytes)
    }
}

struct TileSource {
    first: Span,
    second: Option<Span>,
}

impl TileSource {
    fn read(rom: Lorom<'_>, pointer: u16) -> Self {
        let &[lo, hi, bank, first_lo, first_hi, second_lo, second_hi] =
            span(rom, 0x92, pointer, 7).first_chunk().unwrap();
        let address = u16::from_le_bytes([lo, hi]);
        let first = u16::from_le_bytes([first_lo, first_hi]);
        let second = u16::from_le_bytes([second_lo, second_hi]);
        Self {
            first: Span {
                address: GraphicsRef {
                    bank,
                    offset: address,
                },
                bytes: if first == 0 {
                    0x1_0000
                } else {
                    usize::from(first)
                },
            },
            second: if second == 0 {
                None
            } else {
                Some(Span {
                    address: GraphicsRef {
                        bank,
                        offset: address.wrapping_add(first),
                    },
                    bytes: usize::from(second),
                })
            },
        }
    }
}

struct PoseFrame {
    image_name: &'static str,
    pose_index: u8,
}

const POSE_FRAMES: &[PoseFrame; 4] = &[
    PoseFrame {
        image_name: "samus.standing.right",
        pose_index: 0x01,
    },
    PoseFrame {
        image_name: "samus.standing.left",
        pose_index: 0x02,
    },
    PoseFrame {
        image_name: "samus.crouching.right",
        pose_index: 0x27,
    },
    PoseFrame {
        image_name: "samus.crouching.left",
        pose_index: 0x28,
    },
];

fn named_poses(check: &mut Check, rom: Lorom<'_>, content: &Content) {
    for pose in POSE_FRAMES {
        named_frame(check, rom, content, pose);
    }
}

fn pose_word(rom: Lorom<'_>, table: u16, index: u8) -> u16 {
    let at = table.strict_add(u16::from(index).strict_mul(2));
    u16::from_le_bytes(span(rom, 0x92, at, 2).first_chunk().copied().unwrap())
}

struct FrameHalf {
    table: u16,
    list: u8,
    index: u8,
    selected: Option<TilesId>,
    label: String,
}

fn named_frame(check: &mut Check, rom: Lorom<'_>, content: &Content, pose: &PoseFrame) {
    use data::assets::samus::looks::FIGURES;
    use player::appearance::{BodyLook, Step};
    let name = pose.image_name;
    let start = pose_word(rom, 0xd94e, pose.pose_index);
    let look = BodyLook {
        figure: FIGURES.id(name).unwrap(),
        step: Step::FIRST,
    };
    let frame = content.samus_body.clips.frame(look).unwrap().tiles.unwrap();
    let &[upper, top, lower, bottom] = span(rom, 0x92, start, 4).first_chunk().unwrap();
    for half in [
        FrameHalf {
            table: 0xd91e,
            list: upper,
            index: top,
            selected: Some(frame.top),
            label: format!("{name} first frame top"),
        },
        FrameHalf {
            table: 0xd938,
            list: lower,
            index: bottom,
            selected: frame.bottom,
            label: format!("{name} first frame bottom"),
        },
    ] {
        frame_half(check, rom, content, &half);
    }
}

fn frame_half(check: &mut Check, rom: Lorom<'_>, content: &Content, half: &FrameHalf) {
    let label = &half.label;
    assert_eq!(
        half.selected.is_some(),
        half.list != 0xff,
        "{label} presence"
    );
    if let Some(id) = half.selected {
        let descriptor =
            pose_word(rom, half.table, half.list).strict_add(u16::from(half.index).strict_mul(7));
        let TileSource { first, second } = TileSource::read(rom, descriptor);
        let actual = content
            .samus_body
            .uploads
            .get(id.index())
            .expect("the selected upload");
        check.planar_4.bytes(
            label,
            planar_4bpp(actual.first.tiles()),
            first.expected(rom),
        );
        assert_eq!(
            actual.second.is_some(),
            second.is_some(),
            "{label} continuation"
        );
        if let Some((strip, source)) = actual.second.as_ref().zip(second) {
            check
                .planar_4
                .bytes(label, planar_4bpp(strip.tiles()), source.expected(rom));
        }
    }
}

pub(super) fn compare(
    check: &mut Check,
    rom: Lorom<'_>,
    content: &Content,
    places: &import::Places,
) {
    named_poses(check, rom, content);
    standing(check, rom, content, places);
    palettes(check, rom, content);
}

struct SecondUpload {
    id: usize,
    span: Span,
    tiles: usize,
}

fn second_upload(check: &mut Check, rom: Lorom<'_>, video: &Video, second: &SecondUpload) {
    check.planar_4.bytes(
        &format!("Samus ordinary second {}", second.id),
        uploaded(video, 0x6100, second.span, second.tiles),
        second.span.expected(rom),
    );
}

fn ordinary(
    check: &mut Check,
    rom: Lorom<'_>,
    content: &Content,
    places: &import::Places,
) -> HashSet<Span> {
    let uploads = &content.samus_body.uploads;
    let pointers = &places.samus_tile_pointers;
    let mut video = Video::default();
    assert_eq!(uploads.len(), pointers.len());
    assert_eq!(uploads.len(), places.samus_sources.len());
    uploads
        .iter()
        .zip(pointers)
        .zip(places.samus_sources.iter())
        .enumerate()
        .map(|(id, ((upload, &pointer), &source))| OrdinaryUpload {
            id,
            upload,
            uploads,
            pointer,
            source,
        })
        .flat_map(|item| ordinary_upload(check, rom, &mut video, &item))
        .collect()
}

struct OrdinaryUpload<'content> {
    id: usize,
    upload: &'content data::assets::samus::TileUpload,
    uploads: &'content [data::assets::samus::TileUpload],
    pointer: u16,
    source: GraphicsRef,
}

fn transfer_ordinary(video: &mut Video, item: &OrdinaryUpload<'_>) {
    video
        .batch
        .queue_samus_tiles(game::state::video::SamusTileUploads {
            top: Some(TilesId(u16::try_from(item.id).unwrap())),
            ..video.batch.samus_tiles
        });
    video.transfer_samus_tiles(item.uploads).unwrap();
}

fn ordinary_upload(
    check: &mut Check,
    rom: Lorom<'_>,
    video: &mut Video,
    item: &OrdinaryUpload<'_>,
) -> impl Iterator<Item = Span> + use<> {
    let id = item.id;
    let upload = item.upload;
    let TileSource { first, second } = TileSource::read(rom, item.pointer);
    assert_eq!(
        item.source, first.address,
        "{} Samus ordinary source {id}",
        check.path
    );
    transfer_ordinary(video, item);
    check.planar_4.bytes(
        &format!("Samus ordinary first {id}"),
        uploaded(video, 0x6000, first, upload.first.tiles().as_slice().len()),
        first.expected(rom),
    );
    assert_eq!(
        upload.second.is_some(),
        second.is_some(),
        "{} Samus ordinary second {id} presence",
        check.path
    );
    let second_strip = upload
        .second
        .as_ref()
        .zip(second)
        .map(|(strip, span)| SecondUpload {
            id,
            span,
            tiles: strip.tiles().as_slice().len(),
        });
    if let Some(strip) = &second_strip {
        second_upload(check, rom, video, strip);
    }
    core::iter::once(first).chain(second_strip.map(|strip| strip.span))
}

fn uploaded(video: &Video, start: usize, span: Span, tiles: usize) -> Vec<u8> {
    assert_eq!(tiles.saturating_mul(32), span.bytes, "Samus upload length");
    let end = start.checked_add(span.bytes / 2).unwrap();
    words(
        video
            .memory
            .vram
            .as_slice()
            .get(start..end)
            .expect("uploaded span"),
    )
}

fn standing(check: &mut Check, rom: Lorom<'_>, content: &Content, places: &import::Places) {
    let observed_spans = ordinary(check, rom, content, places);
    let sources = &places.samus_standing_sources;
    let uploads = &content.standing_samus.uploads;
    assert_eq!(uploads.len(), sources.len());
    for (id, strip) in uploads {
        let entry = sources.get(id).expect("Samus standing source");
        let source = Span {
            address: entry.from,
            bytes: usize::from(entry.words).saturating_mul(2),
        };
        assert!(
            observed_spans.get(&source) == Some(&source),
            "{} Samus standing source {}",
            check.path,
            id.0
        );
        check.planar_4.bytes(
            &format!("Samus standing {}", id.0),
            planar_4bpp(strip.tiles()),
            source.expected(rom),
        );
    }
}

enum PlayerPalette {
    PowerSuit,
    VariaSuit,
    GravitySuit,
    Hurt,
    CinematicGrey,
}

struct PaletteReading {
    offset: u16,
    row: render::RowColours,
}

impl PlayerPalette {
    fn reading(&self, art: &SamusPalettes) -> PaletteReading {
        use types::suit::Suit;
        match self {
            Self::PowerSuit => PaletteReading {
                offset: 0x9400,
                row: art.suits[Suit::Power],
            },
            Self::VariaSuit => PaletteReading {
                offset: 0x9520,
                row: art.suits[Suit::Varia],
            },
            Self::GravitySuit => PaletteReading {
                offset: 0x9800,
                row: art.suits[Suit::Gravity],
            },
            Self::Hurt => PaletteReading {
                offset: 0xa380,
                row: art.hurt,
            },
            Self::CinematicGrey => PaletteReading {
                offset: 0xa3a0,
                row: art.cinematic_grey,
            },
        }
    }
}

fn palettes(check: &mut Check, rom: Lorom<'_>, content: &Content) {
    use PlayerPalette::{CinematicGrey, GravitySuit, Hurt, PowerSuit, VariaSuit};
    let art = &content.rooms.samus;
    for palette in [PowerSuit, VariaSuit, GravitySuit, Hurt, CinematicGrey] {
        let name = match palette {
            PowerSuit => "Samus power suit",
            VariaSuit => "Samus Varia suit",
            GravitySuit => "Samus Gravity suit",
            Hurt => "Samus hurt",
            CinematicGrey => "Samus cinematic grey",
        };
        let PaletteReading { offset, row } = palette.reading(art);
        check
            .palette
            .bytes(name, row_bytes(row), span(rom, 0x9b, offset, 32));
    }

    assert_eq!(
        art.beams.len(),
        12,
        "{} Samus beam palette count",
        check.path
    );
    for (index, palette) in art.beams.iter().enumerate() {
        let id = u16::try_from(index).unwrap();
        let source = 0xc3c9_u16.wrapping_add(id.wrapping_mul(2));
        let pointer =
            u16::from_le_bytes(span(rom, 0x90, source, 2).first_chunk().copied().unwrap());
        check.palette.bytes(
            &format!("Samus beam {id}"),
            row_bytes(palette.palette),
            span(rom, 0x90, pointer, 32),
        );
    }
}

fn row_bytes(row: render::RowColours) -> Vec<u8> {
    let render::RowColours(colours) = row;
    let unused = render::PALETTE_SLOTS.strict_sub(ROW_COLOURS);
    let palette = render::Palette::try_from(Vec::from_iter(
        colours
            .into_iter()
            .chain(core::iter::repeat_n(render::Colour::BLACK, unused)),
    ))
    .expect("a full palette");
    let encoded = game::exact::encode::colours::palette(&palette);
    words(
        &encoded
            .iter()
            .take(render::ROW_COLOURS)
            .map(|&game::state::video::CgramWord(word)| word)
            .collect::<Vec<u16>>(),
    )
}
