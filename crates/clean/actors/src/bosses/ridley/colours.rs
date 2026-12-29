use render::{ActorOwner, Colour, ColourOwner, SeenColours};

use crate::bosses::ridley::RidleyRun;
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
        let laid = |set, run| RidleyColourRun { set, run };
        let mut runs = Vec::new();
        if let Some(set) = self.colours {
            let SeenColours(shades) = &content.baby_sets[set];
            runs.push(laid(RidleyColours::Baby, over(owners.baby, shades)));
        }
        if let Some(eye) = self.eye_colours {
            runs.push(laid(
                RidleyColours::Eye,
                his_colours(owners.ridley, BodyColours::BLACK, eye),
            ));
        }
        if let Some(body) = self.body_colours {
            let BodyColours(body_rows) = &body;
            runs.extend([
                laid(
                    RidleyColours::Body,
                    his_colours(owners.ridley, body, content.eye_steps.last()),
                ),
                laid(RidleyColours::Body, over(owners.ridley_species, body_rows)),
            ]);
        }
        if self.backdrop.is_some() {
            let body = &content.getaway.body_colours;
            let walls = &content.getaway.wall_colours;
            runs.extend([
                laid(RidleyColours::GetawayBody, over(owners.flyby, body)),
                laid(RidleyColours::GetawayWalls, over(owners.wall_tiles, walls)),
                laid(RidleyColours::GetawaySpriteWalls, over(owners.doors, walls)),
            ]);
        }
        runs
    }

    #[must_use]
    pub fn flyby_colours(&self, owners: PaletteOwners) -> Option<ColourRun> {
        let GetawayView::Flyby { body_colours, .. } = self.getaway?.view else {
            return None;
        };
        Some(over(owners.flyby, &body_colours))
    }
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
