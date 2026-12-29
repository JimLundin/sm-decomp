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
pub struct LaidColours {
    pub set: RidleyColours,
    pub run: ColourRun,
}

const fn laid(set: RidleyColours, run: ColourRun) -> LaidColours {
    LaidColours { set, run }
}

impl RidleyRun {
    #[must_use]
    pub fn colour_runs(&self, content: &RidleyContent, owners: PaletteOwners) -> Vec<LaidColours> {
        let baby = self.colours.map(|set| baby_run(content, owners, set));
        let eye = self.eye_colours.map(|eye| eye_run(owners, eye));
        let body = self
            .body_colours
            .map(|body| body_runs(content, owners, body));
        let getaway = self.backdrop.map(|_| getaway_runs(content, owners));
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

fn baby_run(content: &RidleyContent, owners: PaletteOwners, set: BabyColours) -> LaidColours {
    let SeenColours(shades) = &content.baby_sets[set];
    laid(RidleyColours::Baby, over(owners.baby, shades))
}

fn eye_run(owners: PaletteOwners, eye: EyeColours) -> LaidColours {
    laid(
        RidleyColours::Eye,
        his_colours(owners.ridley, BodyColours::BLACK, eye),
    )
}

fn body_runs(
    content: &RidleyContent,
    owners: PaletteOwners,
    body: BodyColours,
) -> [LaidColours; 2] {
    let BodyColours(body_rows) = &body;
    [
        laid(
            RidleyColours::Body,
            his_colours(owners.ridley, body, content.eye_steps.last()),
        ),
        laid(RidleyColours::Body, over(owners.ridley_species, body_rows)),
    ]
}

fn getaway_runs(content: &RidleyContent, owners: PaletteOwners) -> [LaidColours; 3] {
    let body = &content.getaway.body_colours;
    let walls = &content.getaway.wall_colours;
    [
        laid(RidleyColours::GetawayBody, over(owners.flyby, body)),
        laid(RidleyColours::GetawayWalls, over(owners.wall_tiles, walls)),
        laid(RidleyColours::GetawaySpriteWalls, over(owners.doors, walls)),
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
