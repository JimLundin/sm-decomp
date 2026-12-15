use crate::discovery::state::{DropletStage, Droplets, PieceId, RoomPoint, SlimeDroplet};
use types::Pair;

use crate::discovery::scene::{Animation, DropletContent};

#[must_use]
pub fn shed(cohort: &[DropletContent], anchor: RoomPoint) -> Droplets {
    Droplets::gathered((0..=u8::MAX).zip(cohort).map(|(identity, _)| SlimeDroplet {
        identity: PieceId(identity),
        place: anchor,
        stage: DropletStage::Falling { steps: 0 },
    }))
}

pub fn fall(droplets: &mut Droplets, cohort: &[DropletContent], splash: &Animation, floor_y: i32) {
    droplets.update(|droplet| match droplet.stage {
        DropletStage::Falling { steps } => {
            let content = cohort.get(usize::from(droplet.identity.0))?;
            Some(flown(droplet, steps, content, floor_y))
        }
        DropletStage::Splashing { age } => {
            let age = age.saturating_add(1);
            if !splash.holds(age) {
                return None;
            }
            Some(SlimeDroplet {
                stage: DropletStage::Splashing { age },
                ..droplet
            })
        }
    });
}

fn flown(
    droplet: SlimeDroplet,
    steps: u16,
    content: &DropletContent,
    floor_y: i32,
) -> SlimeDroplet {
    let place = Pair {
        x: droplet.place.x.moved(content.drift),
        y: droplet.place.y.moved(content.track.at_or_last(steps)),
    };
    let stage = if place.y.whole() < floor_y {
        DropletStage::Falling {
            steps: steps.saturating_add(1),
        }
    } else {
        DropletStage::Splashing { age: 0 }
    };
    SlimeDroplet {
        place,
        stage,
        ..droplet
    }
}
