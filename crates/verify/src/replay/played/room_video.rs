#[cfg(test)]
use super::rows::RowLocation;
#[cfg(test)]
use crate::replay::played::ReplayStop;
#[cfg(test)]
use crate::replay::played::rows::Playback;

mod picture;
mod witnesses;
#[cfg(test)]
use crate::replay::sprites::{oam_bytes, packed_oam};
use game::production::played::room_video::StandardObjects;
pub(crate) use witnesses::{Lane, Picture, RoomVideoWitnesses};

#[cfg(test)]
use super::{open_rows, read_lock, seed_controller, tests::sources};
use game::production::played::{
    arrival::Readiness,
    room_video::{EnemyStaging, RoomVideo},
};
#[cfg(test)]
use import::rom::Rom;
use oracle_record::FrameRecord;

use super::{Observation, Outcome};
use data::assets::shaft::PlatformTile;
#[cfg(test)]
use game::production::played::room_video::ShaftOverlay;
use game::state::video::Video;
use picture::{
    BorrowedArt, ShaftDraw, ShaftSprite, compare_arrival_hud, compare_borrowed_draw_art,
    compare_shaft_backdrop,
};

pub(super) struct Fields<'a> {
    pub(super) expected: &'a mut Vec<Observation>,
    pub(super) actual: &'a mut Vec<Observation>,
}

const ENEMY_STAGING_WRAM: core::ops::Range<usize> = 0x7000..0x9800;

pub(crate) fn admit_enemy_staging(wram: &[u8]) -> Option<EnemyStaging> {
    if wram.get(ENEMY_STAGING_WRAM)?.iter().all(|&byte| byte == 0) {
        Some(EnemyStaging::Cleared)
    } else {
        None
    }
}

#[cfg(test)]
pub(super) fn rom_words_match(bytes: &[u8], words: &[u16]) -> bool {
    words
        .iter()
        .copied()
        .flat_map(u16::to_le_bytes)
        .eq(bytes.iter().copied())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_sprite_strips_match_rom_and_native_publication() -> Result<(), Outcome> {
    use super::{Run, ordinary};

    let sources = sources();
    let content = ordinary::Content::load(&sources.rom)?;
    let strips = arrival_strips(content.rom.lorom());
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival")?;
    let seed = rows.record(0)?;
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut run = Run::from_record(&seed, &content, &witnesses)?;
    let mut prior = seed;
    for strip in strips {
        let ArrivalStrip { first, cut, .. } = strip;
        let controller = seed_controller(&prior)?;
        assert_eq!(
            run.through(&mut rows, Playback::new(prior, controller, first..=cut))?,
            ReplayStop::expected_end(cut.saturating_sub(first).saturating_add(1))
        );
        prior = rows.record(cut)?;
        assert!(
            rom_words_match(&strip.image, prior.vram.get(strip.range.clone()).unwrap()),
            "native strip at {cut}"
        );
        let played = &run.view()?.video.video.memory.vram;
        let actual = played.as_slice().get(strip.range).expect("published strip");
        assert!(
            rom_words_match(&strip.image, actual),
            "published strip at {cut}"
        );
    }
    let controller = seed_controller(&prior)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 192..=222))?,
        ReplayStop::expected_end(31)
    );
    Ok(())
}

#[cfg(test)]
struct ArrivalStrip {
    first: u64,
    cut: u64,
    range: std::ops::Range<usize>,
    image: Vec<u8>,
}

#[cfg(test)]
fn arrival_strips(rom: import::rom::Lorom<'_>) -> [ArrivalStrip; 2] {
    use import::rom::RomAddress;
    let word = rom.read(RomAddress::new(0x90, 0xc3b1), 2).unwrap();
    let beam = u16::from_le_bytes(word.try_into().unwrap());
    let tiles = rom.read(RomAddress::new(0x9a, beam), 0x100).unwrap();
    let overlay = rom.read(RomAddress::new(0xb0, 0xc400), 0x400).unwrap();
    [
        ArrivalStrip {
            first: 1,
            cut: 86,
            range: 0x6300..0x6380,
            image: tiles.to_vec(),
        },
        ArrivalStrip {
            first: 87,
            cut: 191,
            range: 0x7000..0x7200,
            image: overlay.to_vec(),
        },
    ]
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_beam_cut_accepts_channel_residue_and_rejects_changed_art() -> Result<(), Outcome> {
    use super::rows::Turn;
    use game::production::RoomAdmission;
    use std::sync::Arc;

    const CUT: u64 = 86;
    const FIELD: &str = "room-video.beam-tiles";
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=CUT - 1))?,
        ReplayStop::expected_end(CUT - 1),
    );
    let previous = rows.record(CUT - 1)?;
    let current = rows.record(CUT)?;
    let place = rows.place(CUT)?;
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous: &previous,
        current: &current,
        cut: CUT,
        place: place.borrowed(),
    };
    let mut alternate = run.clone();
    let mut faulty = run.clone();
    let baseline = turn.fields(&mut run)?;
    compare_beam_upload(&run.view()?.video.video, &current, CUT)?;

    let mut with_residue = current.clone();
    with_residue.ppu.dma[1][2] ^= 1;
    let residual_turn = Turn {
        current: &with_residue,
        ..turn
    };
    let fields = residual_turn.fields(&mut alternate)?;
    assert!(
        fields == baseline,
        "same observations with a different channel byte"
    );
    assert!(Turn::is_same_room(&alternate, &run));

    let mut changed = faulty.played.content().clone();
    let graphics = Arc::make_mut(changed.graphics.as_mut().unwrap());
    graphics.beam.0[0].0[0][0] ^= 1;
    faulty.played = RoomAdmission::new(changed, faulty.played.rules().clone()).unwrap();
    let snapshot = RoomAdmission::into_room(faulty.production).unwrap();
    faulty.production = faulty.played.admit(snapshot).unwrap();
    let _ = turn.fields(&mut faulty)?;
    assert_eq!(
        compare_beam_upload(&faulty.view()?.video.video, &current, CUT),
        Err(Outcome::Difference {
            cut: CUT,
            field: FIELD.into()
        }),
    );
    Ok(())
}

#[cfg(test)]
fn compare_beam_upload(video: &Video, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let beam = 0x6300..0x6380;
    if video.memory.vram.as_slice().get(beam.clone()) == record.vram.get(beam) {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "room-video.beam-tiles".into(),
        })
    }
}

#[cfg(test)]
#[track_caller]
fn has_native_vram(video: &Video, native: &FrameRecord, window: std::ops::Range<usize>) -> bool {
    video
        .memory
        .vram
        .as_slice()
        .get(window.clone())
        .expect("played VRAM window")
        == native.vram.get(window).expect("native VRAM window")
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_overlay_placement_publishes_its_complete_strip() {
    let sources = sources();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let art = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .shaft;
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "chain-any-0010-DF8D").unwrap();
    let prior = rows.record(224).unwrap();
    let placed = rows.record(225).unwrap();
    let mut video = Video::default();
    video.memory.vram = prior.vram.to_vec().try_into().unwrap();
    let before = video.clone();
    let strip = 0x7000..0x7200;

    let matches = prior.vram.get(strip.clone()).expect("prior strip")
        != placed.vram.get(strip.clone()).expect("placed strip");
    assert!(matches, "native strip changed");
    assert_eq!(ShaftOverlay::publish(&mut video, art), Some(()));
    let strip_matches = has_native_vram(&video, &placed, strip.clone());
    assert!(strip_matches, "published strip");
    let source = rom
        .lorom()
        .read(import::rom::RomAddress::new(0xb0, 0xc400), 0x400)
        .unwrap();
    assert!(
        rom_words_match(
            source,
            video.memory.vram.as_slice().get(strip.clone()).unwrap()
        ),
        "ROM strip"
    );
    check_outside_strip(&video, &before, strip);
}

#[cfg(test)]
fn check_outside_strip(video: &Video, before: &Video, strip: std::ops::Range<usize>) {
    let actual = video.memory.vram.as_slice();
    let previous_vram = before.memory.vram.as_slice();
    let prefix_matches = actual.get(..strip.start).expect("played prefix")
        == previous_vram.get(..strip.start).expect("previous prefix");
    assert!(prefix_matches, "prefix retained");
    let suffix_matches = actual.get(strip.end..).expect("played suffix")
        == previous_vram.get(strip.end..).expect("previous suffix");
    assert!(suffix_matches, "suffix retained");
    assert!(video.batch == before.batch, "pending batch retained");
    assert!(video.committed == before.committed, "registers retained");
    assert!(video.memory.cgram == before.memory.cgram && video.memory.oam == before.memory.oam);
}

pub(super) fn compare(
    room: &RoomVideo,
    station: &game::production::played::station::State,
    frame: &super::Frame<'_>,
    Fields { expected, actual }: Fields<'_>,
) -> Result<(), super::Outcome> {
    let trace = frame.witnesses.room_video()?;
    if trace.overlay_placement.contains(frame.place) && !station.shaft_overlay() {
        Err(super::Outcome::Difference {
            cut: frame.cut,
            field: "room-video.shaft-overlay-placement".into(),
        })
    } else {
        compare_placed(room, frame, trace, Fields { expected, actual })
    }
}

fn compare_placed(
    room: &RoomVideo,
    frame: &super::Frame<'_>,
    trace: &RoomVideoWitnesses,
    Fields { expected, actual }: Fields<'_>,
) -> Result<(), super::Outcome> {
    compare_shaft_picture(room, frame, trace, Fields { expected, actual })?;
    if trace.shaft_backdrop.contains(frame.place) {
        compare_shaft_backdrop(&room.video, frame.current, frame.cut)?;
    }
    if trace.shaft_transform.contains(frame.place) {
        let crate::replay::compare::ObservationLanes {
            expected: native,
            actual: published,
        } = crate::replay::shaft_entry::affine_publication(frame.current, &room.video.committed)?;
        expected.push(native);
        actual.push(published);
        if room.standard_objects().is_some() {
            compare_shaft_bg2_scroll(&room.video, frame.current, frame.cut)?;
        }
    }
    if frame.witnesses.front_end()?.is_hud_visible(frame.place) {
        compare_arrival_hud(&room.video, frame.current, frame.cut)?;
    }
    compare_standard_art(room, frame, trace)?;
    compare_arrival(room, frame, Fields { expected, actual })
}

fn compare_standard_art(
    room: &RoomVideo,
    frame: &super::Frame,
    trace: &RoomVideoWitnesses,
) -> Result<(), Outcome> {
    match standard_art(room, frame, trace) {
        Some(art) => compare_borrowed_draw_art(&room.video, frame.current, frame.cut, art),
        None => Ok(()),
    }
}

fn standard_art(
    room: &RoomVideo,
    frame: &super::Frame,
    trace: &RoomVideoWitnesses,
) -> Option<BorrowedArt> {
    if room.standard_objects() == Some(StandardObjects::Published) {
        published_art(room, frame, trace)
    } else {
        None
    }
}

fn published_art(
    room: &RoomVideo,
    frame: &super::Frame,
    trace: &RoomVideoWitnesses,
) -> Option<BorrowedArt> {
    if trace.calm_sprites.contains(frame.place) {
        Some(BorrowedArt::Arrival(room.video.committed.objects))
    } else if trace.ridley_sprites.contains(frame.place) {
        Some(BorrowedArt::RidleyDoorway)
    } else {
        None
    }
}

pub(crate) fn compare_shaft_bg2_scroll(
    video: &Video,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let [_, pending, ..] = video.batch.registers.scroll;
    if shaft_back_offset([pending.x, pending.y]) == shaft_back_offset(prepared_back_scroll(record)?)
    {
        compare_live_scroll(video, record, cut)
    } else {
        Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-bg2-prepared".into(),
        })
    }
}

fn compare_live_scroll(video: &Video, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let [_, live, ..] = video.committed.scroll;
    let [_, native, ..] = record.ppu.bg_scroll;
    if shaft_back_offset([live.x, live.y]) == shaft_back_offset(native) {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-bg2-scroll".into(),
        })
    }
}

pub(super) const fn shaft_back_offset([x, y]: [u16; 2]) -> [u16; 2] {
    [x % 512, y % 256]
}

pub(crate) fn prepared_back_scroll(record: &FrameRecord) -> Result<[u16; 2], Outcome> {
    let [x, y] = [0xb5, 0xb7].map(|offset| {
        super::word(
            &record.wram,
            crate::source::WramWord {
                name: "shaft BG2 scroll",
                offset,
            },
        )
    });
    Ok([x?, y?])
}

#[derive(serde::Serialize)]
enum GraphicsProgress {
    Waiting,
    Ready,
}

struct ArrivalGraphics {
    milestone: GraphicsMilestone,
    progress: GraphicsProgress,
}

enum GraphicsMilestone {
    CommonBackground,
    CommonObjects,
    EnemyArt,
}

impl GraphicsMilestone {
    const fn field(&self) -> &'static str {
        match self {
            Self::CommonBackground => "room-video.common-background-ready",
            Self::CommonObjects => "room-video.common-objects-ready",
            Self::EnemyArt => "room-video.enemy-art-staged",
        }
    }
}

fn arrival_graphics(room: &RoomVideo, start: Readiness) -> Option<ArrivalGraphics> {
    use GraphicsProgress::{Ready, Waiting};
    match start {
        Readiness::StandardBackground => Some(ArrivalGraphics {
            milestone: GraphicsMilestone::CommonBackground,
            progress: if room.standard_objects() == Some(StandardObjects::Loading) {
                Ready
            } else {
                Waiting
            },
        }),
        Readiness::StandardObjectsFinished => Some(ArrivalGraphics {
            milestone: GraphicsMilestone::CommonObjects,
            progress: if room.standard_objects() == Some(StandardObjects::Published) {
                Ready
            } else {
                Waiting
            },
        }),
        Readiness::RoomEffects => Some(ArrivalGraphics {
            milestone: GraphicsMilestone::EnemyArt,
            progress: match room.staged_enemy_tiles() {
                Some(_) => Ready,
                None => Waiting,
            },
        }),
        Readiness::NotYet
        | Readiness::BeamGraphics
        | Readiness::EnemyGraphics
        | Readiness::EnemyActors
        | Readiness::FinalMusicWait
        | Readiness::Ready => None,
    }
}

fn compare_arrival(
    room: &RoomVideo,
    frame: &super::Frame<'_>,
    Fields { expected, actual }: Fields<'_>,
) -> Result<(), Outcome> {
    let &super::Frame {
        previous,
        current,
        cut,
        passing,
        ..
    } = frame;
    if let Some(ArrivalGraphics {
        milestone,
        progress,
    }) = arrival_graphics(room, passing.admitted.start)
    {
        ComparedField {
            cut,
            field: milestone.field(),
        }
        .record(
            &GraphicsProgress::Ready,
            &progress,
            Fields { expected, actual },
        )?;
    }
    if let Some(words) = super::arrival::enemy_tiles_written(previous, current)? {
        expected.push(enemy_upload_progress(words, cut)?);
        let uploaded = room.uploaded_enemy_tiles().unwrap_or_default();
        actual.push(enemy_upload_progress(uploaded.len(), cut)?);
    }
    Ok(())
}

fn enemy_upload_progress(words: usize, cut: u64) -> Result<Observation, Outcome> {
    const FIELD: &str = "room-video.enemy-art-upload-progress";
    let transfers =
        i64::try_from(words / 0x400).map_err(|_| super::data_failure(Some(cut), FIELD))?;
    Ok(Observation::quantity(FIELD, transfers))
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_produces_standard_background_before_hud() {
    let row = "any-ceres-arrival";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=1))
            .unwrap(),
        ReplayStop::expected_end(1)
    );
    assert!(run.view().unwrap().video.standard_bg3().is_none());
    let prior = rows.record(1).unwrap();
    let prior_controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, prior_controller, 2..=2))
            .unwrap(),
        ReplayStop::expected_end(1)
    );
    let written = run.view().unwrap().video.standard_bg3().unwrap().to_vec();
    let sampled = rows.record(2).unwrap();
    let matches = written == sampled.vram.get(0x4000..0x4800).expect("native BG3 words");
    assert!(matches, "standard BG3 native words");
    let video = run.view().unwrap().video;
    assert_eq!(video.standard_objects(), Some(StandardObjects::Loading));

    let sampled_controller = seed_controller(&sampled).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(sampled, sampled_controller, 3..=85)
        )
        .unwrap(),
        ReplayStop::expected_end(83)
    );
    let active_video = run.view().unwrap().video;
    assert_eq!(
        active_video.standard_objects(),
        Some(StandardObjects::Published)
    );
    let prefix = 0x6000..0x7700;
    let retained = rows.record(85).unwrap();
    let retained_matches = has_native_vram(&active_video.video, &retained, prefix);
    assert!(
        retained_matches,
        "ROM-backed object words carried to the next sprite writer"
    );
    let retained_controller = seed_controller(&retained).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(retained, retained_controller, 86..=222)
        )
        .unwrap(),
        ReplayStop::expected_end(137)
    );
    let background_matches = run.view().unwrap().video.standard_bg3() == Some(written.as_slice());
    assert!(background_matches, "standard BG3 retained");
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_publishes_the_complete_shaft_sheet() -> Result<(), Outcome> {
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("chain-any-0010-DF8D", 0)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=220))?,
        ReplayStop::expected_end(220)
    );
    let start = rows.record(220)?;
    let start_controller = seed_controller(&start)?;
    rows.replay(
        Playback::new(start, start_controller, 221..=278),
        (),
        |(), turn, _| {
            let _ = turn.fields(&mut run)?;
            let room = run.view()?.video;
            if turn.cut <= 224 {
                assert!(
                    has_native_vram(&room.video, turn.current, 0..0x4000),
                    "shaft tileset layout at hall cut {}",
                    turn.cut
                );
            }
            let shadow = crate::source::BG2_TILEMAP_BUFFER
                .read(&turn.current.wram)
                .map_err(|_| super::data_failure(Some(turn.cut), "shaft BG2 shadow extent"))?;
            let expected = shadow
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes);
            assert!(
                matches!(room.shaft_bg2_shadow(), Some(words) if words.iter().copied().eq(expected)),
                "shaft tileset shadow at hall cut {}",
                turn.cut
            );
            Ok(())
        },
    )
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_slide_latches_back_scroll_on_an_overrun() -> Result<(), super::Outcome> {
    const DISPLACEMENT: game::state::video::Scroll = game::state::video::Scroll { x: 512, y: 256 };
    fn shifted(scroll: game::state::video::Scroll) -> game::state::video::Scroll {
        game::state::video::Scroll {
            x: types::bounded::add_words(scroll.x, DISPLACEMENT.x)
                .value
                .get(),
            y: types::bounded::add_words(scroll.y, DISPLACEMENT.y)
                .value
                .get(),
        }
    }

    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("chain-any-0010-DF8D", 0)?;
    let controller = seed_controller(&seed)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=169))?,
        ReplayStop::expected_end(169)
    );
    let previous = rows.record(169)?;
    let previous_controller = seed_controller(&previous)?;
    let mut cursor = super::RoomTurnCursor::new(previous, previous_controller);
    for cut in 170..=233 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = super::rows::Turn {
            controller: cursor.controller,
            previous: &cursor.previous,
            current: &current,
            cut,
            place: place.borrowed(),
        };
        let restored = if cut == 172 {
            Some(run.restore_room(171)?)
        } else {
            None
        };
        let direct = run.step_with_outputs(&turn)?;
        let room = run.view()?.video;
        compare_shaft_bg2_scroll(&room.video, &current, cut)?;
        let prepared = room.picture.prepared;
        assert_eq!(
            shaft_back_offset([prepared.x.0, prepared.y.0]),
            shaft_back_offset(prepared_back_scroll(&current)?),
            "model-prepared back offset at {cut}",
        );
        if let Some(mut resumed) = restored {
            turn.check_continuation(&mut resumed, &run, &direct)?;
            assert_eq!(current.nmi().unwrap().kind, oracle_record::NmiKind::Overrun);
            assert_eq!(direct.outputs.serviced_vram.len(), 0);

            let mut wrapped = (*room.video).clone();
            wrapped.batch.registers.scroll[1] = shifted(wrapped.batch.registers.scroll[1]);
            wrapped.committed.scroll[1] = shifted(wrapped.committed.scroll[1]);
            compare_shaft_bg2_scroll(&wrapped, &current, cut)?;

            let [x, y] = cursor.previous.ppu.bg_scroll[1];
            wrapped.committed.scroll[1] = game::state::video::Scroll { x, y };
            assert_eq!(
                compare_shaft_bg2_scroll(&wrapped, &current, cut),
                Err(Outcome::Difference {
                    cut,
                    field: "room-video.shaft-bg2-scroll".into()
                }),
                "a missed latch changes the back picture",
            );
        }
        cursor.finish(current);
    }
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_publishes_common_sprites_when_the_load_resumes() {
    use game::production::played::arrival::Readiness;

    let sources = sources();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let graphics = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .standard;
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let prior = rows.record(1).unwrap();
    let interrupted = rows.record(2).unwrap();
    let finished = rows.record(3).unwrap();

    assert_eq!(
        super::arrival::start(&prior, &interrupted),
        Ok(Readiness::StandardBackground)
    );
    assert_eq!(
        super::arrival::start(&interrupted, &finished),
        Ok(Readiness::StandardObjectsFinished)
    );
    let mut unrelated = finished.clone();
    unrelated.ppu.dma[1].fill(0);
    assert_eq!(
        super::arrival::start(&interrupted, &unrelated),
        Ok(Readiness::StandardObjectsFinished)
    );
    let mut video = RoomVideo::default();
    video.video.memory.vram.as_mut_slice().fill(0x1234);
    assert_eq!(video.standard_graphics(graphics), Some(()));
    assert_eq!(
        video
            .video
            .memory
            .vram
            .as_slice()
            .iter()
            .skip(0x6000)
            .position(|&word| word != 0x1234),
        None
    );
    assert_eq!(video.finish_standard_objects(&graphics.sprites), Some(()));
    let played_objects = video.video.memory.vram.as_slice().get(0x6000..0x7700);
    let objects_match = played_objects.expect("played objects")
        == finished.vram.get(0x6000..0x7700).expect("native objects");
    assert!(objects_match, "finished standard objects");
    assert_eq!(
        video
            .video
            .memory
            .vram
            .as_slice()
            .iter()
            .skip(0x7700)
            .position(|&word| word != 0x1234),
        None
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_stages_enemy_tiles_before_publication() {
    use super::{Run, ordinary};
    use game::production::played::room_video::EnemyStaging;

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let mut boot = open_rows(&sources, &lock, "any-power-on").unwrap();
    assert_eq!(admit_enemy_staging(&boot.record(0).unwrap().wram), None);
    assert_eq!(
        admit_enemy_staging(&boot.record(257).unwrap().wram),
        Some(EnemyStaging::Cleared)
    );

    let row = "any-ceres-arrival";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=105))
            .unwrap(),
        ReplayStop::expected_end(105)
    );
    assert!(run.view().unwrap().video.staged_enemy_tiles().is_none());

    let prior = rows.record(105).unwrap();
    let prior_controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, prior_controller, 106..=106))
            .unwrap(),
        ReplayStop::expected_end(1)
    );
    assert_ne!(run.view().unwrap().video.staged_enemy_tiles(), None);
    let before_turn = rows.record(106).unwrap();
    let turn_controller = seed_controller(&before_turn).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(before_turn, turn_controller, 107..=183)
        )
        .unwrap(),
        ReplayStop::expected_end(77)
    );
    assert_eq!(
        run.view()
            .unwrap()
            .video
            .uploaded_enemy_tiles()
            .map(<[_]>::len),
        Some(0)
    );
    let before_resume = rows.record(183).unwrap();
    let resume_controller = seed_controller(&before_resume).unwrap();
    let mut occupied = run.clone();
    occupied.edit_room(|game::production::RoomSnapshot { video: room, .. }| {
        room.video
            .memory
            .vram
            .as_mut_slice()
            .get_mut(0x6c00..0x8000)
            .expect("occupied enemy art")
            .fill(u16::MAX);
    });
    let _ = rows
        .replay(
            Playback::new(before_resume, resume_controller, 184..=188),
            None,
            |mut restored, turn, _| {
                let _ = turn.fields(&mut run)?;
                let _ = turn.fields(&mut occupied)?;
                let end = usize::try_from(turn.cut - 183).unwrap() * 0x400;
                let native = turn
                    .current
                    .vram
                    .get(0x6c00..0x6c00 + end)
                    .expect("native enemy art");
                for candidate in [&run, &occupied] {
                    let sampled = candidate.view()?.video.uploaded_enemy_tiles();
                    assert!(
                        sampled == Some(native),
                        "encoded enemy art at cut {}",
                        turn.cut
                    );
                }
                if let Some(reloaded) = &mut restored {
                    let _ = turn.fields(reloaded)?;
                    assert!(
                        super::rows::Turn::is_same_room(reloaded, &run),
                        "restore preserved the staged source"
                    );
                } else if turn.cut == 185 {
                    restored = Some(run.restore_room(turn.cut)?);
                }
                Ok(restored)
            },
        )
        .unwrap();
}

const PLATFORM_CELLS: core::ops::Range<usize> = 0x060e..0x0612;

fn platform_tiles(vram: &[u16], cut: u64) -> Result<[PlatformTile; 4], Outcome> {
    let cells = vram
        .get(PLATFORM_CELLS)
        .and_then(|cells| cells.first_chunk())
        .ok_or_else(|| super::data_failure(Some(cut), "shaft platform picture"))?;
    Ok(cells.map(platform_tile))
}

const fn platform_tile(word: u16) -> PlatformTile {
    let [low, _] = word.to_le_bytes();
    PlatformTile(low)
}

fn compare_shaft_picture(
    room: &RoomVideo,
    frame: &super::Frame<'_>,
    trace: &RoomVideoWitnesses,
    Fields { expected, actual }: Fields<'_>,
) -> Result<(), super::Outcome> {
    let record = frame.current;
    let cut = frame.cut;
    let place = frame.place;
    if let Some(&picture) = trace.picture(place) {
        match shaft_draw(picture, trace.overlay_pieces) {
            ShaftPublication::OverlayTransfer { draw, platform } => {
                draw.compare(room, frame, Fields { expected, actual })?;
                platform_publication(cut, platform, room, Fields { expected, actual })?;
            }
            ShaftPublication::Sprites(sprites) => {
                sprites.compare(room, frame, Fields { expected, actual })?;
            }
        }
    }
    if trace.platform.iter().any(|window| window.contains(place)) {
        const FIELD: &str = "room-video.shaft-platform-look";
        expected.push(Observation::encoded(
            FIELD,
            &platform_tiles(&record.vram, cut)?,
        )?);
        actual.push(Observation::encoded(
            FIELD,
            &platform_tiles(room.video.memory.vram.as_slice(), cut)?,
        )?);
    }

    Ok(())
}

#[derive(Clone, Copy, serde::Serialize)]
enum PlatformPublication {
    Pending,
    Clear,
}

enum ShaftPublication {
    OverlayTransfer {
        draw: ShaftDraw,
        platform: PlatformPublication,
    },
    Sprites(ShaftDraw),
}

fn shaft_draw(picture: Picture, overlay_pieces: u8) -> ShaftPublication {
    let overlay_slots = 0..usize::from(overlay_pieces);
    match picture {
        Picture::Prepare => ShaftPublication::OverlayTransfer {
            draw: ShaftDraw {
                field: "room-video.shaft-overlay-prepared",
                lane: Lane::Prepared,
                kind: ShaftSprite::Overlay,
                slots: overlay_slots,
            },
            platform: PlatformPublication::Pending,
        },
        Picture::Publish => ShaftPublication::OverlayTransfer {
            draw: ShaftDraw {
                field: "room-video.shaft-overlay-published",
                lane: Lane::Published,
                kind: ShaftSprite::Overlay,
                slots: overlay_slots,
            },
            platform: PlatformPublication::Clear,
        },
        Picture::FirstEffect { lane, slot } => ShaftPublication::Sprites(ShaftDraw {
            field: "room-video.shaft-effects-first",
            lane,
            kind: ShaftSprite::Effect,
            slots: usize::from(slot)..usize::from(slot).saturating_add(1),
        }),
        Picture::Overlay { slot } => ShaftPublication::Sprites(ShaftDraw {
            field: "room-video.shaft-overlay-after-effects",
            lane: Lane::Prepared,
            kind: ShaftSprite::Overlay,
            slots: usize::from(slot)..usize::from(slot).saturating_add(usize::from(overlay_pieces)),
        }),
    }
}

fn platform_publication(
    cut: u64,
    queued: PlatformPublication,
    room: &RoomVideo,
    fields: Fields<'_>,
) -> Result<(), Outcome> {
    let pending = match room.pending_platform() {
        Some(_) => PlatformPublication::Pending,
        None => PlatformPublication::Clear,
    };
    let field = "room-video.shaft-platform-pending";
    ComparedField { cut, field }.record(&queued, &pending, fields)
}

struct ComparedField {
    cut: u64,
    field: &'static str,
}

impl ComparedField {
    fn record<T: serde::Serialize>(
        &self,
        native: &T,
        played: &T,
        fields: Fields<'_>,
    ) -> Result<(), Outcome> {
        self.record_bytes(
            crate::replay::compare::framed(self.field, native)?,
            crate::replay::compare::framed(self.field, played)?,
            fields,
        )
    }

    fn record_bytes(
        &self,
        native: Vec<u8>,
        played: Vec<u8>,
        Fields { expected, actual }: Fields<'_>,
    ) -> Result<(), Outcome> {
        let &Self { cut, field } = self;
        if native == played {
            expected.push(Observation {
                field: field.into(),
                bytes: native,
            });
            actual.push(Observation {
                field: field.into(),
                bytes: played,
            });
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: field.into(),
            })
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_prepares_then_publishes_the_shaft_picture() {
    let row = "chain-any-0010-DF8D";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=238))
            .unwrap(),
        ReplayStop::expected_end(238)
    );
    let prior = rows.record(238).unwrap();
    let initial_controller = seed_controller(&prior).unwrap();
    let before = run.view().unwrap().video.video.memory.clone();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(prior, initial_controller, 239..=239)
        )
        .unwrap(),
        ReplayStop::expected_end(1)
    );
    let held = run.view().unwrap().video.video.memory == before;
    assert!(held, "the interrupted cut holds physical video");

    let mut restored = run.restore_room(239).unwrap();
    let pending = run.view().unwrap().video.video.batch.clone();

    let clocks = |current: &super::Run| {
        super::shaft_native::clocks(&current.view().unwrap().state.station.actors)
            .collect::<Vec<_>>()
    };
    let pending_platform = run.view().unwrap().video.pending_platform().unwrap();
    let restored_platform = restored.view().unwrap().video.pending_platform().unwrap();
    assert!(
        pending_platform == restored_platform,
        "restore retains the prepared platform look"
    );
    let before_clocks = clocks(&run);
    let interrupted = rows.record(239).unwrap();
    let native_count = super::super::blackout::word(&interrupted.wram, 0x0590).unwrap();
    assert_eq!(pending.sprites.0 * 4, native_count);
    let owned = 0..usize::from(pending.sprites.0);
    let sprites = super::super::sprites::packed_oam;
    let oam = super::super::sprites::oam_bytes;
    let native = interrupted
        .wram
        .get(super::super::ridley_warning_native::SHADOW_OAM)
        .unwrap();
    assert!(
        sprites(&oam(&pending.oam), owned.clone()) == sprites(native, owned.clone()),
        "complete prepared prefix at hall 239"
    );

    let interrupted_controller = seed_controller(&interrupted).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(interrupted.clone(), interrupted_controller, 240..=240)
        )
        .unwrap(),
        ReplayStop::expected_end(1)
    );
    assert_eq!(
        restored
            .through(
                &mut rows,
                Playback::new(interrupted, interrupted_controller, 240..=240)
            )
            .unwrap(),
        ReplayStop::expected_end(1)
    );
    let video = &run.view().unwrap().video.video;
    let mut finished = pending;
    finished.finalise_oam().unwrap();
    assert!(
        video.memory.oam == finished.oam,
        "publish the interrupted OAM once"
    );
    assert_eq!(video.batch.sprites.0, 0);
    let completed_record = rows.record(240).unwrap();
    assert!(
        pending_platform.tiles == platform_tiles(&completed_record.vram, 240).unwrap(),
        "the next picture consumes the prepared platform look",
    );
    assert!(
        sprites(&oam(&video.memory.oam), owned.clone()) == sprites(&completed_record.oam, owned),
        "complete published prefix at hall 240"
    );

    assert_eq!(clocks(&run), before_clocks);
    let same = run.view().unwrap().video == restored.view().unwrap().video;
    assert!(same, "the restored pending picture publishes identically");

    publish_passage_prefix(&mut run, &mut rows);
}

#[cfg(test)]
fn publish_passage_prefix(run: &mut super::Run<'_>, rows: &mut super::rows::Rows<'_>) {
    let completed = rows.record(240).unwrap();
    let completed_controller = seed_controller(&completed).unwrap();
    let passage = rows.record(278).unwrap();
    let reached = run.witness_through(
        rows,
        Playback::new(completed, completed_controller, 241..=440),
        |current, cut, _| {
            compare_published_passage_prefix(current.view().unwrap().video, &passage, cut)
        },
    );
    assert_eq!(reached.unwrap(), ReplayStop::expected_end(200));
}

#[cfg(test)]
fn compare_published_passage_prefix(
    room: &RoomVideo,
    record: &oracle_record::FrameRecord,
    cut: u64,
) -> Result<(), super::Outcome> {
    if cut == 278
        && packed_oam(&oam_bytes(&room.video.memory.oam), 0..22) != packed_oam(&record.oam, 0..22)
    {
        Err(super::Outcome::Difference {
            cut,
            field: "room-video.shaft-passage-prefix".into(),
        })
    } else {
        Ok(())
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn locked_shaft_publishes_timer_then_standing() -> Result<(), super::Outcome> {
    use super::super::blackout::standing::compare_live;

    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let content = run.content;
    let art = (content.rom.lorom(), &content.assets.standing_samus);
    let controller = seed_controller(&seed)?;
    let previous = seed;
    let first_locked = 4922;
    let final_overrun = 4996;
    let vents = &content.assets.looks.shaft_vents.figures;
    let mut retained = 24;
    let mut cursor = super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=final_overrun {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let _ = run.step(&super::rows::Turn {
            controller: cursor.controller,
            previous: &cursor.previous,
            current: &current,
            cut,
            place: place.borrowed(),
        })?;
        let local = place.local_cut;
        if cut == first_locked {
            let mut wrong = (*run.view()?.video.video).clone();
            wrong.committed.objects.0 ^= 1;
            assert_eq!(
                compare_live(&wrong, &current, art, local),
                Err(super::Outcome::Difference {
                    cut: local,
                    field: "live-shaft.timer-published-oam".into()
                }),
            );
        }
        if cut >= first_locked {
            assert_eq!(place.row, "chain-any-0011-DF45");
            assert_eq!(local, cut - first_locked + 165);
            let video = &run.view()?.video.video;
            compare_live(video, &current, art, local)?;
            super::steam::mounted_picture::compare_live_written(
                (&cursor.previous, &current),
                &run.view().unwrap().video.video,
                vents,
                &mut retained,
            )?;
        }
        cursor.finish(current);
    }
    assert!(
        matches!(&run.view().unwrap().state.blackout, Some(blackout) if blackout.awaits_blank())
    );
    super::tests::diagnostic(&format!(
        "LOCKED_SHAFT arrival=0..{final_overrun} shaft=165..239 cuts={}",
        final_overrun - first_locked + 1
    ));
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_scrolls_live_bg1() {
    assert_bg1("chain-any-0010-DF8D", 169, 224);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn earlier_return_rooms_bg1() {
    assert_bg1("chain-any-0007-E06B", 0, 1078);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn opening_shaft_starts_rightward_bg1_slide() {
    assert_bg1("chain-any-0001-DF45", 302, 367);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn fresh_arrival_produces_retained_bg1() {
    let row = "any-ceres-arrival";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let end = 4702;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=end))
            .unwrap(),
        ReplayStop::expected_end(end)
    );
    let played = &run.view().unwrap().video.video.memory.vram;
    let actual = played.as_slice().get(0x5000..0x5800).expect("played BG1");
    let native = rows.record(end).unwrap();
    let expected = native.vram.get(0x5000..0x5800).expect("native BG1 page");
    let differs = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
    assert_eq!(differs, 0, "room-video.bg1 at hall endpoint");
}

#[cfg(test)]
fn assert_bg1(row: &str, origin: u64, end: u64) {
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=origin))
            .unwrap(),
        ReplayStop::expected_end(origin)
    );

    let page = 0x5000..0x5800;
    let mut previous = rows.record(origin).unwrap();
    run.edit_room(|game::production::RoomSnapshot { video: room, .. }| {
        room.video
            .memory
            .vram
            .as_mut_slice()
            .get_mut(page.clone())
            .expect("played BG1 page")
            .copy_from_slice(previous.vram.get(page.clone()).expect("native BG1 page"));
    });
    for cut in origin.saturating_add(1)..=end {
        let current = rows.record(cut).unwrap();
        let prior_controller = seed_controller(&previous).unwrap();
        assert_eq!(
            run.through(
                &mut rows,
                Playback::new(previous, prior_controller, cut..=cut)
            )
            .unwrap(),
            ReplayStop::expected_end(1)
        );
        let expected = current.vram.get(page.clone()).expect("native BG1 page");
        let played = &run.view().unwrap().video.video.memory.vram;
        let actual = played.as_slice().get(page.clone()).expect("played BG1");
        let differs = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
        assert_eq!(differs, 0, "room-video.bg1 at {row} cut {cut}");
        previous = current;
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_display_events_match_native_cuts() {
    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let preparation = rows.witnesses().unwrap().preparation;
    let mut before = rows.record(0).unwrap();
    for cut in 1..=222 {
        let after = rows.joined(cut, &before).unwrap();
        assert_eq!(
            preparation.at(RowLocation::new("any-ceres-arrival", cut), cut),
            super::arrival::start(&before, &after),
            "cut {cut}"
        );
        before = after;
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ridley_doorway_publishes_the_selected_enemy_sheets() {
    const ENEMY_SHEETS_START: usize = 0x6d00;
    let row = "chain-any-0005-E06B";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=177))
            .unwrap(),
        ReplayStop::expected_end(177)
    );
    let before = run
        .view()
        .unwrap()
        .video
        .video
        .memory
        .vram
        .as_slice()
        .to_vec();

    let prior = rows.record(177).unwrap();
    let current = rows.record(178).unwrap();
    assert_eq!(
        super::platform::door_enemy_tiles(&prior, &current),
        game::production::played::passage::EnemyTileTransfer::Published
    );
    let initial_controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(prior, initial_controller, 178..=178)
        )
        .unwrap(),
        ReplayStop::expected_end(1)
    );
    let published = &run.view().unwrap().video.video;
    let published_words = published.memory.vram.as_slice();
    let (retained_words, enemy_sheets) = published_words
        .split_at_checked(ENEMY_SHEETS_START)
        .unwrap();
    let (before_retained_words, _) = before.split_at_checked(ENEMY_SHEETS_START).unwrap();
    assert!(
        retained_words == before_retained_words,
        "the doorway preserves the preceding VRAM"
    );
    let matches_current = Some(enemy_sheets) == current.vram.get(ENEMY_SHEETS_START..);
    assert!(matches_current, "the doorway publishes both sheets");

    let restored: Box<Video> =
        canonical::from_bytes(&canonical::try_to_bytes(published).unwrap()).unwrap();
    assert!(
        restored.as_ref() == published.as_ref(),
        "the physical video checkpoint preserves both sheets"
    );
    run.edit_room(|game::production::RoomSnapshot { video: room, .. }| room.video = restored);
    let current_controller = seed_controller(&current).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(current, current_controller, 179..=181)
        )
        .unwrap(),
        ReplayStop::expected_end(3)
    );
    let native = rows.record(181).unwrap();
    let vram = run.view().unwrap().video.video.memory.vram.as_slice();
    let (_, restored_enemy_sheets) = vram.split_at_checked(ENEMY_SHEETS_START).unwrap();
    let matches_video = Some(restored_enemy_sheets) == native.vram.get(ENEMY_SHEETS_START..);
    assert!(matches_video, "the sheets carry through actor placement");
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_object_upload_restores_the_live_video() {
    let row = "chain-any-0006-E0B5";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 1270).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1271..=1271))
            .unwrap(),
        ReplayStop::expected_end(1)
    );
    let previous = rows.record(1271).unwrap();
    let published = &run.view().unwrap().video.video;
    let same = has_native_vram(published, &previous, 0x7e00..0x7f00);
    assert!(same, "the first warning sheet reaches carried VRAM");
    let mut restored = run.clone();
    restored.edit_room(|game::production::RoomSnapshot { video: room, .. }| {
        room.video = canonical::from_bytes(&canonical::try_to_bytes(published).unwrap()).unwrap();
    });
    let previous_controller = seed_controller(&previous).unwrap();
    for current in [&mut run, &mut restored] {
        assert_eq!(
            current
                .through(
                    &mut rows,
                    Playback::new(previous.clone(), previous_controller, 1272..=1277)
                )
                .unwrap(),
            ReplayStop::expected_end(6)
        );
    }
    let matches_run = restored.view().unwrap().video == run.view().unwrap().video;
    assert!(
        matches_run,
        "the remaining sheets match after restoring physical video"
    );
}

#[cfg(test)]
mod tests;
