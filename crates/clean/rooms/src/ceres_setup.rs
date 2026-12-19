use actors::bosses::ridley::outcome::RidleyOutcome;
use effects::haze::HazeColour;

#[must_use]
pub const fn haze_colour(ridley: RidleyOutcome) -> HazeColour {
    match ridley {
        RidleyOutcome::Undefeated => HazeColour::Blue,
        RidleyOutcome::Defeated => HazeColour::Red,
    }
}
