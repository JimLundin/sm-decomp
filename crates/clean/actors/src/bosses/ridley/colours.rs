use render::{ActorOwner, Colour, ColourOwner, SeenColours};

use crate::bosses::ridley::RidleyRun;
use crate::bosses::ridley::baby::BabyColours;
use crate::bosses::ridley::flyby::GetawayView;
use crate::bosses::ridley::waking::{BodyColours, EyeColours, RidleyContent};
use crate::colour::{ColourRun, PaletteOwners};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum RidleyColours {
    Baby,
    Eye,
    Body,
    GetawayBody,
    GetawayWalls,
    GetawaySpriteWalls,
    FlybyBody,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidleyColourRun {
    pub set: RidleyColours,
    pub run: ColourRun,
}

impl RidleyRun {
    #[must_use]
    pub fn colour_runs(
        &self,
        content: &RidleyContent,
        owners: PaletteOwners,
    ) -> Vec<RidleyColourRun> {
        let baby = self.colours.map(|set| baby_run(content, owners, set));
        let eye = self.eye_colours.map(|eye| RidleyColourRun {
            set: RidleyColours::Eye,
            run: his_colours(owners.ridley, BodyColours::BLACK, eye),
        });
        let body = self
            .body_colours
            .map(|body| body_runs(content, owners, body));
        let getaway = self
            .backdrop
            .as_ref()
            .map(|_| getaway_runs(content, owners));
        baby.into_iter()
            .chain(eye)
            .chain(body.into_iter().flatten())
            .chain(getaway.into_iter().flatten())
            .collect()
    }

    #[must_use]
    pub fn flyby_colours(&self, owners: PaletteOwners) -> Option<ColourRun> {
        let GetawayView::Flyby { body_colours, .. } = self.getaway?.view else {
            return None;
        };
        Some(over(owners.flyby, &body_colours))
    }
}

fn baby_run(content: &RidleyContent, owners: PaletteOwners, set: BabyColours) -> RidleyColourRun {
    let SeenColours(shades) = &content.baby_sets[set];
    RidleyColourRun {
        set: RidleyColours::Baby,
        run: over(owners.baby, shades),
    }
}

fn body_runs(
    content: &RidleyContent,
    owners: PaletteOwners,
    body: BodyColours,
) -> [RidleyColourRun; 2] {
    let BodyColours(body_rows) = &body;
    let &last_eye = content.eye_steps.last();
    [
        RidleyColourRun {
            set: RidleyColours::Body,
            run: his_colours(owners.ridley, body, last_eye),
        },
        RidleyColourRun {
            set: RidleyColours::Body,
            run: over(owners.ridley_species, body_rows),
        },
    ]
}

fn getaway_runs(content: &RidleyContent, owners: PaletteOwners) -> [RidleyColourRun; 3] {
    let body = &content.getaway.body_colours;
    let walls = &content.getaway.wall_colours;
    [
        RidleyColourRun {
            set: RidleyColours::GetawayBody,
            run: over(owners.flyby, body),
        },
        RidleyColourRun {
            set: RidleyColours::GetawayWalls,
            run: over(owners.wall_tiles, walls),
        },
        RidleyColourRun {
            set: RidleyColours::GetawaySpriteWalls,
            run: over(owners.doors, walls),
        },
    ]
}

fn over(owner: ActorOwner, colours: &[Colour]) -> ColourRun {
    ColourRun {
        over: ColourOwner::Actor(owner),
        colours: colours.to_vec(),
    }
}

fn his_colours(
    owner: ActorOwner,
    BodyColours(body): BodyColours,
    EyeColours(eye): EyeColours,
) -> ColourRun {
    ColourRun {
        over: ColourOwner::Actor(owner),
        colours: body.into_iter().chain(eye).collect(),
    }
}
