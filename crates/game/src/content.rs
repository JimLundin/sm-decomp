use crate::production::played::{Content, arrival, shaft, warning};
use crate::production::{AppearanceContent, MovementContent, ridley};
use data::assets::samus::body::{Standing, StandingStripId};
use data::dma::{GraphicsRef, RomWords};
use hud::{HerMap, HudPictures};
use rooms::doors::ColourGroup;
use std::collections::BTreeMap;
use std::sync::Arc;
use types::options::Language;

pub mod loader;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct SamusUploads {
    pub art: Arc<[data::assets::samus::TileUpload]>,
    // LEGACY: Only the exact DMA cursor depends on the observed first source for each upload.
    pub observed_source: Arc<[GraphicsRef]>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct StandingArt {
    pub art: Standing,
    // LEGACY: Remove these receipts when channel 1's terminal source is no longer compared.
    pub observed_source: BTreeMap<StandingStripId, RomWords>,
}

pub struct RoomIntake {
    pub samus_sources: Arc<[GraphicsRef]>,
    pub standing_sources: BTreeMap<StandingStripId, RomWords>,
    pub movement: MovementContent,
    pub colour_groups: [ColourGroup; render::PALETTE_SLOTS],
    pub hud: HudPictures,
    pub map: HerMap,
    pub language: Language,
    pub opening_hud: OpeningHud,
    pub room_of: loader::RoomOf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningHud {
    Load,
    Omit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFault {
    Hud,
    Ridley,
    Start,
    Warning,
    ShaftBurstEncoding,
    Loader(loader::ContentFault),
}

impl Content {
    pub fn from_cartridge(
        assets: &data::assets::Content,
        intake: RoomIntake,
    ) -> Result<Self, ImportFault> {
        let ceres = &assets.ceres;
        let looks = &assets.looks;
        let shaft = &ceres.graphics.shaft;
        let ridley = ridley::content(
            &assets.rooms.actors.ceres_ridley,
            &ceres.flyby,
            &looks.ridley,
        )
        .map_err(|ridley::ColourFault| ImportFault::Ridley)?;
        let warning = match intake.language {
            Language::English => Some(
                warning::Content::new(ceres.warning.clone(), intake.language)
                    .ok_or(ImportFault::Warning)?,
            ),
            Language::Japanese => None,
        };
        Ok(Self {
            cartridge_format: crate::exact::save_files::Format(assets.save.clone()),
            clock_figures: looks.clock.clone(),
            standing: Some(StandingArt {
                art: assets.standing_samus.clone(),
                observed_source: intake.standing_sources,
            }),
            graphics: Some(ceres.graphics.clone()),
            shaft_track: Some(shaft::track(shaft)),
            wall_jump_dust_art: Some(ceres.wall_jump_dust),
            depths: looks.depths,
            door_program: looks.door_program.clone(),
            vent_content: looks.shaft_vents.clone(),
            overlay_program: looks.overlay_program.clone(),
            pad_program: looks.pad_program.clone(),
            shaft_burst_art: Some(
                shaft::BurstArt::new(ceres.shaft_burst.clone())
                    .map_err(|_| ImportFault::ShaftBurstEncoding)?,
            ),
            movement: intake.movement,
            appearance: AppearanceContent::from_cartridge(assets),
            samus_uploads: Some(SamusUploads {
                art: assets.samus_body.uploads.clone(),
                observed_source: intake.samus_sources,
            }),
            ridley_picture: Some(looks.ridley.ordinary.clone()),
            colour_groups: intake.colour_groups,
            loader: loader::loader_content(
                &assets.rooms,
                loader::flashback_rooms(&assets.scenes.intro_rooms).map_err(ImportFault::Loader)?,
                intake.room_of,
            )
            .map_err(ImportFault::Loader)?,
            owner_sets: loader::owner_sets().map_err(ImportFault::Loader)?,
            ceres_colours: loader::ceres_colours(&assets.rooms.actors),
            rooms: assets.rooms.clone(),
            hud: intake.hud,
            opening_hud: match intake.opening_hud {
                OpeningHud::Load => Some(opening(&assets.screens.opening)?),
                OpeningHud::Omit => None,
            },
            map: intake.map,
            start: arrival::start(
                &assets.start,
                assets
                    .rooms
                    .starts
                    .station_start()
                    .ok_or(ImportFault::Start)?,
            ),
            ridley,
            ridley_flyby_art: Some(ceres.flyby.art.clone()),
            ridley_ribs_art: Some(looks.ridley_ribs.clone()),
            warning,
        })
    }
}

fn opening(
    asset: &data::assets::start::Hud,
) -> Result<(hud::OpeningFrame, hud::OpeningPreview), ImportFault> {
    use hud::{ColourSet, HudGrid, OpeningFrame, PreviewCell, Tile};

    let tile = |cell: data::assets::art::Cell| {
        let colours = ColourSet::try_from(cell.palette.0).ok()?;
        cell.look().map(|look| Tile::new(look, colours))
    };
    let [upper, lower @ ..] = asset.frame;
    let upper_row: hud::UpperRow = upper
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
    let preview_cell = |glyph| {
        let Some(glyph) = glyph else {
            return PreviewCell::Empty;
        };
        PreviewCell::Shows(glyph)
    };
    Ok((
        OpeningFrame {
            upper_row,
            lower_rows: grid,
        },
        asset.preview.map(|row| row.map(preview_cell)),
    ))
}
