//! Ceres Ridley in the played frame (boss-ceres-ridley parts 3 and 4a): what his placing hands
//! the HUD, his content in the model's terms, and the baby's colours and his own on the screen.
//!
//! He runs first of the room's enemies, on each frame they run; the door of his room runs
//! after him. Fetching his room's contents places him.

use boss_ceres_ridley::{
    BabyColours, BodyColours, Boss, EyeColours, FadeSets, GetawayColours, GetawayContent,
    PaletteBank, RidleyColours, RidleyContent,
};
use data::assets::actors::{BabyShades, CeresRidleyColours};
use data::assets::art::{Colour, ROW_COLOURS};
use world_doors::Palette;

/// The screen's first palette of pieces: the eight background palettes come first.
const SPRITE_ROW: usize = 8;

/// A colour of his content or the baby's has more than 15 bits, or one of his fades has no
/// colour set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColourFault;

/// The boss his placing hands the HUD as encountered, in the HUD's terms.
#[must_use]
pub const fn encountered(boss: Boss) -> interface_hud::Boss {
    match boss {
        Boss::CeresRidley => interface_hud::Boss::RidleyInCeres,
    }
}

/// His content as the model reads it: the eye's steps and the body's colour sets, imported.
///
/// # Errors
/// [`ColourFault`] for a colour past 15 bits, or a fade with no set.
pub fn content(
    colours: &CeresRidleyColours,
    art: &data::assets::ridley_flyby::Flyby,
) -> Result<RidleyContent, ColourFault> {
    Ok(RidleyContent {
        flyby: flyby_content(art)?,
        eye_steps: fade(&colours.eye_steps, EyeColours)?,
        body_sets: fade(&colours.body_sets, BodyColours)?,
        getaway: GetawayContent {
            left_wall: colours.getaway.left_wall,
            right_wall: colours.getaway.right_wall,
            body_colours: checked(&colours.getaway.body_colours)?,
            wall_colours: checked(&colours.getaway.wall_colours)?,
        },
    })
}

fn flyby_content(
    art: &data::assets::ridley_flyby::Flyby,
) -> Result<boss_ceres_ridley::FlybyContent, ColourFault> {
    use boss_ceres_ridley::{FlybyContent, FlybyFrame, FlybyPath, FlybyZoom};
    let frame = |picture: &data::assets::ridley_flyby::PathPicture| {
        Ok(FlybyFrame {
            shift: picture.shift,
            zoom: FlybyZoom::new(picture.zoom).ok_or(ColourFault)?,
        })
    };
    let (first, rest) = art.path.split_first().ok_or(ColourFault)?;
    let mut body_shades = [[types::Colour::BLACK; 15]; 9];
    for (palette, source) in body_shades.iter_mut().zip(&art.body) {
        *palette = checked(source)?;
    }
    let second = types::Picture::new(1).ok_or(ColourFault)?;
    let third = types::Picture::new(2).ok_or(ColourFault)?;
    Ok(FlybyContent {
        path: FlybyPath {
            first: frame(first)?,
            rest: rest.iter().map(frame).collect::<Result<_, _>>()?,
        },
        body_shades,
        baby_looks: enum_map::enum_map! {
            boss_ceres_ridley::FlybyBabyLook::First => types::Picture::default(),
            boss_ceres_ridley::FlybyBabyLook::Middle => second,
            boss_ceres_ridley::FlybyBabyLook::Third => third,
        },
        wing_looks: enum_map::enum_map! {
            types::ceres_getaway::FlybyWingBeat::First => types::Picture::default(),
            types::ceres_getaway::FlybyWingBeat::Second => second,
        },
    })
}

/// `GetawayPicture`: the body colours an active flyby picture selects.
pub(super) fn show_flyby(body: &[types::Colour; 15], palette: &mut Palette) {
    show(RidleyColours::FlybyBody, body, palette);
}

/// A fade's sets, each colour checked, in the model's terms.
fn fade<const N: usize, T: Copy>(
    sets: &[[Colour; N]],
    set: fn([types::Colour; N]) -> T,
) -> Result<FadeSets<T>, ColourFault> {
    let sets = sets
        .iter()
        .map(|shades| checked(shades).map(set))
        .collect::<Result<Vec<_>, _>>()?;
    FadeSets::new(sets).ok_or(ColourFault)
}

/// These content colours as the screen's, each within 15 bits.
fn checked<const N: usize>(shades: &[Colour; N]) -> Result<[types::Colour; N], ColourFault> {
    let mut colours = [types::Colour::BLACK; N];
    for (colour, shade) in colours.iter_mut().zip(shades) {
        *colour = types::Colour::new(shade.0).ok_or(ColourFault)?;
    }
    Ok(colours)
}

/// `ColoursWhere`: the screen shows `colours` at once in each palette the set goes to, from
/// the span's first colour to its last.
fn show(which: RidleyColours, colours: &[types::Colour], palette: &mut Palette) {
    let (rows, _) = palette.screen.as_chunks_mut::<ROW_COLOURS>();
    for span in which.colours_where() {
        let bank = match span.bank {
            PaletteBank::Backgrounds => 0,
            PaletteBank::Pieces => SPRITE_ROW,
        };
        let shown = rows
            .get_mut(bank.saturating_add(usize::from(span.palette)))
            .and_then(|row| row.get_mut(usize::from(span.first)..=usize::from(span.last)));
        for (colour, &set) in shown.into_iter().flatten().zip(colours) {
            *colour = set;
        }
    }
}

/// `BabyCries`: the screen shows the baby's colour set at once; the colours the fade heads
/// for are left as they are.
///
/// # Errors
/// [`ColourFault`] for a content colour past 15 bits, leaving the screen as it was.
pub fn show_baby(
    colours: BabyColours,
    content: &CeresRidleyColours,
    palette: &mut Palette,
) -> Result<(), ColourFault> {
    let shades: &BabyShades = match colours {
        BabyColours::Glow1 => &content.glow1,
        BabyColours::Glow2 => &content.glow2,
        BabyColours::Glow3 => &content.glow3,
        BabyColours::Rest => &content.rest,
    };
    show(RidleyColours::Baby, &checked(shades)?, palette);
    Ok(())
}

/// `EyeFadesIn`: the screen shows the eye's set at once.
pub fn show_eye(colours: EyeColours, palette: &mut Palette) {
    show(RidleyColours::Eye, &colours.0, palette);
}

/// `BodyFadesIn`: the screen shows the body's set at once.
pub fn show_body(colours: BodyColours, palette: &mut Palette) {
    show(RidleyColours::Body, &colours.0, palette);
}

/// One of the three getaway colour sets at the stopped cut.
pub(super) fn show_getaway(which: RidleyColours, colours: GetawayColours, palette: &mut Palette) {
    let set: &[types::Colour] = match which {
        RidleyColours::GetawayBody => &colours.background_body,
        RidleyColours::GetawayWalls => &colours.background_walls,
        RidleyColours::GetawaySpriteWalls => &colours.sprite_walls,
        RidleyColours::Baby
        | RidleyColours::Eye
        | RidleyColours::Body
        | RidleyColours::FlybyBody => {
            return;
        }
    };
    show(which, set, palette);
}
