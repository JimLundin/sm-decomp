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
        let mut remaining = names;
        while let Some((&name, rest)) = remaining.split_first() {
            assert!(first_named(rest, name).is_none(), "duplicate registry name");
            remaining = rest;
        }
        Self { names, key }
    }

    #[must_use]
    pub const fn names(&self) -> &'static [&'static str] {
        self.names
    }

    pub fn ids(&self) -> impl Iterator<Item = K> + '_ {
        (0..=u16::MAX).take(self.names.len()).map(self.key)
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

const fn first_named(names: &'static [&'static str], name: &str) -> Option<&'static str> {
    match names.split_first() {
        Some((&other, tail)) => {
            if is_same_name(name.as_bytes(), other.as_bytes()) {
                Some(other)
            } else {
                first_named(tail, name)
            }
        }
        None => None,
    }
}

const fn is_same_name(left: &[u8], right: &[u8]) -> bool {
    match (left.split_first(), right.split_first()) {
        (Some((&byte, rest)), Some((&other, tail))) => byte == other && is_same_name(rest, tail),
        (first, second) => first.is_none() && second.is_none(),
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
