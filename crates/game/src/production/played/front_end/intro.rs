use super::{Actors, ActorsContent, Content};
use crate::production::played::intro::{self, State};
use crate::production::systems::intro_timing::TimedWork;
use scenes::intro::{HandOn, UnsupportedLanguage, enter};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayingIntro {
    pub scene: State,
    pub actors: Actors,
    pub(in crate::production) pending: Option<Box<TimedWork>>,
}

impl PlayingIntro {
    pub fn resume_at(
        &mut self,
        scene: State,
        room: crate::production::played::intro_rooms::State,
        missiles: u16,
    ) {
        self.scene = scene;
        self.actors.enter_room(room, missiles);
    }

    #[must_use]
    pub const fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(in crate::production) fn begin(entry: &HandOn) -> Result<Self, UnsupportedLanguage> {
        let entered = enter::<core::convert::Infallible>(entry)?;
        Ok(Self {
            scene: State {
                intro: entered.timing.scene,
                colours: render::Palette::BLACK,
            },
            actors: Actors::waiting(entered.samus, &entry.profile),
            pending: None,
        })
    }
}

pub(in crate::production) fn actors_content(
    content: &Content,
) -> Result<&ActorsContent, intro::Fault> {
    content.actors.as_ref().ok_or(intro::Fault::ZebesFightRoom)
}
