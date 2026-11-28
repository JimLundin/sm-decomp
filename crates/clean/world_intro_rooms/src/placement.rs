//! Spec: `PlaceSamusInIntroRoom`. Samus appears at her own spot in each flashback, with the
//! item that scene shows.
//!
//! Her pose there is the same standing-left placement as the handoff. `RememberIntroPose`,
//! which the samus-intro-turns domain owns, decides it; this placement holds no pose.

use core::num::Wrapping;

use types::intro_rooms::{DemoPad, IntroActor, RoomStart};
use types::save_files::SelectedWeapon;
use types::{Pair, Parts, Position, Px, fixed};

/// Where a flashback places her and what she has selected there.
struct Spot {
    /// The whole pixels of her centre.
    centre: Pair<Px>,
    /// Her selected item.
    selection: SelectedWeapon,
}

/// Spec: `PlaceSamusInIntroRoom`. The fight places her at (155, 115) px with missiles selected.
const FIGHT_SPOT: Spot = Spot {
    centre: Pair {
        x: Wrapping(155),
        y: Wrapping(115),
    },
    selection: SelectedWeapon::Missiles,
};

/// Spec: `PlaceSamusInIntroRoom`. The discovery places her at (376, 147) px with nothing
/// selected.
const DISCOVERY_SPOT: Spot = Spot {
    centre: Pair {
        x: Wrapping(376),
        y: Wrapping(147),
    },
    selection: SelectedWeapon::Nothing,
};

/// Each flashback's spot.
const fn spot(start: RoomStart) -> Spot {
    match start {
        RoomStart::Fight => FIGHT_SPOT,
        RoomStart::Discovery => DISCOVERY_SPOT,
    }
}

/// Spec: `PlaceSamusInIntroRoom`. Places Samus at the started flashback's spot.
///
/// The whole pixels of her centre and of her previous centre become the spot's, each of the
/// four fractions keeping its value; the scene's item is selected; and the demo pad is left
/// with no held or new press.
pub fn place_samus_in_intro_room(samus: &mut IntroActor, start: RoomStart) {
    let spot = spot(start);
    samus.centre = moved_to(samus.centre, spot.centre);
    samus.previous = moved_to(samus.previous, spot.centre);
    samus.selection = spot.selection;
    samus.pad = DemoPad::NEUTRAL;
}

/// The position at these whole pixels, with the fraction it had on each axis.
fn moved_to(position: Position, whole: Pair<Px>) -> Position {
    Pair {
        x: fixed(whole.x, position.x.sub()),
        y: fixed(whole.y, position.y.sub()),
    }
}
