use super::{BehaviourId, CATALOGUE};
use crate::tests::names_each_member_once;

#[test]
fn the_catalogue_names_each_entry_once() {
    assert!(names_each_member_once::<BehaviourId, _>(
        &CATALOGUE,
        |behaviour| behaviour.id
    ));
}
