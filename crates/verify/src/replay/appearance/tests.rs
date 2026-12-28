use super::{
    Appearance, AppearanceContent, Content, Frames, actual, expected, input, seed, sounds_waiting,
    validate_step,
};
use crate::replay::tests::write_word;

#[test]
fn admission_ignores_animation_owned_outputs_but_rejects_producer_changes() {
    let mut prior = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    for (at, value) in [(0x0998, 8), (0x0a1c, 1), (0x0a44, 0xe725)] {
        write_word(&mut prior, at, value);
    }
    let mut current = prior.clone();
    write_word(&mut current, 0x05b6, 1);
    for at in [0x0a94, 0x0a96, 0x0b3e, 0x0a2c, 0x0a32] {
        write_word(&mut current, at, 99);
    }
    assert_eq!(
        validate_step(&prior, &current).err(),
        None,
        "validate_step(&prior, &current) must be accepted"
    );
    write_word(&mut current, 0x09a2, 8);
    assert_eq!(
        validate_step(&prior, &current),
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
    assert_eq!(
        plain_content.appearance.paces(),
        &assets.samus_body.clips.paces
    );
    let named = |step: &NamedStep| BodyLook {
        figure: FIGURES.id(&step.figure).unwrap(),
        step: step.step,
    };
    let [change] = pack.replacements.as_array::<1>().expect("one substitution");
    let to = named(&change.target);
    assert_eq!(
        mounted_content.appearance.frame(to),
        plain_content.appearance.frame(named(&change.picture))
    );
    assert_eq!(
        mounted_content.appearance.get(to.figure),
        plain_content.appearance.get(to.figure)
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
    assert_eq!(*run, before, "a refused pack changed the admitted game");
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn standing_look_changes_only_its_picture_and_tiles_across_restore() {
    let sources = played::tests::sources();
    let mut cache = row_cache(&sources, "samus-input-poses", 450).unwrap();
    let content = Content::load(&sources.rom).unwrap();
    let mut prior = record(&mut cache, 434).unwrap();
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
    assert_ne!(replacement.picture, original.picture);
    assert_ne!(replacement.tiles, original.tiles);
    let mut changed = base.clone();
    assert_eq!(
        changed.replace_frame(step, replacement.clone()).as_ref(),
        Some(original)
    );
    let unmodified = standing_run(initial, one_figure(&content, figure, base.clone()));
    let changed_run = standing_run(initial, one_figure(&content, figure, changed));
    assert_eq!(
        changed_run.restore_from(&unmodified.save().unwrap()),
        Err(game::production::AdmissionFault::ContentChanged)
    );
    let mut plain = standing_run(initial, loaded);
    let mut other = plain.clone();
    other.switch_look(Some(&pack)).unwrap();
    reject_pack_edits(&mut other, &pack);
    assert_eq!(plain.save().unwrap(), other.save().unwrap());
    let mut differences = 0;
    for cut in 435..=450 {
        let now = record(&mut cache, cut).unwrap();
        validate_step(&prior.wram, &now.wram).unwrap();
        let frame = input(&prior.wram, &content).unwrap();
        let turn = FrameInput {
            borrowed: Borrowed {
                appearance: Some((&frame, sounds_waiting(&prior.wram).unwrap())),
                ..Borrowed::default()
            },
        };
        plain = plain.restore_from(&plain.save().unwrap()).unwrap();
        other = Production::restore(
            &plain.save().unwrap(),
            other.content().clone(),
            Rules::default(),
        )
        .unwrap();
        assert_eq!(plain.save().unwrap(), other.save().unwrap());
        let (state, ahead, art) = at_step(&plain, figure);
        let (paired, next, mounted) = at_step(&other, figure);
        assert_eq!((state, ahead), (paired, next));
        if state.animation.progress.step() == step {
            assert_eq!((art, mounted), (original, &replacement));
            differences += 1;
        } else {
            assert_eq!(art, mounted);
        }
        assert_eq!(plain.advance(turn).unwrap(), other.advance(turn).unwrap());
        assert_eq!(plain.state(), other.state());
        assert_eq!(
            actual(&plain.state().appearance.unwrap(), &content).unwrap(),
            expected(&now.wram, &content).unwrap(),
            "cut {cut}"
        );
        prior = now;
    }
    assert!((1..16).contains(&differences));
    other.switch_look(None).unwrap();
    assert_eq!(other, plain, "switching back must restore the base look");
}
