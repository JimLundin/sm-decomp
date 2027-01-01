use super::{ClockObservations, played, ridley_warning_native};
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

struct Piece {
    entry: OamEntry,
    obj_bits: u8,
}

impl Piece {
    const fn from_packed([x, y, tile, attributes, obj_bits]: [u8; 5]) -> Self {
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

impl core::fmt::Display for Drawing {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::Prepared => "ridley.warning.clock.prepared",
            Self::Published => "ridley.warning.clock.published",
        })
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
        display,
        area: Bounds::from_clock(clock),
        native_vram: record.vram.clone(),
        played_vram: room_video.video.memory.vram.as_slice().to_vec(),
        native_cgram: record.cgram.clone(),
        played_cgram: room_video.video.memory.cgram.map(|CgramWord(bits)| bits),
    };
    if context.display.is_forced_blank()
        || context.display.brightness == game::state::video::Brightness(0)
        || !context.display.main_screen.contains(Layer::Objects)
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
    context: &ClockScene,
) -> Result<ClockObservations, Outcome> {
    let bad = || data_failure(Some(record.index), "Ceres countdown drawing");
    let mut observations =
        context.draws(Drawing::Published, &record.oam, &clock_picture.published)?;
    if !publication.should_publish() {
        let shadow = record
            .wram
            .get(ridley_warning_native::SHADOW_OAM)
            .ok_or_else(bad)?;
        let prepared = context.draws(Drawing::Prepared, shadow, &clock_picture.prepared)?;
        observations.expected.extend(prepared.expected);
        observations.actual.extend(prepared.actual);
    }
    Ok(observations)
}

struct ClockScene {
    display: Registers,
    area: Bounds,
    native_vram: Vec<u16>,
    played_vram: Vec<u16>,
    native_cgram: Vec<u16>,
    played_cgram: [u16; render::PALETTE_SLOTS],
}

impl ClockScene {
    fn slot_art(
        &self,
        scene: &SpritePicture,
        at: usize,
        projection: ClockProjection,
    ) -> Result<SlotArt, Outcome> {
        let slot = at..at.strict_add(1);
        let vram = self.vram(projection.memory);
        let drawing = scene.drawing(slot.clone(), vram)?;
        let colours = if drawing.is_empty() {
            Vec::new()
        } else {
            self.slot_colours(scene, slot, projection)?
        };
        Ok(SlotArt { drawing, colours })
    }

    fn slot_colours(
        &self,
        scene: &SpritePicture,
        slot: core::ops::Range<usize>,
        projection: ClockProjection,
    ) -> Result<Vec<u8>, Outcome> {
        let ClockProjection { phase, memory } = projection;
        match phase {
            Drawing::Prepared => Ok(Vec::new()),
            Drawing::Published => scene.colours(slot, self.vram(memory), self.cgram(memory)),
        }
    }

    const fn vram(&self, memory: PictureMemory) -> &[u16] {
        match memory {
            PictureMemory::Native => self.native_vram.as_slice(),
            PictureMemory::Played => self.played_vram.as_slice(),
        }
    }

    const fn cgram(&self, memory: PictureMemory) -> &[u16] {
        match memory {
            PictureMemory::Native => self.native_cgram.as_slice(),
            PictureMemory::Played => &self.played_cgram,
        }
    }

    fn draws(
        &self,
        phase: Drawing,
        image: &[u8],
        result: &[played::clock_picture::ClockPiece],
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
    projection: ClockProjection,
    image: &[u8],
    slots: &[usize],
) -> Result<Vec<Observation>, Outcome> {
    let scene = SpritePicture::published(image, &context.display)?;
    let shown = slots
        .iter()
        .map(|&at| context.slot_art(&scene, at, projection))
        .collect::<Result<Vec<SlotArt>, Outcome>>()?;
    let drawn = Observation {
        field: projection.phase.to_string(),
        bytes: shown
            .iter()
            .flat_map(|slot| slot.drawing.iter().copied())
            .collect(),
    };
    let coloured = match projection.phase {
        Drawing::Prepared => None,
        Drawing::Published => Some(Observation {
            field: "ridley.warning.clock.colours".into(),
            bytes: shown
                .iter()
                .flat_map(|slot| slot.colours.iter().copied())
                .collect(),
        }),
    };
    Ok(core::iter::once(drawn).chain(coloured).collect())
}

#[derive(Clone, Copy)]
enum PictureMemory {
    Native,
    Played,
}

struct SlotArt {
    drawing: Vec<u8>,
    colours: Vec<u8>,
}

#[derive(Clone, Copy)]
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

fn planned(piece: played::clock_picture::ClockPiece) -> Piece {
    let game::exact::sprites::ClockEntry { entry, obj_bits } =
        game::exact::sprites::clock_entry(piece);
    Piece { entry, obj_bits }
}

fn compose(
    mut context: Vec<Piece>,
    original: &[usize],
    result: &[played::clock_picture::ClockPiece],
) -> Result<ComposedClock, Outcome> {
    let bad = || data_failure(None, "Ceres countdown object slot");
    let mut pieces = result.iter().copied().map(planned);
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
        image: encode(&context),
        slots,
    })
}

fn encode(pieces: &[Piece]) -> Vec<u8> {
    oam_bytes(&Oam {
        low: core::array::from_fn(|slot| entry_at(pieces, slot)),
        high: core::array::from_fn(|byte| high_bits(pieces, byte)),
    })
}

fn entry_at(pieces: &[Piece], slot: usize) -> OamEntry {
    match pieces.get(slot) {
        Some(piece) => piece.entry,
        None => OamEntry::default(),
    }
}

fn high_bits(pieces: &[Piece], byte: usize) -> u8 {
    pieces
        .iter()
        .skip(byte.strict_mul(4))
        .take(4)
        .enumerate()
        .map(|(lane, piece)| (piece.obj_bits & 3) << lane.strict_mul(2))
        .fold(0, core::ops::BitOr::bitor)
}
