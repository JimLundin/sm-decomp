use render::{ActorOwner, Colour, ColourOwner};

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

impl RidleyRun {
    #[must_use]
    pub fn colour_runs(
        &self,
        content: &RidleyContent,
        owners: PaletteOwners,
    ) -> Vec<(RidleyColours, ColourRun)> {
        let laid = |set, owner, shades: &[Colour]| (set, over(owner, shades));
        let mut runs = Vec::new();
        if let Some(set) = self.colours {
            let shades = &content.baby_sets[set].0;
            runs.push(laid(RidleyColours::Baby, owners.baby, shades));
        }
        if let Some(eye) = self.eye_colours {
            let shades = his_colours(BodyColours::BLACK, eye);
            runs.push(laid(RidleyColours::Eye, owners.ridley, &shades));
        }
        if let Some(body) = self.body_colours {
            let shades = his_colours(body, content.eye_steps.last());
            runs.extend([
                laid(RidleyColours::Body, owners.ridley, &shades),
                laid(RidleyColours::Body, owners.ridley_species, &body.0),
            ]);
        }
        if self.backdrop.is_some() {
            let body = &content.getaway.body_colours;
            let walls = &content.getaway.wall_colours;
            runs.extend([
                laid(RidleyColours::GetawayBody, owners.flyby, body),
                laid(RidleyColours::GetawayWalls, owners.wall_tiles, walls),
                laid(RidleyColours::GetawaySpriteWalls, owners.doors, walls),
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

fn his_colours(body: BodyColours, eye: EyeColours) -> Vec<Colour> {
    body.0.into_iter().chain(eye.0).collect()
}
