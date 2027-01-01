pub(super) mod art;

struct VideoWords {
    vram: Vec<u16>,
    palette: Vec<u16>,
}
mod visibility;

#[cfg(test)]
pub(super) use visibility::compare_shown;

use crate::replay::plane::{PlaneEdge, PublishedTransform};

use crate::replay::BackgroundMode;
use crate::replay::compare::{Observation, ObservationLanes};
use game::state::video::{
    DisplaySettings, Layer, Mode7Select, Registers, SCROLL_BITS, TilemapBase,
};

const OBJECT_LAYER: u32 = 0x10;
const EXTRA_AFFINE_BACKGROUND: u8 = 0x40;
const FLIPS: u8 = 0b11;
const SCREEN_OVERFLOW: u8 = 0x80;
const TILE_ZERO_FILL: u8 = 0x40;

use crate::replay::sprites::{SpritePicture, oam_bytes};

pub(in crate::replay) fn zebes(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) -> Result<(), super::Outcome> {
    departure(record, video, cut)?;
    visibility::check(record, video, cut)
}

pub(in crate::replay) fn departure(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) -> Result<(), super::Outcome> {
    let native = crate::ppu::registers(&record.ppu);
    let mut lanes = ObservationLanes {
        expected: Vec::new(),
        actual: Vec::new(),
    };
    observe(&mut lanes, record, &native, video)?;
    crate::replay::compared(cut, &lanes.expected, &lanes.actual)?;
    art::check(record, &native, video, cut)
}

pub(super) fn observe(
    lanes: &mut ObservationLanes<Vec<Observation>>,
    record: &oracle_record::FrameRecord,
    native: &Registers,
    video: &game::state::video::Video,
) -> Result<(), super::Outcome> {
    plane(lanes, native, &video.committed)?;
    let ObservationLanes { expected, actual } = lanes;
    if is_lit(native) && native.main_screen.contains(Layer::Objects) {
        let field = |picture: SpritePicture| Observation {
            field: "cinematic.sprites".into(),
            bytes: picture.draws(),
        };
        expected.push(field(SpritePicture::published(&record.oam, native)?));
        actual.push(field(SpritePicture::published(
            &oam_bytes(&video.memory.oam),
            &video.committed,
        )?));
    }
    Ok(())
}

fn plane(
    lanes: &mut ObservationLanes<Vec<Observation>>,
    native: &Registers,
    committed: &Registers,
) -> Result<(), super::Outcome> {
    lanes.expected.push(light(native));
    lanes.actual.push(light(committed));
    if is_lit(native) {
        shown_plane(lanes, native, committed)
    } else {
        Ok(())
    }
}

fn shown_plane(
    lanes: &mut ObservationLanes<Vec<Observation>>,
    native: &Registers,
    committed: &Registers,
) -> Result<(), super::Outcome> {
    let ObservationLanes { expected, actual } = lanes;
    let main = |registers| quantity("main", main_layers(registers).into());
    expected.push(main(native));
    actual.push(main(committed));
    if native.main_screen.contains(Layer::Bg1) {
        expected.extend(background(native));
        actual.extend(background(committed));
        if native.mode.is_mode7() {
            expected.extend(affine(native)?);
            actual.extend(affine(committed)?);
        } else {
            expected.push(tile_side(native));
            actual.push(tile_side(committed));
        }
    }
    Ok(())
}

pub(super) fn light(registers: &Registers) -> Observation {
    quantity(
        "light",
        i64::from(crate::replay::light::visible_brightness(registers)),
    )
}

pub(super) const fn is_lit(registers: &Registers) -> bool {
    crate::replay::light::visible_brightness(registers) != 0
}

const fn main_layers(registers: &Registers) -> u32 {
    let DisplaySettings(settings) = registers.settings;
    let backgrounds = match BackgroundMode::read(registers.mode).code() {
        0 => 0b1111,
        1 => 0b0111,
        6 => 0b0001,
        7 => match settings & EXTRA_AFFINE_BACKGROUND {
            0 => 0b0001,
            _ => 0b0011,
        },
        _ => 0b0011,
    };
    registers.main_screen.bits & (backgrounds | OBJECT_LAYER)
}

fn tile_side(registers: &Registers) -> Observation {
    quantity(
        "tile-side",
        if BackgroundMode::read(registers.mode).has_small_bg1() {
            8
        } else {
            16
        },
    )
}

const fn last_pixel(map_bits: u8, extra_page: u8) -> u16 {
    if map_bits & extra_page == 0 { 255 } else { 511 }
}

fn background(registers: &Registers) -> [Observation; 3] {
    let [bg1, ..] = registers.scroll;
    let [TilemapBase(map_bits), ..] = registers.tilemaps;
    let position = |value: u16, extra_page: u8| {
        if registers.mode.is_mode7() {
            value & SCROLL_BITS
        } else {
            value & last_pixel(map_bits, extra_page)
        }
    };
    [
        quantity(
            "layout",
            i64::from(BackgroundMode::read(registers.mode).code()),
        ),
        quantity("scroll-x", i64::from(position(bg1.x, 1))),
        quantity("scroll-y", i64::from(position(bg1.y, 2))),
    ]
}

fn affine(registers: &Registers) -> Result<[Observation; 2], super::Outcome> {
    let plane = registers.mode7;
    let Mode7Select(select) = plane.select;
    let mask = if select & SCREEN_OVERFLOW == 0 {
        FLIPS
    } else {
        FLIPS | SCREEN_OVERFLOW | TILE_ZERO_FILL
    };
    let effective = select & mask;
    let transform = PublishedTransform::from_plane(plane, PlaneEdge::read(plane));
    Ok([
        Observation::unframed("cinematic.plane.transform", &transform)?,
        quantity("orientation-and-edges", effective.into()),
    ])
}

fn quantity(field: &str, value: i64) -> Observation {
    Observation::quantity(&format!("cinematic.plane.{field}"), value)
}

#[cfg(test)]
mod tests;
