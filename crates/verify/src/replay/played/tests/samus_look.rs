use crate::replay::played::tests::seed_world;
use core::ops::Range;

use data::assets::samus::looks::{FIGURES, NamedStep, Pack, Replacement};
use game::production::{self, Production, RoomAdmission, RoomOutput};
use game::state::video::{NmiBatch, Oam, OamEntry, SamusTileUploads, Video};
use player::appearance::{BodyLook, Step};
use render::budget::{Rules, SlotsUsed};
use rooms::doors::{Doors, PassagePublication};

use crate::replay::played::{
    self, Outcome, Run,
    rows::{Playback, Replay, Turn},
};

use super::{RoomFixture, diagnostic};

const ROW: &str = "chain-any-0006-E0B5";
const SEED: u64 = 606;
const LOOK_CUT: u64 = 608;
const SAMUS_TILES: Range<usize> = 0x6000..0x6200;
const CROUCHING: &str = "samus.crouching.right";
const STANDING: &str = "samus.standing.right";

#[test]
#[ignore = "pinned record cache and player ROM"]
fn named_look_changes_the_pending_and_published_played_body() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut seeded, mut rows, seed) = fixture.start(ROW, SEED)?;
    let mut seeded_room = seeded.room_snapshot();
    copy_samus_tiles(
        seeded_room.video.video.memory.vram.as_mut_slice(),
        &seed.vram,
    );
    seeded.admit_room(seeded_room);
    let Installations {
        plain,
        mounted,
        pack,
    } = installations(&fixture.content.assets);
    let plain_station = plain.station().unwrap().clone();
    let mounted_station = mounted.station().unwrap();
    let mut base = station_run(plain_station, seeded);
    let controller = played::seed_controller(&seed)?;
    let mut pending = None;
    let mut replay = Replay::new(Playback::new(
        seed,
        controller,
        SEED.saturating_add(1)..=LOOK_CUT.saturating_add(1),
    ));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        pending = if turn.cut == LOOK_CUT {
            Some(compare_look(&mut base, mounted_station, &pack, turn)?)
        } else {
            pending_turn(&mut base, pending, turn)?
        };
    }
    diagnostic(&format!(
        "PLAYED SAMUS LOOK row={ROW} seed={SEED} target={LOOK_CUT} continued={}",
        LOOK_CUT.saturating_add(1)
    ));
    Ok(())
}

fn station_run(station: RoomAdmission, seeded: Run) -> Run {
    let production = station
        .admit(RoomAdmission::into_room(seeded.production).unwrap())
        .unwrap();
    Run {
        production,
        played: station,
        ..seeded
    }
}

struct Installations {
    plain: Production,
    mounted: Production,
    pack: Pack,
}

fn installations(assets: &data::assets::Content) -> Installations {
    let directory = tempfile::tempdir().unwrap();
    let base = directory.path().join("station.sm-content");
    let look = directory.path().join("standing.sm-look");
    std::fs::write(&base, data::cache::encode(assets).unwrap().as_slice()).unwrap();
    let step = |figure: &str| NamedStep {
        figure: figure.to_owned(),
        step: Step::FIRST,
    };
    let pack = Pack {
        name: "Standing Samus".to_owned(),
        replacements: Vec::from([Replacement {
            target: step(CROUCHING),
            hold: 10,
            picture: step(STANDING),
        }]),
    };
    std::fs::write(&look, canonical::try_to_bytes(&pack).unwrap().as_slice()).unwrap();
    Installations {
        plain: crate::replay::tests::installed_production(&base, None).unwrap(),
        mounted: crate::replay::tests::installed_production(&base, Some(&look)).unwrap(),
        pack,
    }
}

pub(crate) fn check_receivers(
    fixture: &RoomFixture,
    rows: &played::rows::Rows,
) -> Result<Production, Outcome> {
    let Installations {
        plain,
        mut mounted,
        pack,
    } = installations(&fixture.content.assets);
    let at = |cut| &rows.handoff(cut).saved;
    assert!(
        plain.save().unwrap() == mounted.save().unwrap(),
        "plain and mounted saves"
    );
    check_restore_order(fixture, &plain, rows)?;
    let active = check_switched_looks(&plain, &mut mounted, &pack, at(8315));
    check_station_picture(fixture, &plain.restore_from(at(10_769)).unwrap(), &pack)?;
    Ok(active)
}

fn check_restore_order(
    fixture: &RoomFixture,
    plain: &Production,
    rows: &played::rows::Rows,
) -> Result<(), Outcome> {
    use game::production::AdmissionFault;

    let at = |cut| &rows.handoff(cut).saved;
    let reference = production::played::front_end::Rules::REFERENCE;
    let power_on = reference.power_on;
    let wrong = production::played::front_end::Rules {
        power_on: scenes::boot::Rules {
            fade_step: render::light::Levels::new(2).unwrap(),
            ..power_on
        },
        ..reference
    };
    let opening = production::played::front_end::OpeningRules {
        screens: wrong,
        ..production::played::front_end::OpeningRules::REFERENCE
    };
    let wrong_start = Production::start(&fixture.content.assets, opening).unwrap();
    let mut later = plain.restore_from(at(13_311)).unwrap();
    assert_ne!(later.blackout(), None);
    for cut in [13_311, 8506, 8315, 8314, 7512, 568] {
        let saved = at(cut);
        assert_eq!(
            wrong_start.restore_from(saved).err(),
            Some(AdmissionFault::RulesChanged)
        );
        let cold = plain.restore_from(saved).unwrap();
        later = later.restore_from(saved).unwrap();
        assert!(cold == later, "restore backwards at {cut}");
        assert!(&cold.save().unwrap() == saved, "fresh receiver at {cut}");
    }
    played::explosion::check_escape_receivers(plain, &wrong_start, at(13_311))
}

fn shown(run: &Production) -> player::appearance::MountedFrame {
    use game::production::SceneContent;
    let room = run
        .content()
        .scene
        .as_ref()
        .and_then(SceneContent::played)
        .expect("not in the station");
    let current = run.station().unwrap().content();
    assert!(room == current, "the station plays the scene's content");
    current.appearance.frame(look(CROUCHING)).unwrap().clone()
}

fn check_switched_looks(
    plain: &Production,
    mounted: &mut Production,
    pack: &Pack,
    saved: &production::SavedProduction,
) -> Production {
    let mut active = plain.restore_from(saved).unwrap();
    let original = shown(&active);
    let expected = plain
        .station()
        .unwrap()
        .content()
        .appearance
        .frame(look(STANDING))
        .unwrap()
        .clone();
    assert!(original != expected, "standing and crouching station looks");
    assert!(
        shown(&mounted.restore_from(saved).unwrap()) == expected,
        "mounted restore shows the replacement"
    );
    active.switch_look(Some(pack)).unwrap();
    assert!(
        shown(&active) == expected,
        "switched look shows the replacement"
    );
    assert!(
        &active.save().unwrap() == saved,
        "switched look keeps the save"
    );
    check_refused_look(&mut active, pack, saved, &expected);
    check_cleared_look(&mut active, mounted, saved, &original);
    active
}

fn check_cleared_look(
    active: &mut Production,
    mounted: &mut Production,
    saved: &production::SavedProduction,
    original: &player::appearance::MountedFrame,
) {
    active.switch_look(None).unwrap();
    assert!(
        &shown(active) == original,
        "cleared look shows the original"
    );
    mounted.switch_look(None).unwrap();
    assert!(
        &shown(&mounted.restore_from(saved).unwrap()) == original,
        "cleared mounted restore shows the original"
    );
    assert!(
        &active.save().unwrap() == saved,
        "cleared look keeps the save"
    );
}

fn check_refused_look(
    active: &mut Production,
    pack: &Pack,
    saved: &production::SavedProduction,
    expected: &player::appearance::MountedFrame,
) {
    use data::assets::samus::looks::Fault;
    let invalid = changed_hold(pack);
    assert_eq!(
        active.switch_look(Some(&invalid)),
        Err(Fault::ChangedHold(
            invalid
                .replacements
                .first()
                .expect("a changed replacement")
                .target
                .clone()
        ))
    );
    assert!(
        &shown(active) == expected,
        "refused look keeps the replacement"
    );
    assert!(
        &shown(&active.restore_from(saved).unwrap()) == expected,
        "restore keeps the replacement"
    );
}

fn changed_hold(pack: &Pack) -> Pack {
    let (first, rest) = pack.replacements.split_first().unwrap();
    Pack {
        name: pack.name.clone(),
        replacements: core::iter::once(Replacement {
            hold: 11,
            ..first.clone()
        })
        .chain(rest.iter().cloned())
        .collect(),
    }
}

fn check_station_picture(
    fixture: &RoomFixture,
    origin: &Production,
    pack: &Pack,
) -> Result<(), Outcome> {
    let (mut run, mut rows, previous) = fixture.start(ROW, SEED)?;
    let controller = played::seed_controller(&previous)?;
    let plain = origin.clone();
    let mut switched = origin.clone();
    switched.switch_look(Some(pack)).unwrap();
    let invalid = changed_hold(pack);
    assert_eq!(
        switched.switch_look(Some(&invalid)).ok(),
        None,
        "switched.switch_look(Some(&invalid)) must be refused"
    );
    let restored = switched.restore_from(&plain.save().unwrap()).unwrap();
    let mut looks = StationLooks {
        plain,
        switched,
        restored,
    };
    let mut replay = Replay::new(Playback::new(previous, controller, SEED + 1..=LOOK_CUT + 1));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        if turn.cut >= LOOK_CUT {
            looks.advance(&mut run, turn)?;
            looks.compare_pictures(turn.cut)?;
        }
    }
    Ok(())
}

struct StationLooks {
    plain: Production,
    switched: Production,
    restored: Production,
}

impl StationLooks {
    fn advance(&mut self, run: &mut Run, turn: &Turn) -> Result<(), Outcome> {
        use game::production::SceneFrame;
        run.replace_production(self.plain.clone());
        let passing = run.room_work(turn)?;
        let input = SceneFrame::Station {
            pad: turn.controller.pad(),
            passing: &passing,
        };
        let _ = self.plain.advance(input.into()).unwrap();
        let changed = self.switched.advance(input.into()).unwrap();
        assert!(
            changed == self.restored.advance(input.into()).unwrap(),
            "restored station output at cut {}",
            turn.cut
        );
        assert!(
            self.switched == self.restored,
            "restored station at cut {}",
            turn.cut
        );
        Ok(())
    }

    fn compare_pictures(&mut self, cut: u64) -> Result<(), Outcome> {
        let base = played::room(&self.plain)?;
        let other = played::room(&self.switched)?;
        assert_eq!(base.clock, other.clock);
        assert_eq!(
            base.state.samus.held().body_look(),
            other.state.samus.held().body_look()
        );
        let base_video = &base.video.video;
        let other_video = &other.video.video;
        if cut == LOOK_CUT {
            assert!(vram(base_video) != vram(other_video), "station body tiles");
            assert!(
                base_video.memory.oam != other_video.memory.oam,
                "station picture"
            );
            let saved = self.switched.save().unwrap();
            self.restored = self.restored.restore_from(&saved).unwrap();
            assert!(
                self.plain.restore_from(&saved).unwrap().save().unwrap() == saved,
                "fresh receiver save at look cut {LOOK_CUT}"
            );
        } else {
            assert!(
                base_video.memory.oam == other_video.memory.oam,
                "next station picture"
            );
        }
        Ok(())
    }
}

struct PendingLook<T> {
    plain_pending: T,
    mounted_pending: T,
}

impl PendingLook<Run<'_>> {
    const fn borrowed(&self) -> PendingLook<&Run<'_>> {
        PendingLook {
            plain_pending: &self.plain_pending,
            mounted_pending: &self.mounted_pending,
        }
    }
}

fn mounted_look(
    origin: &Production,
    admission: &RoomAdmission,
    pack: &Pack,
    saved: &production::SavedProduction,
) -> Production {
    let installed = admission
        .admit(RoomAdmission::into_room(origin.clone()).unwrap())
        .unwrap();
    assert!(
        saved == &installed.save().unwrap(),
        "the mounted look changed the checkpoint"
    );
    let mut switched = origin.clone();
    switched.switch_look(Some(pack)).unwrap();
    assert!(
        switched == installed,
        "in-place switch differs from the installed look"
    );
    assert!(
        &switched.save().unwrap() == saved,
        "in-place switch changes stored world"
    );
    switched.restore_from(saved).unwrap()
}

fn compare_look<'a>(
    base: &mut Run<'a>,
    admission: &RoomAdmission,
    pack: &Pack,
    turn: &Turn,
) -> Result<PendingLook<Run<'a>>, Outcome> {
    let origin = base.clone();
    let saved = origin.production.save().unwrap();
    let mut mounted = Run {
        production: mounted_look(&origin.production, admission, pack, &saved),
        ..origin.clone()
    };
    let recorded = turn.advance(base)?;
    let base_span = recorded_span(base, &recorded, turn)?;
    let mut pending = PendingLook {
        plain_pending: origin.clone(),
        mounted_pending: mounted.clone(),
    };
    let step = room_step(&origin, &mut pending.plain_pending, turn)?;
    let published_span = publish_mounted(base, &mut mounted, &step, &recorded.outputs)?;
    prepare_held(step, &mut pending, &published_span)?;
    let spans = LookSpans {
        base_span,
        published_span,
    };
    check_oam(base, &mounted, &pending.mounted_pending, spans)?;
    check_vram(&origin, base, &mounted, &pending.borrowed())?;
    check_published_restore(&base.production, &mounted.production);
    let back = Recorded {
        turn,
        saved,
        output: recorded,
    };
    returned_look(origin, base, pending, &back)
}

fn recorded_span(
    base: &Run,
    recorded: &played::TurnOutput,
    turn: &Turn,
) -> Result<Range<usize>, Outcome> {
    assert_ne!(recorded.fields.iter().position(is_prepared_field), None);
    let base_span = recorded
        .outputs
        .samus_body
        .clone()
        .expect("body span in the recorded cut");
    assert_eq!(base.view()?.state.samus.held().body_look(), look(CROUCHING));
    assert!(
        vram(base.video()?) == samus_tiles(&turn.current.vram),
        "recorded Samus VRAM at cut {LOOK_CUT}"
    );
    Ok(base_span)
}

struct RoomStep<'turn> {
    turn: &'turn Turn,
    inputs: production::played::Inputs,
    passing: production::played::passage::Passing,
    hud: production::played::HudFrame,
}

fn room_step<'turn>(
    origin: &Run,
    plain_pending: &mut Run,
    turn: &'turn Turn,
) -> Result<RoomStep<'turn>, Outcome> {
    assert_eq!(origin.view()?.state.passage.doors, Doors::Play);
    let inputs = origin.room_inputs(turn, &Doors::Play)?;
    let passing = plain_pending.room_work(turn)?;
    let hud = played::hud::frame(&origin.room.as_ref().unwrap().hud, turn.controller);
    assert_eq!(passing.timing.publishes, PassagePublication::Publishes);
    Ok(RoomStep {
        turn,
        inputs,
        passing,
        hud,
    })
}

fn publish_mounted(
    base: &Run,
    mounted: &mut Run,
    step: &RoomStep<'_>,
    base_output: &production::played::Outputs,
) -> Result<Range<usize>, Outcome> {
    let publication = mounted.advance_room(
        production::played::Frame {
            inputs: &step.inputs,
            passing: &step.passing,
            hud: step.hud,
        },
        step.turn,
    )?;
    assert_eq!(publication.blackout, None);
    let mut published = publication.room;
    let published_span = published.samus_body.take().unwrap();
    published.samus_body.clone_from(&base_output.samus_body);
    published
        .station
        .attached_ridley_door
        .clone_from(&base_output.station.attached_ridley_door);
    assert!(base_output == &published, "events at cut {LOOK_CUT}");
    same_gameplay(base, mounted, LOOK_CUT);
    Ok(published_span)
}

fn prepare_held(
    RoomStep {
        turn,
        inputs,
        passing,
        hud,
    }: RoomStep<'_>,
    pending: &mut PendingLook<Run>,
    published_span: &Range<usize>,
) -> Result<(), Outcome> {
    let production::played::passage::Passing { timing, admitted } = passing;
    let held = production::played::passage::Passing {
        timing: production::played::passage::Timing {
            publishes: PassagePublication::Held,
            ..timing
        },
        admitted,
    };
    let prepare = production::played::Frame {
        inputs: &inputs,
        passing: &held,
        hud,
    };
    let _ = pending.plain_pending.advance_room(prepare, turn)?;
    let RoomOutput { room: prepared, .. } = pending.mounted_pending.advance_room(prepare, turn)?;
    assert_eq!(prepared.samus_body.as_ref(), Some(published_span));
    same_gameplay(&pending.plain_pending, &pending.mounted_pending, LOOK_CUT);
    Ok(())
}

struct Recorded<'turn> {
    turn: &'turn Turn,
    saved: production::SavedProduction,
    output: played::TurnOutput,
}

fn returned_look<'a>(
    origin: Run<'a>,
    base: &Run,
    PendingLook {
        plain_pending,
        mounted_pending,
    }: PendingLook<Run<'a>>,
    back: &Recorded<'_>,
) -> Result<PendingLook<Run<'a>>, Outcome> {
    let switched = Run {
        production: switched_off(&origin.production, &mounted_pending.production),
        ..mounted_pending
    };
    let mut returned = Run {
        production: switched.production.restore_from(&back.saved).unwrap(),
        ..origin
    };
    assert!(
        back.turn.advance(&mut returned)? == back.output,
        "the returned run replays the recorded fields at cut {LOOK_CUT}"
    );
    assert!(
        returned.room() == base.room(),
        "return to base at cut {LOOK_CUT}"
    );
    Ok(PendingLook {
        plain_pending,
        mounted_pending: switched,
    })
}

fn switched_off(origin: &Production, mounted: &Production) -> Production {
    let pending = mounted.save().unwrap();
    let mut restored = mounted.restore_from(&pending).unwrap();
    let plain_restore = origin.restore_from(&pending).unwrap();
    restored.switch_look(None).unwrap();
    assert!(
        restored == plain_restore,
        "switching off changed the saved pending picture"
    );
    assert!(
        restored.save().unwrap() == pending,
        "restore lost the saved pending picture"
    );
    restored
}

fn check_published_restore(
    base: &game::production::Production,
    mounted: &game::production::Production,
) {
    let post_publication = mounted.save().unwrap();
    let with_look = mounted.restore_from(&post_publication).unwrap();
    let without_look = base.restore_from(&post_publication).unwrap();
    for restored in [with_look, without_look] {
        assert!(
            seed_world(&restored) == seed_world(mounted),
            "published look changes on restore"
        );
        assert!(
            restored.save().unwrap() == post_publication,
            "published checkpoint changes on restore"
        );
    }
}

struct LookSpans {
    base_span: Range<usize>,
    published_span: Range<usize>,
}

fn check_oam(
    base: &Run,
    mounted: &Run,
    pending: &Run,
    LookSpans {
        base_span,
        published_span: mounted_span,
    }: LookSpans,
) -> Result<(), Outcome> {
    let live = base.view()?;
    let expected = standing_batch(base, &live, base_span.start);
    let span = base_span.start..usize::from(expected.sprites.used.count());
    let expected_pieces = pieces(&expected.oam, span.clone());
    assert!(
        expected_pieces != pieces(&live.video.video.batch.oam, base_span),
        "the replacement must change the Samus body"
    );
    assert_eq!(
        mounted_span, span,
        "replacement pending Samus OAM span at cut {LOOK_CUT}"
    );
    assert!(
        expected_pieces == pieces(&pending.video()?.batch.oam, span.clone()),
        "replacement pending Samus OAM at cut {LOOK_CUT}"
    );
    assert!(
        expected_pieces == pieces(&mounted.video()?.memory.oam, span),
        "replacement published Samus OAM at cut {LOOK_CUT}"
    );
    Ok(())
}

fn standing_batch(base: &Run, live: &played::Room<'_>, start: usize) -> NmiBatch {
    let current_drawing = live
        .state
        .samus
        .held()
        .body_drawing(live.state.camera.position(), None);
    let drawing = player::appearance::BodyDrawing {
        look: look(STANDING),
        ..current_drawing
    };
    let mut expected = NmiBatch {
        sprites: render::budget::Cursor {
            rules: render::budget::Rules::REFERENCE,
            used: SlotsUsed::restore(Rules::REFERENCE, u16::try_from(start).unwrap()).unwrap(),
        },
        ..NmiBatch::default()
    };
    let frame = base.played.content().mounted_frame(drawing.look);
    for group in drawing.picture(frame).unwrap() {
        expected
            .append_sprite_request(
                &data::assets::actors::BASE_COLOURS,
                &group.sprite_group().unwrap().request(),
            )
            .unwrap();
    }
    expected
}

fn standing_upload(base: &Run) -> SamusTileUploads {
    let tiles = base
        .played
        .content()
        .appearance
        .frame(look(STANDING))
        .unwrap()
        .tiles
        .unwrap();
    SamusTileUploads {
        top: Some(tiles.top),
        bottom: tiles.bottom,
    }
}

fn uploaded_video(live_before: &Video, upload: SamusTileUploads, base: &Run) -> Video {
    let before = live_before.clone();
    let batch = before.batch;
    let mut expected = Video {
        batch: NmiBatch {
            samus_tiles: upload,
            ..batch
        },
        ..before
    };
    expected
        .transfer_samus_tiles(base.played.content().samus_uploads.as_ref().unwrap())
        .unwrap();
    expected
}

fn check_pending_upload(
    pending: &Video,
    plain_pending: &Run,
    expected_upload: SamusTileUploads,
) -> Result<(), Outcome> {
    assert_eq!(
        pending.batch.samus_tiles, expected_upload,
        "replacement pending Samus tiles at cut {LOOK_CUT}"
    );
    assert_ne!(
        pending.batch.samus_tiles,
        plain_pending.video()?.batch.samus_tiles
    );
    Ok(())
}

fn check_vram(
    origin: &Run,
    base: &Run,
    mounted: &Run,
    PendingLook {
        plain_pending,
        mounted_pending,
    }: &PendingLook<&Run>,
) -> Result<(), Outcome> {
    let expected_upload = standing_upload(base);
    let pending = mounted_pending.video()?;
    check_pending_upload(pending, plain_pending, expected_upload)?;
    let live_before = origin.video()?;
    assert!(
        pending.memory.oam == live_before.memory.oam && vram(pending) == vram(live_before),
        "the held cut published Samus art"
    );

    let expected = uploaded_video(live_before, expected_upload, base);
    assert!(
        vram(&expected) != vram(base.video()?),
        "the replacement must change Samus tiles"
    );
    let published = mounted.video()?;
    assert!(
        vram(published) == vram(&expected),
        "replacement published Samus VRAM at cut {LOOK_CUT}"
    );
    assert_eq!(
        published.batch.samus_tiles,
        SamusTileUploads::default(),
        "stale Samus tiles at cut {LOOK_CUT}"
    );
    Ok(())
}

fn pending_turn<'a>(
    base: &mut Run<'_>,
    pending: Option<PendingLook<Run<'a>>>,
    turn: &Turn,
) -> Result<Option<PendingLook<Run<'a>>>, Outcome> {
    let _ = turn.advance(base)?;
    pending
        .map(|mut look| continue_pending(&mut look, turn).map(|()| look))
        .transpose()
}

fn continue_pending(look: &mut PendingLook<Run>, turn: &Turn) -> Result<(), Outcome> {
    let PendingLook {
        plain_pending: plain,
        mounted_pending: mounted,
    } = look;
    assert!(
        turn.advance(plain)? == turn.advance(mounted)?,
        "continued outputs at cut {}",
        turn.cut
    );
    same_gameplay(plain, mounted, turn.cut);
    let plain_video = plain.video()?;
    let mounted_video = mounted.video()?;
    assert!(
        plain_video.memory.oam == mounted_video.memory.oam
            && vram(plain_video) == vram(mounted_video),
        "stale pending Samus art at cut {}",
        turn.cut
    );
    assert_eq!(mounted_video.batch.samus_tiles, SamusTileUploads::default());
    Ok(())
}

fn look(figure: &str) -> BodyLook {
    BodyLook {
        figure: FIGURES.id(figure).unwrap(),
        step: Step::FIRST,
    }
}

impl Run<'_> {
    fn video(&self) -> Result<&Video, Outcome> {
        Ok(&self.view()?.video.video)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct SpriteObservation {
    entry: OamEntry,
    high_bits: u8,
}

fn pieces(oam: &Oam, span: Range<usize>) -> Vec<SpriteObservation> {
    span.map(|slot| piece(oam, slot)).collect()
}

fn piece(oam: &Oam, slot: usize) -> SpriteObservation {
    let shift = (slot % 4).wrapping_mul(2);
    SpriteObservation {
        entry: oam.low.get(slot).copied().expect("a low OAM slot"),
        high_bits: (oam.high.get(slot / 4).expect("a high OAM byte") >> shift) & 3,
    }
}

fn vram(video: &Video) -> &[u16] {
    samus_tiles(video.memory.vram.as_slice())
}

fn samus_tiles(vram: &[u16]) -> &[u16] {
    vram.get(SAMUS_TILES).expect("VRAM holds Samus's tiles")
}

fn copy_samus_tiles(vram: &mut [u16], seed: &[u16]) {
    vram.get_mut(SAMUS_TILES)
        .expect("VRAM holds Samus's tiles")
        .copy_from_slice(samus_tiles(seed));
}

fn same_gameplay(base: &Run, other: &Run, cut: u64) {
    let without_video = |run: &Run| game::State {
        video: None,
        ..seed_world(&run.production)
    };
    assert!(
        without_video(base) == without_video(other),
        "gameplay, animation or frame clock at cut {cut}"
    );
}

fn is_prepared_field(field: &crate::replay::compare::Observation) -> bool {
    field.field == "samus-oam.prepared"
}
