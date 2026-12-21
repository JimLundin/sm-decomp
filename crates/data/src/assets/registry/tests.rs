use super::*;
use crate::assets::{
    actors::SPECIES,
    tilesets::TILESETS,
    world::{doorways::DOORWAYS, rooms::ROOMS},
};

fn check_registry<K: std::fmt::Debug + PartialEq>(registry: &Registry<K>) {
    for (place, (&name, key)) in registry.names().iter().zip(registry.ids()).enumerate() {
        assert_eq!(registry.name(u16::try_from(place).unwrap()), Some(name));
        assert_eq!(registry.id(name), Some(key));
    }
    assert_eq!(
        registry.name(u16::try_from(registry.names().len()).unwrap()),
        None
    );
    assert_eq!(registry.id(""), None);
}

#[test]
fn stable_names_resolve_to_unique_dense_keys() {
    check_registry(&ROOMS);
    check_registry(&DOORWAYS);
    check_registry(&TILESETS);
    check_registry(&SPECIES);
    check_registry(&crate::assets::samus::looks::FIGURES);
}
