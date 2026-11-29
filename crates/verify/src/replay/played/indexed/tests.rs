use crate::replay::index::{DoorAppend, Index, PlayedWindow};

#[test]
fn a_played_window_belongs_to_its_provider() {
    let index = Index::parse(include_str!(
        "../../../../../../scenarios/replay/index.toml"
    ))
    .unwrap();
    let mut flyby = index
        .cases
        .iter()
        .find(|case| case.id.0 == "ridley/alternate-flyby")
        .unwrap()
        .clone();
    assert!(flyby.validate().is_ok());
    flyby.expectations.played = Some(PlayedWindow::FightPicture {
        appends: [
            DoorAppend { cut: 10, cursor: 3 },
            DoorAppend { cut: 14, cursor: 4 },
        ],
    });
    assert!(flyby.validate().is_err());
}
