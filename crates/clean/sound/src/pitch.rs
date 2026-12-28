use types::{bounded::Bounded, bounded_quantity};

bounded_quantity! {
    pub struct MusicalPitch(Bounded<u8, 19, 51>) as u8;
}

bounded_quantity! {
    pub struct EffectPitch(Bounded<u8, 0, 71>) as u8;
}

impl EffectPitch {
    pub const PRENOTE: Self = Self(Bounded::LOWEST);
    const HIGHEST: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub fn carry(self, value: u8) -> Self {
        Self::new(self.get().saturating_add(value)).unwrap_or(Self::HIGHEST)
    }
}
