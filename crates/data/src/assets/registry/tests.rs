use super::{Names, Registered, Registry};
use crate::assets::world::{doorways::DOORWAYS, rooms::ROOMS};
use rooms::loader::RoomId;
use types::DoorwayId;

fn check_registry<K: std::fmt::Debug + Copy + PartialEq>(registry: &Registry<K>) {
    let ids = registry.ids();
    assert_eq!(ids.len(), registry.count());
    for (place, &key) in ids.iter().enumerate() {
        let name = registry.name(key).expect("one name per registry key");
        assert_eq!(registry.id(name), Some(key));
        assert_eq!(
            ids.iter().take(place).position(|&earlier| earlier == key),
            None
        );
    }
    assert_eq!(registry.id(""), None);
}

#[test]
fn stable_names_resolve_to_unique_keys() {
    check_registry(&ROOMS);
    check_registry(&DOORWAYS);
    check_registry(&crate::assets::samus::looks::FIGURES);
}

#[test]
fn numbered_keys_count_up_from_zero() {
    assert_eq!(
        ROOMS.ids(),
        (0..).take(ROOMS.count()).map(RoomId).collect::<Vec<_>>()
    );
    assert_eq!(
        DOORWAYS.ids(),
        (0..)
            .take(DOORWAYS.count())
            .map(DoorwayId)
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_registry_names_repeated_names() {
    let registry = Registry::new(&[
        Registered {
            key: 0_u16,
            name: "same",
        },
        Registered {
            key: 1,
            name: "other",
        },
        Registered {
            key: 2,
            name: "same",
        },
    ]);
    assert_eq!(registry.names(), Names::Repeated);
    assert_eq!(crate::assets::samus::looks::FIGURES.names(), Names::Unique);
}
