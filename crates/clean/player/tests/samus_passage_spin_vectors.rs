#![cfg(test)]

use player::appearance::{
    Appearance, AppearanceContent, AppearanceProgram, Branch, Clip, ClipMarks, ClipProgress,
    Control, Figure, Frames, Hold, Pace, Paces, PassageSpinOpportunity, PassageSpinRefusal,
    PulseColours, Step, passage_spin_restart,
};
use player::equipment::Spin;
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use serde::Deserialize;
use sound::{CueId, EffectOccasion, EffectOffer};
use types::program::{self, Program};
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
    offer: Option<(CueId, EffectOccasion)>,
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
            None => Ok(self
                .offer
                .map(|(cue, occasion)| EffectOffer::new(cue, occasion))),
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
        let mut rows = shown_rows(usize::from(self.steps));
        *rows.get_mut(2).unwrap() = program::Step::Family(Control::Branch(branch));
        *rows.last_mut().unwrap() = program::Step::Family(Control::Again(branch.spin));
        Clip::new(Program(rows), ClipMarks::default())
    }
}

fn shown_rows(steps: usize) -> Vec<program::Step<AppearanceProgram>> {
    std::iter::repeat_n(AppearanceProgram::show(Hold::new(5).unwrap(), None), steps).collect()
}

fn figure_clip(step: Step) -> Clip {
    let shows = shown_rows(usize::from(step.0).saturating_add(1).max(2));
    let rows = shows
        .into_iter()
        .chain([program::Step::Family(Control::Again(Step::FIRST))])
        .collect();
    Clip::new(Program(rows), ClipMarks::default())
}

struct ClipContent {
    figure: Figure,
    clip: Clip,
    paces: Paces,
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
        panic!("passage spin does not use pulse colours")
    }
}

#[test]
fn every_held_passage_spin_vector_passes() {
    let file: Vectors = vector_file::load("samus-passage-spin").expect("the vector file reads");
    let count = vector_file::for_each_case(&file.vector, |case| check(case, &file.clip))
        .expect("the vector suite contains cases");
    assert_eq!(count, file.vector.len());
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
    let clip = if case.action == Action::WallJumping {
        authored.with_sections(case.sections(authored.branch))
    } else {
        figure_clip(case.step)
    };
    let content = ClipContent {
        figure,
        clip,
        paces: Paces {
            plain: Pace(Vec::new()),
            boosted: enum_map::EnumMap::from_fn(|_| Pace(Vec::new())),
        },
    };
    assert_eq!(
        content.clip.admits(figure, content.paces()),
        player::appearance::Admission::Admitted,
        "{id}: structurally valid clip"
    );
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
    let state = player::State {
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
    };
    let before = state.clone();
    let equipped = match case.equipped {
        Spin::Plain => Set::default(),
        Spin::SpaceJump => types::set_of([Item::SpaceJump]),
        Spin::ScrewAttack => types::set_of([Item::ScrewAttack]),
    };
    let equipment = player::equipment::Equipment::from(equipped);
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
