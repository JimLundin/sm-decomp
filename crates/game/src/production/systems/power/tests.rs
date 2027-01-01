use super::{BeamSetup, Input, Output};
use projectiles::State;

impl Input {
    pub(in crate::production) fn early_selection(&self) -> hud::Selection {
        let mut hud = self.hud.clone();
        hud.begin_play_frame(hud::ItemControls::Ran, self.controls().unwrap())
            .selection()
    }

    pub(in crate::production) fn check_staged_flight(
        &self,
        entering: &State,
        setup: BeamSetup<'_>,
        launched: &Output,
    ) -> State {
        let mut hud = self.hud.clone();
        let super::Candidate {
            weapons,
            frame,
            events,
        } = self.stage(entering, setup, &mut hud).unwrap();

        assert_eq!(weapons.pending_aim, None);
        assert_eq!(events, launched.events);
        assert_eq!(frame.selection(), hud::Selection::None);
        let later = self.later.as_ref().unwrap();
        let content = hud::HudContent {
            look: hud::HudLook {
                rules: &later.rules,
                pictures: &later.pictures,
            },
            map: &later.map,
        };
        assert_eq!(
            frame.finish(content, later.inputs),
            Err(hud::UnsupportedFrame::StartWhilePresenting)
        );
        assert_eq!(hud, self.hud);
        weapons.shots
    }
}
