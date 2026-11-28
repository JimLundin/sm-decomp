//! First-room admission from imported new-game content. Timings and controls are held
//! from the original run seed, and the arrival and frame clock come from the active scene.

use super::seed;
use crate::replay::{connected, data_failure, result::Outcome};
use game::production::played::{self, room_video::EnemyStaging};

/// The actor, controls, room effects and held appearance inputs that precede room loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Carried {
    pub(super) play_time: types::PlayTime,
    pub(super) language: types::options::Language,
    pub(super) health: samus_health::State,
    pub(super) bindings: crate::replay::hud::Bindings,
    pub(super) appearance: connected::AppearanceInputs,
    pub(super) quake: world_quake::State,
    pub(super) enemy_staging: Option<EnemyStaging>,
}

impl Carried {
    pub(super) fn seed(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            play_time: super::play_time::read(wram)?,
            language: super::seed::language(wram)?,
            health: crate::replay::health_tail::decode(wram, None)?,
            bindings: crate::replay::hud::bindings(wram)?,
            appearance: connected::AppearanceInputs::seed(wram)?,
            quake: super::quake::seed(wram)?,
            enemy_staging: EnemyStaging::admit(wram),
        })
    }

    /// The intro still has its borrowed controls. Its end restores the saved bindings.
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

/// The new game's first room from `content`'s start, with the carried scene and clock.
pub(super) fn admit(
    carried: Carried,
    content: &played::Content,
    arrival: played::arrival::State,
    frame: played::frame::State,
) -> Result<(seed::Room, played::State), Outcome> {
    let mut state = played::State::new_game(
        content,
        carried.health,
        arrival,
        frame,
        carried.quake,
        carried.enemy_staging,
    )
    .map_err(|_| data_failure(None, "played new game's start"))?;
    state.play_time = carried.play_time;
    let room = &state.passage.room;
    let inputs = carried.appearance.inputs(
        carried.health.energy.whole.get(),
        state.progress.inventory.items_switched_on,
        types::Set::default(),
        room.geometry.clone(),
        room.camera.clone(),
    );
    Ok((
        seed::Room {
            inputs,
            hud: super::hud::fresh(carried.bindings, &state.progress)?,
            ceres: boss_ceres_ridley::Stage::Calm,
            map: (state.passage.map_room, room.area),
        },
        state,
    ))
}
