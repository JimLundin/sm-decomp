use render::{ActorOwner, Colour, ColourBand, ColourOwner, SeenColours};

use crate::bosses::ridley::RidleyRun;
use crate::bosses::ridley::baby::BabyColours;
use crate::bosses::ridley::flyby::GetawayView;
use crate::bosses::ridley::waking::{BODY_COLOURS, Fade, RidleyContent};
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
    pub run: ColourRun<ColourBand>,
}

impl RidleyRun {
    #[must_use]
    pub fn colour_runs(
        &self,
        content: &RidleyContent,
        owners: PaletteOwners,
    ) -> Vec<RidleyColourRun> {
        let baby = self.colours.map(|set| baby_run(content, owners, set));
        let fade = self.fade.and_then(|effect| effect.primary(content));
        let body = fade
            .as_ref()
            .filter(|row| row.set == RidleyColours::Body)
            .and_then(|row| row.run.colours.first_chunk::<BODY_COLOURS>())
            .map(|shades| RidleyColourRun {
                set: RidleyColours::Body,
                run: over(owners.ridley_species, shades),
            });
        let getaway = self
            .backdrop
            .as_ref()
            .map(|_| getaway_runs(content, owners));
        baby.into_iter()
            .chain(fade)
            .chain(body)
            .chain(getaway.into_iter().flatten())
            .collect()
    }

    #[must_use]
    pub fn flyby_colours(&self, owners: PaletteOwners) -> Option<ColourRun<ColourBand>> {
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

impl Fade {
    fn primary(self, content: &RidleyContent) -> Option<RidleyColourRun> {
        let row = match self {
            Self::Eye(step) => RidleyColourRun {
                set: RidleyColours::Eye,
                run: ColourRun::from(content.fades.eye.sample(step)?),
            },
            Self::Body(step) => RidleyColourRun {
                set: RidleyColours::Body,
                run: ColourRun::from(content.fades.body.sample(step)?),
            },
        };
        Some(row)
    }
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

fn over(owner: ActorOwner, colours: &[Colour]) -> ColourRun<ColourBand> {
    ColourRun {
        over: ColourBand::visible(ColourOwner::Actor(owner)),
        colours: colours.to_vec(),
    }
}
