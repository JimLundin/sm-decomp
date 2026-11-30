use crate::production::played::{Content, arrival, shaft, warning};
use crate::production::{AppearanceContent, MovementContent, ridley};
use crate::samus_appearance_bridge::body::BodyArt;
use interface_hud::{HerMap, HudPictures};
use types::options::Language;
use world_doors::ColourGroup;

pub struct RoomIntake {
    pub movement: MovementContent,
    pub appearance: AppearanceContent,
    pub colour_groups: [ColourGroup; world_doors::COLOURS],
    pub hud: HudPictures,
    pub map: HerMap,
    pub language: Language,
    pub preparing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFault {
    Hud,
    Ridley,
    Warning,
}

impl Content {
    pub fn from_cartridge(
        assets: &data::assets::Content,
        intake: RoomIntake,
    ) -> Result<Self, ImportFault> {
        let ceres = &assets.ceres;
        let looks = &assets.looks;
        let shaft = &ceres.shaft;
        let ridley = ridley::content(&assets.rooms.actors.ceres_ridley, &ceres.flyby)
            .map_err(|ridley::ColourFault| ImportFault::Ridley)?;
        let warning = match intake.language {
            Language::English => Some(
                warning::Content::new(ceres.warning.clone(), intake.language)
                    .ok_or(ImportFault::Warning)?,
            ),
            Language::Japanese => None,
        };
        Ok(Self {
            clock_figures: looks.clock.clone(),
            standing: Some(assets.samus.standing.clone()),
            shaft_track: Some(shaft::track(shaft)),
            shaft_overlay_art: Some(shaft.clone()),
            wall_jump_dust_art: Some(ceres.wall_jump_dust),
            shaft_vent_art: Some(looks.shaft_vents.clone()),
            shaft_burst_art: Some(shaft::BurstArt::new(ceres.shaft_burst.clone())),
            shaft_effects: ceres.shaft_effects.clone(),
            arrival_beam_tiles: Some(ceres.beam.clone()),
            arrival_overlay: Some(Box::new(shaft.overlay)),
            arrival_graphics: Some(assets.scenes.landing.clone()),
            shaft_raster: Some(ceres.shaft_raster),
            ridley_main_screen: Some(ceres.ridley_main_screen),
            movement: intake.movement,
            appearance: intake.appearance,
            samus_body_art: Some(BodyArt::new(assets.samus.body.clone())),
            ridley_picture: Some(looks.ridley.clone()),
            colour_groups: intake.colour_groups,
            rooms: assets.rooms.clone(),
            hud: intake.hud,
            opening_hud: intake
                .preparing
                .then(|| opening(&assets.screens.opening))
                .transpose()?,
            map: intake.map,
            start: arrival::start(&assets.start),
            ridley,
            ridley_ribs_art: Some(looks.ridley_ribs.clone()),
            warning,
        })
    }
}

fn opening(
    asset: &data::assets::start::Hud,
) -> Result<(interface_hud::OpeningFrame, interface_hud::OpeningPreview), ImportFault> {
    use interface_hud::{ColourSet, HudGrid, OpeningFrame, Place, PreviewCell, Tile};
    let bad = || ImportFault::Hud;
    let tile = |cell: data::assets::art::Cell| -> Result<Tile, ImportFault> {
        Ok(Tile::new(
            cell.look().ok_or_else(bad)?,
            ColourSet::new(cell.palette.0).ok_or_else(bad)?,
        ))
    };
    let [upper, lower @ ..] = &asset.frame;
    let upper_row = upper
        .iter()
        .copied()
        .map(tile)
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| bad())?;
    let [[first, ..], ..] = lower;
    let mut lower_rows = HudGrid::filled(tile(*first)?);
    for (y, row) in (0..).zip(lower) {
        for (x, &cell) in (0..).zip(row) {
            lower_rows.set(Place { x, y }, tile(cell)?);
        }
    }
    Ok((
        OpeningFrame {
            upper_row,
            lower_rows,
        },
        asset
            .preview
            .map(|row| row.map(|look| look.map_or(PreviewCell::Empty, PreviewCell::Shows))),
    ))
}
