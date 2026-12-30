use crate::replay::index::{Case, DoorAppend, Expectations, Index, IndexFault, PlayedWindow};

#[test]
fn a_played_window_belongs_to_its_provider() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let declared = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "ridley/alternate-flyby")
        .unwrap()
        .clone();
    assert_eq!(
        declared.validate(&index.operations).err(),
        None,
        "flyby.validate() must be accepted"
    );
    let flyby = Case {
        expectations: Expectations {
            played: Some(PlayedWindow::FightPicture {
                appends: [
                    DoorAppend { cut: 10, cursor: 3 },
                    DoorAppend { cut: 14, cursor: 4 },
                ],
            }),
            ..declared.expectations.clone()
        },
        ..declared
    };
    assert_eq!(
        flyby.validate(&index.operations).err(),
        Some(IndexFault::InvalidCase(flyby.id))
    );
}
