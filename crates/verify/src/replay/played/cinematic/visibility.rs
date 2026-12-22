use super::super::background::{HEIGHT, TiledLayer, WIDTH};
use super::{Layer, Registers, SpritePicture, art, lit, oam_bytes};
use crate::replay::{
    data_failure,
    result::Outcome,
    sprites::{SpriteInk, SpriteRows},
};
use data::assets::art::BackgroundPriority;
use game::state::video::{Layers, Video, Windows};
use oracle_record::FrameRecord;
use render::Colour;

const INTERLEAVE: u8 = 8;
const INTERLACED_OBJECTS: u8 = 2;
const BACKDROP: u8 = 0x20;

pub(super) fn check(record: &FrameRecord, video: &Video, cut: u64) -> Result<(), Outcome> {
    let native = crate::ppu::registers(&record.ppu);
    let shown = &video.committed;
    if !lit(&native) || (plain(&native) && plain(shown)) {
        return Ok(());
    }
    let palette = video.memory.cgram.map(|colour| colour.0);
    let oam = oam_bytes(&video.memory.oam);
    let fields = |view: &Registers| {
        if view.settings.0 & INTERLACED_OBJECTS == 0 {
            [SpriteRows::All, SpriteRows::All]
        } else {
            [SpriteRows::Even, SpriteRows::Odd]
        }
    };
    for (original, produced) in fields(&native).into_iter().zip(fields(shown)) {
        let expected = picture(
            &native,
            &record.oam,
            (&record.vram, &record.cgram),
            original,
        )?;
        let actual = picture(
            shown,
            &oam,
            (video.memory.vram.as_slice(), &palette),
            produced,
        )?;
        if expected != actual {
            return Err(Outcome::Difference {
                cut,
                field: "cinematic.visibility".into(),
            });
        }
        if matches!((original, produced), (SpriteRows::All, SpriteRows::All)) {
            break;
        }
    }
    Ok(())
}

fn plain(view: &Registers) -> bool {
    let math = view.colour_math;
    view.settings.0 & (INTERLEAVE | INTERLACED_OBJECTS) == 0
        && view.main_window_mask.is_empty()
        && math.select.0 & 0xc0 == 0
        && math.layers.0 & 0x31 == 0
        && (!view.mode.is_mode7()
            || !view.main_screen.contains(Layer::Bg1)
            || (math.select.0 & 1 == 0 && art::mosaic(view).get() == 1))
}

fn picture(
    view: &Registers,
    oam: &[u8],
    (vram, colours): (&[u16], &[u16]),
    rows: SpriteRows,
) -> Result<Vec<[Colour; 2]>, Outcome> {
    let mut sprites = vec![[None; WIDTH]; HEIGHT];
    for ink in SpritePicture::scan(oam, view, rows)?.ink(vram)? {
        if let Some(pixel) = sprites
            .get_mut(usize::from(ink.y))
            .and_then(|line| line.get_mut(usize::from(ink.x)))
        {
            *pixel = Some(ink);
        }
    }
    let tiled = TiledLayer::from_screen(view, 0)?;
    let step = art::mosaic(view);
    let mut output = Vec::with_capacity(WIDTH * HEIGHT);
    for (y, line) in sprites.into_iter().enumerate() {
        let row = art::sample_origin(y, step).strict_add(1);
        let affine = art::PlaneRow::new(view, row)?;
        for (x, object) in line.into_iter().enumerate() {
            let point = [art::sample_origin(x, step), row];
            let plane = background(view, (tiled, &affine), point, vram)?;
            let layers = Picture { plane, object };
            output.push(layers.colours(view, x.to_le_bytes()[0], colours)?);
        }
    }
    Ok(output)
}

fn background(
    view: &Registers,
    (tiled, affine): (TiledLayer, &art::PlaneRow),
    [x, y]: [usize; 2],
    page: &[u16],
) -> Result<Option<(u8, usize)>, Outcome> {
    if !view.mode.is_mode7() {
        return Ok(tiled.sample([x, y], page)?.map(|(priority, slot)| {
            (
                match priority {
                    BackgroundPriority::Behind => 2,
                    BackgroundPriority::Front => 3,
                },
                slot,
            )
        }));
    }
    let Some(point) = affine.point(x) else {
        return Ok(None);
    };
    match art::affine_index(page, point)? {
        0 => Ok(None),
        ink => Ok(Some((1, ink))),
    }
}

struct Picture {
    plane: Option<(u8, usize)>,
    object: Option<SpriteInk>,
}

#[derive(Clone, Copy)]
struct Pixel {
    colour: Colour,
    blend: u8,
}

impl Picture {
    fn colours(&self, view: &Registers, x: u8, palette: &[u16]) -> Result<[Colour; 2], Outcome> {
        let w = view.windows;
        let [bg, _, sprites] = w.select;
        let mut hidden = Layers::default();
        if window(w, x, bg.0, w.background_logic.0) {
            hidden.insert(Layer::Bg1);
        }
        if window(w, x, sprites.0, w.object_logic.0) {
            hidden.insert(Layer::Objects);
        }
        let get = |layers: Layers, mask: Layers| {
            let shown =
                |layer| layers.contains(layer) && !(hidden.contains(layer) && mask.contains(layer));
            pixel(
                view,
                palette,
                self.plane.filter(|_| shown(Layer::Bg1)),
                self.object.filter(|_| shown(Layer::Objects)),
            )
        };
        let main = get(view.main_screen, view.main_window_mask)?;
        let sub = get(view.sub_screen, view.sub_window_mask)?;
        let shown = colour(view, main, sub, x);
        Ok(if view.settings.0 & INTERLEAVE == 0 {
            [shown; 2]
        } else {
            [sub.colour, shown]
        })
    }
}

fn pixel(
    view: &Registers,
    palette: &[u16],
    plane: Option<(u8, usize)>,
    object: Option<SpriteInk>,
) -> Result<Pixel, Outcome> {
    let (blend, slot) = match (plane, object) {
        (Some((priority, slot)), Some(ink)) if ink.priority < priority => (1, slot),
        (_, Some(ink)) => (if ink.slot < 192 { 0 } else { 0x10 }, ink.slot),
        (Some((_, slot)), None) => (1, slot),
        (None, None) => (BACKDROP, 0),
    };
    let colour = if blend == 1 && view.mode.is_mode7() && view.colour_math.select.0 & 1 != 0 {
        let ink = u16::try_from(slot).map_err(|_| data_failure(None, "Zebes direct colour"))?;
        Colour::from_channels([(ink & 7) << 2, (ink & 0x38) >> 1, (ink & 0xc0) >> 3])
    } else {
        palette
            .get(slot)
            .and_then(|rgb| Colour::new(rgb & 0x7fff))
            .ok_or_else(|| data_failure(None, "Zebes displayed colour"))?
    };
    Ok(Pixel { colour, blend })
}

fn colour(view: &Registers, main: Pixel, sub: Pixel, column: u8) -> Colour {
    let windows = view.windows;
    let [_, _, selection] = windows.select;
    let applies = |rule: u8| match rule & 3 {
        0 => false,
        1 | 2 => {
            window(
                windows,
                column,
                selection.0 >> 4,
                windows.object_logic.0 >> 2,
            ) == (rule & 3 == 2)
        }
        _ => true,
    };
    let blend = view.colour_math;
    let base = if applies(blend.select.0 >> 6) {
        Colour::BLACK
    } else {
        main.colour
    };
    if blend.layers.0 & main.blend == 0 || applies(blend.select.0 >> 4) {
        return base;
    }
    let fixed = blend.fixed;
    let use_sub = blend.select.0 & 2 != 0;
    let operand = if use_sub && sub.blend != BACKDROP {
        sub.colour.channels()
    } else {
        [fixed.red, fixed.green, fixed.blue].map(u16::from)
    };
    let shift = u32::from(blend.layers.0 & 0x40 != 0 && (!use_sub || sub.blend != BACKDROP));
    let channel = |a: u16, b: u16| {
        let combined = if blend.layers.0 & 0x80 == 0 {
            a.saturating_add(b)
        } else {
            a.saturating_sub(b)
        };
        (combined >> shift).min(31)
    };
    let [red, green, blue] = base.channels();
    let [r, g, b] = operand;
    Colour::from_channels([channel(red, r), channel(green, g), channel(blue, b)])
}

fn window(windows: Windows, column: u8, select: u8, logic: u8) -> bool {
    let [left, right, other_left, other_right] = windows.edges;
    let first = (left..=right).contains(&column) ^ (select & 1 != 0);
    let second = (other_left..=other_right).contains(&column) ^ (select & 4 != 0);
    match select & 0x0a {
        0 => false,
        2 => first,
        8 => second,
        _ => match logic & 3 {
            0 => first || second,
            1 => first && second,
            2 => first != second,
            _ => first == second,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inverted_or_combined_window_only_masks_its_selected_pixels() {
        let windows = Windows {
            edges: [7, 18, 13, 21],
            ..Windows::default()
        };
        let masked = |select, logic| {
            (0..=30)
                .filter(|&x| window(windows, x, select, logic))
                .collect::<Vec<_>>()
        };
        assert_eq!(masked(2, 0), (7..=18).collect::<Vec<_>>());
        assert_eq!(masked(3, 0), (0..7).chain(19..=30).collect::<Vec<_>>());
        assert_eq!(masked(10, 0), (7..=21).collect::<Vec<_>>());
        assert_eq!(masked(10, 1), (13..=18).collect::<Vec<_>>());
        assert_eq!(masked(10, 2), (7..13).chain(19..=21).collect::<Vec<_>>());
        assert_eq!(
            masked(10, 3),
            (0..7).chain(13..=18).chain(22..=30).collect::<Vec<_>>()
        );
    }
}
