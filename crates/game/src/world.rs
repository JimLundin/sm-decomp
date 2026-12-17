use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub movement: Option<player::movement::Samus>,
    pub figure: Option<player::appearance::Figure>,
    pub appearance: Option<player::appearance::AppearanceState>,
    pub camera: Option<camera::Camera>,
    pub progress: Option<session::progress::Progress>,
    pub projectiles: Option<Box<projectiles::State>>,
    pub audio: Option<Box<sound::State>>,
}
