use actors::bosses::ridley::flyby::{FlybyContent, FlybyFrame, FlybyPath, FlybyZoom};
use actors::bosses::ridley::getaway::GetawayContent;
use actors::bosses::ridley::waking::{BodyColours, EyeColours, FadeSets, RidleyContent};
use enum_map::enum_map;
use render::{Colour, SeenColours};
use types::{Pair, Picture, Px};

use super::ridley_fixture::{baby_program, pictures};

pub(crate) fn basic_content(
    left_wall: Pair<Px>,
    right_wall: Pair<Px>,
    initial_zoom: FlybyZoom,
) -> RidleyContent {
    RidleyContent {
        baby_program: baby_program(),
        pictures: pictures(),
        baby_sets: enum_map! { _ => SeenColours::BLACK },
        eye_steps: FadeSets::new(vec![EyeColours([Colour::BLACK; 3])]).unwrap(),
        body_sets: FadeSets::new(Vec::from([BodyColours::BLACK])).unwrap(),
        getaway: GetawayContent {
            left_wall,
            right_wall,
            body_colours: [Colour::BLACK; 15],
            wall_colours: [Colour::BLACK; 8],
        },
        flyby: FlybyContent {
            path: FlybyPath {
                first: FlybyFrame {
                    shift: Pair { x: 0, y: 0 },
                    zoom: initial_zoom,
                },
                rest: Vec::new(),
            },
            body_shades: [[Colour::BLACK; 15]; 9],
            baby_looks: enum_map! { _ => Picture::new(0).unwrap() },
            wing_looks: enum_map! { _ => Picture::new(0).unwrap() },
        },
    }
}
