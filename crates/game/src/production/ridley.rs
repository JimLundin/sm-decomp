use actors::bosses::Boss;
use actors::bosses::ridley::getaway::GetawayContent;
use actors::bosses::ridley::waking::{BodyColours, EyeColours, FadeSets, RidleyContent};
use data::assets::actors::CeresRidleyColours;
use data::assets::art::Colour;
use render::SeenColours;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentFault {
    UnfitZoom,
    EmptyFlybyPath,
    MissingPicture,
    UnfitFadeSets,
}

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
) -> Result<RidleyContent, ContentFault> {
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
) -> Result<actors::bosses::ridley::flyby::FlybyContent, ContentFault> {
    use actors::bosses::ridley::flyby::{FlybyContent, FlybyFrame, FlybyPath, FlybyZoom};
    let frame = |picture: &data::assets::ridley_flyby::PathPicture| {
        Ok(FlybyFrame {
            shift: picture.shift,
            zoom: FlybyZoom::new(picture.zoom).ok_or(ContentFault::UnfitZoom)?,
        })
    };
    let (first, rest) = art.path.split_first().ok_or(ContentFault::EmptyFlybyPath)?;
    let second = types::Picture::new(1).ok_or(ContentFault::MissingPicture)?;
    let third = types::Picture::new(2).ok_or(ContentFault::MissingPicture)?;
    Ok(FlybyContent {
        path: FlybyPath {
            first: frame(first)?,
            rest: rest
                .iter()
                .map(frame)
                .collect::<Result<Vec<FlybyFrame>, ContentFault>>()?,
        },
        body_shades: art.body,
        baby_looks: enum_map::EnumMap::from_array([types::Picture::default(), second, third]),
        wing_looks: enum_map::EnumMap::from_array([types::Picture::default(), second]),
    })
}

fn fade<const N: usize, T>(
    sets: &[[Colour; N]],
    set: fn([render::Colour; N]) -> T,
) -> Result<FadeSets<T>, ContentFault> {
    let colour_sets = sets.iter().copied().map(set).collect();
    FadeSets::new(colour_sets).ok_or(ContentFault::UnfitFadeSets)
}
