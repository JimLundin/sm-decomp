use actors::passage_fade::{FadeSteps, PassageFade};

#[test]
fn each_direction_loads_exactly_the_frames_it_can_construct() {
    for t in 0..=u8::MAX {
        assert_eq!(FadeSteps::new(t).is_some(), t <= 14);
        for (kind, checked, last) in [
            ("Darkening", PassageFade::darkening(t), 13),
            ("Brightening", PassageFade::brightening(t), 14),
        ] {
            assert_eq!(checked.is_some(), t <= last, "{kind} frame {t}");
            let loaded = toml::from_str::<PassageFade>(&format!("{kind} = {t}"));
            assert_eq!(loaded.ok(), checked, "{kind} frame {t}");
        }
    }
}

#[test]
fn darkening_counts_the_current_step_and_brightening_counts_the_remaining_steps() {
    for t in 0..=13 {
        assert_eq!(FadeSteps::taken(PassageFade::darkening(t)).steps(), t + 1);
    }
    for t in 0..=14 {
        assert_eq!(FadeSteps::taken(PassageFade::brightening(t)).steps(), t);
    }
    assert_eq!(FadeSteps::MOST, 14);
}
