use crate::production::played::{Content, OpeningHudArt, Rules, arrival, shaft, warning};
use crate::production::{
    AdmissionFault, AppearanceContent, MovementContent, RoomAdmission, ridley,
};
use data::assets;
use hud::{HudPictures, Icons, MapCellSet, MapPictures, SamusMap};
use types::{Area, Pair, options::Language};

pub mod authored;
pub mod encounter;
#[cfg(test)]
pub(crate) mod fixtures;
pub mod loader;
mod power_on;
pub(crate) use power_on::{NewGameContent, PowerOnContent};

#[derive(Clone, Copy)]
pub struct RoomIntake {
    pub sprites: render::budget::Rules,
    pub area: Area,
    pub language: Language,
    pub opening_hud: OpeningHud,
}

impl RoomIntake {
    pub const STATION: Self = Self {
        sprites: render::budget::Rules::REFERENCE,
        area: Area::Ceres,
        language: Language::English,
        opening_hud: OpeningHud::Load,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningHud {
    Load,
    Omit,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImportFault {
    Music,
    Discovery,
    Missiles,
    Weapons(crate::weapons_projectiles_bridge::Fault),
    Hud,
    Admission(AdmissionFault),
    Ridley,
    Start,
    Warning,
    ShaftBurstEncoding,
    Beacon,
    Loader(loader::ContentFault),
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadFault {
    Base(data::cache::Fault),
    Pack(data::cache::Fault),
    Content(ImportFault),
    Look(data::assets::samus::looks::Fault),
}

impl crate::production::played::departure::Content {
    #[must_use]
    pub fn from_cartridge(assets: &data::assets::Content) -> Self {
        let data::assets::Scenes {
            explosion, zebes, ..
        } = &assets.scenes;
        let graphics = &assets.ceres.graphics;
        Self {
            station: explosion.clone(),
            flight: zebes.clone(),
            landing: graphics.standard.clone(),
        }
    }
}

impl RoomAdmission {
    pub fn from_cartridge(
        assets: &data::assets::Content,
        intake: RoomIntake,
    ) -> Result<Self, ImportFault> {
        use player::{appearance::AppearanceRules, health::HealthRules, movement::MovementRules};
        let content = Content::from_cartridge(assets, intake)?;
        let rules = Rules {
            sprites: intake.sprites,
            movement: MovementRules::default(),
            appearance: AppearanceRules::VANILLA,
            camera: camera::Rules::REFERENCE,
            doors: rooms::doors::Rules::default(),
            health: HealthRules::REFERENCE,
            hud: hud::Rules::reference(),
            encounter: encounter::Settings::default(),
            ceres: assets.rooms.actors.population_rules(),
            arrival: scenes::arrival::Rules::REFERENCE,
        };
        Self::new(content, rules).map_err(ImportFault::Admission)
    }
}

impl Content {
    fn from_cartridge(assets: &assets::Content, intake: RoomIntake) -> Result<Self, ImportFault> {
        let actors = &assets.rooms.actors;
        let ridley = ridley_content(assets)?;
        let warning = warning_content(&assets.ceres, intake.language)?;
        Ok(Self {
            effect_bank: assets.sound.content.effect_bank.clone(),
            cartridge_format: crate::exact::save_files::Format(assets.save.clone()),
            clock_figures: assets.looks.clock.clone(),
            standing: Some(assets.standing_samus.clone()),
            graphics: Some(room_graphics(&assets.ceres)),
            shaft_track: Some(shaft::track(&assets.ceres.graphics.shaft)),
            jump_dust_art: Some(assets.ceres.wall_jump_dust),
            depths: assets.looks.depths,
            door_program: assets.looks.door_program.clone(),
            vent_content: assets.looks.shaft_vents.clone(),
            overlay_program: assets.looks.overlay_program.clone(),
            pad_program: assets.looks.pad_program.clone(),
            shaft_burst_art: Some(burst_art(&assets.ceres)?),
            movement: MovementContent::from_cartridge(assets).map_err(ImportFault::Admission)?,
            appearance: AppearanceContent::from_cartridge(assets),
            samus_uploads: Some(assets.samus_body.uploads.clone()),
            ridley_picture: Some(assets.looks.ridley.ordinary.clone()),
            colour_groups: data::assets::hud::passage_colour_groups(),
            loader: room_loader(assets)?,
            ceres_colours: loader::ceres_colours(actors),
            beacon: actors.beacon.effect().map_err(|_| ImportFault::Beacon)?,
            rooms: assets.rooms.clone(),
            hud: hud_pictures(assets.screens.hud),
            opening_hud: intake.opening_hud.load(&assets.screens.opening)?,
            map: area_map(&assets.screens.maps, intake.area),
            start: station_start(assets)?,
            ridley,
            ridley_flyby_art: Some(assets.ceres.flyby.art.clone()),
            ridley_ribs_art: Some(assets.looks.ridley_ribs.clone()),
            warning,
            encounter: None,
        })
    }
}

fn room_graphics(ceres: &assets::Ceres) -> Box<assets::RoomGraphics> {
    Box::new(assets::RoomGraphics::clone(&ceres.graphics))
}

fn ridley_content(
    assets: &assets::Content,
) -> Result<actors::bosses::ridley::waking::RidleyContent, ImportFault> {
    ridley::content(
        &assets.rooms.actors.ceres_ridley,
        &assets.ceres.flyby,
        &assets.looks.ridley,
    )
    .map_err(|_| ImportFault::Ridley)
}

fn warning_content(
    ceres: &assets::Ceres,
    language: Language,
) -> Result<Option<warning::Content>, ImportFault> {
    Ok(match language {
        Language::English => Some(
            warning::Content::new(ceres.warning.clone(), language).ok_or(ImportFault::Warning)?,
        ),
        Language::Japanese => None,
    })
}

fn burst_art(ceres: &assets::Ceres) -> Result<shaft::BurstArt, ImportFault> {
    shaft::BurstArt::new(ceres.shaft_burst.clone()).map_err(|_| ImportFault::ShaftBurstEncoding)
}

fn room_loader(assets: &assets::Content) -> Result<rooms::loader::LoaderContent, ImportFault> {
    loader::loader_content(
        &assets.rooms,
        loader::flashback_rooms(&assets.scenes.intro_rooms).map_err(ImportFault::Loader)?,
    )
    .map_err(ImportFault::Loader)
}

fn station_start(assets: &assets::Content) -> Result<scenes::arrival::Start, ImportFault> {
    Ok(arrival::start(
        &assets.start,
        assets.rooms.starts.names().station,
        assets
            .rooms
            .starts
            .station_start()
            .ok_or(ImportFault::Start)?,
    ))
}

#[must_use]
pub const fn hud_pictures(pictures: data::assets::hud::HudPictures) -> HudPictures {
    let [super_missiles, power_bombs, grapple_beam, x_ray_scope] = pictures.icons.other;
    HudPictures {
        blank: pictures.blank,
        digits: pictures.digits,
        full_tank: pictures.full_tank,
        empty_tank: pictures.empty_tank,
        reserve_sign: pictures.reserve_sign,
        icons: Icons {
            missiles: pictures.icons.missiles,
            super_missiles,
            power_bombs,
            grapple_beam,
            x_ray_scope,
        },
        map_blank: pictures.map_blank,
        diagonal: pictures.diagonal,
    }
}

#[must_use]
pub fn area_map(maps: &data::map::AreaMaps, area: Area) -> SamusMap {
    let map = maps.get(area);
    let columns = usize::from(data::map::MAP_PICTURE_COLUMNS);
    let mut pictures = MapPictures::default();
    for (y, row) in (0..).zip(map.pictures.chunks_exact(columns)) {
        for (x, &look) in (0..).zip(row) {
            pictures.set(Pair { x, y }, look);
        }
    }
    SamusMap {
        pictures,
        charted: map_cells(&map.station),
    }
}

pub(crate) fn map_cells(&data::map::MapCells(rows): &data::map::MapCells) -> MapCellSet {
    (0..)
        .zip(rows)
        .flat_map(|(y, row)| {
            (0..i32::from(data::map::MAP_COLUMNS))
                .filter(move |x| row & (1_u64 << x) != 0)
                .map(move |x| Pair { x, y })
        })
        .collect()
}

fn hud_tile(cell: data::assets::art::Cell) -> Option<hud::Tile> {
    let data::assets::art::PaletteRow(row) = cell.palette;
    let colours = hud::ColourSet::try_from(row).ok()?;
    cell.look().map(|look| hud::Tile::new(look, colours))
}

const fn preview_cell(glyph: Option<types::Look>) -> hud::PreviewCell {
    match glyph {
        Some(look) => hud::PreviewCell::Shows(look),
        None => hud::PreviewCell::Empty,
    }
}

impl OpeningHud {
    fn load(self, asset: &data::assets::start::Hud) -> Result<Option<OpeningHudArt>, ImportFault> {
        match self {
            Self::Load => opening(asset).map(Some),
            Self::Omit => Ok(None),
        }
    }
}

fn opening(asset: &data::assets::start::Hud) -> Result<OpeningHudArt, ImportFault> {
    use hud::{HudGrid, OpeningFrame, Tile};

    let [upper, lower @ ..] = asset.frame;
    let upper_row: hud::UpperRow = upper
        .into_iter()
        .map(hud_tile)
        .collect::<Option<Vec<Tile>>>()
        .and_then(|row| row.try_into().ok())
        .ok_or(ImportFault::Hud)?;
    let [first, ..] = upper_row;
    let mut grid = HudGrid::filled(first);
    for (y, row) in (0..).zip(lower) {
        for (x, cell) in (0..).zip(row) {
            grid.set(
                types::Pair { x, y },
                hud_tile(cell).ok_or(ImportFault::Hud)?,
            );
        }
    }
    Ok(OpeningHudArt {
        frame: OpeningFrame {
            upper_row,
            lower_rows: grid,
        },
        preview: asset.preview.map(|row| row.map(preview_cell)),
    })
}
