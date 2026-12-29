use crate::clip;
use crate::discovery::state::Cohort;
use crate::discovery::state::MOST_DROPLETS;
use crate::discovery::state::{DropletStage, PieceId, RoomPoint, SlimeDroplet};
use types::Pair;
use types::program::Cursor;

use crate::discovery::scene::{DiscoveryScene, DropletContent};

#[must_use]
pub(crate) fn shed(
    cohort: &[DropletContent],
    anchor: RoomPoint,
) -> Cohort<SlimeDroplet, MOST_DROPLETS> {
    Cohort::<SlimeDroplet, MOST_DROPLETS>::gathered(
        (0..=u8::MAX)
            .take(cohort.len())
            .map(|identity| SlimeDroplet {
                identity: PieceId(identity),
                place: anchor,
                stage: DropletStage::Falling { steps: 0 },
            })
            .collect(),
    )
}

#[must_use]
pub(crate) fn falling(
    droplets: &Cohort<SlimeDroplet, MOST_DROPLETS>,
    scene: &DiscoveryScene,
    floor_y: i32,
) -> Cohort<SlimeDroplet, MOST_DROPLETS> {
    droplets.updated(|&droplet| match droplet.stage {
        DropletStage::Falling { steps } => flown(droplet, steps, scene, floor_y),
        DropletStage::Splashing { show } => {
            clip::stepped(show, &scene.splash).map(|next| splashed(droplet, next))
        }
    })
}

fn flown(
    droplet: SlimeDroplet,
    steps: u16,
    scene: &DiscoveryScene,
    floor_y: i32,
) -> Option<SlimeDroplet> {
    let content = scene.droplet_content(&droplet)?;
    let place = Pair {
        x: droplet.place.x.moved(content.drift),
        y: droplet.place.y.moved(content.track.offset_at(steps)),
    };
    let moved = SlimeDroplet { place, ..droplet };
    if place.y.whole() < floor_y {
        Some(SlimeDroplet {
            stage: DropletStage::Falling {
                steps: steps.saturating_add(1),
            },
            ..moved
        })
    } else {
        clip::begun(&scene.splash).map(|show| splashed(moved, show))
    }
}

const fn splashed(droplet: SlimeDroplet, show: Cursor) -> SlimeDroplet {
    SlimeDroplet {
        stage: DropletStage::Splashing { show },
        ..droplet
    }
}
