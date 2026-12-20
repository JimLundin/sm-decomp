use enum_map::Enum;
use render::RowColours;
use sound::{EffectOffer, EffectRefusal};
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
use crate::appearance::run::{BoostSound, dash_began, dash_lost};
use crate::appearance::sounds::{
    GraphicalContact, at_the_door, foot_contact, spin_end, spin_start,
};
use crate::appearance::starting::start;
use crate::appearance::state::{Animation, Appearance};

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
    pub sounds: PlayerSoundOffers,
    pub passage_entry: Option<EffectOffer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerSoundOffers {
    pub stride: Option<EffectOffer>,
    pub clip: Option<EffectOffer>,
    pub selected_figure: Option<EffectOffer>,
    pub palette: Option<EffectOffer>,
    pub drawing: Option<EffectOffer>,
}

impl PlayerSoundOffers {
    pub const NONE: Self = Self {
        stride: None,
        clip: None,
        selected_figure: None,
        palette: None,
        drawing: None,
    };

    /// Ordinary appearance offers in the order they were made.
    pub fn offers(self) -> impl Iterator<Item = EffectOffer> {
        self.with_passage_entry(None)
    }

    fn with_passage_entry(
        self,
        passage_entry: Option<EffectOffer>,
    ) -> impl Iterator<Item = EffectOffer> {
        [
            self.stride,
            self.clip,
            self.selected_figure,
            self.palette,
            passage_entry,
            self.drawing,
        ]
        .into_iter()
        .flatten()
    }
}

impl FrameOutputs {
    pub fn offers(&self) -> impl Iterator<Item = EffectOffer> {
        self.sounds.with_passage_entry(self.passage_entry)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppearanceRefusal {
    Clip(MissingClip),
    Sound(EffectRefusal),
}

impl From<MissingClip> for AppearanceRefusal {
    fn from(clip: MissingClip) -> Self {
        Self::Clip(clip)
    }
}

pub fn update(
    state: Appearance,
    (frame, mut sound): (&AppearanceFrame, BoostSound<'_>),
    content: &impl AppearanceContent,
    rules: &AppearanceRules,
) -> Result<(Appearance, FrameOutputs), AppearanceRefusal> {
    let (inputs, parts) = (&frame.inputs, &frame.parts);
    let mut state = if parts[FramePart::Initialization] {
        Appearance::initialized(inputs.energy)
    } else {
        state
    }
    .after_item_controls(frame.item_controls);
    let cannon = state.cannon;
    if parts[FramePart::Preparation] {
        state.prepare_action(inputs.figure.pose.action);
    }
    let (animation, contact, hurt_count, mut sounds) = if parts[FramePart::Movement] {
        let moved = move_her(state.animation, (inputs, &mut sound), content, rules)?;
        (
            moved.animation,
            moved.contact,
            pushed(state.hurt_count, inputs),
            moved.sounds,
        )
    } else {
        (
            state.animation,
            None,
            state.hurt_count,
            PlayerSoundOffers::NONE,
        )
    };
    let (colours, dry_colours) =
        ordinary_dry_colours(state.colours, frame.palette, inputs, hurt_count);
    let ((hurt_count, her_colours, hurt_sound), hurt_colours) =
        palette_pulse(hurt_count, frame.palette, inputs, content);
    sounds.palette = hurt_sound;
    let passage_entry = if parts[FramePart::PassageEntry] {
        at_the_door(inputs.figure_after, inputs.shoot_held, inputs.charge)
    } else {
        None
    };
    let (hurt_count, drawn_energy) = if parts[FramePart::Drawing] {
        sounds.drawing = spin_end(state.kept_action, inputs.figure_after.pose.action);
        drawn(hurt_count, state.drawn_energy, inputs.energy)
    } else {
        (hurt_count, state.drawn_energy)
    };
    let after = Appearance {
        animation,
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
        sounds,
        passage_entry,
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
    sounds: PlayerSoundOffers,
}

fn move_her(
    at_start: Animation,
    (inputs, sound): (&Inputs, &mut BoostSound<'_>),
    content: &impl AppearanceContent,
    rules: &AppearanceRules,
) -> Result<MovedAppearance, AppearanceRefusal> {
    let clip_at_start = clip_of(content, inputs.figure)?;
    let clip_after = clip_of(content, inputs.figure_after)?;
    let (contact, footstep) = foot_contact(at_start, inputs, clip_at_start);
    if let Some(offer) = footstep {
        sound.at_offer(offer).map_err(AppearanceRefusal::Sound)?;
    }
    let (from, clip, at_start) = if inputs.moves[MoveEvent::ForcedRecoil] {
        let restarted = at_start.with_progress(recoil_restart(inputs, clip_after));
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
    let (played, sound) =
        play_her_clip(at_start, &playing, sound).map_err(AppearanceRefusal::Sound)?;
    let spin = spin_start(inputs);
    let started = played.with_progress(start(played.progress, from, inputs, clip_after));
    Ok(MovedAppearance {
        animation: dash_lost(started, inputs),
        contact,
        sounds: PlayerSoundOffers {
            stride: footstep,
            clip: sound,
            selected_figure: spin,
            ..PlayerSoundOffers::NONE
        },
    })
}

fn play_her_clip(
    animation: Animation,
    playing: &ClipPlay<'_>,
    sound: &mut BoostSound<'_>,
) -> Result<(Animation, Option<EffectOffer>), EffectRefusal> {
    let (inputs, clip, rules) = (playing.inputs, playing.clip, playing.rules);
    let begun = dash_began(animation, inputs, rules);
    let progress = standing_restart(begun.progress, inputs, rules);
    let progress = wall_jump_ready(progress, inputs, clip);
    let progress = fast_fall(progress, inputs, clip, rules);
    let progress = rising_hold(progress, inputs, clip, rules);
    playing.play(begun.with_progress(progress), sound)
}
