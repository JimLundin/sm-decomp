use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub appearance: Option<samus_appearance::AppearanceState>,
    pub camera: Option<world_camera::Camera>,
}
