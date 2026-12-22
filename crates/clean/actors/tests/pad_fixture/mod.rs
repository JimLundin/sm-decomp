use actors::shaft::look::AlternatingLook;
use actors::shaft::pad::PadProgram;
use types::program::Frames;

pub(crate) const REFERENCE_SHOWS: [(AlternatingLook, Frames); 2] = [
    (AlternatingLook::First, Frames::ONE),
    (AlternatingLook::Second, Frames::ONE),
];

pub(crate) fn reference() -> PadProgram {
    let [first, second] = REFERENCE_SHOWS;
    PadProgram::new(first, [second])
}
