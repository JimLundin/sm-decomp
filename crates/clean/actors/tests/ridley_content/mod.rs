use actors::bosses::ridley::flyby::{FlybyContent, FlybyFrame, FlybyPath, FlybyZoom};
use actors::bosses::ridley::getaway::GetawayContent;
use actors::bosses::ridley::waking::{BodyColours, EyeColours, FadeSets, RidleyContent};
use enum_map::enum_map;
use render::{Colour, SeenColours};
use types::{Pair, Px};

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
        eye_steps: FadeSets::new(Vec::from([EyeColours(std::array::repeat(Colour::BLACK))]))
            .unwrap(),
        body_sets: FadeSets::new(Vec::from([BodyColours::BLACK])).unwrap(),
        getaway: GetawayContent {
            left_wall,
            right_wall,
            body_colours: std::array::repeat(Colour::BLACK),
            wall_colours: std::array::repeat(Colour::BLACK),
        },
        flyby: FlybyContent {
            path: FlybyPath {
                first: FlybyFrame {
                    shift: Pair { x: 0, y: 0 },
                    zoom: initial_zoom,
                },
                rest: Vec::new(),
            },
            body_shades: std::array::repeat(std::array::repeat(Colour::BLACK)),
            baby_looks: enum_map::EnumMap::default(),
            wing_looks: enum_map::EnumMap::default(),
        },
    }
}
