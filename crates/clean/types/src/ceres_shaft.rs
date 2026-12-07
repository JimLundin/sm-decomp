use serde::{Deserialize, Serialize};

use crate::{Pair, Px};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftView {
    pub pivot: Pair<Px>,
    pub matrix: [i16; 4],
}
