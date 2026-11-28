//! Checkpoint and placement contracts for the camera State: `RememberedHeightFraction`,
//! Remembering, `TheLeadSetting` and `HeldFrames`.

#[cfg(test)]
mod tests {
    use core::num;
    use types::{Pair, VerticalFraction};
    use world_camera::{Camera, LeadSetting, Reading, RememberedPosition, ViewPosition};

    #[test]
    fn every_receipt_can_be_restored_and_survives_position_placement() {
        let view = ViewPosition(Pair {
            x: num::Wrapping(123),
            y: num::Wrapping(456),
        });
        let seen = RememberedPosition(Pair {
            x: num::Wrapping(789),
            y: num::Wrapping(321),
        });
        for count in 0..=u16::MAX {
            let camera = Camera::restore(
                view,
                seen,
                VerticalFraction(count),
                LeadSetting::Near,
                Reading::default(),
            );
            let placed = camera
                .with_view(ViewPosition(seen.0))
                .with_remembered(RememberedPosition(view.0));
            assert_eq!(placed.vertical_fraction(), VerticalFraction(count));
            assert_eq!(placed.position(), seen.0);
            assert_eq!(placed.seen(), view.0);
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
            Reading {
                backwards: true,
                rising: false,
            },
        );
        let checkpoint = toml::to_string(&camera).unwrap();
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
            for (backwards, rising) in [(false, false), (false, true), (true, false), (true, true)]
            {
                let reading = Reading { backwards, rising };
                let camera = Camera::restore(
                    ViewPosition(origin),
                    RememberedPosition(origin),
                    VerticalFraction::ZERO,
                    lead,
                    reading,
                );
                assert_eq!(camera.lead(), lead);
                assert_eq!(camera.last_read(), reading);
            }
        }
    }
}
