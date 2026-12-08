#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clearing {
    Leave(usize),
    Whole,
}
