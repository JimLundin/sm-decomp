use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LocationId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DoorId(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remembered<Id: Ord>(pub BTreeSet<Id>);

impl<Id: Ord + Copy> Remembered<Id> {
    pub(crate) fn remember(&mut self, id: Option<Id>) {
        self.0.extend(id);
    }

    #[must_use]
    pub fn has(&self, id: Id) -> bool {
        self.0.contains(&id)
    }
}

impl<Id: Ord> Default for Remembered<Id> {
    fn default() -> Self {
        Self(BTreeSet::new())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapStatus {
    #[default]
    Unmapped,
    Downloaded,
    OnArrival,
}

impl MapStatus {
    #[must_use]
    pub const fn is_known(self) -> bool {
        matches!(self, Self::Downloaded | Self::OnArrival)
    }

    pub(crate) const fn entered(self) -> Self {
        match self {
            Self::Downloaded => Self::Downloaded,
            Self::Unmapped | Self::OnArrival => Self::OnArrival,
        }
    }

    pub(crate) const fn left(self) -> Self {
        match self {
            Self::OnArrival => Self::Downloaded,
            Self::Unmapped | Self::Downloaded => self,
        }
    }
}
