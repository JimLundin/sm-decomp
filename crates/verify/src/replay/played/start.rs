use super::seed;
use crate::replay::{data_failure, ordinary, result::Outcome};
use game::production::{flight_admission::ArrivalCarry, played};

pub(super) const ARRIVAL_PALETTES: &str = "Arrival entry: current and target palettes";
pub(super) const ARRIVAL_SCREENS: &str = "retained camera screens for the first room from the seed";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ArrivalInputs {
    pub(crate) bindings: crate::replay::hud::Bindings,
    pub(crate) appearance: ordinary::AppearanceInputs,
}

pub(crate) fn screens_before(
    wram: &[u8],
) -> Result<[types::ScreenKind; tilemap::SCREEN_COUNT], Outcome> {
    super::seed::screen_kinds(wram)?
        .try_into()
        .map_err(|_| data_failure(None, "played screens before the start"))
}

pub(crate) fn arrival(wram: &[u8]) -> Result<ArrivalCarry, Outcome> {
    Ok(ArrivalCarry {
        screens: screens_before(wram)?,
        play_time: super::play_time::read(wram)?,
        language: super::seed::language(wram)?,
        health: crate::replay::health_tail::decode(wram, None)?,
        quake: super::quake::seed(wram)?,
        enemy_staging: super::room_video::admit_enemy_staging(wram),
    })
}

impl ArrivalInputs {
    pub(crate) fn seed(wram: &[u8]) -> Result<Self, Outcome> {
        Ok(Self {
            bindings: crate::replay::hud::bindings(wram)?,
            appearance: ordinary::AppearanceInputs::seed(wram)?,
        })
    }

    pub(crate) fn last_pages(wram: &[u8]) -> Result<Self, Outcome> {
        let saved = |offset: usize| {
            wram.get(offset..offset.wrapping_add(2))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
                .ok_or_else(|| data_failure(None, "intro saved bindings"))
        };
        let mut input = Self::seed(wram)?;
        input.bindings = crate::replay::hud::Bindings::new(saved(0x0d8a)?, saved(0x0d88)?);
        Ok(input)
    }
}

pub(super) enum Arrival {
    Seed(ArrivalCarry, render::light::ScreenLight),
    Flight {
        production: game::production::Production,
        input: ArrivalInputs,
        witness: Option<Box<super::power_on::CartridgeWitness>>,
    },
}

impl Arrival {
    pub(super) fn language(&self) -> Result<types::options::Language, Outcome> {
        match self {
            Self::Seed(carry, _) => Ok(carry.language),
            Self::Flight { production, .. } => production
                .flight()
                .map(|state| state.arrival.language)
                .ok_or_else(|| data_failure(None, "expected a flight at arrival")),
        }
    }

    pub(super) fn admit(
        self,
        seed: &[u8],
        rooms: &game::production::RoomAdmission,
    ) -> Result<
        (
            game::production::Production,
            seed::Room,
            Option<super::power_on::CartridgeWitness>,
        ),
        Outcome,
    > {
        let bad = |fault| data_failure(None, &crate::replay::failure_text(&fault));
        let colours = super::colours::palette(seed)?;
        let (production, input, witness) = match self {
            Self::Seed(carry, brightness) => {
                let production = rooms
                    .seed_arrival((carry, brightness), colours, super::frame::seed(seed)?)
                    .map_err(bad)?;
                (production, ArrivalInputs::seed(seed)?, None)
            }
            Self::Flight {
                mut production,
                input,
                witness,
            } => {
                rooms.after_flight(&mut production, colours).map_err(bad)?;
                (production, input, witness.map(|held| *held))
            }
        };
        let current = super::room(&production)?;
        let room = entered(current.state, current.progress, input)?;
        Ok((production, room, witness))
    }
}

fn entered(
    state: &played::State,
    progress: &session::progress::Progress,
    input: ArrivalInputs,
) -> Result<seed::Room, Outcome> {
    let inputs = ordinary::HeldTurn {
        energy: state.health.energy.whole,
        items: progress.inventory.items_switched_on,
        activities: types::Set::default(),
        geometry: game::production::world::MovementWorld::new(
            state.passage.room.blocks.cells.clone(),
            state.passage.room.content.clone(),
            state.passage.room.enemies.clone(),
        )
        .map_err(|_| data_failure(None, "played new game geometry"))?,
        appearance: input.appearance,
    };
    Ok(seed::Room {
        inputs,
        hud: super::hud::fresh(input.bindings),
        ceres: state.station.stage,
        map: (state.passage.map_room, state.passage.room.area),
        seeded_inside_contents: None,
    })
}
