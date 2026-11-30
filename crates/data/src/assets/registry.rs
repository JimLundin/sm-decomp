#[derive(Clone, Copy, Debug)]
pub struct Registry<K> {
    names: &'static [&'static str],
    key: fn(u16) -> K,
}

impl<K> Registry<K> {
    #[must_use]
    pub const fn new(names: &'static [&'static str], key: fn(u16) -> K) -> Self {
        Self { names, key }
    }

    #[must_use]
    pub const fn names(&self) -> &'static [&'static str] {
        self.names
    }

    pub fn ids(&self) -> impl Iterator<Item = K> + '_ {
        (0..self.names.len())
            .filter_map(|place| u16::try_from(place).ok())
            .map(self.key)
    }

    #[must_use]
    pub fn name(&self, place: u16) -> Option<&'static str> {
        self.names.get(usize::from(place)).copied()
    }

    #[must_use]
    pub fn id(&self, name: &str) -> Option<K> {
        let place = self
            .names
            .iter()
            .position(|registered| *registered == name)?;
        Some((self.key)(u16::try_from(place).ok()?))
    }
}

macro_rules! define_registry {
    (
        $(#[$table_doc:meta])*
        $table:ident: $key:ident {
            $($(#[$id_doc:meta])* $id:ident = $place:literal => $label:literal),+ $(,)?
        }
    ) => {
        $(
            $(#[$id_doc])*
            pub const $id: $key = $key($place);
        )+
        $(#[$table_doc])*
        pub const $table: $crate::assets::Registry<$key> =
            $crate::assets::Registry::new(&[$($label),+], $key);
        const _: () = {
            let mut places: &[u16] = &[$($place),+];
            let mut expected = 0_u16;
            while let Some((&place, rest)) = places.split_first() {
                assert!(place == expected);
                expected = expected.saturating_add(1);
                places = rest;
            }
        };
    };
}

pub(crate) use define_registry;

#[cfg(test)]
mod tests;
