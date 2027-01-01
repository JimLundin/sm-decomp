mod playback;
pub(in crate::production) use playback::Script;
pub use playback::{Playback, ScriptCut, ScriptTurn};

use render::Palette;
use scenes::intro::state::IntroState;
use scenes::intro::{FightReply, IntroTiming, Language, UnsupportedLanguage, plays};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightInput {
    Integrated,
    Scoped(FightReply),
    ScopedScene(EncounterReplies),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    FlightBegins,
    Opening(flow::modes::OpeningCutRefusal),
    ZebesFightRoom,
    DiscoveryRoom,
    IntroRoom(super::intro_rooms::Fault),
    ActorUnstarted,
    IntroControls,
    UnsupportedEquipment,
    IntroWeapon(crate::weapons_projectiles_bridge::Fault),
    IntroPicture(crate::production::sprite_budget::Refusal),
    IntroShotContact,
    IntroRoomTurn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub intro: IntroState,
    pub colours: Palette,
}

impl State {
    pub(crate) fn show(&mut self, intro: IntroState) {
        self.intro = intro;
    }
}

pub fn begins(language: Language) -> Result<State, UnsupportedLanguage> {
    admit(
        language,
        IntroTiming::<core::convert::Infallible>::waiting().scene,
        Palette::BLACK,
    )
}

pub fn admit(
    language: Language,
    intro: IntroState,
    colours: Palette,
) -> Result<State, UnsupportedLanguage> {
    plays(language)?;
    Ok(State { intro, colours })
}

pub use scenes::intro::{AdvancePress, EncounterReplies};

#[cfg(test)]
mod tests;
