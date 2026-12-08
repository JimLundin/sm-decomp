use actors::ceres::{
    BabyColours, BodyColours, Boss, EyeColours, FadeSets, GetawayColours, GetawayContent,
    PaletteBank, RidleyColours, RidleyContent,
};
use data::assets::actors::{BabyShades, CeresRidleyColours};
use data::assets::art::{Colour, ROW_COLOURS};
use render::Palettes;

/// The palette's first sprite row, past the backgrounds' eight.
const SPRITE_ROW: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColourFault;

#[must_use]
pub const fn encountered(boss: Boss) -> hud::Boss {
    match boss {
        Boss::CeresRidley => hud::Boss::RidleyInCeres,
    }
}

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
            body_colours: colours.getaway.body_colours,
            wall_colours: colours.getaway.wall_colours,
        },
    })
}

fn flyby_content(
    art: &data::assets::ridley_flyby::Flyby,
) -> Result<actors::ceres::FlybyContent, ColourFault> {
    use actors::ceres::{FlybyContent, FlybyFrame, FlybyPath, FlybyZoom};
    let frame = |picture: &data::assets::ridley_flyby::PathPicture| {
        Ok(FlybyFrame {
            shift: picture.shift,
            zoom: FlybyZoom::new(picture.zoom).ok_or(ColourFault)?,
        })
    };
    let (first, rest) = art.path.split_first().ok_or(ColourFault)?;
    let second = types::Picture::new(1).ok_or(ColourFault)?;
    let third = types::Picture::new(2).ok_or(ColourFault)?;
    Ok(FlybyContent {
        path: FlybyPath {
            first: frame(first)?,
            rest: rest.iter().map(frame).collect::<Result<_, _>>()?,
        },
        body_shades: art.body,
        baby_looks: enum_map::enum_map! {
            actors::ceres::FlybyBabyLook::First => types::Picture::default(),
            actors::ceres::FlybyBabyLook::Middle => second,
            actors::ceres::FlybyBabyLook::Third => third,
        },
        wing_looks: enum_map::enum_map! {
            actors::ceres::ceres_getaway::FlybyWingBeat::First => types::Picture::default(),
            actors::ceres::ceres_getaway::FlybyWingBeat::Second => second,
        },
    })
}

pub(super) fn show_flyby(body: &[render::Colour; 15], palette: &mut Palettes) {
    show(RidleyColours::FlybyBody, body, palette);
}

fn fade<const N: usize, T: Copy>(
    sets: &[[Colour; N]],
    set: fn([render::Colour; N]) -> T,
) -> Result<FadeSets<T>, ColourFault> {
    let sets = sets.iter().copied().map(set).collect();
    FadeSets::new(sets).ok_or(ColourFault)
}

fn show(which: RidleyColours, colours: &[render::Colour], palette: &mut Palettes) {
    let (rows, _) = palette.current.0.as_chunks_mut::<ROW_COLOURS>();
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

pub fn show_baby(colours: BabyColours, content: &CeresRidleyColours, palette: &mut Palettes) {
    let shades: &BabyShades = match colours {
        BabyColours::Glow1 => &content.glow1,
        BabyColours::Glow2 => &content.glow2,
        BabyColours::Glow3 => &content.glow3,
        BabyColours::Rest => &content.rest,
    };
    show(RidleyColours::Baby, shades, palette);
}

pub fn show_eye(colours: EyeColours, palette: &mut Palettes) {
    show(RidleyColours::Eye, &colours.0, palette);
}

pub fn show_body(colours: BodyColours, palette: &mut Palettes) {
    show(RidleyColours::Body, &colours.0, palette);
}

pub(super) fn show_getaway(which: RidleyColours, colours: GetawayColours, palette: &mut Palettes) {
    let set: &[render::Colour] = match which {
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
