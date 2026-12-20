use super::*;

fn write(wram: &mut [u8], at: usize, value: u16) {
    wram[at..at.saturating_add(2)].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn admission_ignores_animation_owned_outputs_but_rejects_producer_changes() {
    let mut prior = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    for (at, value) in [(0x0998, 8), (0x0a1c, 1), (0x0a44, 0xe725)] {
        write(&mut prior, at, value);
    }
    let mut current = prior.clone();
    write(&mut current, 0x05b6, 1);
    for at in [0x0a94, 0x0a96, 0x0b3e, 0x0a2c, 0x0a32] {
        write(&mut current, at, 99);
    }
    assert!(validate_step(&prior, &current).is_ok());
    write(&mut current, 0x09a2, 8);
    assert!(matches!(
        validate_step(&prior, &current),
        Err(Outcome::Unsupported { .. })
    ));
    assert!(matches!(
        validate_step(&[], &[]),
        Err(Outcome::DataFailure { .. })
    ));
}

use crate::replay::{played, readers::record, row_cache};
use game::production::{Borrowed, FrameInput, Production, Rules, Selection, System};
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
        (
            Box::new(world),
            Selection::from_fn(|system| system == System::Appearance),
        ),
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
        vec![game::production::FigureClip { figure, clip }],
        content.model.paces().clone(),
        *content.model.pulse_colours(),
    )
    .unwrap()
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn standing_look_changes_only_its_picture_and_tiles_across_restore() {
    let sources = played::tests::sources();
    let mut cache = row_cache(&sources, "samus-input-poses", 450).unwrap();
    let content = Content::load(&sources.rom).unwrap();
    let mut prior = record(&mut cache, 434).unwrap();
    let initial = seed(&prior.wram, &content).unwrap();
    let figure = figure(&prior.wram, &content).unwrap().figure;
    let step = initial.animation.progress.step();
    assert!(initial.animation.progress.time_left() > Frames::LAST);
    let base = content.model.get(figure).unwrap();
    let original = base.frame(step).unwrap();
    let replacement = data::assets::samus::map::MAP
        .iter()
        .filter_map(|entry| {
            content
                .model
                .get(entry.figure())?
                .frame(player::appearance::Step::FIRST)
        })
        .find(|frame| {
            frame.picture.is_some()
                && frame.tiles.is_some()
                && frame.picture != original.picture
                && frame.tiles != original.tiles
        })
        .unwrap();
    let mut changed = base.clone();
    assert_eq!(
        changed.replace_frame(step, replacement.clone()).as_ref(),
        Some(original)
    );
    let mut plain = standing_run(initial, one_figure(&content, figure, base.clone()));
    let mut other = standing_run(initial, one_figure(&content, figure, changed));
    assert_eq!(
        other.restore_from(&plain.save().unwrap()),
        Err(game::production::AdmissionFault::ContentChanged)
    );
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
        other = other.restore_from(&other.save().unwrap()).unwrap();
        let (state, ahead, art) = at_step(&plain, figure);
        let (paired, next, mounted) = at_step(&other, figure);
        assert_eq!((state, ahead), (paired, next));
        if state.animation.progress.step() == step {
            assert_eq!((art, mounted), (original, replacement));
            differences += 1;
        } else {
            assert_eq!(art, mounted);
        }
        assert_eq!(plain.advance(turn).unwrap(), other.advance(turn).unwrap());
        assert_eq!(plain.state(), other.state());
        assert_eq!(
            actual(&plain.state().appearance.unwrap(), &content),
            expected(&now.wram, &content).unwrap(),
            "cut {cut}"
        );
        prior = now;
    }
    assert!((1..16).contains(&differences));
}
