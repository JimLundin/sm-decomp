use super::{ClockObservations, native, played};
use crate::replay::sprites::{SpritePicture, oam_bytes, packed_oam};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use game::state::video::{CgramWord, Layer, OAM_SPRITES, Oam, OamEntry, Registers};
use oracle_record::FrameRecord;

const CLOCK_PALETTE: u8 = 5;
const HIDDEN: Piece = Piece {
    entry: OamEntry {
        x: 0,
        y: 240,
        tile: 0,
        attributes: 0,
    },
    obj_bits: 0,
};

type PackedPiece = [u8; 5];

struct Piece {
    entry: OamEntry,
    obj_bits: u8,
}

impl Piece {
    const fn from_packed([x, y, tile, attributes, obj_bits]: PackedPiece) -> Self {
        Self {
            entry: OamEntry {
                x,
                y,
                tile,
                attributes,
            },
            obj_bits,
        }
    }
}

#[derive(Clone, Copy)]
enum Drawing {
    Prepared,
    Published,
}

impl Drawing {
    const fn field(self) -> &'static str {
        match self {
            Self::Prepared => "ridley.warning.clock.prepared",
            Self::Published => "ridley.warning.clock.published",
        }
    }
}

pub(super) fn fields(
    record: &FrameRecord,
    room_video: &played::room_video::RoomVideo,
    clock: hud::BegunCountdown,
    publication: rooms::doors::PassagePublication,
) -> Result<ClockObservations, Outcome> {
    let display = crate::ppu::registers(&record.ppu);
    let context = ClockScene {
        display: &display,
        area: Bounds::from_clock(clock),
        native_vram: &record.vram,
        played_vram: room_video.video.memory.vram.as_slice(),
        native_cgram: &record.cgram,
        played_cgram: room_video.video.memory.cgram.map(|CgramWord(bits)| bits),
    };
    if display.is_forced_blank()
        || display.brightness == game::state::video::Brightness(0)
        || !display.main_screen.contains(Layer::Objects)
    {
        Ok(ClockObservations::default())
    } else {
        shown_clock(record, &room_video.clock_picture, publication, &context)
    }
}

fn shown_clock(
    record: &FrameRecord,
    clock_picture: &game::production::played::clock_picture::ClockPicture,
    publication: rooms::doors::PassagePublication,
    context: &ClockScene<'_>,
) -> Result<ClockObservations, Outcome> {
    let bad = || data_failure(Some(record.index), "Ceres countdown drawing");
    let mut observations =
        context.draws(Drawing::Published, &record.oam, &clock_picture.published)?;
    if !publication.publishes() {
        let shadow = record.wram.get(native::SHADOW_OAM).ok_or_else(bad)?;
        let prepared = context.draws(Drawing::Prepared, shadow, &clock_picture.prepared)?;
        observations.expected.extend(prepared.expected);
        observations.actual.extend(prepared.actual);
    }
    Ok(observations)
}

struct ClockScene<'a> {
    display: &'a Registers,
    area: Bounds,
    native_vram: &'a [u16],
    played_vram: &'a [u16],
    native_cgram: &'a [u16],
    played_cgram: [u16; render::PALETTE_SLOTS],
}

impl ClockScene<'_> {
    fn draws(
        &self,
        phase: Drawing,
        image: &[u8],
        result: &[PackedPiece],
    ) -> Result<ClockObservations, Outcome> {
        let pieces = packed(image)?;
        let slots = attributed(&pieces, self.area);
        let expected = project(
            self,
            ClockProjection {
                phase,
                memory: PictureMemory::Native,
            },
            image,
            &slots,
        )?;
        let composed = compose(pieces, &slots, result)?;
        let actual = project(
            self,
            ClockProjection {
                phase,
                memory: PictureMemory::Played,
            },
            &composed.image,
            &composed.slots,
        )?;
        Ok(ClockObservations { expected, actual })
    }
}

fn project(
    context: &ClockScene,
    ClockProjection { phase, memory }: ClockProjection,
    image: &[u8],
    slots: &[usize],
) -> Result<Vec<Observation>, Outcome> {
    let scene = SpritePicture::published(image, context.display)?;
    let (vram, cgram) = match memory {
        PictureMemory::Native => (context.native_vram, context.native_cgram),
        PictureMemory::Played => (context.played_vram, context.played_cgram.as_slice()),
    };
    let mut art = Vec::new();
    let mut colours = match phase {
        Drawing::Prepared => None,
        Drawing::Published => Some(Vec::new()),
    };
    for &at in slots {
        let slot = at..at.strict_add(1);
        let drawing = scene.drawing(slot.clone(), vram)?;
        if drawing.is_empty() {
            continue;
        }
        art.extend(drawing);
        if let Some(palette) = &mut colours {
            palette.extend(scene.colours(slot, vram, cgram)?);
        }
    }
    let drawn = Observation {
        field: phase.field().into(),
        bytes: art,
    };
    let coloured = colours.map(|observed| Observation {
        field: "ridley.warning.clock.colours".into(),
        bytes: observed,
    });
    Ok(core::iter::once(drawn).chain(coloured).collect())
}

enum PictureMemory {
    Native,
    Played,
}

struct ClockProjection {
    phase: Drawing,
    memory: PictureMemory,
}

#[derive(Clone, Copy)]
struct Bounds {
    x: i16,
    y: u8,
}

impl Bounds {
    const fn from_clock(clock: hud::BegunCountdown) -> Self {
        let types::Pair { x, y } = clock.place.whole_pixels().pixels();
        Self {
            x: x.cast_signed(),
            y: low_byte(y),
        }
    }

    fn has_piece(self, &Piece { entry, obj_bits }: &Piece) -> bool {
        let screen_x = i16::from(entry.x).wrapping_sub(i16::from(obj_bits & 1) << 8);
        let screen_y = i16::from(entry.y.wrapping_sub(self.y).cast_signed());
        (entry.attributes >> 1) & 7 == CLOCK_PALETTE
            && (-48..48).contains(&screen_x.wrapping_sub(self.x))
            && (-24..24).contains(&screen_y)
    }
}

const fn low_byte(value: u16) -> u8 {
    let [low, _] = value.to_le_bytes();
    low
}

fn attributed(pieces: &[Piece], area: Bounds) -> Vec<usize> {
    pieces
        .iter()
        .enumerate()
        .filter(|&(_, piece)| area.has_piece(piece))
        .map(|(at, _)| at)
        .collect()
}

fn packed(image: &[u8]) -> Result<Vec<Piece>, Outcome> {
    let bytes = packed_oam(image, 0..OAM_SPRITES)
        .ok_or_else(|| data_failure(None, "Ceres countdown object table"))?;
    let (pieces, _) = bytes.as_chunks();
    Ok(pieces.iter().copied().map(Piece::from_packed).collect())
}

struct ComposedClock {
    image: Vec<u8>,
    slots: Vec<usize>,
}

fn compose(
    mut context: Vec<Piece>,
    original: &[usize],
    result: &[PackedPiece],
) -> Result<ComposedClock, Outcome> {
    let bad = || data_failure(None, "Ceres countdown object slot");
    let mut pieces = result.iter().copied().map(Piece::from_packed);
    for &slot in original {
        *context.get_mut(slot).ok_or_else(bad)? = pieces.next().unwrap_or(HIDDEN);
    }

    let after = original
        .last()
        .map(|slot| slot.strict_add(1))
        .unwrap_or_default();
    let extra = pieces.len().min(OAM_SPRITES.saturating_sub(after));
    let _ = context.splice(after..after, pieces.take(extra));
    let slots = original
        .iter()
        .copied()
        .take(result.len())
        .chain(after..after.strict_add(extra))
        .collect();
    Ok(ComposedClock {
        image: encode(context)?,
        slots,
    })
}

fn encode(pieces: Vec<Piece>) -> Result<Vec<u8>, Outcome> {
    let bad = || data_failure(None, "Ceres countdown object slot");
    let mut oam = Oam::default();
    for (slot, Piece { entry, obj_bits }) in pieces.into_iter().take(OAM_SPRITES).enumerate() {
        *oam.low.get_mut(slot).ok_or_else(bad)? = entry;
        *oam.high.get_mut(slot / 4).ok_or_else(bad)? |=
            (obj_bits & 3) << ((slot % 4).strict_mul(2));
    }
    Ok(oam_bytes(&oam))
}
