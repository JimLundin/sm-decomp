use serde::{Deserialize, Serialize};

use crate::supplies::Selectable;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemControls {
    Ran,
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemControlOutcome {
    Skipped,
    Ran(ItemControlAnswer),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemControlAnswer {
    pub eligible: bool,
    pub before: Option<Selectable>,
    pub after: Option<Selectable>,
}
