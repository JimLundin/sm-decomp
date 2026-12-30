use play::SelectedSystems;
use types::Set;

#[derive(Clone, Copy, Debug, PartialEq, Eq, enum_map::Enum, serde::Deserialize)]
pub enum System {
    Movement,
    Appearance,
    Camera,
    Progress,
    Audio,
    Projectiles,
    Scene,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedFrame<Turn> {
    pub systems: SelectedSystems<Turn>,
    pub scene: Option<Turn>,
}

impl SelectedFrame<System> {
    #[must_use]
    pub fn from_selection(selection: Set<System>) -> Self {
        let selected = |system| Some(system).filter(|&key| selection.contains(key));
        Self {
            systems: SelectedSystems {
                movement: selected(System::Movement),
                appearance: selected(System::Appearance),
                camera: selected(System::Camera),
                progress: selected(System::Progress),
                audio: selected(System::Audio),
                projectiles: selected(System::Projectiles),
            },
            scene: selected(System::Scene),
        }
    }
}

impl<Turn> SelectedFrame<Turn> {
    pub fn turns(self) -> impl Iterator<Item = Turn> {
        self.systems.in_order().chain(self.scene)
    }
}
