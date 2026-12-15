use render::{Colour, ColourOwner};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourRun {
    pub over: ColourOwner,
    pub colours: Vec<Colour>,
}
