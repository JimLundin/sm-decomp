use super::{CAPACITY, Registry};
use crate::assets::{
    actors::SPECIES,
    tilesets::TILESETS,
    world::{doorways::DOORWAYS, rooms::ROOMS},
};

fn check_registry<K: std::fmt::Debug + PartialEq>(registry: &Registry<K>) {
    let ids: Vec<K> = registry.ids().collect();
    assert_eq!(ids.len(), registry.names().len());
    for (place, (&name, key)) in registry.names().iter().zip(&ids).enumerate() {
        assert_eq!(registry.name(u16::try_from(place).unwrap()), Some(name));
        assert_eq!(registry.id(name).as_ref(), Some(key));
        assert_eq!(
            ids.iter().take(place).position(|earlier| earlier == key),
            None
        );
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

#[test]
#[should_panic(expected = "too many registry names")]
fn a_registry_refuses_names_past_the_id_range() {
    const TOO_MANY_NAMES: usize = CAPACITY + 1;
    static NAMES: [&str; TOO_MANY_NAMES] = ["name"; TOO_MANY_NAMES];
    let _ = Registry::new(&NAMES, std::convert::identity);
}

#[test]
#[should_panic(expected = "duplicate registry name")]
fn a_registry_refuses_repeated_names() {
    let _ = Registry::new(&["same", "other", "same"], std::convert::identity);
}
