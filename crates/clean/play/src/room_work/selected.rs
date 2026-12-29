#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedSystems<Turn> {
    pub movement: Option<Turn>,
    pub appearance: Option<Turn>,
    pub camera: Option<Turn>,
    pub progress: Option<Turn>,
    pub audio: Option<Turn>,
    pub projectiles: Option<Turn>,
}

const SYSTEMS: usize = 6;

impl<Turn> SelectedSystems<Turn> {
    pub fn in_order(self) -> core::iter::Flatten<core::array::IntoIter<Option<Turn>, SYSTEMS>> {
        [
            self.movement,
            self.appearance,
            self.camera,
            self.progress,
            self.audio,
            self.projectiles,
        ]
        .into_iter()
        .flatten()
    }
}
