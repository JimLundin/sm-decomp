use super::{CAPACITY, Registry};
use crate::assets::{
    actors::SPECIES,
    tilesets::TILESETS,
    world::{doorways::DOORWAYS, rooms::ROOMS},
};

fn check_registry<K: std::fmt::Debug + PartialEq>(registry: &Registry<K>) {
    let ids: Vec<K> = registry.ids().collect();
    assert_eq!(ids.len(), registry.names().len());
    for (place, &name) in registry.names().iter().enumerate() {
        assert_eq!(registry.name(u16::try_from(place).unwrap()), Some(name));
        let key = ids.get(place).expect("one key per registry name");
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
    let names: Vec<&str> = std::iter::repeat_n("name", CAPACITY + 1).collect();
    let _ = Registry::new(names.leak(), std::convert::identity);
}

#[test]
#[should_panic(expected = "duplicate registry name")]
fn a_registry_refuses_repeated_names() {
    let _ = Registry::new(&["same", "other", "same"], std::convert::identity);
}
