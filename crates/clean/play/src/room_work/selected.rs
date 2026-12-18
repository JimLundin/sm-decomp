#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedSystems<Turn> {
    pub movement: Option<Turn>,
    pub appearance: Option<Turn>,
    pub camera: Option<Turn>,
    pub progress: Option<Turn>,
    pub audio: Option<Turn>,
    pub projectiles: Option<Turn>,
}

impl<Turn> SelectedSystems<Turn> {
    pub fn in_order(self) -> impl Iterator<Item = Turn> {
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
