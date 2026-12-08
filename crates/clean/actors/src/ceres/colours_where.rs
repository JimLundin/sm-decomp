use render::{ActorOwner, Colour, ColourOwner};

use crate::ceres::actors::RidleyColours;
use crate::ceres::flyby::GetawayView;
use crate::ceres::placing::CeresOwners;
use crate::ceres::ridley::RidleyRun;
use crate::ceres::waking::{BodyColours, EyeColours, RidleyContent};
use crate::population::exchange::ColourRun;

#[must_use]
pub fn colours_where(
    shown: RidleyColours,
    run: &RidleyRun,
    content: &RidleyContent,
    owners: CeresOwners,
) -> Vec<ColourRun> {
    let getaway = &content.getaway;
    let with_backdrop =
        |owner, colours: &[Colour]| run.backdrop.map(|_| vec![over(owner, colours)]);
    match shown {
        RidleyColours::Baby => run
            .colours
            .map(|set| vec![over(owners.baby, &content.baby_sets[set].0)]),
        RidleyColours::Eye => run
            .eye_colours
            .map(|eye| vec![over(owners.ridley, &his_colours(BodyColours::BLACK, eye))]),
        RidleyColours::Body => run.body_colours.map(|body| {
            let eye = content.eye_steps.last();
            vec![
                over(owners.ridley, &his_colours(body, eye)),
                over(owners.ridley_species, &body.0),
            ]
        }),
        RidleyColours::GetawayBody => with_backdrop(owners.flyby, &getaway.body_colours),
        RidleyColours::GetawayWalls => with_backdrop(owners.wall_tiles, &getaway.wall_colours),
        RidleyColours::GetawaySpriteWalls => with_backdrop(owners.doors, &getaway.wall_colours),
        RidleyColours::FlybyBody => match run.getaway.map(|effects| effects.view) {
            Some(GetawayView::Flyby { body_colours, .. }) => {
                Some(vec![over(owners.flyby, &body_colours)])
            }
            Some(GetawayView::Room) | None => None,
        },
    }
    .unwrap_or_default()
}

fn over(owner: ActorOwner, colours: &[Colour]) -> ColourRun {
    ColourRun {
        over: ColourOwner::Actor(owner),
        colours: colours.to_vec(),
    }
}

fn his_colours(body: BodyColours, eye: EyeColours) -> Vec<Colour> {
    body.0.into_iter().chain(eye.0).collect()
}
