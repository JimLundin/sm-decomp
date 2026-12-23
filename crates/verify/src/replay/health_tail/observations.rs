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
#[derive(Deserialize)]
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

impl TryFrom<Option<EffectOffer>> for WarningSound {
    type Error = Outcome;

    fn try_from(offer: Option<EffectOffer>) -> Result<Self, Outcome> {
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Status {
    shown_after: u16,
    gauge: GaugePublication,
    gauge_words: [u16; GAUGE_WORDS],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expected {
    pub(crate) end_cut: u64,
    protection_after_impact: u8,
    protection_after_late_tick: u8,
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
        let actual = project(&Cut {
            health: &Maintenance::new(state.health, WarningSound::try_from(health.warning_sound)?),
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
        project(&Cut {
            health: &self.after_maintenance,
            protection: self.protection_after_late_tick,
            protection_drawn: self.protection_after_impact,
            drawn_energy: self.previous_energy_after,
            shown_energy: self.status.shown_after,
            gauge: self.status.gauge,
            gauge_words: self.status.gauge_words,
        })
    }
}

struct Cut<'a> {
    health: &'a Maintenance,
    protection: u8,
    protection_drawn: u8,
    drawn_energy: u16,
    shown_energy: u16,
    gauge: GaugePublication,
    gauge_words: [u16; GAUGE_WORDS],
}

fn project(cut: &Cut<'_>) -> Result<Vec<Observation>, Outcome> {
    let health = cut.health;
    let mut fields = Vec::from([
        Observation::quantity("health.protection", i64::from(cut.protection)),
        Observation::quantity("health.energy.whole", i64::from(health.energy_whole)),
        Observation::quantity("health.energy.fraction", i64::from(health.energy_fraction)),
        Observation::quantity("health.pending.whole", i64::from(health.pending_whole)),
        Observation::quantity(
            "health.pending.fraction",
            i64::from(health.pending_fraction),
        ),
        Observation::encoded("health.warning", &health.warning)?,
        Observation::quantity("appearance.drawing.energy", i64::from(cut.drawn_energy)),
        Observation::quantity("hud.gauge.shown", i64::from(cut.shown_energy)),
        Observation::encoded("hud.gauge.redrawn", &cut.gauge)?,
    ]);
    fields.push(Observation::encoded(
        "health.warning.request",
        &health.warning_sound,
    )?);
    fields.push(Observation::quantity(
        "health.protection_drawn",
        i64::from(cut.protection_drawn),
    ));
    fields.extend(cut.gauge_words.iter().enumerate().map(|(index, word)| {
        Observation::quantity(format!("hud.gauge.word.{index}"), i64::from(*word))
    }));
    Ok(fields)
}

#[cfg(test)]
impl Expected {
    pub(super) const fn gauge_words(&self) -> [u16; GAUGE_WORDS] {
        self.status.gauge_words
    }
}

pub(super) fn gauge_words(hud: &hud::HudState) -> Result<[u16; GAUGE_WORDS], Outcome> {
    let encoded = tilemap(hud).map_err(|_| data_failure(None, "Health tail HUD tile encoding"))?;
    let mut gauge = [0; GAUGE_WORDS];
    for (slot, cell) in gauge
        .iter_mut()
        .zip((33_usize..40).chain(1..8).chain(70..72))
    {
        *slot = encoded
            .get(cell.saturating_mul(2)..)
            .and_then(<[u8]>::first_chunk::<2>)
            .copied()
            .map(u16::from_le_bytes)
            .ok_or_else(|| data_failure(None, "Health tail gauge cell"))?;
    }
    Ok(gauge)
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
    window: &Window<'_>,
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
    assert!(toml::from_str::<Status>(&gauge).is_ok());
    assert!(toml::from_str::<Status>(&format!("{gauge}\ngauge_redrawn = true")).is_err());
    let warning = r#"
        energy_whole = 12
        energy_fraction = 0
        pending_whole = 0
        pending_fraction = 0
        warning = "On"
        warning_sound = "Start"
    "#;
    assert!(toml::from_str::<Maintenance>(warning).is_ok());
    assert!(
        toml::from_str::<Maintenance>(&format!("{warning}\nwarning_enqueued = false")).is_err()
    );
}
