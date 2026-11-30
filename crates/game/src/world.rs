use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub movement: Option<samus_movement::Samus>,
    pub playing: Option<samus_appearance::Figure>,
    pub hud: Option<interface_hud::HudState>,
    pub early_map_position: Option<[u32; 2]>,
    pub cartridge: Option<Box<crate::production::save_files::State>>,
    pub appearance: Option<samus_appearance::AppearanceState>,
    pub camera: Option<world_camera::Camera>,
}
