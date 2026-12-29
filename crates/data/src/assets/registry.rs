#[derive(Clone, Copy, Debug)]
pub struct Registry<K> {
    names: &'static [&'static str],
    key: fn(u16) -> K,
}

const CAPACITY: usize = 1 << u16::BITS;

impl<K> Registry<K> {
    #[must_use]
    pub(crate) const fn new(names: &'static [&'static str], key: fn(u16) -> K) -> Self {
        assert!(names.len() <= CAPACITY, "too many registry names");
        assert!(!has_repeat(names), "duplicate registry name");
        Self { names, key }
    }

    #[must_use]
    pub const fn names(&self) -> &'static [&'static str] {
        self.names
    }

    #[must_use]
    pub fn ids(&self) -> Vec<K> {
        (0..=u16::MAX)
            .take(self.names.len())
            .map(self.key)
            .collect()
    }

    #[must_use]
    pub fn name(&self, place: u16) -> Option<&'static str> {
        self.names.get(usize::from(place)).copied()
    }

    #[must_use]
    pub fn id(&self, name: &str) -> Option<K> {
        let position = self
            .names
            .iter()
            .position(|&registered| registered == name)?;
        let place = u16::try_from(position).ok()?;
        Some((self.key)(place))
    }
}

const fn has_repeat(names: &[&str]) -> bool {
    match names.split_first() {
        Some((&name, rest)) => has_name(rest, name) || has_repeat(rest),
        None => false,
    }
}

const fn has_name(names: &[&str], name: &str) -> bool {
    match names.split_first() {
        Some((&other, tail)) => {
            is_same_name(name.as_bytes(), other.as_bytes()) || has_name(tail, name)
        }
        None => false,
    }
}

const fn is_same_name(left: &[u8], right: &[u8]) -> bool {
    match (left.split_first(), right.split_first()) {
        (Some((&byte, rest)), Some((&other, tail))) => byte == other && is_same_name(rest, tail),
        (None, _) | (Some(_), None) => left.is_empty() && right.is_empty(),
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
        impl $crate::assets::Registry<$key> {
            #[must_use]
            pub fn name_of(&self, $key(ordinal): $key) -> Option<&'static str> {
                self.name(ordinal)
            }
        }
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
