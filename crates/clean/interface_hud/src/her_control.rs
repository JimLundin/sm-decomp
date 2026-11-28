//! Her control as the frame begins (§1.3): who moves her and which way she faces, both as her
//! control reports them. Select and item cancel read both; the countdown reads who moves her.

/// Who moves her as the frame begins (§1.3). The opening's scenes aren't frames of play, so
/// they have no value here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MovedBy {
    /// The player.
    Player,
    /// A demo that plays by itself.
    Demo,
    /// Someone else holds her: a scene, a station, a hit's push.
    SomeoneElse,
    /// The station's elevator holds her, from the frame after she reaches it: she is locked and
    /// the screen blacks out.
    Elevator,
}

/// Which way her pose faces as the frame begins, as the last frame left it (§1.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Facing {
    /// Any way but the screen.
    Away,
    /// Her pose faces the screen.
    Screen,
}

/// Spec: CyclingItems, CancellingTheItem. She can switch when the player or a demo that plays
/// by itself moves her and she doesn't face the screen, both as the frame begins. While someone
/// else or the station's elevator holds her, or she faces the screen, item select and item
/// cancel do nothing. The pose that counts is the one the last frame left, so on the frame she
/// turns to face the screen she can still switch.
pub const fn she_can_switch(moved_by: MovedBy, facing: Facing) -> bool {
    match (moved_by, facing) {
        (MovedBy::Player | MovedBy::Demo, Facing::Away) => true,
        (MovedBy::SomeoneElse | MovedBy::Elevator, _) | (_, Facing::Screen) => false,
    }
}
