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

struct WireChoice<T> {
    name: String,
    expected: T,
}

impl<T> WireChoice<T> {
    fn expecting(name: &str, expected: T) -> Self {
        Self {
            name: name.to_owned(),
            expected,
        }
    }
}

fn named_choices<T: DeserializeOwned + Debug + PartialEq>(choices: [WireChoice<T>; 2]) {
    for WireChoice { name, expected } in choices {
        let parsed = toml::from_str::<Choice<T>>(&format!("value = \"{name}\""));
        assert_eq!(
            parsed.as_ref().map(|choice| &choice.value).ok(),
            Some(&expected),
            "{name}"
        );
    }
    for boolean in ["false", "true"] {
        assert_ne!(
            toml::from_str::<Choice<T>>(&format!("value = {boolean}")).err(),
            None,
            "accepted a boolean choice"
        );
    }
}

#[test]
fn room_choices_use_names_and_reject_booleans() {
    passage_choices();
    display_choices();
}

fn passage_choices() {
    named_choices([
        WireChoice::expecting("Pending", PassageWork::Pending),
        WireChoice::expecting("Ready", PassageWork::Ready),
    ]);
    named_choices([
        WireChoice::expecting("Held", PassagePublication::Held),
        WireChoice::expecting("Publishes", PassagePublication::Publishes),
    ]);
    named_choices([
        WireChoice::expecting("Unchanged", PassageMiniMap::Unchanged),
        WireChoice::expecting("TurnOn", PassageMiniMap::TurnOn),
    ]);
    named_choices([
        WireChoice::expecting("Visible", ItemVisibility::Visible),
        WireChoice::expecting("Dark", ItemVisibility::Dark),
    ]);
    named_choices([
        WireChoice::expecting("Pending", ArrivalPlacement::Pending),
        WireChoice::expecting("Placed", ArrivalPlacement::Placed),
    ]);
    named_choices([
        WireChoice::expecting("Unsent", SilenceRequest::Unsent),
        WireChoice::expecting("Asked", SilenceRequest::Asked),
    ]);
    named_choices([
        WireChoice::expecting("Waiting", ArrivalMusic::Waiting),
        WireChoice::expecting("Started", ArrivalMusic::Started),
    ]);
}

fn display_choices() {
    named_choices([
        WireChoice::expecting("Unmapped", MapAvailability::Unmapped),
        WireChoice::expecting("Mapped", MapAvailability::Mapped),
    ]);
    named_choices([
        WireChoice::expecting("Clear", WindowMask::Clear),
        WireChoice::expecting("Applied", WindowMask::Applied),
    ]);
    named_choices([
        WireChoice::expecting("Off", ColourBlending::Off),
        WireChoice::expecting("On", ColourBlending::On),
    ]);
    named_choices([
        WireChoice::expecting("None", HazePlacement::None),
        WireChoice::expecting("Ceres", HazePlacement::Ceres),
    ]);
    named_choices([
        WireChoice::expecting("Waiting", FlashbackLoadProgress::Waiting),
        WireChoice::expecting("Placed", FlashbackLoadProgress::Placed),
    ]);
    named_choices([
        WireChoice::expecting("Off", AffineView::Off),
        WireChoice::expecting("On", AffineView::On),
    ]);
}
