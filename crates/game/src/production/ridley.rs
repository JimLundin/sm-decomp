use actors::bosses::Boss;
use actors::bosses::ridley::getaway::GetawayContent;
use actors::bosses::ridley::waking::{BodyColours, EyeColours, FadeSets, RidleyContent};
use data::assets::actors::CeresRidleyColours;
use data::assets::art::Colour;
use render::SeenColours;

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
    pictures: &data::assets::ridley_picture::Art,
) -> Result<RidleyContent, ColourFault> {
    Ok(RidleyContent {
        pictures: pictures.pictures.clone(),
        baby_program: pictures.baby_program.clone(),
        flyby: flyby_content(art)?,
        baby_sets: enum_map::EnumMap::from_array(
            [colours.glow1, colours.glow2, colours.glow3, colours.rest].map(SeenColours),
        ),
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
) -> Result<actors::bosses::ridley::flyby::FlybyContent, ColourFault> {
    use actors::bosses::ridley::flyby::{FlybyContent, FlybyFrame, FlybyPath, FlybyZoom};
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
            rest: rest
                .iter()
                .map(frame)
                .collect::<Result<Vec<FlybyFrame>, ColourFault>>()?,
        },
        body_shades: art.body,
        baby_looks: enum_map::enum_map! {
            actors::bosses::ridley::flyby::FlybyBabyLook::First => types::Picture::default(),
            actors::bosses::ridley::flyby::FlybyBabyLook::Middle => second,
            actors::bosses::ridley::flyby::FlybyBabyLook::Third => third,
        },
        wing_looks: enum_map::enum_map! {
            actors::bosses::ridley::getaway::progress::FlybyWingBeat::First => types::Picture::default(),
            actors::bosses::ridley::getaway::progress::FlybyWingBeat::Second => second,
        },
    })
}

fn fade<const N: usize, T: Copy>(
    sets: &[[Colour; N]],
    set: fn([render::Colour; N]) -> T,
) -> Result<FadeSets<T>, ColourFault> {
    let colour_sets = sets.iter().copied().map(set).collect();
    FadeSets::new(colour_sets).ok_or(ColourFault)
}
