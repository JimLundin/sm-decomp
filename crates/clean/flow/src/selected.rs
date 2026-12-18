use play::SelectedSystems;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedFrame<Turn> {
    pub systems: SelectedSystems<Turn>,
    pub scene: Option<Turn>,
}

impl<Turn> SelectedFrame<Turn> {
    pub fn visit<E>(self, visit: impl FnMut(Turn) -> Result<(), E>) -> Result<(), E> {
        self.systems
            .in_order()
            .chain(self.scene)
            .try_for_each(visit)
    }
}
