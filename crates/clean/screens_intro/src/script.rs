pub use types::intro::{Letter, PictureName, Shows, Signal};
use types::program::{self, Cursor, Flow, Frames, NoRow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroPictures {}

impl program::Family for IntroPictures {
    type Shows = Shows;
    type Hold = Frames;
    type Signal = Signal;
    type Spawn = NoRow;
    type Own = NoRow;
}

pub type Script = program::Program<IntroPictures>;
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

pub fn walk(cursor: Cursor, script: &Script) -> program::Ran<'_, IntroPictures> {
    program::run(cursor, script, &mut PictureTurn)
}
