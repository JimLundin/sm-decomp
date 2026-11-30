use crate::production::played::{Content, arrival, shaft, warning};
use crate::production::{AdmissionFault, AppearanceContent, MovementContent, ridley};
use crate::samus_appearance_bridge::body::BodyArt;
use interface_hud::{HerMap, HudPictures};
use types::options::Language;
use world_doors::ColourGroup;

impl MovementContent {
    pub fn from_cartridge(assets: &data::assets::Content) -> Result<Self, AdmissionFault> {
        Self::new(assets.samus_motion.poses.clone())
    }
}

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
        let shaft = &ceres.graphics.shaft;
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
            standing: Some(assets.standing_samus.clone()),
            graphics: Some(ceres.graphics.clone()),
            shaft_track: Some(shaft::track(shaft)),
            wall_jump_dust_art: Some(ceres.wall_jump_dust),
            shaft_vent_art: Some(looks.shaft_vents.clone()),
            shaft_burst_art: Some(shaft::BurstArt::new(ceres.shaft_burst.clone())),
            movement: intake.movement,
            appearance: intake.appearance,
            samus_body_art: Some(BodyArt::new(assets.samus_body.clone())),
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
    use interface_hud::{ColourSet, HudGrid, OpeningFrame, PreviewCell, Tile};

    let tile = |cell: data::assets::art::Cell| {
        let colours = ColourSet::try_from(cell.palette.0).ok()?;
        cell.look().map(|look| Tile::new(look, colours))
    };
    let [upper, lower @ ..] = asset.frame;
    let upper_row: interface_hud::UpperRow = upper
        .into_iter()
        .map(tile)
        .collect::<Option<Vec<_>>>()
        .and_then(|row| row.try_into().ok())
        .ok_or(ImportFault::Hud)?;
    let [first, ..] = upper_row;
    let mut grid = HudGrid::filled(first);
    for (place, cell) in (0..).zip(lower).flat_map(|(y, row)| {
        (0..)
            .zip(row)
            .map(move |(x, cell)| (types::Pair { x, y }, cell))
    }) {
        grid.set(place, tile(cell).ok_or(ImportFault::Hud)?);
    }
    let preview_cell =
        |glyph: Option<types::Look>| glyph.map_or(PreviewCell::Empty, PreviewCell::Shows);
    Ok((
        OpeningFrame {
            upper_row,
            lower_rows: grid,
        },
        asset.preview.map(|row| row.map(preview_cell)),
    ))
}
