use super::Fault;
use hud::{
    CancelButton, FrameInputs, HerMap, HudPictures, MiniMapInputs, MiniMapPower, Rules,
    SelectButton, Selection,
};
use types::Parts;

#[derive(Clone, Copy, Debug)]
pub struct MapFrame<'a> {
    pub hud: FrameInputs,
    pub enabled: bool,
    pub map: &'a HerMap,
    pub pictures: &'a HudPictures,
    pub rules: &'a Rules,
}

pub(super) fn play(
    state: &mut hud::HudState,
    position: types::Position,
    input: MapFrame<'_>,
) -> Result<(), Fault> {
    let controls = input.hud.controls;
    if (controls.select, controls.cancel) != (SelectButton::NotPressed, CancelButton::NotPressed)
        || state.selection != Selection::None
        || (state.mini_map == MiniMapPower::On) != input.enabled
    {
        return Err(Fault::HudMap);
    }
    let mini_map = MiniMapInputs {
        position: hud::Pair {
            x: position.x.pixel().0,
            y: position.y.pixel().0,
        },
        ..input.hud.mini_map
    };
    let outputs = state
        .frame_of_play(
            hud::HudContent {
                look: hud::HudLook {
                    rules: input.rules,
                    pictures: input.pictures,
                },
                map: input.map,
            },
            &FrameInputs {
                mini_map,
                ..input.hud
            },
        )
        .map_err(|_| Fault::HudMap)?;
    if !outputs.events.is_empty() {
        return Err(Fault::HudMap);
    }
    Ok(())
}
