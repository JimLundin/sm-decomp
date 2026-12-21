use std::fmt::Debug;

use rooms::doors::{
    ArrivalMusic, ArrivalPlacement, ItemVisibility, PassageMiniMap, PassagePublication,
    PassageWork, SilenceRequest,
};
use rooms::landing_load::{ColourBlending, MapAvailability, WindowMask};
use rooms::loader::{FlashbackLoadProgress, HazePlacement};
use rooms::shaft_entry::state::AffineView;
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
struct Choice<T> {
    value: T,
}

fn named_choices<T: DeserializeOwned + Debug + PartialEq>(choices: [(&str, T); 2]) {
    for (name, expected) in choices {
        let parsed = toml::from_str::<Choice<T>>(&format!("value = \"{name}\""));
        assert_eq!(
            parsed.as_ref().map(|choice| &choice.value).ok(),
            Some(&expected),
            "{name}"
        );
    }
    for boolean in ["false", "true"] {
        assert!(toml::from_str::<Choice<T>>(&format!("value = {boolean}")).is_err());
    }
}

#[test]
fn room_choices_use_names_and_reject_booleans() {
    named_choices([
        ("Pending", PassageWork::Pending),
        ("Ready", PassageWork::Ready),
    ]);
    named_choices([
        ("Held", PassagePublication::Held),
        ("Publishes", PassagePublication::Publishes),
    ]);
    named_choices([
        ("Unchanged", PassageMiniMap::Unchanged),
        ("TurnOn", PassageMiniMap::TurnOn),
    ]);
    named_choices([
        ("Visible", ItemVisibility::Visible),
        ("Dark", ItemVisibility::Dark),
    ]);
    named_choices([
        ("Pending", ArrivalPlacement::Pending),
        ("Placed", ArrivalPlacement::Placed),
    ]);
    named_choices([
        ("Unsent", SilenceRequest::Unsent),
        ("Asked", SilenceRequest::Asked),
    ]);
    named_choices([
        ("Waiting", ArrivalMusic::Waiting),
        ("Started", ArrivalMusic::Started),
    ]);
    named_choices([
        ("Unmapped", MapAvailability::Unmapped),
        ("Mapped", MapAvailability::Mapped),
    ]);
    named_choices([
        ("Clear", WindowMask::Clear),
        ("Applied", WindowMask::Applied),
    ]);
    named_choices([("Off", ColourBlending::Off), ("On", ColourBlending::On)]);
    named_choices([
        ("None", HazePlacement::None),
        ("Ceres", HazePlacement::Ceres),
    ]);
    named_choices([
        ("Waiting", FlashbackLoadProgress::Waiting),
        ("Placed", FlashbackLoadProgress::Placed),
    ]);
    named_choices([("Off", AffineView::Off), ("On", AffineView::On)]);
}
