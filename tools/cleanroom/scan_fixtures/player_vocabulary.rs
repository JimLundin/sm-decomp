//! Player vocabulary the name scan once refused, from confined sessions' scan logs. Each line
//! here hit the scan before a pair stopped crossing a boundary and prose stopped counting pairs.

/// The colours of one palette that a colour set fills, from its first to its last.
/// The vector's check: its colour sets' palettes, or its picture's draws.
/// Her moves: the push `hit` gives her this frame, where a hit pushes her.
/// A step outside play that gives a frame of play's outputs.
/// While the station's elevator holds her, and through a door's passage.
/// Drawing with no pieces.
/// No equipment at all, cleared whole: no item, no beam and no part.
/// The row its origin would be at.
/// How many times a frame draws the game's random number.
/// A frame draws the random number 0 or 1 times.
/// A frame, whatever the stage and whether or not it is drawn.
/// Below shows that piece 512 rows up, at the screen's top edge.
/// The art origin is her centre on screen.
/// A button newly pressed, then held, then released.
/// The A, B, X, Y, L, R, Start, Select, Up, Down, Left and Right buttons.
pub fn finished(frames: &[u16]) -> u16 {
    let mut newly_pressed = 0;
    for &pressed in input::finished_frames(frames) {
        newly_pressed |= pressed;
    }
    newly_pressed
}

/// Which way she faces while she stands.
pub const fn standing_facing(left: bool) -> bool {
    left
}

/// The pad's buttons, by the names the controller setup gives them.
pub struct Buttons {
    pub b_button: bool,
    pub x_button: bool,
    pub y_button: bool,
    pub l_button: bool,
    pub r_button: bool,
    pub start_button: bool,
    pub select_button: bool,
}

mod input {
    pub fn finished_frames(frames: &[u16]) -> &[u16] {
        frames
    }
}
