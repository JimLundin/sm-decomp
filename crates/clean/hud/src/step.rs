use types::item_controls::{ItemControlOutcome, ItemControls};

use crate::countdown::{CountdownAnswer, CountdownPicture, UnsupportedFrame};
use crate::events::HudEvent;
use crate::inputs::{FrameInputs, LaterInputs, NewArea, PassageInputs};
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
        self.begin_play_frame(
            ItemControls::Ran,
            ItemControlInputs {
                controls: inputs.controls,
                moved_by: inputs.moved_by,
                stock: inputs.stock_at_start,
            },
        )
        .finish(content, inputs.into())
    }

    pub fn begin_play_frame(
        &mut self,
        decision: ItemControls,
        start: ItemControlInputs,
    ) -> PlayFrame<'_> {
        let controlled = self.selection.run_item_controls(decision, start);
        PlayFrame {
            hud: self,
            start,
            controlled,
        }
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

#[must_use]
pub struct PlayFrame<'a> {
    hud: &'a mut HudState,
    start: ItemControlInputs,
    controlled: ItemControlTurn,
}
impl PlayFrame<'_> {
    #[must_use]
    pub const fn selection(&self) -> Selection {
        self.controlled.selection
    }
    pub fn finish(
        self,
        content: HudContent<'_>,
        later: LaterInputs,
    ) -> Result<FrameOutputs, UnsupportedFrame> {
        let Self {
            hud,
            start,
            controlled,
        } = self;
        let inputs = FrameInputs {
            controls: start.controls,
            moved_by: start.moved_by,
            stock_at_start: start.stock,
            frame: later.frame,
            mini_map: later.mini_map,
            mother_brain_falls: later.mother_brain_falls,
            energy: later.energy,
            supplies: later.supplies,
            collected: later.collected,
            click_context: later.click_context,
            dropped_before_bar: later.dropped_before_bar,
            dropped_after_bar: later.dropped_after_bar,
            countdown: later.countdown,
        };
        hud.complete(content, &inputs, controlled)
    }
}

impl HudState {
    fn complete(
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
}
