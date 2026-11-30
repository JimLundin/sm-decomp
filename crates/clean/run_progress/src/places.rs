use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered<Id>(pub BTreeSet<Id>);

impl<Id: Ord + Copy> Remembered<Id> {
    pub(crate) fn remember(&mut self, id: Option<Id>) {
        self.0.extend(id);
    }

    #[must_use]
    pub fn contains(&self, id: Id) -> bool {
        self.0.contains(&id)
    }
}

impl<Id> Default for Remembered<Id> {
    fn default() -> Self {
        Self(BTreeSet::new())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
}
