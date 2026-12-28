use types::{Fixed, Pair};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ViewPosition(pub Pair<Fixed>);

impl ViewPosition {
    #[must_use]
    pub const fn position(self) -> Pair<Fixed> {
        self.0
    }
}
