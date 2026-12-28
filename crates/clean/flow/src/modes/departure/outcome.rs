use rooms::LandingLoadEntry;
use scenes::zebes::HandOn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraw {
    Drawn,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutTaken<Health, Sprites> {
    Station(RandomDraw),
    FlightStarts(HandOn<Health, Sprites>, RandomDraw),
    Flight(RandomDraw),
    LoaderOpens(LandingLoadEntry),
    LoaderContinues,
    Refused,
}

impl<Health, Sprites> CutTaken<Health, Sprites> {
    #[must_use]
    pub const fn draw(&self) -> RandomDraw {
        match self {
            &Self::Station(draw) | &Self::FlightStarts(_, draw) | &Self::Flight(draw) => draw,
            Self::LoaderOpens(_) | Self::LoaderContinues | Self::Refused => RandomDraw::Skipped,
        }
    }
}
