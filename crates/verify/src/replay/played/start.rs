use super::seed;
use crate::replay::{connected, data_failure, result::Outcome};
use data::assets::start::NewGame;
use game::production::played::{self, room_video::EnemyStaging};
use game::production::room_loading::{self, Rooms};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Carried {
    pub(super) screens: [[types::ScreenKind; 25]; 2],
    pub(super) play_time: types::PlayTime,
    pub(super) language: types::options::Language,
    pub(super) health: samus_health::State,
    pub(super) bindings: crate::replay::hud::Bindings,
    pub(super) appearance: connected::AppearanceInputs,
    pub(super) quake: world_quake::State,
    pub(super) enemy_staging: Option<EnemyStaging>,
    pub(super) camera_frame: game::production::connected::inputs::CameraFrame,
}

pub(super) fn screens_before(wram: &[u8]) -> Result<[[types::ScreenKind; 25]; 2], Outcome> {
    let bad = || data_failure(None, "played screens before the start");
    let kinds = super::seed::screen_kinds(wram)?;
    let (first, rest) = kinds.split_at_checked(25).ok_or_else(bad)?;
    Ok([
        first.try_into().map_err(|_| bad())?,
        rest.try_into().map_err(|_| bad())?,
    ])
}

impl Carried {
    pub(super) fn seed(wram: &[u8]) -> Result<Self, Outcome> {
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

    pub(super) fn last_pages(wram: &[u8]) -> Result<Self, Outcome> {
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

pub(super) fn admit(
    carried: Carried,
    admitting: &oracle_record::FrameRecord,
    start: &NewGame,
    rooms: &Rooms,
    brightness: types::brightness::Brightness,
    frame: played::frame::State,
) -> Result<(seed::Room, played::State), Outcome> {
    let bad = || data_failure(None, "played new game's start");
    let progress = run_progress::Progress::default();
    let ceres = boss_ceres_ridley::Stage::Calm;
    let room = import::Places::room(start.room).ok_or_else(bad)?;
    let (mut state, map) = played::State::new_game(
        played::NewGameBegins {
            start,
            room,
            rooms,
            run: room_loading::Run {
                progress: &progress,
                ceres,
            },
            colours: super::colours::palette(&admitting.wram)?,
            hud: unseen_hud().ok_or_else(bad)?,
            screens: carried.screens.concat().try_into().map_err(|_| bad())?,
        },
        carried.health.energy.whole,
        brightness,
        frame,
        carried.quake,
        carried.enemy_staging,
    )
    .map_err(|_| bad())?;
    let inputs = carried.appearance.inputs(
        carried.health.energy.whole,
        progress.inventory.items_switched_on,
        types::Set::default(),
        state.passage.room.geometry.clone(),
        state.passage.room.camera.clone(),
        carried.camera_frame,
    );
    state.play_time = carried.play_time;
    Ok((
        seed::Room {
            inputs,
            hud: super::hud::fresh(carried.bindings, &progress)?,
            ceres,
            map,
        },
        state,
    ))
}

fn unseen_hud() -> Option<interface_hud::HudState> {
    Some(interface_hud::HudState {
        countdown: interface_hud::Countdown::Dormant,
        grid: interface_hud::HudGrid::filled(interface_hud::Tile::new(
            types::Look::default(),
            interface_hud::ColourSet::new(0)?,
        )),
        shown: interface_hud::Shown::default(),
        selection: interface_hud::Selection::None,
        explored: interface_hud::MapCellSet::default(),
        mini_map: interface_hud::MiniMapPower::On,
    })
}
