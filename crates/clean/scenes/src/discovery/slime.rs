use crate::clip;
use crate::discovery::state::{DropletStage, Droplets, PieceId, RoomPoint, SlimeDroplet};
use types::Pair;
use types::program::Cursor;

use crate::discovery::scene::{DiscoveryScene, DropletContent};

#[must_use]
pub fn shed(cohort: &[DropletContent], anchor: RoomPoint) -> Droplets {
    Droplets::gathered(
        (0..=u8::MAX)
            .take(cohort.len())
            .map(|identity| SlimeDroplet {
                identity: PieceId(identity),
                place: anchor,
                stage: DropletStage::Falling { steps: 0 },
            }),
    )
}

pub fn fall(droplets: &mut Droplets, scene: &DiscoveryScene, floor_y: i32) {
    droplets.update(|droplet| match droplet.stage {
        DropletStage::Falling { steps } => flown(droplet, steps, scene, floor_y),
        DropletStage::Splashing { show } => {
            clip::stepped(show, &scene.splash).map(|show| splashed(droplet, show))
        }
    });
}

fn flown(
    droplet: SlimeDroplet,
    steps: u16,
    scene: &DiscoveryScene,
    floor_y: i32,
) -> Option<SlimeDroplet> {
    let content = scene.droplets.get(usize::from(droplet.identity.0))?;
    let place = Pair {
        x: droplet.place.x.moved(content.drift),
        y: droplet.place.y.moved(content.track.at_or_last(steps)),
    };
    let droplet = SlimeDroplet { place, ..droplet };
    if place.y.whole() < floor_y {
        Some(SlimeDroplet {
            stage: DropletStage::Falling {
                steps: steps.saturating_add(1),
            },
            ..droplet
        })
    } else {
        clip::begun(&scene.splash).map(|show| splashed(droplet, show))
    }
}

const fn splashed(droplet: SlimeDroplet, show: Cursor) -> SlimeDroplet {
    SlimeDroplet {
        stage: DropletStage::Splashing { show },
        ..droplet
    }
}
