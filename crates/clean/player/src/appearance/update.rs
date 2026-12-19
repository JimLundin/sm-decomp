use enum_map::Enum;
use render::RowColours;
use types::Set;
use types::item_controls::ItemControlOutcome;

use crate::appearance::colours::{
    DryColourOutcome, HurtCount, PaletteObservations, PaletteOpportunity, PulseObservations,
    Reading, ordinary_dry_colours,
};
use crate::appearance::hurt::{Pulse, PulseOutcome, Pulsed, drawn, pulse, pushed};
use crate::appearance::inputs::{AppearanceContent, Inputs, MissingClip, MoveEvent, clip_of};
use crate::appearance::moves::{
    fast_fall, recoil_restart, rising_hold, standing_restart, wall_jump_ready,
};
use crate::appearance::play::ClipPlay;
use crate::appearance::rules::AppearanceRules;
use crate::appearance::run::{dash_began, dash_lost};
use crate::appearance::sounds::{
    GraphicalContact, Sound, SoundOffer, at_the_door, foot_contact, spin_end, spin_start,
};
use crate::appearance::starting::start;
use crate::appearance::state::{Animation, AppearanceState};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Enum)]
pub enum FramePart {
    Initialization,
    Preparation,
    Movement,
    PassageEntry,
    Drawing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppearanceFrame {
    pub inputs: Inputs,
    pub parts: Set<FramePart>,
    pub item_controls: ItemControlOutcome,
    pub palette: PaletteOpportunity,
}

const PLAYED: [FramePart; 3] = [
    FramePart::Preparation,
    FramePart::Movement,
    FramePart::Drawing,
];

impl AppearanceFrame {
    #[must_use]
    pub fn of_play(inputs: Inputs, hurt: Option<PulseObservations>) -> Self {
        let mut parts = Set::default();
        for part in PLAYED {
            parts[part] = true;
        }
        Self {
            inputs,
            parts,
            item_controls: ItemControlOutcome::Skipped,
            palette: played_palette(hurt),
        }
    }
}

const fn played_palette(hurt: Option<PulseObservations>) -> PaletteOpportunity {
    let Some(pulse) = hurt else {
        return PaletteOpportunity::Absent;
    };
    PaletteOpportunity::Observed(PaletteObservations {
        completed_suit: Reading::Unreadable,
        pulse,
        room_colours: Reading::Unreadable,
        levels: Reading::Unreadable,
        effects: Reading::Unreadable,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameOutputs {
    pub contact: Option<GraphicalContact>,
    pub dry_colours: Option<DryColourOutcome>,
    pub her_colours: Option<RowColours>,
    pub hurt_colours: Option<PulseOutcome>,
    pub sounds: Vec<SoundOffer>,
}

pub fn update(
    state: AppearanceState,
    frame: &AppearanceFrame,
    content: &impl AppearanceContent,
    rules: &AppearanceRules,
) -> Result<(AppearanceState, FrameOutputs), MissingClip> {
    let (inputs, parts) = (&frame.inputs, &frame.parts);
    let state = if parts[FramePart::Initialization] {
        AppearanceState::initialized(inputs.energy)
    } else {
        state
    }
    .after_item_controls(frame.item_controls);
    let cannon = state.cannon;
    let kept_action = if parts[FramePart::Preparation] {
        inputs.figure.pose.action
    } else {
        state.kept_action
    };
    let mut sounds = Vec::new();
    let (animation, contact, hurt_count) = if parts[FramePart::Movement] {
        let moved = move_her(state.animation, inputs, content, rules)?;
        sounds.extend(moved.sounds.into_iter().flatten());
        (
            moved.animation,
            moved.contact,
            pushed(state.hurt_count, inputs),
        )
    } else {
        (state.animation, None, state.hurt_count)
    };
    let (colours, dry_colours) =
        ordinary_dry_colours(state.colours, frame.palette, inputs, hurt_count);
    let ((hurt_count, her_colours, hurt_sound), hurt_colours) =
        palette_pulse(hurt_count, frame.palette, inputs, content);
    sounds.extend(hurt_sound);
    if parts[FramePart::PassageEntry] {
        sounds.extend(at_the_door(inputs));
    }
    let (hurt_count, drawn_energy) = if parts[FramePart::Drawing] {
        sounds.extend(spin_end(kept_action, inputs));
        drawn(hurt_count, state.drawn_energy, inputs.energy)
    } else {
        (hurt_count, state.drawn_energy)
    };
    let after = AppearanceState {
        animation,
        kept_action,
        cannon,
        colours,
        hurt_count,
        drawn_energy,
        ..state
    };
    let outputs = FrameOutputs {
        contact,
        dry_colours,
        her_colours,
        hurt_colours,
        sounds: sounds.into_iter().map(Sound::offer).collect(),
    };
    Ok((after, outputs))
}

fn palette_pulse(
    count: HurtCount,
    opportunity: PaletteOpportunity,
    inputs: &Inputs,
    content: &impl AppearanceContent,
) -> (Pulse, Option<PulseOutcome>) {
    let held = (count, None, None);
    let PaletteOpportunity::Observed(observed) = opportunity else {
        return (held, None);
    };
    match pulse(count, observed.pulse, inputs, content.pulse_colours()) {
        Ok(pulsed) => (pulsed, Some(Ok(Pulsed))),
        Err(unrecognized) => (held, Some(Err(unrecognized))),
    }
}

struct MovedAppearance {
    animation: Animation,
    contact: Option<GraphicalContact>,
    sounds: [Option<Sound>; 3],
}

fn move_her(
    at_start: Animation,
    inputs: &Inputs,
    content: &impl AppearanceContent,
    rules: &AppearanceRules,
) -> Result<MovedAppearance, MissingClip> {
    let clip_at_start = clip_of(content, inputs.figure)?;
    let clip_after = clip_of(content, inputs.figure_after)?;
    let (contact, footstep) = foot_contact(at_start, inputs, clip_at_start);
    let (from, clip, at_start) = if inputs.moves[MoveEvent::ForcedRecoil] {
        let restarted = at_start.with_playhead(recoil_restart(inputs, clip_after));
        (inputs.figure_after, clip_after, restarted)
    } else {
        (inputs.figure, clip_at_start, at_start)
    };
    let playing = ClipPlay {
        inputs,
        clip,
        paces: content.paces(),
        rules,
    };
    let (played, sound) = play_her_clip(at_start, &playing);
    let spin = spin_start(inputs);
    let started = played.with_playhead(start(played.playhead, from, inputs, clip_after));
    Ok(MovedAppearance {
        animation: dash_lost(started, inputs),
        contact,
        sounds: [footstep, sound, spin],
    })
}

fn play_her_clip(animation: Animation, playing: &ClipPlay<'_>) -> (Animation, Option<Sound>) {
    let (inputs, clip, rules) = (playing.inputs, playing.clip, playing.rules);
    let begun = dash_began(animation, inputs, rules);
    let playhead = standing_restart(begun.playhead, inputs, rules);
    let playhead = wall_jump_ready(playhead, inputs, clip);
    let playhead = fast_fall(playhead, inputs, clip, rules);
    let playhead = rising_hold(playhead, inputs, clip, rules);
    playing.play(begun.with_playhead(playhead))
}
