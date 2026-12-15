use super::{AdmissionFault, ProductionFault, Unsupported};
use hud::{
    CancelButton, FrameInputs, HudPictures, HudState, MiniMapPower, SelectButton, Selection,
};
use player::health::{Impact, ProtectionFrames, WarningSound};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub origin_identity: [u8; 32],
    pub pictures: HudPictures,
    pub map: hud::HerMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub time_stopped: bool,
    pub varia: bool,
    pub gravity: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub health: player::health::HealthRules,
    pub hud: hud::Rules,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub played: u64,
    pub context: Context,
    pub tail: Impact,
    pub hud: FrameInputs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output {
    pub warning_sound: WarningSound,
    pub protection_drawn: ProtectionFrames,
    pub gauge_redrawn: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    origin_identity: [u8; 32],
    health: player::health::State,
    hud: hud::HudState,
    drawn_energy: u16,
    played: u64,
}

impl State {
    #[must_use]
    pub const fn new(
        origin_identity: [u8; 32],
        health: player::health::State,
        hud: HudState,
        drawn_energy: u16,
    ) -> Self {
        Self {
            origin_identity,
            health,
            hud,
            drawn_energy,
            played: 0,
        }
    }

    pub(super) fn validate(&self, content: &Content) -> Result<(), AdmissionFault> {
        if self.origin_identity != content.origin_identity {
            return Err(AdmissionFault::HealthTailOrigin);
        }
        Ok(())
    }

    #[must_use]
    pub const fn hud(&self) -> &HudState {
        &self.hud
    }

    #[must_use]
    pub const fn health(&self) -> player::health::State {
        self.health
    }

    #[must_use]
    pub const fn drawn_energy(&self) -> u16 {
        self.drawn_energy
    }

    pub(super) fn advance(
        &mut self,
        content: &Content,
        rules: &Rules,
        frame: &Frame,
    ) -> Result<Output, ProductionFault> {
        let Context {
            time_stopped,
            varia,
            gravity,
        } = frame.context;
        if frame.played != self.played || time_stopped || varia || gravity {
            return Err(missing());
        }
        let health = self.health.play_frame(frame.tail, &rules.health);
        let energy = health.state.energy.whole;
        let hud = self.hud_frame(content, &rules.hud, &frame.hud, energy)?;
        let played = self.played.checked_add(1).ok_or_else(missing)?;
        let gauge_redrawn = hud.shown.energy != self.hud.shown.energy;
        self.health = health.state;
        self.hud = hud;
        self.drawn_energy = energy.get();
        self.played = played;
        Ok(Output {
            warning_sound: health.warning_sound,
            protection_drawn: health.protection_drawn,
            gauge_redrawn,
        })
    }

    fn hud_frame(
        &self,
        content: &Content,
        rules: &hud::Rules,
        input: &FrameInputs,
        energy: types::WholeEnergy,
    ) -> Result<HudState, ProductionFault> {
        let prior = &self.hud;
        if prior.selection != Selection::None
            || prior.shown.highlighted.is_some()
            || prior.mini_map != MiniMapPower::Off
            || input.controls.select != SelectButton::NotPressed
            || input.controls.cancel != CancelButton::NotPressed
        {
            return Err(missing());
        }
        let mut hud = prior.clone();
        let outputs = hud
            .frame_of_play(
                hud::HudContent {
                    look: hud::HudLook {
                        rules,
                        pictures: &content.pictures,
                    },
                    map: &content.map,
                },
                &FrameInputs { energy, ..*input },
            )
            .map_err(|_| missing())?;
        if !outputs.events.is_empty() {
            return Err(missing());
        }
        Ok(hud)
    }
}

const fn missing() -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::HealthTailFrame)
}
