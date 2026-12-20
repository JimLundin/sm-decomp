use serde::{Deserialize, Serialize};
use types::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FigureLook {
    Closed,
    Ajar1,
    Ajar2,
    Ajar3,
    Open,
    Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figure {
    pub look: FigureLook,
    pub facing: Side,
}
