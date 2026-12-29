use actors::shaft::look::AlternatingLook;
use actors::shaft::pad::{PadFrame, PadProgram};
use types::program::Frames;

pub(crate) struct PadShow {
    pub look: AlternatingLook,
    pub hold: Frames,
}

impl PadShow {
    pub(crate) fn program<const REST: usize>(self, rest: [Self; REST]) -> PadProgram {
        PadProgram::new(
            self.frame(),
            Vec::from_iter(rest.into_iter().map(Self::frame)),
        )
    }

    const fn frame(self) -> PadFrame {
        PadFrame {
            look: self.look,
            hold: self.hold,
        }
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
