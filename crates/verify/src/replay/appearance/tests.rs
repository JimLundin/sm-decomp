use super::{
    Appearance, AppearanceContent, Content, Frames, actual, expected, input, seed, sounds_waiting,
    validate_step,
};
use crate::replay::tests::FixtureWram;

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
use game::production::{Borrowed, FrameInput, Production, Rules, System};
use player::appearance::Step;
use player::appearance::{Ahead, AppearanceContent as _, BodyLook, Clip, Figure, MountedFrame};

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
        (Box::new(world), types::set_of([System::Appearance])),
        content,
        Rules::default(),
    )
    .unwrap()
}

fn at_step(run: &Production, figure: Figure) -> (Appearance, Ahead, &MountedFrame) {
    let state = run.state().appearance.unwrap();
    let clips = run.content().appearance.as_deref().unwrap();
    let look = BodyLook {
        figure,
        step: state.animation.progress.step(),
    };
    (
        state,
        Ahead::of(&state, figure, clips).unwrap(),
        clips.frame(look).unwrap(),
    )
}

fn one_figure(content: &Content, figure: Figure, clip: Clip) -> AppearanceContent {
    AppearanceContent::new(
        Vec::from([game::production::FigureClip { figure, clip }]),
        content.model.paces().clone(),
        *content.model.pulse_colours(),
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
    std::fs::write(&base, data::cache::encode(&assets).unwrap().as_slice()).unwrap();
    let pack = standing_pack();
    std::fs::write(&look, canonical::try_to_bytes(&pack).unwrap().as_slice()).unwrap();
    let plain = Production::load(&base, None).unwrap();
    let mounted = Production::load(&base, Some(&look)).unwrap();
    let plain_content = plain.station().unwrap().content();
    let mounted_content = mounted.station().unwrap().content();
    assert!(
        plain_content
            .standing
            .as_ref()
            .unwrap()
            .eq(&assets.standing_samus)
    );
    assert!(
        plain_content
            .samus_uploads
            .as_ref()
            .unwrap()
            .eq(&assets.samus_body.uploads)
    );
    assert!(
        plain_content
            .appearance
            .paces()
            .eq(&assets.samus_body.clips.paces)
    );
    let named = |step: &NamedStep| BodyLook {
        figure: FIGURES.id(&step.figure).unwrap(),
        step: step.step,
    };
    let [change] = pack.replacements.as_array::<1>().expect("one substitution");
    let to = named(&change.target);
    assert!(
        mounted_content
            .appearance
            .frame(to)
            .eq(&plain_content.appearance.frame(named(&change.picture)))
    );
    assert!(
        mounted_content
            .appearance
            .get(to.figure)
            .eq(&plain_content.appearance.get(to.figure))
    );
    for hold in [0, 11, 128, u8::MAX] {
        let wrong = with_replacements(
            &pack,
            [Replacement {
                hold,
                ..change.clone()
            }],
        );
        std::fs::write(&look, canonical::try_to_bytes(&wrong).unwrap().as_slice()).unwrap();
        assert_eq!(
            Production::load(&base, Some(&look)).err(),
            Some(game::content::LoadFault::Look(Fault::ChangedHold(
                change.target.clone()
            )))
        );
    }
    let clip = plain_content.appearance.get(to.figure).unwrap();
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
    let control = with_replacements(&pack, [installed_control.clone()]);
    std::fs::write(&look, canonical::try_to_bytes(&control).unwrap().as_slice()).unwrap();
    assert_eq!(
        Production::load(&base, Some(&look)).err(),
        Some(game::content::LoadFault::Look(Fault::ControlStep(
            installed_control.target
        )))
    );
    AppearanceInstallation {
        unmodified: plain_content.appearance.clone(),
        pack,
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
    assert!(
        Production::eq(run, &before),
        "a refused pack changed the admitted game"
    );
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
    assert!(initial.animation.progress.time_left() > Frames::LAST);
    let base = content.model.get(figure).unwrap();
    let original = base.frame(step).unwrap();
    let AppearanceInstallation {
        unmodified: loaded,
        pack,
    } = installed_appearance(&sources.rom);
    assert!(loaded.eq(&content.model));
    assert_eq!(figure, FIGURES.id("samus.standing.right").unwrap());
    assert_eq!(step, Step::FIRST);
    let replacement = loaded
        .get(FIGURES.id("samus.crouching.right").unwrap())
        .unwrap()
        .frame(Step::FIRST)
        .unwrap()
        .clone();
    assert!(replacement.picture.ne(&original.picture));
    assert!(replacement.tiles.ne(&original.tiles));
    let mut changed = base.clone();
    assert!(
        changed
            .replace_frame(step, replacement.clone())
            .as_ref()
            .eq(&Some(original))
    );
    let unmodified = standing_run(initial, one_figure(&content, figure, base.clone()));
    let changed_run = standing_run(initial, one_figure(&content, figure, changed));
    assert_eq!(
        changed_run.restore_from(&unmodified.save().unwrap()),
        Err(game::production::AdmissionFault::ContentChanged)
    );
    let plain = standing_run(initial, loaded);
    let mut other = plain.clone();
    other.switch_look(Some(&pack)).unwrap();
    reject_pack_edits(&mut other, &pack);
    assert!(plain.save().unwrap().eq(&other.save().unwrap()));
    let look = LookStep {
        figure,
        step,
        original: original.clone(),
        replacement,
    };
    let LookRun {
        plain: ended,
        other: mut looked,
        differences,
        ..
    } = (435..=450)
        .map(|cut| record(&mut cache, cut).unwrap())
        .fold(
            LookRun {
                prior,
                plain,
                other,
                differences: 0,
            },
            |run, now| run.next(now, &content, &look),
        );
    assert!((1..16).contains(&differences));
    looked.switch_look(None).unwrap();
    assert!(
        looked.eq(&ended),
        "switching back must restore the base look"
    );
}

/// The standing step a look pack replaces, with its art before and after.
struct LookStep {
    figure: Figure,
    step: Step,
    original: MountedFrame,
    replacement: MountedFrame,
}

/// The plain and looked runs after each recorded cut, with how often the replaced step showed.
struct LookRun {
    prior: oracle_record::FrameRecord,
    plain: Production,
    other: Production,
    differences: usize,
}

impl LookRun {
    fn next(self, now: oracle_record::FrameRecord, content: &Content, look: &LookStep) -> Self {
        let Self {
            prior,
            plain: before,
            other: before_other,
            differences,
        } = self;
        let cut = now.index;
        validate_step(&prior.wram, &now.wram).unwrap();
        let frame = input(&prior.wram, content).unwrap();
        let turn = FrameInput {
            borrowed: Borrowed {
                appearance: Some((&frame, sounds_waiting(&prior.wram).unwrap())),
                ..Borrowed::default()
            },
        };
        let mut plain = before.restore_from(&before.save().unwrap()).unwrap();
        let mut other = Production::restore(
            &plain.save().unwrap(),
            before_other.content().clone(),
            Rules::default(),
        )
        .unwrap();
        assert!(plain.save().unwrap().eq(&other.save().unwrap()));
        let shown = replaced_showings(&plain, &other, look);
        assert!(
            plain
                .advance(turn)
                .unwrap()
                .eq(&other.advance(turn).unwrap())
        );
        assert!(plain.state().eq(other.state()));
        assert!(
            actual(&plain.state().appearance.unwrap(), content)
                .unwrap()
                .eq(&expected(&now.wram, content).unwrap()),
            "cut {cut}"
        );
        Self {
            prior: now,
            plain,
            other,
            differences: differences.saturating_add(shown),
        }
    }
}

/// Compares both runs at their current step, and counts the replaced step if it showed.
fn replaced_showings(plain: &Production, other: &Production, look: &LookStep) -> usize {
    let (state, ahead, art) = at_step(plain, look.figure);
    let (paired, next, mounted) = at_step(other, look.figure);
    assert!((state, ahead).eq(&(paired, next)));
    if state.animation.progress.step() == look.step {
        assert!((art, mounted).eq(&(&look.original, &look.replacement)));
        1
    } else {
        assert!(art.eq(mounted));
        0
    }
}
