use types::item_controls::{ItemControlOutcome, ItemControls};

use crate::countdown::{CountdownAnswer, CountdownPicture, UnsupportedFrame};
use crate::events::HudEvent;
use crate::inputs::{FrameInputs, NewArea, PassageInputs};
use crate::map::SamusMap;
use crate::pictures::HudPictures;
use crate::rules::Rules;
use crate::selection::{ItemControlInputs, ItemControlTurn};
use crate::state::{HudState, Selection};

#[derive(Clone, Copy)]
pub struct HudLook<'a> {
    pub rules: &'a Rules,
    pub pictures: &'a HudPictures,
}

#[derive(Clone, Copy)]
pub struct HudContent<'a> {
    pub look: HudLook<'a>,
    pub map: &'a SamusMap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameOutputs {
    pub selection_after_controls: Selection,
    pub item_control_outcome: ItemControlOutcome,
    pub events: Vec<HudEvent>,
    pub countdown: CountdownAnswer,
}

impl HudState {
    pub fn frame_of_play(
        &mut self,
        content: HudContent<'_>,
        inputs: &FrameInputs,
    ) -> Result<FrameOutputs, UnsupportedFrame> {
        let controlled = self.selection.run_item_controls(
            ItemControls::Ran,
            ItemControlInputs {
                controls: inputs.controls,
                moved_by: inputs.moved_by,
                stock: inputs.stock_at_start,
            },
        );
        self.finish_frame_of_play(content, inputs, controlled)
    }

    /// Finish the HUD visit with the item-control result carried through weapons.
    pub fn finish_frame_of_play(
        &mut self,
        content: HudContent<'_>,
        inputs: &FrameInputs,
        controlled: ItemControlTurn,
    ) -> Result<FrameOutputs, UnsupportedFrame> {
        let countdown = self.countdown.play(inputs.countdown, inputs.moved_by)?;
        self.selection = controlled.selection;
        self.mini_map_turn(content, inputs);
        self.selection = self.selection.dropped(inputs.dropped_before_bar);
        let click = self.draw_status_bar(content.look.rules, content.look.pictures, inputs);
        self.selection = self.selection.dropped(inputs.dropped_after_bar);
        Ok(FrameOutputs {
            selection_after_controls: controlled.selection,
            item_control_outcome: controlled.outcome,
            events: controlled.switched.into_iter().chain(click).collect(),
            countdown,
        })
    }

    pub const fn out_of_play(&mut self, inputs: &PassageInputs) -> CountdownPicture {
        self.apply_map_wake(inputs.mini_map_wake);
        if let NewArea::Entered(explored) = &inputs.new_area {
            self.explored = **explored;
        }
        self.selection = self.selection.dropped(inputs.dropped);
        self.countdown.passage_picture(inputs.doors_draw)
    }
}
