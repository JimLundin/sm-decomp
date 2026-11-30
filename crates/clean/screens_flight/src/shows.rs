use types::flight::{FlightShows, NoFlightAction};
use types::program::{self, At, Cursor, Flow, Frames, StepIndex};

pub const PROGRAM_ENTRY: Cursor = Cursor {
    at: At::Before(StepIndex(0)),
    hold: Frames::ONE,
    counter: None,
};

pub struct FlightShowOwner;

impl<T: program::Row> program::Owner<FlightShows<T>> for FlightShowOwner {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, _own: &NoFlightAction) -> Flow {
        Flow::End
    }
}
