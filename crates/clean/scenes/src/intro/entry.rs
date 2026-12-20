use player::intro_entry::state::{IntroFile, Supplies};
use player::intro_entry::{self, IntroEntryState};
use render::light::{FadeCount, ScreenLight};
use save_files::PlayerProfile;
use types::options::Settings;

use crate::intro::language::{UnsupportedLanguage, plays};
use crate::intro::state::{ClickTurn, StageWait};
use crate::intro::state::{FadingColours, FightVisibility, Glows, IntroStage, IntroState, Pan};
use crate::intro::work::{IntroTiming, IntroWork};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOn {
    pub settings: Settings,
    pub profile: Box<PlayerProfile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroEntered<Picture> {
    pub timing: IntroTiming<Picture>,
    pub samus: IntroEntryState,
}

pub fn enter<Picture>(hand_on: &HandOn) -> Result<IntroEntered<Picture>, UnsupportedLanguage> {
    plays(hand_on.settings.language)?;
    Ok(IntroEntered {
        timing: IntroTiming::waiting(),
        samus: intro_entry::readied_from(file(hand_on)),
    })
}

fn file(hand_on: &HandOn) -> IntroFile {
    IntroFile {
        energy: hand_on.profile.energy.count,
        supplies: supplies(&hand_on.profile),
        controls: hand_on.profile.controls,
        settings: hand_on.settings,
    }
}

const fn supplies(profile: &PlayerProfile) -> Supplies {
    Supplies {
        energy_capacity: profile.energy.capacity,
        ammunition: profile.ammunition,
        reserves: profile.reserves,
    }
}

impl<Picture> IntroTiming<Picture> {
    #[must_use]
    pub const fn waiting() -> Self {
        Self {
            scene: IntroState {
                stage: IntroStage::Begins,
                wait: StageWait::ZERO,
                colours: FadingColours::still_black(),
                dissolve: 0,
                pan: Pan::AT_REST,
                height: 0,
                fight: FightVisibility::Hidden,
                baby: None,
                page: None,
                eyes: None,
                caret: None,
                glows: Glows::none(),
                click: ClickTurn::Off,
                brightness: ScreenLight::BLACK,
                fade: FadeCount::ZERO,
            },
            room: None,
            work: IntroWork::AtRest,
        }
    }
}
