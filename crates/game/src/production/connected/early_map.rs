use super::Fault;
use interface_hud::{
    CancelButton, Controls, CountdownInputs, Dropped, Facing, FrameCount, FrameInputs, HerMap,
    HudPictures, MiniMapInputs, MiniMapPower, MovedBy, Mute, Room, Rules, SelectButton, Selection,
    Status, StockAtStart,
};
use serde::{Deserialize, Serialize};
use types::Parts;

#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub map: &'a HerMap,
    pub room: Room,
    pub frame: FrameCount,
    pub controls: (SelectButton, CancelButton),
    pub moved_by: MovedBy,
    pub facing: Facing,
    pub stock_at_start: StockAtStart,
    pub status: Status,
    pub muted_by: Option<Mute>,
    pub countdown: CountdownInputs,
    pub enabled: bool,
    pub map_collected: bool,
    pub pictures: &'a HudPictures,
    pub rules: &'a Rules,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub(super) struct State {
    pub(super) hud: interface_hud::HudState,
    pub(super) position: Option<[u32; 2]>,
}

impl State {
    pub(super) fn play(
        &mut self,
        position: types::Position,
        input: Inputs<'_>,
    ) -> Result<(), Fault> {
        let state = &self.hud;
        if input.controls != (SelectButton::NotPressed, CancelButton::NotPressed)
            || state.selection != Selection::None
            || (state.mini_map == MiniMapPower::On) != input.enabled
        {
            return Err(Fault::HudMap);
        }
        let mut hud = state.clone();
        let outputs = hud
            .frame_of_play(
                input.rules,
                input.pictures,
                &FrameInputs {
                    frame: input.frame,
                    stock_at_start: input.stock_at_start,
                    moved_by: input.moved_by,
                    controls: Controls {
                        select: input.controls.0,
                        cancel: input.controls.1,
                        facing: input.facing,
                    },
                    mini_map: MiniMapInputs {
                        runs: true,
                        turned_on: false,
                        position: interface_hud::Pair {
                            x: position.x.pixel().0,
                            y: position.y.pixel().0,
                        },
                        room: input.room,
                        map: input.map,
                        map_collected: input.map_collected,
                    },
                    mother_brain_falls: false,
                    status: input.status,
                    collected: None,
                    muted_by: input.muted_by,
                    dropped_before_status_bar: Dropped::Nothing,
                    dropped_after_status_bar: Dropped::Nothing,
                    countdown: input.countdown,
                },
            )
            .map_err(|_| Fault::HudMap)?;
        if !outputs.events.is_empty() {
            return Err(Fault::HudMap);
        }
        self.hud = hud;
        self.position = Some([position.x.0, position.y.0]);
        Ok(())
    }
}
