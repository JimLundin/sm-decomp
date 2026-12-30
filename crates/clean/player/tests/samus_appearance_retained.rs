#![cfg(test)]

use core::num::Wrapping;
use enum_map::EnumMap;
use player::appearance::{
    Activity, Animation, Appearance, AppearanceContent, AppearanceFrame, AppearanceProgram,
    AppearanceRules, AppearanceUpdate, BoostSound, BoostStage, CannonDelay, Charge,
    ChargeGlowPosition, Clip, ClipMarks, ClipProgress, ColourSequences, Control, Dash, Figure,
    FigureClip, FrameOutputs, FramePart, Frames, GrappleActivity, Hold, HurtCount, Inputs, Laps,
    LapsLeft, Liquid, MoveEvent, Pace, Paces, PaletteObservations, PaletteOpportunity,
    PulseColours, PulseObservations, Reading, RoomColours, ShownFrames, Step, Unrecognized,
    VisorDelay, VisorStep, update,
};
use player::equipment::{Equipment, Spin};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use render::{Colour, RowColours};
use sound::{CueId, EffectOffer, SoundsWaiting};
use types::item_controls::{ItemControlAnswer, ItemControlOutcome, ItemSwitchEligibility};
use types::program::{self, Program};
use types::suit::Suit;
use types::{Facing, Item, Set, WholeEnergy, ZERO, set_of};

const fn upright(action: Action) -> Figure {
    Figure {
        pose: Pose {
            body: Body::Upright,
            action,
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: Sprite::Plain,
    }
}

fn hold(frames: u8) -> Hold {
    Hold::new(frames).expect("expected a hold of 1 to 127 frames")
}

fn stride_clip(contact: Step) -> Clip {
    Clip::new(
        Program(Vec::from([
            AppearanceProgram::show(hold(3), None),
            program::Step::Family(Control::Again(Step::FIRST)),
        ])),
        ClipMarks {
            contacts: std::iter::once(contact).collect(),
            ..ClipMarks::default()
        },
    )
}

struct OneClip {
    clips: Vec<FigureClip>,
    paces: Paces,
    pulse_colours: PulseColours,
}

const SHOWN_ACTIONS: [Action; 8] = [
    Action::Falling,
    Action::Leaping,
    Action::Recoiling,
    Action::Running,
    Action::Spinning,
    Action::Still,
    Action::Unmorphing,
    Action::WallJumping,
];

const SHOWN_SPRITES: [Sprite; 3] = [Sprite::Plain, Sprite::SpaceJump, Sprite::ScrewAttack];

fn every_shown_figure(clip: &Clip) -> Vec<FigureClip> {
    SHOWN_ACTIONS
        .into_iter()
        .flat_map(|action| {
            SHOWN_SPRITES.map(|sprite| FigureClip {
                figure: Figure {
                    sprite,
                    ..upright(action)
                },
                clip: clip.clone(),
            })
        })
        .collect()
}

fn even_pace() -> Pace {
    Pace(Vec::from([hold(3), hold(3)]))
}

fn stage_pace(_: BoostStage) -> Pace {
    even_pace()
}

const fn black_suit(_: Suit) -> RowColours {
    RowColours::BLACK
}

impl OneClip {
    fn of(clip: &Clip) -> Self {
        Self {
            clips: every_shown_figure(clip),
            paces: Paces {
                plain: even_pace(),
                boosted: EnumMap::from_fn(stage_pace),
            },
            pulse_colours: PulseColours {
                hurt: RowColours::BLACK,
                suits: EnumMap::from_fn(black_suit),
                cinematic_grey: RowColours::BLACK,
            },
        }
    }
}

impl OneClip {
    fn view(&self) -> AppearanceContent<'_> {
        AppearanceContent {
            clips: &self.clips,
            paces: &self.paces,
            pulse_colours: &self.pulse_colours,
        }
    }
}

const COLOURS: ColourSequences = ColourSequences {
    visor_delay: VisorDelay::new(7),
    visor_step: VisorStep::new(5),
    charge_glow_position: ChargeGlowPosition::new(2),
};

fn energy() -> WholeEnergy {
    WholeEnergy::new(99).expect("expected an energy of 99 in range")
}

fn appearance(animation: Animation) -> Appearance {
    Appearance {
        animation,
        kept_action: Action::Spinning,
        cannon: CannonDelay::new(1).expect("expected a delay of 1 in range"),
        colours: COLOURS,
        hurt_count: HurtCount::new(17).expect("expected a hurt count of 17 in range"),
        drawn_energy: energy(),
        dust: None,
    }
}

fn inputs(figure: Figure, figure_after: Figure) -> Inputs {
    Inputs {
        figure,
        figure_after,
        moves: Set::default(),
        dash: Dash::Off,
        run_held: player::appearance::ButtonHold::Released,
        heading_down: player::appearance::DrawVerticalHeading::NotDown,
        vertical_speed: ZERO,
        energy: energy(),
        items: Set::default().into(),
        liquid: Liquid::NONE,
        activities: Set::default(),
        shoot_held: player::appearance::ButtonHold::Released,
        charge: Charge::new(0).expect("expected no charge in range"),
    }
}

fn frame<const N: usize>(inputs: Inputs, parts: [FramePart; N]) -> AppearanceFrame {
    AppearanceFrame {
        inputs,
        parts: set_of(parts),
        item_controls: ItemControlOutcome::Skipped,
        palette: PaletteOpportunity::Absent,
    }
}

fn on_contact(stage: BoostStage, laps_left: LapsLeft) -> Animation {
    Animation {
        progress: ClipProgress::new(Step::FIRST, Frames::LAST),
        stage,
        laps_left,
    }
}

fn try_play(
    state: Appearance,
    frame: &AppearanceFrame,
    content: &OneClip,
) -> Result<AppearanceUpdate, player::appearance::AppearanceRefusal> {
    update(
        state,
        frame,
        BoostSound::Observed(SoundsWaiting::NONE),
        &player::appearance::AppearanceModel {
            content: content.view(),
            rules: &AppearanceRules::VANILLA,
        },
    )
}

fn quiet(inputs: &player::PlayerFrame) -> player::FrameTurn<'_> {
    player::FrameTurn {
        inputs,
        sound: BoostSound::Observed(SoundsWaiting::NONE),
    }
}

fn play(state: Appearance, frame: &AppearanceFrame) -> AppearanceUpdate {
    try_play(state, frame, &OneClip::of(&stride_clip(Step::FIRST)))
        .expect("expected a clip for every figure")
}

fn asked(outputs: &FrameOutputs) -> Vec<CueId> {
    outputs.offers().map(|offer| offer.cue).collect()
}

fn assert_saved_animation(text: &str) {
    for part in [
        "[progress]",
        "On = 255",
        "hold = 255",
        "stage =",
        "laps_left",
    ] {
        assert_ne!(text.find(part), None, "expected {part} in {text}");
    }
}

#[test]
fn samus_animation_saves_every_quantity_and_restores_it() {
    for stage in BoostStage::ALL {
        for laps_left in [
            LapsLeft::WithoutBooster,
            LapsLeft::WithBooster(Laps::new(u8::MAX).expect("expected 255 laps in range")),
        ] {
            let animation = Animation {
                progress: ClipProgress::new(Step(u8::MAX), Frames(u8::MAX)),
                stage,
                laps_left,
            };
            let text = toml::to_string(&animation).expect("expected her animation to save");
            assert_saved_animation(&text);
            assert_eq!(
                toml::from_str::<Animation>(&text).expect("expected her animation to restore"),
                animation,
                "expected her animation restored as saved"
            );
        }
    }
}

#[test]
fn the_appearance_state_saves_all_it_remembers() {
    let state = Appearance {
        kept_action: Action::WallJumping,
        ..appearance(on_contact(BoostStage::Stage3, LapsLeft::WithoutBooster))
    };
    let text = toml::to_string(&state).expect("expected the appearance State to save");
    for part in [
        "animation",
        "kept_action = \"WallJumping\"",
        "cannon",
        "colours",
        "visor_delay = 7",
        "visor_step = 5",
        "charge_glow_position = 2",
        "hurt_count = 17",
    ] {
        assert_ne!(text.find(part), None, "expected {part} in {text}");
    }
    assert_eq!(
        toml::from_str::<Appearance>(&text).expect("expected the State to restore"),
        state,
        "expected the State restored as saved"
    );
}

#[test]
fn restored_laps_cannot_bypass_the_positive_range() {
    let animation = on_contact(BoostStage::Stage0, LapsLeft::WithBooster(Laps::ONE));
    let text = toml::to_string(&animation).expect("expected her animation to save");
    assert_eq!(
        toml::from_str::<Animation>(&text).expect("expected one lap to restore"),
        animation,
    );
    let zero_laps = text.replacen("WithBooster = 1", "WithBooster = 0", 1);
    assert_ne!(zero_laps, text, "expected one lap saved: {text}");
    assert_eq!(
        toml::from_str::<Animation>(&zero_laps)
            .ok()
            .map(|admitted| admitted.laps_left),
        None,
        "expected a restored 0 laps with the booster refused"
    );
    assert_eq!(Laps::new(0), None, "expected 0 laps refused");
    assert_eq!(
        Charge::new(0).map(Charge::frames),
        Some(0),
        "expected no charge built"
    );
    assert_eq!(
        Charge::new(Charge::MOST).map(Charge::frames),
        Some(Charge::MOST),
        "expected the most charge built"
    );
    assert_eq!(
        Charge::new(Charge::MOST + 1),
        None,
        "expected a charge past the most refused"
    );
}

#[test]
fn frames_shown_are_checked_and_counted_as_shown() {
    assert_eq!(ShownFrames::new(0), None, "expected 0 frames refused");
    assert_eq!(ShownFrames::new(127), None, "expected 127 frames refused");
    assert_eq!(
        ShownFrames::new(126).map(ShownFrames::count),
        Some(126),
        "expected 126 frames built"
    );
    let vanilla = AppearanceRules::VANILLA;
    let counts = [
        vanilla.restart_frames,
        vanilla.fast_fall_frames,
        vanilla.rising_frames,
    ]
    .map(ShownFrames::count);
    assert_eq!(counts, [15, 7, 3], "expected the spec's frames shown");
    let text = toml::to_string(&vanilla).expect("expected the tuning to save");
    assert_eq!(
        toml::from_str::<AppearanceRules>(&text).expect("expected the tuning to restore"),
        vanilla,
        "expected the tuning restored as saved"
    );
    let beyond = text.replace("restart_frames = 15", "restart_frames = 127");
    assert_ne!(beyond, text, "expected restart_frames saved as 15: {text}");
    assert_eq!(
        toml::from_str::<AppearanceRules>(&beyond)
            .ok()
            .map(|admitted| admitted.restart_frames.count()),
        None,
        "expected a restored 127 frames refused"
    );
}

struct Floor {
    solid_from_row: Option<u16>,
}

impl player::SamusPoses for Floor {
    fn radius(&self, _: Pose) -> Option<types::Radius> {
        Some(types::Pair {
            x: core::num::Wrapping(5),
            y: core::num::Wrapping(21),
        })
    }

    fn cannon_heading(&self, _: Pose) -> Option<types::weapons::FiringDirection> {
        None
    }
}

impl types::World for Floor {
    type Reason = core::convert::Infallible;

    fn span(&self, span: types::Span) -> impl FnMut() -> Result<types::SpanCell, Self::Reason> {
        let mut cells = span.geometric_cells();
        move || {
            let cell: types::Cell = cells.next().unwrap().into();
            let block = match self.solid_from_row {
                Some(first) if cell.y >= first => types::Block::Solid,
                _ => types::Block::Air,
            };
            Ok(types::SpanCell { cell, block })
        }
    }

    fn lets_through(
        &self,
        _: types::Cell,
        _: types::Way,
    ) -> Result<types::TouchPassage, Self::Reason> {
        Ok(types::TouchPassage::Blocked)
    }

    fn solid_enemies(&self) -> &[types::Hitbox] {
        &[]
    }
}

fn player_frame(given: Inputs) -> player::PlayerFrame {
    player::PlayerFrame {
        held: types::button::RIGHT,
        pressed: types::Buttons::default(),
        items: given.items,
        parity: types::Parity::Even,
        liquid: given.liquid,
        activities: given.activities,
        charge: given.charge,
        hurt: PulseObservations {
            suit: Reading::Unreadable,
            grapple: Reading::Unreadable,
        },
        item_controls: ItemControlOutcome::Skipped,
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: ZERO,
        hit: None,
        energy: given.energy,
    }
}

fn running_contact_start() -> player::State {
    let centre = types::Pair { x: ZERO, y: ZERO };
    let arrived = player::State::appears(centre, Facing::Right, energy());
    let running = upright(Action::Running);
    let arrival_movement = arrived.movement;
    let movement = player::movement::Samus {
        pose: running.pose,
        ..arrival_movement
    };
    player::State {
        figure: running,
        movement,
        appearance: appearance(on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster)),
        ..arrived
    }
}

#[test]
fn played_frame_reports_the_graphical_contact_from_its_start() {
    let state = running_contact_start();
    let running = state.figure;
    let given = inputs(running, running);
    let floor = Floor {
        solid_from_row: None,
    };
    let frame = player::PlayerFrame {
        activities: set_of([Activity::Boss]),
        ..player_frame(given)
    };
    let clip = OneClip::of(&stride_clip(Step::FIRST));
    let rules = player::movement::MovementRules::default();
    let content = player::PlayerContent {
        movement: &floor,
        appearance: clip.view(),
        movement_rules: &rules,
        appearance_rules: &AppearanceRules::VANILLA,
    };
    let expected = player::appearance::GraphicalContact {
        figure: state.figure,
        progress: state.appearance.animation.progress,
    };
    let played = state.frame(quiet(&frame), &floor, content).unwrap();

    assert_eq!(played.contact, Some(expected));
    assert_eq!(played.sound_offers.stride, None);
    assert_eq!(state.held().contact, None);
}

#[test]
fn a_player_turn_uses_the_same_spin_for_its_figure_and_offer() {
    let running = upright(Action::Running);
    let state = running_state();
    let frame = jumping_frame(running);
    let floor = Floor {
        solid_from_row: Some(10),
    };
    let clip = OneClip::of(&stride_clip(Step::FIRST));
    let rules = player::movement::MovementRules::default();
    let content = player::PlayerContent {
        movement: &floor,
        appearance: clip.view(),
        movement_rules: &rules,
        appearance_rules: &AppearanceRules::VANILLA,
    };
    for SpinCase {
        items,
        sprite,
        sound,
    } in spin_cases()
    {
        let player_frame = player::PlayerFrame {
            items: items.into(),
            ..frame
        };
        let played = state.frame(quiet(&player_frame), &floor, content).unwrap();
        assert_eq!(played.figure.pose.action, Action::Spinning);
        assert_eq!(played.figure.sprite, sprite);
        assert_eq!(
            played.sound_offers.selected_figure,
            Some(EffectOffer::usual(sound))
        );
    }
}

fn jumping_frame(running: Figure) -> player::PlayerFrame {
    player::PlayerFrame {
        held: types::button::RIGHT.union(types::button::JUMP),
        pressed: types::button::JUMP,
        ..player_frame(inputs(running, running))
    }
}

fn running_state() -> player::State {
    let centre = types::Pair {
        x: types::fixed(Wrapping(100), 0),
        y: types::fixed(Wrapping(139), u16::MAX),
    };
    let running = upright(Action::Running);
    let base = player::State::appears(centre, Facing::Right, energy());
    let movement = base.movement;
    let run = movement.run;
    player::State {
        figure: running,
        movement: player::movement::Samus {
            pose: running.pose,
            run: player::movement::Run {
                speed: types::fixed(Wrapping(2), 0xc000),
                ..run
            },
            ..movement
        },
        ..base
    }
}

struct SpinCase {
    items: Set<Item>,
    sprite: Sprite,
    sound: CueId,
}

fn spin_cases() -> [SpinCase; 3] {
    [
        SpinCase {
            items: Set::default(),
            sprite: Sprite::Plain,
            sound: CueId::PlainSpin,
        },
        SpinCase {
            items: set_of([Item::SpaceJump]),
            sprite: Sprite::SpaceJump,
            sound: CueId::SpaceJump,
        },
        SpinCase {
            items: set_of([Item::SpaceJump, Item::ScrewAttack]),
            sprite: Sprite::ScrewAttack,
            sound: CueId::ScrewAttack,
        },
    ]
}

fn pulse_frame(given: Inputs, pulse: PulseObservations) -> AppearanceFrame {
    let frame = AppearanceFrame::of_play(given, Some(pulse));
    assert_eq!(
        frame.palette,
        PaletteOpportunity::Observed(PaletteObservations {
            completed_suit: Reading::Unreadable,
            pulse,
            room_colours: Reading::Unreadable,
            levels: Reading::Unreadable,
            effects: Reading::Unreadable,
        }),
        "expected a palette opportunity"
    );
    frame
}

const VARIA_GREEN: Colour = Colour::from_channels([0, 1, 0]);

const VARIA_MARK: RowColours = RowColours([VARIA_GREEN; render::ROW_COLOURS]);

const fn varia_marked(suit: Suit) -> RowColours {
    match suit {
        Suit::Varia => VARIA_MARK,
        Suit::Power | Suit::Gravity => RowColours::BLACK,
    }
}

#[test]
fn ordinary_play_uses_the_pulse_suit_with_no_completed_selection() {
    let running = upright(Action::Running);
    let given = Inputs {
        items: set_of([Item::GravitySuit]).into(),
        ..inputs(running, running)
    };
    let pulse = PulseObservations {
        suit: Reading::Read(Suit::Varia),
        grapple: Reading::Read(GrappleActivity::Dormant),
    };
    let frame = pulse_frame(given, pulse);
    assert_eq!(frame.inputs.items.suit(), Suit::Gravity);

    let OneClip {
        clips,
        paces,
        pulse_colours,
    } = OneClip::of(&stride_clip(Step::FIRST));
    let content = OneClip {
        clips,
        paces,
        pulse_colours: PulseColours {
            suits: EnumMap::from_fn(varia_marked),
            ..pulse_colours
        },
    };
    let before = Appearance {
        hurt_count: HurtCount::new(2).unwrap(),
        ..Appearance::initialized(given.energy)
    };
    let AppearanceUpdate {
        after,
        outputs: shown,
    } = try_play(before, &frame, &content).unwrap();
    assert_eq!(shown.dry_colours, Some(Err(Unrecognized::Unreadable)));
    assert_eq!(shown.samus_colours, Some(VARIA_MARK));
    assert_eq!(after.hurt_count, HurtCount::new(3).unwrap());
}

const RETAINED_APPEARANCE_ITEMS: [Item; 5] = [
    Item::VariaSuit,
    Item::GravitySuit,
    Item::SpaceJump,
    Item::ScrewAttack,
    Item::SpeedBooster,
];

fn reduced_equipment(switched_on: Set<Item>) -> Equipment {
    let mut changed_items = switched_on;
    changed_items.remove(Item::ScrewAttack);
    changed_items.remove(Item::GravitySuit);
    let saved_items = toml::to_string(&changed_items).unwrap();
    let reloaded: Equipment = toml::from_str(&saved_items).unwrap();
    assert_eq!(reloaded.switched_on(), &changed_items);
    assert_eq!(reloaded.suit(), Suit::Varia);
    assert_eq!(reloaded.spin(), Spin::SpaceJump);
    reloaded
}

#[derive(serde::Serialize)]
struct SavedSpin {
    spin: Spin,
}

#[test]
fn appearance_inputs_select_suit_and_spin_from_the_saved_items() {
    let running = upright(Action::Running);
    let switched_on = set_of(RETAINED_APPEARANCE_ITEMS);
    let given = Inputs {
        items: switched_on.into(),
        ..inputs(running, running)
    };
    let saved = toml::to_string(&given).unwrap();
    let restored: Inputs = toml::from_str(&saved).unwrap();
    assert_eq!(restored, given);
    assert_eq!(restored.items.switched_on(), &switched_on);
    assert_eq!(restored.items.suit(), Suit::Gravity);
    assert_eq!(restored.items.spin(), Spin::ScrewAttack);

    assert_eq!(
        toml::to_string(&given.items).unwrap(),
        toml::to_string(&switched_on).unwrap()
    );
    let reloaded = reduced_equipment(switched_on);
    let spin = SavedSpin {
        spin: given.items.spin(),
    };
    let inputs = Inputs {
        items: reloaded,
        ..given
    };
    let inputs_save = toml::to_string(&inputs).unwrap();
    assert_ne!(toml::from_str::<Inputs>(&inputs_save).ok(), None);
    let conflicting_save = format!("{}{inputs_save}", toml::to_string(&spin).unwrap());
    assert_eq!(
        toml::from_str::<Inputs>(&conflicting_save)
            .ok()
            .map(|admitted| admitted.items.spin()),
        None
    );
}

#[test]
fn contact_suppressor_combinations_keep_graphics() {
    use Activity::{Boss, Cinematic, SpecialColourTime};

    for activities in [
        Set::default(),
        set_of([SpecialColourTime]),
        set_of([Boss]),
        set_of([Boss, SpecialColourTime]),
        set_of([Cinematic]),
        set_of([Cinematic, SpecialColourTime]),
        set_of([Cinematic, Boss]),
        set_of([Cinematic, Boss, SpecialColourTime]),
    ] {
        let running = upright(Action::Running);
        let given = Inputs {
            activities,
            ..inputs(running, running)
        };
        let before = appearance(on_contact(BoostStage::Stage3, LapsLeft::WithoutBooster));
        let AppearanceUpdate { outputs, .. } = play(before, &frame(given, [FramePart::Movement]));
        let contact = outputs.contact.expect("expected a graphical contact");
        assert_eq!(
            contact.progress, before.animation.progress,
            "expected the contact's progress as she starts the frame"
        );
        let expected = if activities.is_empty() {
            Vec::from([CueId::Footstep])
        } else {
            Vec::new()
        };
        assert_eq!(
            asked(&outputs),
            expected,
            "expected a footstep unless a suppressor is active"
        );
    }
}

#[test]
fn a_contact_on_a_control_is_none() {
    let clip = stride_clip(Step::SECOND);
    let animation = Animation {
        progress: ClipProgress::new(Step::SECOND, Frames::LAST),
        ..on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster)
    };
    let running = upright(Action::Running);
    let AppearanceUpdate { outputs, .. } = try_play(
        appearance(animation),
        &frame(inputs(running, running), [FramePart::Movement]),
        &OneClip::of(&clip),
    )
    .expect("expected a clip for every figure");
    assert_eq!(outputs.contact, None, "expected no contact on a control");
    assert_eq!(asked(&outputs), [], "expected no sound");
}

struct SoundCase {
    frame: AppearanceFrame,
    expected: Vec<CueId>,
}

fn admission_cases() -> [SoundCase; 3] {
    let most = Charge::new(Charge::MOST).expect("expected the most charge in range");
    let spinning = upright(Action::Spinning);
    [
        SoundCase {
            frame: frame(
                inputs(spinning, upright(Action::Unmorphing)),
                [FramePart::Drawing],
            ),
            expected: Vec::from([CueId::SpinEnded]),
        },
        SoundCase {
            frame: frame(
                Inputs {
                    shoot_held: player::appearance::ButtonHold::Held,
                    charge: most,
                    ..inputs(spinning, spinning)
                },
                [FramePart::PassageEntry],
            ),
            expected: Vec::from([CueId::SpinEnded]),
        },
        SoundCase {
            frame: frame(
                Inputs {
                    charge: most,
                    ..inputs(spinning, upright(Action::Running))
                },
                [FramePart::PassageEntry],
            ),
            expected: Vec::new(),
        },
    ]
}

#[test]
fn drawing_and_passage_have_no_hidden_engine_admission_guards() {
    for SoundCase { frame, expected } in admission_cases() {
        let before = appearance(on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster));
        let AppearanceUpdate { after, outputs } = play(before, &frame);
        assert_eq!(after, before, "expected the State as it was: {frame:?}");
        assert_eq!(
            asked(&outputs),
            expected,
            "expected the rule's sound alone: {frame:?}"
        );
    }
}

#[test]
fn a_frozen_passage_frame_asks_at_the_door_then_draws() {
    let running = upright(Action::Running);
    let frame = frame(
        inputs(running, running),
        [FramePart::PassageEntry, FramePart::Drawing],
    );
    let before = appearance(on_contact(BoostStage::Boosting, LapsLeft::WithoutBooster));
    let AppearanceUpdate { after, outputs } = play(before, &frame);
    assert_eq!(after, before, "expected the State as it was");
    assert_eq!(
        asked(&outputs),
        [CueId::SamusSilence, CueId::SpinEnded],
        "expected the door's request, then drawing's"
    );
}

#[test]
fn a_frame_plays_on_from_samus_initialization() {
    let falling = upright(Action::Falling);
    let frame = frame(
        inputs(falling, falling),
        [FramePart::Initialization, FramePart::Drawing],
    );
    let before = appearance(on_contact(BoostStage::Boosting, LapsLeft::WithoutBooster));
    let AppearanceUpdate { after, outputs } = play(before, &frame);
    assert_eq!(
        after,
        Appearance::initialized(energy()),
        "expected her whole State at initialization, keeping her energy"
    );
    assert_eq!(asked(&outputs), [], "expected no spin's end");
    assert_ne!(
        after.cannon.remaining(),
        0,
        "expected the cannon waiting after initialization"
    );
}

#[test]
fn item_controls_play_on_from_samus_initialization() {
    let standing = upright(Action::Still);
    let frame = AppearanceFrame {
        item_controls: ItemControlOutcome::Ran(ItemControlAnswer {
            before: None,
            after: None,
            eligibility: ItemSwitchEligibility::CanSwitch,
        }),
        ..frame(inputs(standing, standing), [FramePart::Initialization])
    };
    let before = Appearance {
        cannon: CannonDelay::new(0).expect("expected a delay of 0 in range"),
        ..appearance(on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster))
    };
    let AppearanceUpdate { after, .. } = play(before, &frame);
    assert_eq!(
        after.cannon.remaining(),
        1,
        "expected 2 from initialization, less 1 for the unchanged controls"
    );
}

#[test]
fn drawing_reads_the_action_samus_last_prepared_frame_kept() {
    let running = upright(Action::Running);
    let falling = upright(Action::Falling);
    let start = appearance(on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster));
    let state = (0..2).fold(start, |state, _| draw_kept_spin(state, falling));
    let prepared = frame(
        inputs(running, falling),
        [FramePart::Preparation, FramePart::Drawing],
    );
    let AppearanceUpdate { after, outputs } = play(state, &prepared);
    assert_eq!(asked(&outputs), [], "expected no spin's end");
    assert_eq!(
        after.kept_action,
        Action::Running,
        "expected the prepared frame to keep her run"
    );
}

fn draw_kept_spin(state: Appearance, falling: Figure) -> Appearance {
    let AppearanceUpdate { after, outputs } = play(
        state,
        &frame(inputs(falling, falling), [FramePart::Drawing]),
    );
    assert_eq!(
        asked(&outputs),
        [CueId::SpinEnded],
        "expected the kept spin's end"
    );
    assert_eq!(
        after.kept_action,
        Action::Spinning,
        "expected the kept spin unchanged"
    );
    after
}

#[test]
fn the_frames_sounds_come_in_the_frames_order() {
    let running = upright(Action::Running);
    let spinning = upright(Action::Spinning);
    let at_start = on_contact(
        BoostStage::Stage3,
        LapsLeft::WithBooster(Laps::new(1).expect("expected a lap in range")),
    );
    let given = Inputs {
        dash: Dash::On,
        run_held: player::appearance::ButtonHold::Held,
        items: set_of([Item::SpeedBooster]).into(),
        ..inputs(running, spinning)
    };
    let frame = frame(given, [FramePart::Movement, FramePart::PassageEntry]);
    let AppearanceUpdate { after, outputs } = play(appearance(at_start), &frame);
    assert_eq!(
        asked(&outputs),
        [
            CueId::Footstep,
            CueId::Boosting,
            CueId::PlainSpin,
            CueId::SpinEnded
        ],
        "expected the stride's, the update's, the spin start's and the door's, in order"
    );
    assert_ne!(outputs.contact, None, "expected the stride's contact");
    check_boosted_spin(after, at_start);
}

fn check_boosted_spin(after: Appearance, at_start: Animation) {
    assert_eq!(
        after.animation.stage,
        BoostStage::Boosting,
        "expected her boosting"
    );
    assert_eq!(
        after.animation.progress.step(),
        Step::FIRST,
        "expected her spin's clip from step 0"
    );
    assert_eq!(
        after.cannon,
        appearance(at_start).cannon,
        "expected the cannon delay unchanged"
    );
    assert_eq!(after.colours, COLOURS, "expected her colours unchanged");
}

fn power_palette() -> PaletteOpportunity {
    PaletteOpportunity::Observed(PaletteObservations {
        completed_suit: Reading::Read(Suit::Power),
        pulse: PulseObservations {
            suit: Reading::Read(Suit::Power),
            grapple: Reading::Read(GrappleActivity::Dormant),
        },
        room_colours: Reading::Read(RoomColours::Standard),
        levels: Reading::Read(Set::default()),
        effects: Reading::Read(Set::default()),
    })
}

#[test]
fn the_pushs_poses_start_their_clips_as_any_pose_does() {
    let palette = power_palette();
    let running = upright(Action::Running);
    let recoiling = upright(Action::Recoiling);
    let pushed = Inputs {
        moves: set_of([MoveEvent::PushStarted]),
        ..inputs(running, recoiling)
    };
    let before = Appearance {
        hurt_count: HurtCount::NONE,
        ..appearance(on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster))
    };
    let first = AppearanceFrame {
        palette,
        ..frame(pushed, [FramePart::Movement])
    };
    let AppearanceUpdate { after, outputs } = play(before, &first);
    let started = ClipProgress::new(Step::FIRST, Frames(3));
    assert_eq!(
        after.animation.progress, started,
        "expected the recoil's clip from its first step"
    );
    assert_eq!(after.hurt_count.frames(), 2, "expected the pulse begun");
    assert_ne!(outputs.samus_colours, None, "expected her hurt colours");
    assert_eq!(
        asked(&outputs),
        [CueId::Footstep],
        "expected the stride's sound alone"
    );
    check_leap(after, started);
}

fn check_leap(after: Appearance, started: ClipProgress) {
    let recoiling = upright(Action::Recoiling);
    let leaping = upright(Action::Leaping);
    let second = AppearanceFrame {
        palette: power_palette(),
        ..frame(inputs(recoiling, leaping), [FramePart::Movement])
    };
    let AppearanceUpdate {
        after: final_state,
        outputs: second_outputs,
    } = play(after, &second);
    assert_eq!(
        final_state.animation.progress, started,
        "expected the leap's clip from its first step"
    );
    assert_eq!(
        final_state.hurt_count.frames(),
        3,
        "expected the pulse going on"
    );
    assert_eq!(
        asked(&second_outputs),
        [CueId::Hurt],
        "expected the hurt sound"
    );
}

#[test]
fn footstep_offer_names_its_usual_occasion() {
    let running = upright(Action::Running);
    let before = appearance(on_contact(BoostStage::Stage0, LapsLeft::WithoutBooster));
    let AppearanceUpdate { outputs, .. } = play(
        before,
        &frame(inputs(running, running), [FramePart::Movement]),
    );
    assert_eq!(
        outputs.offers().collect::<Vec<_>>(),
        [EffectOffer::usual(CueId::Footstep)],
        "expected the footstep's usual offer"
    );
}
