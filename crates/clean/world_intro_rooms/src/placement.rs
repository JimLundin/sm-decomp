use core::num::Wrapping;

use types::intro_rooms::{DemoPad, IntroActor, RoomStart};
use types::save_files::SelectedWeapon;
use types::{Pair, Parts, Position, Px, fixed};

struct Spot {
    centre: Pair<Px>,
    selection: SelectedWeapon,
}

const FIGHT_SPOT: Spot = Spot {
    centre: Pair {
        x: Wrapping(155),
        y: Wrapping(115),
    },
    selection: SelectedWeapon::Missiles,
};

const DISCOVERY_SPOT: Spot = Spot {
    centre: Pair {
        x: Wrapping(376),
        y: Wrapping(147),
    },
    selection: SelectedWeapon::Nothing,
};

const fn spot(start: RoomStart) -> Spot {
    match start {
        RoomStart::Fight => FIGHT_SPOT,
        RoomStart::Discovery => DISCOVERY_SPOT,
    }
}

pub fn place_samus_in_intro_room(samus: &mut IntroActor, start: RoomStart) {
    let spot = spot(start);
    samus.centre = moved_to(samus.centre, spot.centre);
    samus.previous = moved_to(samus.previous, spot.centre);
    samus.selection = spot.selection;
    samus.pad = DemoPad::NEUTRAL;
}

fn moved_to(position: Position, whole: Pair<Px>) -> Position {
    Pair {
        x: fixed(whole.x, position.x.sub()),
        y: fixed(whole.y, position.y.sub()),
    }
}
