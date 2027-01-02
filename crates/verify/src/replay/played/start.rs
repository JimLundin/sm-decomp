use super::seed;
use crate::replay::{data_failure, ordinary, result::Outcome};
use game::production::{flight_admission::ArrivalCarry, played};

pub(super) const ROOM_GOAL: &str = "the first room colour goal at the scoped start";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ArrivalInputs {
    pub(crate) bindings: crate::replay::hud::Bindings,
    pub(crate) charge: player::appearance::Charge,
}

pub(crate) fn arrival(wram: &[u8]) -> Result<ArrivalCarry, Outcome> {
    Ok(ArrivalCarry {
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
            charge: crate::replay::appearance::charge(wram)?,
        })
    }

    pub(crate) fn last_pages(wram: &[u8]) -> Result<Self, Outcome> {
        let saved = |offset: usize| {
            wram.get(offset..offset.wrapping_add(2))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
                .ok_or_else(|| data_failure(None, "intro saved bindings"))
        };
        let seed = Self::seed(wram)?;
        let bindings = crate::replay::hud::Bindings::new(saved(0x0d8a)?, saved(0x0d88)?);
        Ok(Self { bindings, ..seed })
    }
}

pub(super) enum Arrival<'seed> {
    Seed(
        &'seed oracle_record::FrameRecord,
        render::light::ScreenLight,
    ),
    Flight {
        production: Box<game::production::Production>,
        input: ArrivalInputs,
    },
}

pub(super) struct AdmittedArrival {
    pub(super) production: game::production::Production,
    pub(super) room: seed::Room,
}

impl Arrival<'_> {
    pub(super) fn language(&self) -> Result<types::options::Language, Outcome> {
        match self {
            Self::Seed(seed, _) => seed::language(&seed.wram),
            Self::Flight { production, .. } => production
                .flight()
                .map(|state| state.arrival.language)
                .ok_or_else(|| data_failure(None, "expected a flight at arrival")),
        }
    }

    pub(super) fn admit(
        self,
        rooms: &game::production::RoomAdmission,
    ) -> Result<AdmittedArrival, Outcome> {
        let Entering { production, input } = match self {
            Self::Seed(record, brightness) => Entering::seed(rooms, record, brightness)?,
            Self::Flight {
                mut production,
                input,
            } => {
                rooms
                    .after_flight(&mut production)
                    .map_err(admission_failure)?;
                Entering {
                    production: *production,
                    input,
                }
            }
        };
        let current = super::room(&production)?;
        let room = entered(current.state, current.progress, input);
        Ok(AdmittedArrival { production, room })
    }
}

struct Entering {
    production: game::production::Production,
    input: ArrivalInputs,
}

fn admission_failure(fault: impl std::fmt::Debug) -> Outcome {
    data_failure(None, &crate::replay::failure_text(&fault))
}

impl Entering {
    fn seed(
        rooms: &game::production::RoomAdmission,
        record: &oracle_record::FrameRecord,
        brightness: render::light::ScreenLight,
    ) -> Result<Self, Outcome> {
        let seed = &record.wram;
        let displayed = crate::replay::colour_effects::seed_palette(record, "arrival picture")?;
        let production = rooms
            .seed_arrival(
                game::production::ArrivalSeed {
                    arrival: arrival(seed)?,
                    light: brightness,
                    colours: super::colours::palette(seed)?,
                    displayed: &displayed,
                },
                super::frame::seed(seed)?,
            )
            .map_err(admission_failure)?;
        Ok(Self {
            production,
            input: ArrivalInputs::seed(seed)?,
        })
    }
}

fn entered(
    state: &played::State,
    progress: &session::progress::Progress,
    input: ArrivalInputs,
) -> seed::Room {
    let inputs = ordinary::HeldTurn {
        items: progress.inventory.items_switched_on,
        activities: types::Set::default(),
        charge: input.charge,
    };
    seed::Room {
        inputs,
        hud: super::hud::fresh(input.bindings),
        ceres: state.station.stage,
        map_location: state.passage.map_room,
        area: state.passage.room.area,
        seeded_inside_contents: None,
    }
}
