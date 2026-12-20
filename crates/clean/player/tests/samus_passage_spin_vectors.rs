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
    #[serde(deserialize_with = "restart_opportunity")]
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
        if let Some(refusal) = self.refusal {
            return Err(refusal);
        }
        Ok(self
            .offer
            .map(|(cue, occasion)| EffectOffer::new(cue, occasion)))
    }
}

fn restart_opportunity<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<PassageSpinOpportunity, D::Error> {
    let restart = bool::deserialize(deserializer)?;
    Ok(if restart {
        PassageSpinOpportunity::Restart
    } else {
        PassageSpinOpportunity::Held
    })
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
    vec![AppearanceProgram::show(Hold::new(5).unwrap(), None); steps]
}

fn figure_clip(step: Step) -> Clip {
    let mut rows = shown_rows(usize::from(step.0).saturating_add(2).max(3));
    *rows.last_mut().unwrap() = program::Step::Family(Control::Again(Step::FIRST));
    Clip::new(Program(rows), ClipMarks::default())
}

struct ClipContent {
    figure: Figure,
    clip: Clip,
    paces: Paces,
}

impl AppearanceContent for ClipContent {
    fn clip(&self, figure: &Figure) -> Option<&Clip> {
        if self.figure == *figure {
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
#[expect(
    clippy::print_stdout,
    reason = "report how many passage spin vectors executed"
)]
fn every_held_passage_spin_vector_passes() {
    let file: Vectors = vector_file::load("samus-passage-spin").expect("the vector file reads");
    let count = vector_file::for_each_case(&file.vector, |case| check(case, &file.clip));
    println!("{count} passage spin vectors passed");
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
    assert!(
        content.clip.admits(figure, content.paces()),
        "{id}: structurally valid clip"
    );
    let mut state = player::State::appears(
        types::Pair {
            x: types::ZERO,
            y: types::ZERO,
        },
        figure.pose.facing,
        WholeEnergy::ZERO,
    );
    state.figure = figure;
    state.movement.pose = figure.pose;
    state.appearance = Appearance::initialized(WholeEnergy::ZERO);
    state.appearance.animation.progress = ClipProgress::new(case.step, case.hold);
    let before = state.clone();
    let mut equipped = Set::default();
    equipped[Item::SpaceJump] = case.equipped == Spin::SpaceJump;
    equipped[Item::ScrewAttack] = case.equipped == Spin::ScrewAttack;
    let equipped = player::equipment::Equipment::from(equipped);
    assert_eq!(equipped.spin(), case.equipped, "{id}");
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
