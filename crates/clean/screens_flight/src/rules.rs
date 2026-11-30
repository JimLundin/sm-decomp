use types::flight::FadeFrames;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub rhythm: FadeFrames,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        rhythm: FadeFrames::ONE,
    };
}
