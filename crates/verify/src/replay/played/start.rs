use super::seed;
use crate::replay::{data_failure, ordinary, result::Outcome};
use game::production::{flight_admission::ArrivalCarry, played};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Carried {
    pub(crate) game: ArrivalCarry,
    pub(crate) input: ArrivalInputs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ArrivalInputs {
    pub(crate) bindings: crate::replay::hud::Bindings,
    pub(crate) appearance: ordinary::AppearanceInputs,
    pub(crate) camera_frame: played::CameraFrame,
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
            game: ArrivalCarry {
                screens: screens_before(wram)?,
                play_time: super::play_time::read(wram)?,
                language: super::seed::language(wram)?,
                health: crate::replay::health_tail::decode(wram, None)?,
                quake: super::quake::seed(wram)?,
                enemy_staging: super::room_video::admit_enemy_staging(wram),
            },
            input: ArrivalInputs {
                bindings: crate::replay::hud::bindings(wram)?,
                appearance: ordinary::AppearanceInputs::seed(wram)?,
                camera_frame: ordinary::camera_frame(wram, wram)?,
            },
        })
    }

    pub(crate) fn last_pages(wram: &[u8]) -> Result<Self, Outcome> {
        let saved = |offset: usize| {
            wram.get(offset..offset.wrapping_add(2))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
                .ok_or_else(|| data_failure(None, "intro saved bindings"))
        };
        let mut carried = Self::seed(wram)?;
        carried.input.bindings = crate::replay::hud::Bindings::new(saved(0x0d8a)?, saved(0x0d88)?);
        Ok(carried)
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
            screens: carried
                .game
                .screens
                .concat()
                .try_into()
                .map_err(|_| bad())?,
            energy: carried.game.health.energy.whole,
            brightness,
        },
        frame,
        carried.game.quake,
        carried.game.enemy_staging,
    )
    .map_err(|_| bad())?;
    let inputs = carried.input.appearance.inputs(ordinary::HeldTurn {
        energy: carried.game.health.energy.whole,
        items: progress.inventory.items_switched_on,
        activities: types::Set::default(),
        geometry: game::production::world::MovementWorld::new(
            state.passage.room.blocks.cells.clone(),
            state.passage.room.content.clone(),
            state.passage.room.enemies.clone(),
        )
        .map_err(|_| bad())?,
        camera_frame: carried.input.camera_frame,
    });
    state.play_time = carried.game.play_time;
    Ok((
        seed::Room {
            inputs,
            hud: super::hud::fresh(carried.input.bindings),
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
