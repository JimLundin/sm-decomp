use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentRefused {
    DoorShow,
    DoorProgram,
    RidleyPictures,
    TailMark,
    RemainingTurns,
    WarningSubtitle,
    BabyProgram,
    OverlayProgram,
    PadProgram,
    VentProgram,
    ShutterCapacity,
}

impl fmt::Display for ContentRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::DoorShow => "invalid door show kind or Ridley draw",
            Self::DoorProgram => "invalid door program",
            Self::RidleyPictures => "invalid Ridley picture programs",
            Self::TailMark => "invalid tail mark",
            Self::RemainingTurns => "invalid remaining turns",
            Self::WarningSubtitle => "invalid warning subtitle program",
            Self::BabyProgram => "invalid baby program",
            Self::OverlayProgram => "invalid overlay program",
            Self::PadProgram => "invalid pad program",
            Self::VentProgram => "invalid vent program",
            Self::ShutterCapacity => "the population holds more Shutter entries than their slots",
        })
    }
}
