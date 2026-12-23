use super::{Ammo, MissileSelection, Selectable, Selection};

#[test]
fn cinematic_release_reads_the_whole_selection() {
    let missile = Selectable::Ammo(Ammo::Missiles);
    let other = Selectable::Ammo(Ammo::SuperMissiles);
    for (selection, expected) in [
        (Selection::None, MissileSelection::Unselected),
        (Selection::Item(missile), MissileSelection::Selected),
        (Selection::OneShot(missile), MissileSelection::OneShot),
        (Selection::Item(other), MissileSelection::Unselected),
        (Selection::OneShot(other), MissileSelection::Unselected),
    ] {
        assert_eq!(selection.missile_selection(), expected);
    }
}
