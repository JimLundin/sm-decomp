use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub movement: Option<player::movement::Samus>,
    pub playing: Option<player::appearance::Figure>,
    pub hud: Option<interface_hud::HudState>,
    pub early_map_position: Option<[u32; 2]>,
    pub appearance: Option<player::appearance::AppearanceState>,
    pub camera: Option<world_camera::Camera>,
}
