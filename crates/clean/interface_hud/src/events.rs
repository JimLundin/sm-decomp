use serde::{Deserialize, Serialize};

use crate::item::SelectableItem;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum HudEvent {
    Switched { item: Option<SelectableItem> },
    Click,
}
