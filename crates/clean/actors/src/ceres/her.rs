use types::{Hitbox, Pair, Px, Radius};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Her {
    pub position: Pair<Px>,
    pub body: Radius,
    pub protection: u16,
}

impl Her {
    pub(crate) const fn hitbox(&self) -> Hitbox {
        Hitbox {
            centre: self.position,
            radius: self.body,
        }
    }

    pub(crate) const fn unprotected(&self) -> bool {
        self.protection == 0
    }
}
