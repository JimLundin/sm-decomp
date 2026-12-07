use super::{AdmissionFault, ProductionFault, Unsupported};
use interface_hud::{
    Ammunition, CancelButton, Controls, CountdownInputs, Dropped, Energy, FrameCount, FrameInputs,
    HudPictures, HudState, MiniMapInputs, MiniMapPower, MovedBy, Mute, Reserve, Room, SelectButton,
    SelectableItem, Selection, Status, StockAtStart,
};
use player::health::{Impact, ProtectionFrames, WarningSound};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub origin_identity: [u8; 32],
    pub pictures: HudPictures,
    pub map: interface_hud::HerMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub time_stopped: bool,
    pub varia: bool,
    pub gravity: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub health: player::health::Rules,
    pub hud: interface_hud::Rules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapInput {
    pub runs: bool,
    pub turned_on: bool,
    pub position: types::Pair<u16>,
    pub room: Room,
    pub map_collected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    pub frame: FrameCount,
    pub stock_at_start: StockAtStart,
    pub moved_by: MovedBy,
    pub controls: Controls,
    pub map: MapInput,
    pub capacity: u16,
    pub reserve: Reserve,
    pub ammunition: Ammunition,
    pub mother_brain_falls: bool,
    pub collected: Option<SelectableItem>,
    pub muted_by: Option<Mute>,
    pub dropped_before_status_bar: Dropped,
    pub dropped_after_status_bar: Dropped,
    pub countdown: CountdownInputs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub played: u64,
    pub context: Context,
    pub tail: Impact,
    pub hud: HudFrame,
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
    hud: interface_hud::HudState,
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
        let energy = health.state.energy.whole.get();
        let hud = self.hud_frame(content, &rules.hud, &frame.hud, energy)?;
        let played = self.played.checked_add(1).ok_or_else(missing)?;
        let gauge_redrawn = hud.shown.energy != self.hud.shown.energy;
        self.health = health.state;
        self.hud = hud;
        self.drawn_energy = energy;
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
        rules: &interface_hud::Rules,
        input: &HudFrame,
        energy: u16,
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
                rules,
                &content.pictures,
                &FrameInputs {
                    frame: input.frame,
                    stock_at_start: input.stock_at_start,
                    moved_by: input.moved_by,
                    controls: input.controls,
                    mini_map: MiniMapInputs {
                        runs: input.map.runs,
                        turned_on: input.map.turned_on,
                        position: input.map.position,
                        room: input.map.room,
                        map: &content.map,
                        map_collected: input.map.map_collected,
                    },
                    mother_brain_falls: input.mother_brain_falls,
                    status: Status {
                        energy: Energy {
                            now: energy,
                            capacity: input.capacity,
                        },
                        reserve: input.reserve,
                        ammunition: input.ammunition,
                    },
                    collected: input.collected,
                    muted_by: input.muted_by,
                    dropped_before_status_bar: input.dropped_before_status_bar,
                    dropped_after_status_bar: input.dropped_after_status_bar,
                    countdown: input.countdown,
                },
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
