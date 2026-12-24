use actors::shaft::look::AlternatingLook;
use actors::shaft::pad::PadProgram;
use types::program::Frames;

pub(crate) struct PadShow {
    pub look: AlternatingLook,
    pub hold: Frames,
}

impl PadShow {
    pub(crate) fn program<const REST: usize>(self, rest: [Self; REST]) -> PadProgram {
        PadProgram::new(
            (self.look, self.hold),
            rest.into_iter().map(|show| (show.look, show.hold)),
        )
    }
}

pub(crate) const REFERENCE_SHOWS: [PadShow; 2] = [
    PadShow {
        look: AlternatingLook::First,
        hold: Frames::ONE,
    },
    PadShow {
        look: AlternatingLook::Second,
        hold: Frames::ONE,
    },
];

pub(crate) fn reference() -> PadProgram {
    let [first, second] = REFERENCE_SHOWS;
    first.program([second])
}
