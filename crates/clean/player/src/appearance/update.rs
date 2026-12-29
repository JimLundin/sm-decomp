use core::array;
use core::iter::Flatten;

use enum_map::Enum;
use render::RowColours;
use sound::{EffectOffer, EffectRefusal};
use types::Set;
use types::item_controls::ItemControlOutcome;

use crate::appearance::clip::Clip;
use crate::appearance::colours::{
    ColourSequences, DryColourReset, HurtCount, PaletteObservations, PaletteOpportunity,
    PulseObservations, Reading, Unrecognized, ordinary_dry_colours,
};
use crate::appearance::hurt::{AppearanceDraw, Pulse, Pulsed, drawn, pulse, pushed};
use crate::appearance::inputs::{
    AppearanceContent, Figure, Inputs, MissingClip, MoveEvent, clip_of,
};
use crate::appearance::moves::{
    fast_fall, recoil_restart, rising_hold, standing_restart, wall_jump_ready,
};
use crate::appearance::play::{ClipPlay, PlayedClip};
use crate::appearance::rules::AppearanceRules;
use crate::appearance::run::{BoostSound, dash_began, dash_lost};
use crate::appearance::sounds::{
    FootContact, GraphicalContact, at_the_door, foot_contact, spin_end, spin_start,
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

const OFFER_SOURCES: usize = 6;

const PLAYED: [FramePart; 3] = [
    FramePart::Preparation,
    FramePart::Movement,
    FramePart::Drawing,
];

impl AppearanceFrame {
    #[must_use]
    pub fn of_play(inputs: Inputs, hurt: Option<PulseObservations>) -> Self {
        Self {
            inputs,
            parts: types::set_of(PLAYED),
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
    pub dry_colours: Option<Result<DryColourReset, Unrecognized>>,
    pub her_colours: Option<RowColours>,
    pub hurt_colours: Option<Result<Pulsed, Unrecognized>>,
    pub sounds: PlayerSoundOffers,
    pub passage_entry: Option<EffectOffer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppearanceUpdate {
    pub after: Appearance,
    pub outputs: FrameOutputs,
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

    pub fn offers(self) -> Flatten<array::IntoIter<Option<EffectOffer>, OFFER_SOURCES>> {
        self.with_passage_entry(None)
    }

    fn with_passage_entry(
        self,
        passage_entry: Option<EffectOffer>,
    ) -> Flatten<array::IntoIter<Option<EffectOffer>, OFFER_SOURCES>> {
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
    pub fn offers(&self) -> Flatten<array::IntoIter<Option<EffectOffer>, OFFER_SOURCES>> {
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
) -> Result<AppearanceUpdate, AppearanceRefusal> {
    let prepared = prepare_appearance(state, frame);
    let model = AppearanceModel { content, rules };
    let motion = appearance_motion(&prepared, frame, &mut sound, &model)?;
    Ok(finish_appearance(prepared, &motion, frame, content))
}

fn finish_appearance<C: AppearanceContent>(
    prepared: Appearance,
    motion: &AppearanceMotion,
    frame: &AppearanceFrame,
    content: &C,
) -> AppearanceUpdate {
    let inputs = &frame.inputs;
    let parts = &frame.parts;
    let hurt_count = motion.hurt_count;
    let dry = ordinary_dry_colours(prepared.colours, frame.palette, inputs, hurt_count);
    let PalettePulse {
        pulse: pulsed,
        outcome: hurt_colours,
    } = palette_pulse(hurt_count, frame.palette, inputs, content);
    let passage_entry = if parts.contains(FramePart::PassageEntry) {
        at_the_door(inputs.figure_after, inputs.shoot_held, inputs.charge)
    } else {
        None
    };
    let draw = post_movement_draw(&prepared, frame, pulsed.count);
    let movement_sounds = motion.sounds;
    let sounds = PlayerSoundOffers {
        palette: pulsed.sound,
        drawing: draw.sound,
        ..movement_sounds
    };
    let after = prepared.after_drawing(motion.animation, dry.sequences, &draw.appearance);
    let outputs = FrameOutputs {
        contact: motion.contact,
        dry_colours: dry.outcome,
        her_colours: pulsed.row,
        hurt_colours,
        sounds,
        passage_entry,
    };
    AppearanceUpdate { after, outputs }
}

impl Appearance {
    const fn after_drawing(
        self,
        animation: Animation,
        colours: ColourSequences,
        draw: &AppearanceDraw,
    ) -> Self {
        Self {
            animation,
            colours,
            hurt_count: draw.hurt_count,
            drawn_energy: draw.energy,
            ..self
        }
    }
}

struct MovementDrawing {
    sound: Option<EffectOffer>,
    appearance: AppearanceDraw,
}

fn post_movement_draw(
    state: &Appearance,
    frame: &AppearanceFrame,
    count: HurtCount,
) -> MovementDrawing {
    if frame.parts.contains(FramePart::Drawing) {
        MovementDrawing {
            sound: spin_end(state.kept_action, frame.inputs.figure_after.pose.action),
            appearance: drawn(count, state.drawn_energy, frame.inputs.energy),
        }
    } else {
        MovementDrawing {
            sound: None,
            appearance: AppearanceDraw {
                hurt_count: count,
                energy: state.drawn_energy,
            },
        }
    }
}

fn prepare_appearance(state: Appearance, frame: &AppearanceFrame) -> Appearance {
    let mut next = if frame.parts.contains(FramePart::Initialization) {
        Appearance::initialized(frame.inputs.energy)
    } else {
        state
    }
    .after_item_controls(frame.item_controls);
    if frame.parts.contains(FramePart::Preparation) {
        next.prepare_action(frame.inputs.figure.pose.action);
    }
    next
}

struct AppearanceMotion {
    animation: Animation,
    contact: Option<GraphicalContact>,
    hurt_count: HurtCount,
    sounds: PlayerSoundOffers,
}

struct AppearanceModel<'a, C> {
    content: &'a C,
    rules: &'a AppearanceRules,
}

fn appearance_motion<C: AppearanceContent>(
    state: &Appearance,
    frame: &AppearanceFrame,
    sound: &mut BoostSound<'_>,
    model: &AppearanceModel<'_, C>,
) -> Result<AppearanceMotion, AppearanceRefusal> {
    let motion = if frame.parts.contains(FramePart::Movement) {
        let moved = move_her(state.animation, &frame.inputs, sound, model)?;
        AppearanceMotion {
            animation: moved.animation,
            contact: moved.contact,
            hurt_count: pushed(state.hurt_count, &frame.inputs),
            sounds: moved.sounds,
        }
    } else {
        AppearanceMotion {
            animation: state.animation,
            contact: None,
            hurt_count: state.hurt_count,
            sounds: PlayerSoundOffers::NONE,
        }
    };
    Ok(motion)
}

struct PalettePulse {
    pulse: Pulse,
    outcome: Option<Result<Pulsed, Unrecognized>>,
}

fn palette_pulse(
    count: HurtCount,
    opportunity: PaletteOpportunity,
    inputs: &Inputs,
    content: &impl AppearanceContent,
) -> PalettePulse {
    let held = Pulse::held(count);
    let PaletteOpportunity::Observed(observed) = opportunity else {
        return PalettePulse {
            pulse: held,
            outcome: None,
        };
    };
    match pulse(count, observed.pulse, inputs, content.pulse_colours()) {
        Ok(pulsed) => PalettePulse {
            pulse: pulsed,
            outcome: Some(Ok(Pulsed)),
        },
        Err(unrecognized) => PalettePulse {
            pulse: held,
            outcome: Some(Err(unrecognized)),
        },
    }
}

struct MovedAppearance {
    animation: Animation,
    contact: Option<GraphicalContact>,
    sounds: PlayerSoundOffers,
}

struct ClipStart {
    from: Figure,
    animation: Animation,
}

fn clip_start(at_start: Animation, inputs: &Inputs, clip_after: &Clip) -> ClipStart {
    if inputs.moves.contains(MoveEvent::ForcedRecoil) {
        ClipStart {
            from: inputs.figure_after,
            animation: at_start.with_progress(recoil_restart(inputs, clip_after)),
        }
    } else {
        ClipStart {
            from: inputs.figure,
            animation: at_start,
        }
    }
}

fn move_her<C: AppearanceContent>(
    at_start: Animation,
    inputs: &Inputs,
    sound: &mut BoostSound<'_>,
    &AppearanceModel { content, rules }: &AppearanceModel<'_, C>,
) -> Result<MovedAppearance, AppearanceRefusal> {
    let clip_at_start = clip_of(content, inputs.figure)?;
    let clip_after = clip_of(content, inputs.figure_after)?;
    let FootContact { contact, footstep } = foot_contact(at_start, inputs, clip_at_start);
    if let Some(offer) = footstep {
        let _ = sound.at_offer(offer).map_err(AppearanceRefusal::Sound)?;
    }
    let begun = clip_start(at_start, inputs, clip_after);
    let from = begun.from;
    let playing = ClipPlay {
        inputs,
        clip: clip_of(content, from)?,
        paces: content.paces(),
        rules,
    };
    let played =
        play_her_clip(begun.animation, &playing, sound).map_err(AppearanceRefusal::Sound)?;
    let spin = spin_start(inputs);
    let animation = played.animation;
    let started = animation.with_progress(start(animation.progress, from, inputs, clip_after));
    Ok(MovedAppearance {
        animation: dash_lost(started, inputs),
        contact,
        sounds: PlayerSoundOffers {
            stride: footstep,
            clip: played.sound,
            selected_figure: spin,
            ..PlayerSoundOffers::NONE
        },
    })
}

fn play_her_clip(
    animation: Animation,
    playing: &ClipPlay<'_>,
    sound: &mut BoostSound<'_>,
) -> Result<PlayedClip, EffectRefusal> {
    let &ClipPlay {
        inputs,
        clip,
        rules,
        ..
    } = playing;
    let begun = dash_began(animation, inputs, rules);
    let progress = standing_restart(begun.progress, inputs, rules);
    let wall_ready = wall_jump_ready(progress, inputs, clip);
    let falling = fast_fall(wall_ready, inputs, clip, rules);
    let rising = rising_hold(falling, inputs, clip, rules);
    playing.play(begun.with_progress(rising), sound)
}
