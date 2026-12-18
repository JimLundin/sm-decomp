use play::SelectedSystems;

pub trait SelectedTurn<Adapter> {
    type Refusal;

    fn visit(self, adapter: &mut Adapter) -> Result<(), Self::Refusal>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedFrame<Turn> {
    pub systems: SelectedSystems<Turn>,
    pub scene: Option<Turn>,
}

impl<Turn> SelectedFrame<Turn> {
    pub fn visit<Adapter>(self, adapter: &mut Adapter) -> Result<(), Turn::Refusal>
    where
        Turn: SelectedTurn<Adapter>,
    {
        self.systems
            .in_order()
            .chain(self.scene)
            .try_for_each(|turn| turn.visit(adapter))
    }
}
