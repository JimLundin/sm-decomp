use super::{
    Appearance, AppearanceContent, Content, Frames, actual, expected, input, seed, sounds_waiting,
    validate_step,
};
use crate::replay::played::tests::seed_world;
use crate::replay::tests::FixtureWram;
use core::cmp::Ordering;

#[test]
fn admission_ignores_animation_owned_outputs_but_rejects_producer_changes() {
    let prior = FixtureWram::blank()
        .word(0x0998, 8)
        .word(0x0a1c, 1)
        .word(0x0a44, 0xe725)
        .bytes();
    let current = FixtureWram::from_bytes(prior.clone())
        .word(0x05b6, 1)
        .word(0x0a94, 99)
        .word(0x0a96, 99)
        .word(0x0b3e, 99)
        .word(0x0a2c, 99)
        .word(0x0a32, 99)
        .bytes();
    assert_eq!(
        validate_step(&prior, &current).err(),
        None,
        "validate_step(&prior, &current) must be accepted"
    );
    let produced = FixtureWram::from_bytes(current).word(0x09a2, 8).bytes();
    assert_eq!(
        validate_step(&prior, &produced),
        Err(super::unsupported(
            "appearance unchanged borrowed producers"
        ))
    );
    assert_eq!(
        validate_step(&[], &[]),
        Err(crate::replay::data_failure(None, "appearance record word"))
    );
}

use crate::replay::{cartridge, played, readers::record, row_cache};
use data::assets::samus::looks::{FIGURES, Fault, NamedStep, Pack, Replacement};
use game::production::{FrameInput, Production, Rules, System};
use player::appearance::Step;
use player::appearance::{Ahead, BodyLook, Clip, Figure, MountedFrame};

fn standing_run(state: Appearance, clips: AppearanceContent) -> Production {
    let world = game::State {
        appearance: Some(state),
        ..Default::default()
    };
    let content = game::production::Content {
        appearance: Some(Box::new(clips)),
        ..Default::default()
    };
    Production::admit(
        Box::new(world),
        types::set_of([System::Appearance]),
        content,
        Rules::default(),
    )
    .unwrap()
}

struct Showing {
    state: Appearance,
    ahead: Ahead,
    art: MountedFrame,
}

fn at_step(run: &Production, figure: Figure) -> Showing {
    let state = run.appearance().copied().unwrap();
    let clips = run.content().appearance.as_deref().unwrap();
    let look = BodyLook {
        figure,
        step: state.animation.progress.step(),
    };
    Showing {
        state,
        ahead: Ahead::of(&state, figure, &clips.content()).unwrap(),
        art: clips.frame(look).unwrap().clone(),
    }
}

fn one_figure(content: &Content, figure: Figure, clip: Clip) -> AppearanceContent {
    let &pulse = content.model.content().pulse_colours;
    AppearanceContent::new(
        Vec::from([game::production::FigureClip { figure, clip }]),
        content.model.content().paces.clone(),
        pulse,
    )
    .unwrap()
}

fn standing_pack() -> Pack {
    Pack {
        name: "Crouching Samus".to_owned(),
        replacements: Vec::from([Replacement {
            target: NamedStep {
                figure: "samus.standing.right".to_owned(),
                step: Step::FIRST,
            },
            hold: 10,
            picture: NamedStep {
                figure: "samus.crouching.right".to_owned(),
                step: Step::FIRST,
            },
        }]),
    }
}

struct AppearanceInstallation {
    unmodified: AppearanceContent,
    pack: Pack,
}

fn installed_appearance(rom: &std::path::Path) -> AppearanceInstallation {
    let cartridge = cartridge::open(rom).unwrap();
    let assets = cartridge::from_rom(&cartridge).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.sm-content");
    let look = dir.path().join("crouching.sm-look");
    std::fs::write(
        &base,
        data::cache::encode(content_cache::CARTRIDGE, &assets)
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let pack = standing_pack();
    std::fs::write(&look, canonical::try_to_bytes(&pack).unwrap().as_slice()).unwrap();
    let plain = crate::replay::tests::installed_production(&base, None).unwrap();
    let mounted = crate::replay::tests::installed_production(&base, Some(&look)).unwrap();
    let plain_content = plain.station().unwrap().content();
    let mounted_content = mounted.station().unwrap().content();
    assert_unmodified(plain_content, &assets);
    let [change] = pack.replacements.as_array::<1>().expect("one substitution");
    let to = named(&change.target);
    assert_mounted(mounted_content, plain_content, change);
    reject_changed_holds(&base, &look, &pack);
    let clip = plain_content.appearance.get(to.figure).unwrap();
    reject_control_step(&base, &look, &pack, clip);
    AppearanceInstallation {
        unmodified: plain_content.appearance.clone(),
        pack,
    }
}

fn assert_unmodified(
    plain_content: &game::production::played::Content,
    assets: &data::assets::Content,
) {
    assert!(
        plain_content.standing.as_ref().unwrap() == &assets.standing_samus,
        "the unmodified game keeps the imported standing picture"
    );
    assert!(
        plain_content.samus_uploads.as_deref().unwrap() == &*assets.samus_body.uploads,
        "the unmodified game keeps the imported Samus uploads"
    );
    assert!(
        plain_content.appearance.content().paces == &assets.samus_body.clips.paces,
        "the unmodified game keeps the imported clip paces"
    );
}

fn named(step: &NamedStep) -> BodyLook {
    BodyLook {
        figure: FIGURES.id(&step.figure).unwrap(),
        step: step.step,
    }
}

fn assert_mounted(
    mounted_content: &game::production::played::Content,
    plain_content: &game::production::played::Content,
    change: &Replacement,
) {
    let to = named(&change.target);
    assert!(
        mounted_content.appearance.frame(to)
            == plain_content.appearance.frame(named(&change.picture)),
        "the mounted look shows the replacement picture"
    );
    assert!(
        mounted_content.appearance.get(to.figure) == plain_content.appearance.get(to.figure),
        "the mounted look keeps the clip of its figure"
    );
}

fn reject_control_step(base: &std::path::Path, look: &std::path::Path, pack: &Pack, clip: &Clip) {
    let [change] = pack.replacements.as_array::<1>().expect("one substitution");
    let row = (0..=u8::MAX)
        .map(Step)
        .find(|&step| matches!(clip.at(step), Some(types::program::Step::Family(_))))
        .expect("imported standing clip has a control row");
    let installed_control = Replacement {
        target: NamedStep {
            step: row,
            ..change.target.clone()
        },
        ..change.clone()
    };
    let control = with_replacements(pack, [installed_control.clone()]);
    std::fs::write(look, canonical::try_to_bytes(&control).unwrap().as_slice()).unwrap();
    assert_eq!(
        crate::replay::tests::installed_production(base, Some(look)).err(),
        Some(game::content::LoadFault::Look(Fault::ControlStep(
            installed_control.target
        )))
    );
}

fn reject_changed_holds(base: &std::path::Path, look: &std::path::Path, pack: &Pack) {
    let [change] = pack.replacements.as_array::<1>().expect("one substitution");
    for hold in [0, 11, 128, u8::MAX] {
        let wrong = with_replacements(
            pack,
            [Replacement {
                hold,
                ..change.clone()
            }],
        );
        std::fs::write(look, canonical::try_to_bytes(&wrong).unwrap().as_slice()).unwrap();
        assert_eq!(
            crate::replay::tests::installed_production(base, Some(look)).err(),
            Some(game::content::LoadFault::Look(Fault::ChangedHold(
                change.target.clone()
            )))
        );
    }
}

fn with_replacements<const N: usize>(pack: &Pack, replacements: [Replacement; N]) -> Pack {
    Pack {
        replacements: Vec::from(replacements),
        ..pack.clone()
    }
}

fn reject_pack_edits(run: &mut Production, pack: &Pack) {
    let before = run.clone();
    let [change] = pack
        .replacements
        .as_array::<1>()
        .expect("expected exactly one appearance replacement");
    let changed_hold = with_replacements(
        pack,
        [Replacement {
            hold: 11,
            ..change.clone()
        }],
    );
    assert_eq!(
        run.switch_look(Some(&changed_hold)),
        Err(Fault::ChangedHold(change.target.clone()))
    );
    let duplicated = with_replacements(pack, [change.clone(), change.clone()]);
    assert_eq!(
        run.switch_look(Some(&duplicated)),
        Err(Fault::Duplicate(change.target.clone()))
    );
    let missing = Replacement {
        picture: NamedStep {
            figure: "missing".into(),
            ..change.picture.clone()
        },
        ..change.clone()
    };
    let unknown = with_replacements(pack, [missing, change.clone()]);
    assert_eq!(
        run.switch_look(Some(&unknown)),
        Err(Fault::UnknownFigure("missing".into()))
    );
    assert!(*run == before, "a refused pack changed the admitted game");
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn standing_look_changes_only_its_picture_and_tiles_across_restore() {
    let sources = played::tests::sources();
    let mut cache = row_cache(&sources, "samus-input-poses", 450).unwrap();
    let content = Content::load(&sources.rom).unwrap();
    let prior = record(&mut cache, 434).unwrap();
    let initial = seed(&prior.wram, &content).unwrap();
    let figure = content.standing_figure(&prior.wram).unwrap().figure;
    let step = initial.animation.progress.step();
    assert_eq!(
        initial.animation.progress.time_left().cmp(&Frames::LAST),
        Ordering::Greater
    );
    let base = content.model.get(figure).unwrap();
    let original = base.frame(step).unwrap();
    let AppearanceInstallation {
        unmodified: loaded,
        pack,
    } = installed_appearance(&sources.rom);
    assert!(loaded == content.model, "the installed look");
    assert_eq!(figure, FIGURES.id("samus.standing.right").unwrap());
    assert_eq!(step, Step::FIRST);
    let look = LookStep {
        figure,
        step,
        original: original.clone(),
        replacement: crouching_frame(&loaded, original),
    };
    reject_changed_content(initial, &content, base, &look);
    let plain = standing_run(initial, loaded);
    let mut other = plain.clone();
    other.switch_look(Some(&pack)).unwrap();
    reject_pack_edits(&mut other, &pack);
    assert!(plain.save().unwrap() == other.save().unwrap(), "same save");
    let start = LookRun::start(prior, plain, other);
    check_switch_back(replay_cuts(&mut cache, start, &content, &look));
}

fn check_switch_back(mut finished: LookRun) {
    assert_ne!(finished.differences, 0);
    assert_eq!(finished.differences.cmp(&16), Ordering::Less);
    finished.other.switch_look(None).unwrap();
    assert!(
        finished.other == finished.plain,
        "switching back must restore the base look"
    );
}

fn crouching_frame(loaded: &AppearanceContent, original: &MountedFrame) -> MountedFrame {
    let replacement = loaded
        .get(FIGURES.id("samus.crouching.right").unwrap())
        .unwrap()
        .frame(Step::FIRST)
        .unwrap()
        .clone();
    assert!(
        replacement.picture != original.picture,
        "the crouching picture differs"
    );
    assert!(
        replacement.tiles != original.tiles,
        "the crouching tiles differ"
    );
    replacement
}

fn reject_changed_content(initial: Appearance, content: &Content, base: &Clip, look: &LookStep) {
    let mut changed = base.clone();
    assert!(
        changed
            .replace_frame(look.step, look.replacement.clone())
            .as_ref()
            == Some(&look.original),
        "replacing the frame returns the original frame"
    );
    let unmodified = standing_run(initial, one_figure(content, look.figure, base.clone()));
    let changed_run = standing_run(initial, one_figure(content, look.figure, changed));
    assert_eq!(
        changed_run.restore_from(&unmodified.save().unwrap()),
        Err(game::production::AdmissionFault::ContentChanged)
    );
}

fn replay_cuts(
    cache: &mut crate::cache::Cache,
    start: LookRun,
    content: &Content,
    look: &LookStep,
) -> LookRun {
    (435..=450)
        .map(|cut| record(cache, cut).unwrap())
        .fold(start, |run, now| run.next(now, content, look))
}

struct LookStep {
    figure: Figure,
    step: Step,
    original: MountedFrame,
    replacement: MountedFrame,
}

struct LookRun {
    prior: oracle_record::FrameRecord,
    plain: Production,
    other: Production,
    differences: usize,
}

impl LookRun {
    const fn start(
        prior: oracle_record::FrameRecord,
        plain: Production,
        other: Production,
    ) -> Self {
        Self {
            prior,
            plain,
            other,
            differences: 0,
        }
    }

    fn next(self, now: oracle_record::FrameRecord, content: &Content, look: &LookStep) -> Self {
        let Self {
            prior,
            plain: before,
            other: before_other,
            differences,
        } = self;
        validate_step(&prior.wram, &now.wram).unwrap();
        let frame = input(&prior.wram, content).unwrap();
        let turn = FrameInput {
            appearance: Some(game::production::ObservedAppearance {
                frame: &frame,
                waiting: sounds_waiting(&prior.wram).unwrap(),
            }),
            ..FrameInput::default()
        };
        let mut plain = before.restore_from(&before.save().unwrap()).unwrap();
        let mut other = restored_with(&plain, &before_other);
        assert!(
            plain.save().unwrap() == other.save().unwrap(),
            "the paired runs save the same game"
        );
        let shown = replaced_showings(&plain, &other, look);
        advance_alike(&mut plain, &mut other, turn);
        assert_matches_record(&plain, &now, content);
        Self {
            prior: now,
            plain,
            other,
            differences: differences.saturating_add(shown),
        }
    }
}

fn advance_alike(plain: &mut Production, other: &mut Production, turn: FrameInput<'_>) {
    assert!(
        plain.advance(turn).unwrap() == other.advance(turn).unwrap(),
        "the paired runs advance alike"
    );
    assert!(
        seed_world(plain) == seed_world(other),
        "the paired runs reach the same state"
    );
}

fn restored_with(plain: &Production, content_of: &Production) -> Production {
    Production::restore(
        &plain.save().unwrap(),
        content_of.content().clone(),
        Rules::default(),
    )
    .unwrap()
}

fn assert_matches_record(plain: &Production, now: &oracle_record::FrameRecord, content: &Content) {
    let cut = now.index;
    assert!(
        actual(&plain.appearance().copied().unwrap(), content).unwrap()
            == expected(&now.wram, content).unwrap(),
        "cut {cut}"
    );
}

fn replaced_showings(plain: &Production, other: &Production, look: &LookStep) -> usize {
    let shown = at_step(plain, look.figure);
    let paired = at_step(other, look.figure);
    assert!(
        shown.state == paired.state && shown.ahead == paired.ahead,
        "the paired runs share the figure state"
    );
    if shown.state.animation.progress.step() == look.step {
        assert!(
            shown.art == look.original && paired.art == look.replacement,
            "the replaced step shows each run its own art"
        );
        1
    } else {
        assert!(shown.art == paired.art, "other steps show the same art");
        0
    }
}
