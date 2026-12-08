use types::{Pair, Px, Radius};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Her {
    pub position: Pair<Px>,
    pub body: Radius,
    pub protection: u16,
}

impl Her {
    pub(crate) const fn unprotected(&self) -> bool {
        self.protection == 0
    }
}
