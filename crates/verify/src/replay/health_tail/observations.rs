use game::production::{Production, health_tail::Output};
use player::health::{State, Warning, WarningSound};
use serde::Deserialize;

use super::owner;
use crate::replay::{
    compare::Observation, data_failure, hud::tilemap, readers::ExpectedCut, result::Outcome,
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
    warning: WarningSound,
}

fn warning_sound<'de, D: serde::Deserializer<'de>>(value: D) -> Result<WarningSound, D::Error> {
    Ok(if bool::deserialize(value)? {
        WarningSound::Start
    } else {
        WarningSound::None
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
struct AcceptedHit {
    #[serde(flatten)]
    _fields: serde::de::IgnoredAny,
}

#[derive(Deserialize)]
pub(crate) struct Expected {
    pub(crate) end_cut: u64,
    protection_after_impact: u8,
    protection_after_late_tick: u8,
    accepted_hit: Option<AcceptedHit>,
    after_maintenance: Maintenance,
    drawing: Drawing,
    status: Status,
}

impl Expected {
    pub(crate) const fn observed_impact(&self) -> bool {
        self.accepted_hit.is_some()
    }

    pub(crate) fn played(
        &self,
        state: &game::production::played::State,
        health: player::health::PlayedFrame,
        previous_shown: u16,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let expected = self.project().fields;
        let actual = project(&Cut {
            health: &state.health.into(),
            protection: state.health.protection.get(),
            protection_drawn: health.protection_drawn.get(),
            drawn_energy: state.samus.appearance.drawn_energy.get(),
            shown_energy: state.hud.shown.energy,
            gauge_redrawn: GaugePublication::from(previous_shown != state.hud.shown.energy),
            warning: health.warning_sound,
            gauge_words: gauge_words(&state.hud)?,
        })
        .fields;
        let added = |field: &Observation| {
            !field.field.starts_with("health.")
                || matches!(
                    field.field.as_str(),
                    "health.protection_drawn" | "health.warning.request"
                )
        };
        Ok((
            expected.into_iter().filter(added).collect(),
            actual.into_iter().filter(added).collect(),
        ))
    }

    pub(crate) fn read(tape: &[Self], cut: u64) -> Result<ExpectedCut, Outcome> {
        let entry = tape
            .iter()
            .find(|entry| entry.end_cut == cut)
            .ok_or_else(|| data_failure(Some(cut), "Health tail comparison cut"))?;
        Ok(entry.project())
    }

    fn project(&self) -> ExpectedCut {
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
    warning: WarningSound,
    gauge_words: [u16; GAUGE_WORDS],
}

fn project(cut: &Cut<'_>) -> ExpectedCut {
    let health = cut.health;
    let semantics = Vec::from([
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
    let semantic_count = semantics.len();
    let mut fields = semantics.clone();
    fields.push(Observation::quantity(
        "health.warning.request",
        match cut.warning {
            WarningSound::None => 0,
            WarningSound::Start => 1,
            WarningSound::Stop => 2,
        },
    ));
    fields.push(Observation::quantity(
        "health.protection_drawn",
        i64::from(cut.protection_drawn),
    ));
    fields.extend(cut.gauge_words.iter().enumerate().map(|(index, word)| {
        Observation::quantity(format!("hud.gauge.word.{index}"), i64::from(*word))
    }));
    ExpectedCut {
        output_count: fields.len().saturating_sub(semantic_count),
        semantic_count,
        semantics,
        fields,
        replies: 0,
    }
}

pub(crate) fn actual(production: &Production, output: Output) -> Result<Vec<Observation>, Outcome> {
    let owner = owner(production)?;
    let health = owner.health();
    let hud = owner.hud();
    Ok(project(&Cut {
        health: &health.into(),
        protection: health.protection.get(),
        protection_drawn: output.protection_drawn.get(),
        drawn_energy: owner.drawn_energy(),
        shown_energy: hud.shown.energy,
        gauge_redrawn: GaugePublication::from(output.gauge_redrawn),
        warning: output.warning_sound,
        gauge_words: gauge_words(hud)?,
    })
    .fields)
}

pub(crate) fn initial(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let protection_drawn = owner(production)?.health().protection;
    actual(
        production,
        Output {
            warning_sound: WarningSound::None,
            protection_drawn,
            gauge_redrawn: false,
        },
    )
}

pub(crate) fn gauge_words(hud: &hud::HudState) -> Result<[u16; GAUGE_WORDS], Outcome> {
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
