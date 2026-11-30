use crate::countdown::{CountdownAnswer, CountdownPicture, UnsupportedFrame};
use crate::events::HudEvent;
use crate::inputs::{FrameInputs, NewArea, OutOfPlayInputs};
use crate::pictures::HudPictures;
use crate::rules::Rules;
use crate::state::{HudState, Selection};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameOutputs {
    pub selection_after_controls: Selection,
    pub events: Vec<HudEvent>,
    pub countdown: CountdownAnswer,
}

impl HudState {
    pub fn frame_of_play(
        &mut self,
        rules: &Rules,
        pictures: &HudPictures,
        inputs: &FrameInputs<'_>,
    ) -> Result<FrameOutputs, UnsupportedFrame> {
        let countdown = self.countdown.play(inputs.countdown, inputs.moved_by)?;
        let switched = self.selection.respond_to_controls(
            inputs.controls,
            inputs.moved_by,
            inputs.stock_at_start,
        );
        let selection_after_controls = self.selection;
        self.mini_map_turn(rules, pictures, inputs);
        self.selection.apply_drop(inputs.dropped_before_status_bar);
        let click = self.draw_status_bar(rules, pictures, inputs);
        self.selection.apply_drop(inputs.dropped_after_status_bar);
        Ok(FrameOutputs {
            selection_after_controls,
            events: switched.into_iter().chain(click).collect(),
            countdown,
        })
    }

    pub const fn out_of_play(&mut self, inputs: &OutOfPlayInputs<'_>) -> CountdownPicture {
        self.mini_map_turned_on(inputs.mini_map_turned_on);
        if let NewArea::Entered(explored) = inputs.new_area {
            self.explored = *explored;
        }
        self.selection.apply_drop(inputs.dropped);
        self.countdown.passage_picture(inputs.doors_draw)
    }
}
