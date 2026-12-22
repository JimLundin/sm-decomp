pub use crate::intro::state::{IntroPictures, Letter, PictureName, Script, Shows, Signal};
use types::program::{self, Cursor, Flow, Frames, NoRow};

pub type Step = program::Step<IntroPictures>;

struct PictureTurn;

impl program::Owner<IntroPictures> for PictureTurn {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, _: &NoRow) -> Flow {
        Flow::End
    }
}

pub(crate) fn walk(cursor: Cursor, script: &Script) -> program::Ran<'_, IntroPictures> {
    program::run(cursor, script, &mut PictureTurn)
}
