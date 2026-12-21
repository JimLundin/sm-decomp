use crate::production::played::{Content, Rules, arrival, shaft, warning};
use crate::production::{
    AdmissionFault, AppearanceContent, MovementContent, RoomAdmission, ridley,
};
use hud::{HerMap, HudPictures, Icons, MapCellSet, MapPictures};
use std::sync::Arc;
use types::{Area, Pair, options::Language};

pub mod loader;
mod power_on;
pub(crate) use power_on::NewGameContent;

#[derive(Clone, Copy)]
pub struct RoomIntake {
    pub area: Area,
    pub language: Language,
    pub opening_hud: OpeningHud,
}

impl RoomIntake {
    pub const STATION: Self = Self {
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
    AreaMap(Area),
    Admission(AdmissionFault),
    Ridley,
    Start,
    Warning,
    ShaftBurstEncoding,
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
        use rooms::doors::Rules as DoorRules;
        use scenes::arrival::Rules as ArrivalRules;
        let content = Content::from_cartridge(assets, intake)?;
        let rules = Rules {
            movement: MovementRules::default(),
            appearance: AppearanceRules::VANILLA,
            camera: camera::Rules::REFERENCE,
            doors: DoorRules::default(),
            health: HealthRules::REFERENCE,
            hud: hud::Rules::reference(),
            ceres: assets.rooms.actors.population_rules(),
            arrival: ArrivalRules::REFERENCE,
        };
        Self::new(content, rules).map_err(ImportFault::Admission)
    }
}

impl Content {
    fn from_cartridge(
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
            effect_bank: assets.sound.content.effect_bank.clone(),
            cartridge_format: crate::exact::save_files::Format(assets.save.clone()),
            clock_figures: looks.clock.clone(),
            standing: Some(assets.standing_samus.clone()),
            graphics: Some(Arc::clone(&ceres.graphics)),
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
            movement: MovementContent::from_cartridge(assets).map_err(ImportFault::Admission)?,
            appearance: AppearanceContent::from_cartridge(assets),
            samus_uploads: Some(Arc::clone(&assets.samus_body.uploads)),
            ridley_picture: Some(looks.ridley.ordinary.clone()),
            colour_groups: data::assets::hud::passage_colour_groups(),
            loader: loader::loader_content(
                &assets.rooms,
                loader::flashback_rooms(&assets.scenes.intro_rooms).map_err(ImportFault::Loader)?,
            )
            .map_err(ImportFault::Loader)?,
            owner_sets: loader::owner_sets().map_err(ImportFault::Loader)?,
            ceres_colours: loader::ceres_colours(&assets.rooms.actors),
            rooms: assets.rooms.clone(),
            hud: hud_pictures(assets.screens.hud),
            opening_hud: match intake.opening_hud {
                OpeningHud::Load => Some(opening(&assets.screens.opening)?),
                OpeningHud::Omit => None,
            },
            map: area_map(&assets.screens.maps, intake.area)?,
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

pub fn area_map(maps: &data::map::AreaMaps, area: Area) -> Result<HerMap, ImportFault> {
    use data::map::{MAP_PICTURE_COLUMNS, MAP_ROWS};

    let fault = || ImportFault::AreaMap(area);
    let map = maps
        .0
        .iter()
        .find(|map| map.area == data::room::Area::from(area))
        .ok_or_else(fault)?;
    let columns = usize::from(MAP_PICTURE_COLUMNS);
    if map.pictures.len() != columns.wrapping_mul(usize::from(MAP_ROWS)) {
        return Err(fault());
    }
    let mut pictures = MapPictures::default();
    let looks = (0..)
        .zip(map.pictures.chunks_exact(columns))
        .flat_map(|(y, row)| (0..).zip(row).map(move |(x, &look)| (Pair { x, y }, look)));
    for (place, look) in looks {
        pictures.set(place, look);
    }
    Ok(HerMap {
        pictures,
        charted: map_cells(&map.station),
    })
}

pub(crate) fn map_cells(cells: &data::map::MapCells) -> MapCellSet {
    let mut marked = MapCellSet::default();
    for (y, row) in (0..).zip(cells.0) {
        for x in (0..i32::from(data::map::MAP_COLUMNS)).filter(|x| row & (1_u64 << x) != 0) {
            marked.insert(Pair { x, y });
        }
    }
    marked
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
