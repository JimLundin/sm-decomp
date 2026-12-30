mod baby;
mod drawing;
mod egg;
mod encounter;
pub mod pulse;
mod room;
mod rules;
pub mod scene;
mod shell;
mod slime;
pub mod state;

pub use crate::cut::CutEnd;
pub use crate::intro::{DiscoveryReply, DiscoveryRequest};
pub use drawing::{DiscoveryColours, DiscoveryDrawing, Figure, PictureGroup, Publication};
pub use encounter::{Cut, DiscoveryReport, Encounter};
pub use room::RoomView;

impl state::FlyingFragment {
    fn fragment_content(
        self,
        cohort: &[scene::FragmentContent],
    ) -> Option<&scene::FragmentContent> {
        let state::PieceId(index) = self.identity;
        cohort.get(usize::from(index))
    }
}

impl scene::DiscoveryScene {
    fn droplet_content(&self, droplet: &state::SlimeDroplet) -> Option<&scene::DropletContent> {
        let state::PieceId(index) = droplet.identity;
        self.droplets.get(usize::from(index))
    }
}
