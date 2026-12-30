use player::health::{State, Warning};
use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOccasion, EffectOffer};

use crate::replay::{
    compare::Observation,
    data_failure,
    hud::tilemap,
    index::{FixtureFile, Window},
    result::Outcome,
};

const GAUGE_WORDS: usize = 16;
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Maintenance {
    energy_whole: u16,
    energy_fraction: u16,
    pending_whole: u16,
    pending_fraction: u16,
    warning: Warning,
    warning_sound: WarningSound,
}

impl Maintenance {
    const fn new(state: State, warning_sound: WarningSound) -> Self {
        Self {
            energy_whole: state.energy.whole.get(),
            energy_fraction: state.energy.fraction,
            pending_whole: state.pending_loss.whole.get(),
            pending_fraction: state.pending_loss.fraction,
            warning: state.warning,
            warning_sound,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum WarningSound {
    None,
    Start,
    Stop,
}

impl WarningSound {
    fn observed(offer: Option<EffectOffer>) -> Result<Self, Outcome> {
        match offer {
            None => Ok(Self::None),
            Some(EffectOffer {
                cue: CueId::LowEnergyWarning,
                occasion: EffectOccasion::Usual,
            }) => Ok(Self::Start),
            Some(EffectOffer {
                cue: CueId::ContactSilence,
                occasion: EffectOccasion::Usual,
            }) => Ok(Self::Stop),
            Some(_) => Err(data_failure(None, "unexpected Health warning offer")),
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum GaugePublication {
    Redrawn,
    Held,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Status {
    shown_after: u16,
    gauge: GaugePublication,
    gauge_words: [u16; GAUGE_WORDS],
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expected {
    pub(crate) end_cut: u64,
    protection_after_impact: u8,
    #[serde(rename = "protection_after_late_tick")]
    late_tick_protection: u8,
    after_maintenance: Maintenance,
    previous_energy_after: u16,
    status: Status,
}

impl Expected {
    pub(crate) fn played(
        &self,
        state: &game::production::played::State,
        health: player::health::PlayedFrame,
        previous_shown: u16,
    ) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
        let expected = self.project()?;
        let maintenance =
            Maintenance::new(state.health, WarningSound::observed(health.warning_sound)?);
        let actual = maintenance.project(&Cut {
            protection: state.health.protection.get(),
            protection_drawn: health.protection_drawn.get(),
            drawn_energy: state.samus.appearance.drawn_energy.get(),
            shown_energy: state.hud.shown.energy,
            gauge: if previous_shown == state.hud.shown.energy {
                GaugePublication::Held
            } else {
                GaugePublication::Redrawn
            },
            gauge_words: gauge_words(&state.hud)?,
        })?;
        Ok(crate::replay::compare::ObservationLanes { expected, actual })
    }

    fn project(&self) -> Result<Vec<Observation>, Outcome> {
        self.after_maintenance.project(&Cut {
            protection: self.late_tick_protection,
            protection_drawn: self.protection_after_impact,
            drawn_energy: self.previous_energy_after,
            shown_energy: self.status.shown_after,
            gauge: self.status.gauge,
            gauge_words: self.status.gauge_words,
        })
    }
}

struct Cut {
    protection: u8,
    protection_drawn: u8,
    drawn_energy: u16,
    shown_energy: u16,
    gauge: GaugePublication,
    gauge_words: [u16; GAUGE_WORDS],
}

impl Maintenance {
    fn project(&self, cut: &Cut) -> Result<Vec<Observation>, Outcome> {
        let fields = [
            Observation::quantity("health.protection", i64::from(cut.protection)),
            Observation::quantity("health.energy.whole", i64::from(self.energy_whole)),
            Observation::quantity("health.energy.fraction", i64::from(self.energy_fraction)),
            Observation::quantity("health.pending.whole", i64::from(self.pending_whole)),
            Observation::quantity("health.pending.fraction", i64::from(self.pending_fraction)),
            Observation::encoded("health.warning", &self.warning)?,
            Observation::quantity("appearance.drawing.energy", i64::from(cut.drawn_energy)),
            Observation::quantity("hud.gauge.shown", i64::from(cut.shown_energy)),
            Observation::encoded("hud.gauge.redrawn", &cut.gauge)?,
            Observation::encoded("health.warning.request", &self.warning_sound)?,
            Observation::quantity("health.protection_drawn", i64::from(cut.protection_drawn)),
        ];
        Ok(fields
            .into_iter()
            .chain(
                cut.gauge_words
                    .iter()
                    .enumerate()
                    .map(|(index, &word)| gauge_word(index, word)),
            )
            .collect())
    }
}

fn gauge_word(index: usize, word: u16) -> Observation {
    Observation::quantity(&format!("hud.gauge.word.{index}"), i64::from(word))
}

#[cfg(test)]
impl Expected {
    pub(super) const fn gauge_words(&self) -> [u16; GAUGE_WORDS] {
        self.status.gauge_words
    }
}

pub(super) fn gauge_words(hud: &hud::HudState) -> Result<[u16; GAUGE_WORDS], Outcome> {
    let encoded = tilemap(hud).map_err(|_| data_failure(None, "Health tail HUD tile encoding"))?;
    let words = (33_usize..40)
        .chain(1..8)
        .chain(70..72)
        .map(|cell| gauge_cell(&encoded, cell))
        .collect::<Result<Vec<u16>, Outcome>>()?;
    words
        .as_array::<GAUGE_WORDS>()
        .copied()
        .ok_or_else(|| data_failure(None, "Health tail gauge cell"))
}

fn gauge_cell(encoded: &[u8], cell: usize) -> Result<u16, Outcome> {
    encoded
        .get(cell.saturating_mul(2)..)
        .and_then(|tail| tail.first_chunk::<2>())
        .copied()
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "Health tail gauge cell"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObservedTape {
    format: String,
    row: String,
    opportunity: Vec<Expected>,
}

pub(crate) fn load(
    file: &FixtureFile,
    native: &std::path::Path,
    window: &Window,
) -> Result<Vec<Expected>, Outcome> {
    let tape: ObservedTape = file.read(native)?;
    if tape.format != "ceres-health-tail-expected-v3"
        || tape.row != window.row
        || tape
            .opportunity
            .iter()
            .map(|entry| entry.end_cut)
            .ne(window.cuts.clone())
    {
        Err(data_failure(None, "played Health tail observation window"))
    } else {
        Ok(tape.opportunity)
    }
}

#[test]
fn named_gauge_and_warning_reject_contradictory_flags() {
    let gauge = format!(
        "shown_after = 12\ngauge = \"Held\"\ngauge_words = {:?}",
        [0; GAUGE_WORDS]
    );
    assert_eq!(toml::from_str::<Status>(&gauge).err(), None, "named gauge");
    assert_ne!(
        toml::from_str::<Status>(&format!("{gauge}\ngauge_redrawn = true")).err(),
        None,
        "extra gauge flag"
    );
    let warning = r#"
        energy_whole = 12
        energy_fraction = 0
        pending_whole = 0
        pending_fraction = 0
        warning = "On"
        warning_sound = "Start"
    "#;
    assert_eq!(
        toml::from_str::<Maintenance>(warning).err(),
        None,
        "named warning"
    );
    assert_ne!(
        toml::from_str::<Maintenance>(&format!("{warning}\nwarning_enqueued = false")).err(),
        None,
        "extra warning flag"
    );
}
