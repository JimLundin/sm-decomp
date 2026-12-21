use actors::shaft::picture::{ShaftRoomWork, ShaftRoute};
use session::modes::WorkStart;

pub mod door;
pub mod state;
pub mod view;

#[must_use]
pub const fn play_route(work: WorkStart) -> ShaftRoute {
    ShaftRoute::Play(match work {
        WorkStart::Began => ShaftRoomWork::Continued,
        WorkStart::Continues => ShaftRoomWork::Held,
    })
}
