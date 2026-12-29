use super::{Registered, Registry};
use crate::assets::{
    actors::SPECIES,
    tilesets::TILESETS,
    world::{doorways::DOORWAYS, rooms::ROOMS},
};
use crate::id::SpeciesId;
use rooms::loader::{RoomId, TilesetId};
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
    check_registry(&TILESETS);
    check_registry(&SPECIES);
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
    assert_eq!(
        TILESETS.ids(),
        (0..)
            .take(TILESETS.count())
            .map(TilesetId)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        SPECIES.ids(),
        (0..)
            .take(SPECIES.count())
            .map(SpeciesId)
            .collect::<Vec<_>>()
    );
}

#[test]
#[should_panic(expected = "duplicate registry name")]
fn a_registry_refuses_repeated_names() {
    let _ = Registry::new(&[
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
}
