use super::seed;
use crate::replay::{connected, data_failure, result::Outcome};
use game::production::played::{self, room_video::EnemyStaging};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Carried {
    pub(crate) screens: [[types::ScreenKind; 25]; 2],
    pub(crate) play_time: types::PlayTime,
    pub(crate) language: types::options::Language,
    pub(crate) health: player::health::State,
    pub(crate) bindings: crate::replay::hud::Bindings,
    pub(crate) appearance: connected::AppearanceInputs,
    pub(crate) quake: effects::quake::State,
    pub(crate) enemy_staging: Option<EnemyStaging>,
    pub(crate) camera_frame: game::production::played::CameraFrame,
}

pub(crate) fn screens_before(wram: &[u8]) -> Result<[[types::ScreenKind; 25]; 2], Outcome> {
    let bad = || data_failure(None, "played screens before the start");
    let kinds = super::seed::screen_kinds(wram)?;
    let (first, rest) = kinds.split_at_checked(25).ok_or_else(bad)?;
    Ok([
        first.try_into().map_err(|_| bad())?,
        rest.try_into().map_err(|_| bad())?,
    ])
}

impl Carried {
    pub(crate) fn seed(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            screens: screens_before(wram)?,
            play_time: super::play_time::read(wram)?,
            language: super::seed::language(wram)?,
            health: crate::replay::health_tail::decode(wram, None)?,
            bindings: crate::replay::hud::bindings(wram)?,
            appearance: connected::AppearanceInputs::seed(wram)?,
            quake: super::quake::seed(wram)?,
            enemy_staging: super::room_video::admit_enemy_staging(wram),
            camera_frame: connected::camera_frame(wram, wram)?,
        })
    }

    pub(crate) fn last_pages(wram: &[u8]) -> Result<Self, Outcome> {
        let saved = |offset: usize| {
            wram.get(offset..offset.wrapping_add(2))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
                .ok_or_else(|| data_failure(None, "intro saved bindings"))
        };
        Ok(Self {
            bindings: crate::replay::hud::Bindings::new(saved(0x0d8a)?, saved(0x0d88)?),
            ..Self::seed(wram)?
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Preparing<'a> {
    pub(crate) brightness: render::light::ScreenLight,
    pub(crate) frame: played::frame::State,
    pub(crate) carried: Carried,
    pub(crate) record: &'a oracle_record::FrameRecord,
}

pub(crate) fn admit(
    Preparing {
        brightness,
        frame,
        carried,
        record: admitting,
    }: Preparing<'_>,
    assets: &data::assets::Content,
) -> Result<(seed::Room, played::State), Outcome> {
    let bad = || data_failure(None, "played new game's start");
    let progress = session::progress::Progress::default();
    let ceres = actors::ceres::Stage::Calm;
    let rooms = &assets.rooms;
    let loader = game::content::loader::loader_content(
        rooms,
        game::content::loader::flashback_rooms(&assets.scenes.intro_rooms).map_err(|_| bad())?,
        import::world::id,
    )
    .map_err(|_| bad())?;
    let owner_sets = game::content::loader::owner_sets().map_err(|_| bad())?;
    let ceres_colours = game::content::loader::ceres_colours(&rooms.actors).map_err(|_| bad())?;
    let (mut state, map) = played::State::new_game(
        played::NewGameBegins {
            start: &assets.start,
            loader: played::StartContent {
                content: &loader,
                owner_sets: &owner_sets,
                ceres_colours: &ceres_colours,
                rooms,
            },
            colours: super::colours::palette(&admitting.wram)?,
            hud: unseen_hud().ok_or_else(bad)?,
            screens: carried.screens.concat().try_into().map_err(|_| bad())?,
            energy: carried.health.energy.whole,
            brightness,
        },
        frame,
        carried.quake,
        carried.enemy_staging,
    )
    .map_err(|_| bad())?;
    let inputs = carried.appearance.inputs(connected::HeldTurn {
        energy: carried.health.energy.whole,
        items: progress.inventory.items_switched_on,
        activities: types::Set::default(),
        geometry: game::production::world::MovementWorld::new(
            state.passage.room.blocks.cells.clone(),
            state.passage.room.content.clone(),
            state.passage.room.enemies.clone(),
        )
        .map_err(|_| bad())?,
        camera: crate::replay::connected::camera_input(&admitting.wram)?,
        camera_frame: carried.camera_frame,
    });
    state.play_time = carried.play_time;
    Ok((
        seed::Room {
            inputs,
            hud: super::hud::fresh(carried.bindings),
            ceres,
            map,
            seeded_inside_contents: None,
        },
        state,
    ))
}

fn unseen_hud() -> Option<hud::HudState> {
    Some(hud::HudState {
        countdown: hud::Countdown::Dormant,
        grid: hud::HudGrid::filled(hud::Tile::new(
            types::Look::default(),
            hud::ColourSet::new(0)?,
        )),
        shown: hud::Shown::default(),
        selection: hud::Selection::None,
        explored: hud::MapCellSet::default(),
        mini_map: hud::MiniMapPower::On,
    })
}
