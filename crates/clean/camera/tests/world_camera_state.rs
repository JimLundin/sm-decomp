use camera::{Ascent, Travel, VerticalFraction};
use camera::{Camera, LeadChanges, LeadSetting, Reading, RememberedPosition, ViewPosition};
use core::num;
use types::{DoorwayId, Pair, fixed};

#[test]
fn every_receipt_can_be_restored_and_survives_position_placement() {
    let view = Pair {
        x: num::Wrapping(123),
        y: num::Wrapping(456),
    };
    let seen = Pair {
        x: num::Wrapping(789),
        y: num::Wrapping(321),
    };
    for count in 0..=u16::MAX {
        let camera = Camera::restore(
            ViewPosition(view),
            RememberedPosition(seen),
            VerticalFraction(count),
            LeadSetting::Near,
        );
        let placed = camera
            .with_view(ViewPosition(seen))
            .with_remembered(RememberedPosition(view));
        assert_eq!(placed.vertical_fraction(), VerticalFraction(count));
        assert_eq!(placed.position(), seen);
        assert_eq!(placed.seen(), view);
        assert_eq!(placed.lead(), LeadSetting::Near);
    }
}

#[test]
fn checkpoint_preserves_all_five_quantities() {
    let camera = Camera::restore(
        ViewPosition(Pair {
            x: num::Wrapping(123),
            y: num::Wrapping(456),
        }),
        RememberedPosition(Pair {
            x: num::Wrapping(789),
            y: num::Wrapping(321),
        }),
        VerticalFraction(u16::MAX),
        LeadSetting::KeepRight,
    )
    .with_reading(Reading {
        travel: Travel::Backwards,
        ascent: Ascent::NotRising,
    });
    let checkpoint = toml::to_string(&camera).unwrap();
    assert_ne!(
        checkpoint.find("[last_read]\ntravel = \"Backwards\"\nascent = \"NotRising\"\n"),
        None,
        "the checkpoint holds the last reading"
    );
    let resumed: Camera = toml::from_str(&checkpoint).unwrap();
    assert_eq!(camera, resumed);
    assert_eq!(resumed.vertical_fraction(), VerticalFraction(u16::MAX));
    let fresh = Camera::initialise(
        ViewPosition(camera.position()),
        RememberedPosition(camera.seen()),
    );
    assert_eq!(fresh.vertical_fraction(), VerticalFraction::ZERO);
    assert_eq!(fresh.lead(), LeadSetting::Ahead);
    assert_eq!(fresh.last_read(), Reading::default());
}

#[test]
fn every_lead_setting_and_reading_can_be_restored() {
    let origin = Pair {
        x: num::Wrapping(0),
        y: num::Wrapping(0),
    };
    let leads = [
        LeadSetting::Ahead,
        LeadSetting::KeepLeft,
        LeadSetting::KeepRight,
        LeadSetting::Near,
    ];
    for lead in leads {
        for (travel, ascent) in [
            (Travel::WithFacing, Ascent::NotRising),
            (Travel::WithFacing, Ascent::Rising),
            (Travel::Backwards, Ascent::NotRising),
            (Travel::Backwards, Ascent::Rising),
        ] {
            let reading = Reading { travel, ascent };
            let camera = Camera::restore(
                ViewPosition(origin),
                RememberedPosition(origin),
                VerticalFraction::ZERO,
                lead,
            )
            .with_reading(reading);
            assert_eq!(camera.lead(), lead);
            assert_eq!(camera.last_read(), reading);
        }
    }
}

#[test]
fn a_passage_places_the_view_and_samus_pixel_and_keeps_the_subpixel_it_saw() {
    let camera = Camera::restore(
        ViewPosition(Pair {
            x: fixed(num::Wrapping(123), 111),
            y: fixed(num::Wrapping(456), 222),
        }),
        RememberedPosition(Pair {
            x: fixed(num::Wrapping(789), 333),
            y: fixed(num::Wrapping(321), 444),
        }),
        VerticalFraction(555),
        LeadSetting::KeepLeft,
    )
    .with_reading(Reading {
        travel: Travel::Backwards,
        ascent: Ascent::Rising,
    });
    let view = ViewPosition(Pair {
        x: fixed(num::Wrapping(1000), 666),
        y: fixed(num::Wrapping(2000), 777),
    });
    let passed = camera.passed(
        view,
        Pair {
            x: num::Wrapping(3000),
            y: num::Wrapping(4000),
        },
    );
    assert_eq!(passed.position(), view.0);
    assert_eq!(
        passed.seen(),
        Pair {
            x: fixed(num::Wrapping(3000), 333),
            y: fixed(num::Wrapping(4000), 444),
        }
    );
    assert_eq!(passed.vertical_fraction(), camera.vertical_fraction());
    assert_eq!(passed.lead(), camera.lead());
    assert_eq!(passed.last_read(), camera.last_read());
}

#[test]
fn passage_load_resets_lead_before_the_boss_override() {
    let origin = Pair {
        x: num::Wrapping(0),
        y: num::Wrapping(0),
    };
    let camera = Camera::restore(
        ViewPosition(origin),
        RememberedPosition(origin),
        VerticalFraction::ZERO,
        LeadSetting::KeepLeft,
    );
    let load = Some(DoorwayId(1));
    for (load_kind, boss, expected) in [
        (load, None, LeadSetting::Ahead),
        (None, None, LeadSetting::KeepLeft),
        (load, Some(LeadSetting::Near), LeadSetting::Near),
    ] {
        let changes = LeadChanges::after_passage(load_kind, boss);
        assert_eq!(camera.change_lead(changes).lead(), expected);
    }
}
