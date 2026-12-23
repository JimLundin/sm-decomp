use core::num::Wrapping;

use crate::intro_rooms::state::{DemoPad, IntroActor, RoomStart};
use crate::placement::at_pixels;
use types::supplies::{Ammo, Selectable};
use types::{Pair, Px};

struct Spot {
    centre: Pair<Px>,
    selection: Option<Selectable>,
}

const FIGHT_SPOT: Spot = Spot {
    centre: Pair {
        x: Wrapping(155),
        y: Wrapping(115),
    },
    selection: Some(Selectable::Ammo(Ammo::Missiles)),
};

const DISCOVERY_SPOT: Spot = Spot {
    centre: Pair {
        x: Wrapping(376),
        y: Wrapping(147),
    },
    selection: None,
};

const fn spot(start: RoomStart) -> Spot {
    match start {
        RoomStart::Fight => FIGHT_SPOT,
        RoomStart::Discovery => DISCOVERY_SPOT,
    }
}

pub fn place_samus_in_intro_room(samus: &mut IntroActor, start: RoomStart) {
    let spot = spot(start);
    *samus = IntroActor {
        centre: at_pixels(spot.centre, samus.centre),
        previous: at_pixels(spot.centre, samus.previous),
        selection: spot.selection,
        pad: DemoPad::NEUTRAL,
    };
}
