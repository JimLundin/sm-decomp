#![cfg(test)]

use player::appearance::{
    Appearance, AppearanceContent, AppearanceProgram, BoostStage, Branch, Clip, ClipMarks,
    ClipProgress, Control, Figure, Frames, Hold, Pace, Paces, PassageSpinOpportunity,
    PassageSpinRefusal, PulseColours, Step, passage_spin_restart,
};
use player::equipment::Spin;
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use render::RowColours;
use serde::Deserialize;
use sound::EffectOffer;
use types::program::{self, Program};
use types::suit::Suit;
use types::{Facing, Item, Set, WholeEnergy};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    clip: AuthoredClip,
    vector: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredClip {
    steps: u8,
    branch: Sections,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sections {
    plain: Step,
    space_jump: Step,
    screw_attack: Step,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    branch: Sections,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    source: String,
    entries: Vec<String>,
    restart: PassageSpinOpportunity,
    action: Action,
    sprite: Sprite,
    step: Step,
    hold: Frames,
    equipped: Spin,
    offer: Option<EffectOffer>,
    refusal: Option<PassageSpinRefusal>,
    rules: Option<Rules>,
}

impl Case {
    fn sections(&self, reference: Sections) -> Sections {
        let Some(rules) = &self.rules else {
            return reference;
        };
        rules.branch
    }

    fn expected(&self) -> Result<Option<EffectOffer>, PassageSpinRefusal> {
        match self.refusal {
            Some(refusal) => Err(refusal),
            None => Ok(self.offer),
        }
    }
}

impl AuthoredClip {
    fn with_sections(&self, sections: Sections) -> Clip {
        let branch = Branch {
            spin: sections.plain,
            space_jump: sections.space_jump,
            screw_attack: sections.screw_attack,
        };
        let rows = shown_rows(usize::from(self.steps));
        let branched = replaced(rows, 2, &program::Step::Family(Control::Branch(branch)));
        let last = branched.len().checked_sub(1).unwrap();
        let looped = replaced(
            branched,
            last,
            &program::Step::Family(Control::Again(branch.spin)),
        );
        Clip::new(Program(looped), ClipMarks::default())
    }
}

fn shown_rows(steps: usize) -> Vec<program::Step<AppearanceProgram>> {
    std::iter::repeat_n(AppearanceProgram::show(Hold::new(5).unwrap(), None), steps).collect()
}

fn replaced(
    rows: Vec<program::Step<AppearanceProgram>>,
    index: usize,
    row: &program::Step<AppearanceProgram>,
) -> Vec<program::Step<AppearanceProgram>> {
    assert_ne!(rows.get(index), None, "expected a row to replace");
    rows.into_iter()
        .enumerate()
        .map(|(at, old)| if at == index { row.clone() } else { old })
        .collect()
}

fn figure_clip(Step(step): Step) -> Clip {
    let rows = shown_rows(usize::from(step).saturating_add(2).max(3));
    let last = rows.len().checked_sub(1).unwrap();
    let looped = replaced(
        rows,
        last,
        &program::Step::Family(Control::Again(Step::FIRST)),
    );
    Clip::new(Program(looped), ClipMarks::default())
}

struct ClipContent {
    figure: Figure,
    clip: Clip,
    paces: Paces,
    colours: PulseColours,
}

impl AppearanceContent for ClipContent {
    fn clip(&self, &figure: &Figure) -> Option<&Clip> {
        if self.figure == figure {
            Some(&self.clip)
        } else {
            None
        }
    }

    fn paces(&self) -> &Paces {
        &self.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.colours
    }
}

#[test]
fn every_held_passage_spin_vector_passes() {
    let file: Vectors = vector_file::load("samus-passage-spin").expect("the vector file reads");
    assert_ne!(file.vector.len(), 0, "the vector suite contains cases");
    for case in &file.vector {
        check(case, &file.clip);
    }
}

const fn no_pace(_: BoostStage) -> Pace {
    Pace(Vec::new())
}

fn spin_content(case: &Case, authored: &AuthoredClip, figure: Figure) -> ClipContent {
    let clip = if case.action == Action::WallJumping {
        authored.with_sections(case.sections(authored.branch))
    } else {
        figure_clip(case.step)
    };
    ClipContent {
        figure,
        clip,
        paces: Paces {
            plain: Pace(Vec::new()),
            boosted: enum_map::EnumMap::from_fn(no_pace),
        },
        colours: PulseColours {
            hurt: RowColours::BLACK,
            suits: enum_map::EnumMap::from_fn(no_colours),
            cinematic_grey: RowColours::BLACK,
        },
    }
}

const fn no_colours(_: Suit) -> RowColours {
    RowColours::BLACK
}

fn held_state(case: &Case, figure: Figure) -> player::State {
    let base = player::State::appears(
        types::Pair {
            x: types::ZERO,
            y: types::ZERO,
        },
        figure.pose.facing,
        WholeEnergy::ZERO,
    );
    let movement = base.movement;
    let appearance = Appearance::initialized(WholeEnergy::ZERO);
    player::State {
        figure,
        movement: player::movement::Samus {
            pose: figure.pose,
            ..movement
        },
        appearance: Appearance {
            animation: appearance
                .animation
                .with_progress(ClipProgress::new(case.step, case.hold)),
            ..appearance
        },
        ..base
    }
}

fn equipped_items(spin: Spin) -> Set<Item> {
    match spin {
        Spin::Plain => Set::default(),
        Spin::SpaceJump => types::set_of([Item::SpaceJump]),
        Spin::ScrewAttack => types::set_of([Item::ScrewAttack]),
    }
}

fn check(case: &Case, authored: &AuthoredClip) {
    let id = &case.id;
    assert_eq!(case.entries, ["PassageSpinRestart"], "{id}");
    assert_eq!(case.source, "constructed", "{id}");
    let figure = Figure {
        pose: Pose {
            body: Body::Upright,
            action: case.action,
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: case.sprite,
    };
    let content = spin_content(case, authored, figure);
    assert_eq!(
        content.clip.admission(figure, content.paces()),
        Ok(()),
        "{id}: structurally valid clip"
    );
    let state = held_state(case, figure);
    let before = state;
    let equipment = player::equipment::Equipment::from(equipped_items(case.equipped));
    assert_eq!(equipment.spin(), case.equipped, "{id}");
    let actual = passage_spin_restart(
        case.restart,
        state.figure,
        state.appearance.animation.progress,
        &content,
    );
    assert_eq!(actual, case.expected(), "{id}");
    assert_eq!(state, before, "{id}: held player state");
    assert_eq!(
        state.appearance.animation.progress.time_left(),
        case.hold,
        "{id}"
    );
}
