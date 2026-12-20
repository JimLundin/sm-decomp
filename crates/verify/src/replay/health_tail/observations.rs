use player::health::{State, Warning};
use serde::Deserialize;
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
struct Health {
    energy_whole: u16,
    energy_fraction: u16,
    pending_whole: u16,
    pending_fraction: u16,
    warning: u16,
}

impl From<State> for Health {
    fn from(state: State) -> Self {
        Self {
            energy_whole: state.energy.whole.get(),
            energy_fraction: state.energy.fraction,
            pending_whole: state.pending_loss.whole.get(),
            pending_fraction: state.pending_loss.fraction,
            warning: u16::from(state.warning == Warning::On),
        }
    }
}

#[derive(Deserialize)]
struct Maintenance {
    #[serde(flatten)]
    health: Health,
    #[serde(rename = "warning_enqueued", deserialize_with = "warning_sound")]
    warning: Option<EffectOffer>,
}

fn warning_sound<'de, D: serde::Deserializer<'de>>(
    value: D,
) -> Result<Option<EffectOffer>, D::Error> {
    Ok(if bool::deserialize(value)? {
        Some(EffectOffer::usual(CueId::LowEnergyWarning))
    } else {
        None
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum GaugePublication {
    Redrawn,
    Held,
}

impl From<bool> for GaugePublication {
    fn from(redrawn: bool) -> Self {
        if redrawn { Self::Redrawn } else { Self::Held }
    }
}

#[derive(Deserialize)]
struct Drawing {
    previous_energy_after: u16,
}

#[derive(Deserialize)]
struct Status {
    shown_after: u16,
    gauge_redrawn: GaugePublication,
    gauge_words: [u16; GAUGE_WORDS],
}

#[derive(Deserialize)]
pub(crate) struct Expected {
    pub(crate) end_cut: u64,
    protection_after_impact: u8,
    protection_after_late_tick: u8,
    after_maintenance: Maintenance,
    drawing: Drawing,
    status: Status,
}

impl Expected {
    pub(crate) fn played(
        &self,
        state: &game::production::played::State,
        health: player::health::PlayedFrame,
        previous_shown: u16,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let expected = self.project()?;
        let actual = project(&Cut {
            health: &state.health.into(),
            protection: state.health.protection.get(),
            protection_drawn: health.protection_drawn.get(),
            drawn_energy: state.samus.appearance.drawn_energy.get(),
            shown_energy: state.hud.shown.energy,
            gauge_redrawn: GaugePublication::from(previous_shown != state.hud.shown.energy),
            warning: health.warning_sound,
            gauge_words: gauge_words(&state.hud)?,
        })?;
        Ok((expected, actual))
    }

    fn project(&self) -> Result<Vec<Observation>, Outcome> {
        project(&Cut {
            health: &self.after_maintenance.health,
            protection: self.protection_after_late_tick,
            protection_drawn: self.protection_after_impact,
            drawn_energy: self.drawing.previous_energy_after,
            shown_energy: self.status.shown_after,
            gauge_redrawn: self.status.gauge_redrawn,
            warning: self.after_maintenance.warning,
            gauge_words: self.status.gauge_words,
        })
    }
}

struct Cut<'a> {
    health: &'a Health,
    protection: u8,
    protection_drawn: u8,
    drawn_energy: u16,
    shown_energy: u16,
    gauge_redrawn: GaugePublication,
    warning: Option<EffectOffer>,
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
        Observation::quantity("health.warning", i64::from(health.warning)),
        Observation::quantity("appearance.drawing.energy", i64::from(cut.drawn_energy)),
        Observation::quantity("hud.gauge.shown", i64::from(cut.shown_energy)),
        Observation::quantity(
            "hud.gauge.redrawn",
            i64::from(cut.gauge_redrawn == GaugePublication::Redrawn),
        ),
    ]);
    fields.push(Observation::quantity(
        "health.warning.request",
        match cut.warning {
            None => 0,
            Some(EffectOffer {
                cue: CueId::LowEnergyWarning,
                occasion: EffectOccasion::Usual,
            }) => 1,
            Some(EffectOffer {
                cue: CueId::ContactSilence,
                occasion: EffectOccasion::Usual,
            }) => 2,
            Some(_) => return Err(data_failure(None, "unexpected Health warning offer")),
        },
    ));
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
pub(crate) struct ObservedTape {
    row: String,
    pub(super) opportunity: Vec<Expected>,
}

pub(crate) fn load(
    file: &FixtureFile,
    native: &std::path::Path,
    window: &Window<'_>,
) -> Result<Vec<Expected>, Outcome> {
    let tape: ObservedTape = file.read(native)?;
    if tape.row != window.row
        || tape
            .opportunity
            .iter()
            .map(|entry| entry.end_cut)
            .ne(window.cuts.clone())
    {
        return Err(data_failure(None, "played Health tail observation window"));
    }
    Ok(tape.opportunity)
}
