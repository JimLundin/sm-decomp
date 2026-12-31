#[cfg(test)]
use super::rows::RowLocation;
#[cfg(test)]
use crate::replay::played::ReplayStop;
#[cfg(test)]
use crate::replay::played::rows::{Playback, Replay};

pub(super) mod picture;
mod witnesses;
#[cfg(test)]
use crate::replay::sprites::{oam_bytes, packed_oam};
use game::production::played::room_video::StandardObjects;
pub(crate) use witnesses::{Lane, Picture, RoomVideoWitnesses};

#[cfg(test)]
use super::{open_rows, read_lock, seed_controller, tests::play_span, tests::sources};
use game::production::played::{
    arrival::Readiness,
    room_video::{EnemyStaging, RoomVideo},
};
#[cfg(test)]
use import::rom::Rom;
use oracle_record::FrameRecord;

use super::{Observation, Outcome};
use crate::replay::compare::ObservationLanes;
use data::assets::shaft::PlatformTile;
#[cfg(test)]
use game::production::blackout::LiveRoom;
#[cfg(test)]
use game::production::played::room_video::publish_shaft_overlay;
use game::state::video::Video;
use picture::{
    BorrowedArt, ShaftDraw, ShaftSprite, compare_arrival_hud, compare_borrowed_art,
    compare_shaft_backdrop,
};
#[cfg(test)]
use scenes::blackout::BlackoutPhase;

const ENEMY_STAGING_WRAM: core::ops::Range<usize> = 0x7000..0x9800;

pub(crate) fn admit_enemy_staging(wram: &[u8]) -> Option<EnemyStaging> {
    if wram.get(ENEMY_STAGING_WRAM)?.iter().all(|&byte| byte == 0) {
        Some(EnemyStaging::Cleared)
    } else {
        None
    }
}

#[cfg(test)]
pub(super) fn le_bytes(words: &[u16]) -> Vec<u8> {
    words.iter().copied().flat_map(u16::to_le_bytes).collect()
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
            le_bytes(prior.vram.get(strip.range.clone()).unwrap()) == strip.image,
            "native strip at {cut}"
        );
        let played = &run.view()?.video.video.memory.vram;
        let actual = played.as_slice().get(strip.range).expect("published strip");
        assert!(le_bytes(actual) == strip.image, "published strip at {cut}");
    }
    play_span(&mut run, &mut rows, prior, 192..=222)?;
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

    const CUT: u64 = 86;
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    play_span(&mut run, &mut rows, seed, 1..=CUT - 1)?;
    let previous = rows.record(CUT - 1)?;
    let current = rows.record(CUT)?;
    let place = rows.place(CUT)?;
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous,
        current,
        cut: CUT,
        place,
    };
    let mut alternate = run.clone();
    let before_fault = run.clone();
    let baseline = turn.fields(&mut run)?;
    compare_beam_upload(&run.view()?.video.video, &turn.current, CUT)?;

    let fields = residue_fields(&mut alternate, &turn)?;
    assert!(
        fields == baseline,
        "same observations with a different channel byte"
    );
    assert!(alternate.room() == run.room(), "the room is kept");

    let mut faulty = with_changed_beam(before_fault);
    let _ = turn.fields(&mut faulty)?;
    assert_eq!(
        compare_beam_upload(&faulty.view()?.video.video, &turn.current, CUT),
        Err(Outcome::Difference {
            cut: CUT,
            field: "room-video.beam-tiles".into()
        }),
    );
    Ok(())
}

#[cfg(test)]
fn residue_fields(
    run: &mut super::Run,
    turn: &super::rows::Turn,
) -> Result<Vec<Observation>, Outcome> {
    let mut with_residue = turn.clone();
    let residue = with_residue
        .current
        .ppu
        .dma
        .get_mut(1)
        .and_then(|channel| channel.get_mut(2))
        .expect("DMA channel 1 byte 2");
    *residue ^= 1;
    with_residue.fields(run)
}

#[cfg(test)]
fn with_changed_beam(run: super::Run) -> super::Run {
    use game::production::RoomAdmission;
    let mut changed = run.played.content().clone();
    let graphics = changed.graphics.as_mut().unwrap();
    let data::assets::art::TileSheet(beam) = &mut graphics.beam;
    let data::assets::art::Tile(rows) = beam.first_mut().expect("a beam tile");
    let first_byte = rows
        .first_mut()
        .and_then(|row| row.first_mut())
        .expect("a beam tile row");
    *first_byte ^= 1;
    let played = RoomAdmission::new(changed, run.played.rules().clone()).unwrap();
    let snapshot = RoomAdmission::into_room(run.production).unwrap();
    let production = played.admit(snapshot).unwrap();
    super::Run {
        production,
        played,
        ..run
    }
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
fn played_vram(video: &Video, window: std::ops::Range<usize>) -> &[u16] {
    video
        .memory
        .vram
        .as_slice()
        .get(window)
        .expect("played VRAM window")
}

#[cfg(test)]
#[track_caller]
fn native_vram(native: &FrameRecord, window: std::ops::Range<usize>) -> &[u16] {
    native.vram.get(window).expect("native VRAM window")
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
    let mut video = Video {
        memory: game::state::video::VideoMemory {
            vram: prior.vram.clone().try_into().unwrap(),
            ..game::state::video::VideoMemory::default()
        },
        ..Video::default()
    };
    let before = video.clone();
    let strip = 0x7000..0x7200;

    assert!(
        prior
            .vram
            .get(strip.clone())
            .expect("prior strip")
            .ne(placed.vram.get(strip.clone()).expect("placed strip")),
        "native strip changed"
    );
    assert_eq!(publish_shaft_overlay(&mut video, art), Ok(()));
    assert!(
        played_vram(&video, strip.clone()) == native_vram(&placed, strip.clone()),
        "published strip"
    );
    check_rom_strip(&rom, &video, strip.clone());
    check_outside_strip(&video, &before, strip);
}

#[cfg(test)]
fn check_rom_strip(rom: &Rom, video: &Video, strip: std::ops::Range<usize>) {
    let source = rom
        .lorom()
        .read(import::rom::RomAddress::new(0xb0, 0xc400), 0x400)
        .unwrap();
    assert!(
        le_bytes(video.memory.vram.as_slice().get(strip).unwrap()) == source,
        "ROM strip"
    );
}

#[cfg(test)]
fn check_outside_strip(video: &Video, before: &Video, strip: std::ops::Range<usize>) {
    let actual = video.memory.vram.as_slice();
    let previous_vram = before.memory.vram.as_slice();
    assert!(
        actual.get(..strip.start).expect("played prefix")
            == previous_vram.get(..strip.start).expect("previous prefix"),
        "prefix retained"
    );
    assert!(
        actual.get(strip.end..).expect("played suffix")
            == previous_vram.get(strip.end..).expect("previous suffix"),
        "suffix retained"
    );
    assert!(video.batch == before.batch, "pending batch retained");
    assert!(video.committed == before.committed, "registers retained");
    assert!(
        video.memory.cgram == before.memory.cgram && video.memory.oam == before.memory.oam,
        "outside the strip the palette and OAM stay"
    );
}

pub(super) fn compare(
    room: &RoomVideo,
    station: &game::production::played::station::State,
    frame: &super::Frame<'_>,
    fields: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), super::Outcome> {
    let trace = frame.witnesses.room_video()?;
    if trace.overlay_placement.has(frame.place) && !station.has_shaft_overlay() {
        Err(super::Outcome::Difference {
            cut: frame.cut,
            field: "room-video.shaft-overlay-placement".into(),
        })
    } else {
        compare_placed(room, frame, trace, fields)
    }
}

fn compare_placed(
    room: &RoomVideo,
    frame: &super::Frame<'_>,
    trace: &RoomVideoWitnesses,
    fields: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), super::Outcome> {
    compare_shaft_picture(room, frame, trace, fields)?;
    if trace.shaft_backdrop.has(frame.place) {
        compare_shaft_backdrop(&room.video, frame.current, frame.cut)?;
    }
    if trace.shaft_transform.has(frame.place) {
        let crate::replay::compare::ObservationLanes {
            expected: native,
            actual: published,
        } = crate::replay::shaft_entry::affine_publication(frame.current, &room.video.committed)?;
        fields.expected.push(native);
        fields.actual.push(published);
        if room.standard_objects().is_some() {
            compare_shaft_scroll(&room.video, frame.current, frame.cut)?;
        }
    }
    if frame.witnesses.front_end()?.is_hud_visible(frame.place) {
        compare_arrival_hud(&room.video, frame.current, frame.cut)?;
    }
    compare_standard_art(room, frame, trace)?;
    compare_arrival(room, frame, fields)
}

fn compare_standard_art(
    room: &RoomVideo,
    frame: &super::Frame,
    trace: &RoomVideoWitnesses,
) -> Result<(), Outcome> {
    match standard_art(room, frame, trace) {
        Some(art) => compare_borrowed_art(&room.video, frame.current, frame.cut, art),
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
    if trace.calm_sprites.has(frame.place) {
        Some(BorrowedArt::Arrival(room.video.committed.objects))
    } else if trace.ridley_sprites.has(frame.place) {
        Some(BorrowedArt::RidleyDoorway)
    } else {
        None
    }
}

pub(crate) fn compare_shaft_scroll(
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

fn back_scroll_word(record: &FrameRecord, offset: u16) -> Result<u16, Outcome> {
    super::word(
        &record.wram,
        crate::source::WramWord {
            name: "shaft BG2 scroll",
            offset,
        },
    )
}

pub(crate) fn prepared_back_scroll(record: &FrameRecord) -> Result<[u16; 2], Outcome> {
    let [x, y] = [0xb5, 0xb7].map(|offset| back_scroll_word(record, offset));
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
    const fn field(&self) -> RoomVideoField {
        match self {
            Self::CommonBackground => RoomVideoField::CommonBackgroundReady,
            Self::CommonObjects => RoomVideoField::CommonObjectsReady,
            Self::EnemyArt => RoomVideoField::EnemyArtStaged,
        }
    }
}

#[derive(Clone, Copy)]
enum RoomVideoField {
    CommonBackgroundReady,
    CommonObjectsReady,
    EnemyArtStaged,
    ShaftPlatformPending,
    ShaftOverlayPrepared,
    ShaftOverlayPublished,
    ShaftEffectsFirst,
    OverlayAfterEffects,
}

impl core::fmt::Display for RoomVideoField {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::CommonBackgroundReady => "room-video.common-background-ready",
            Self::CommonObjectsReady => "room-video.common-objects-ready",
            Self::EnemyArtStaged => "room-video.enemy-art-staged",
            Self::ShaftPlatformPending => "room-video.shaft-platform-pending",
            Self::ShaftOverlayPrepared => "room-video.shaft-overlay-prepared",
            Self::ShaftOverlayPublished => "room-video.shaft-overlay-published",
            Self::ShaftEffectsFirst => "room-video.shaft-effects-first",
            Self::OverlayAfterEffects => "room-video.shaft-overlay-after-effects",
        })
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
    fields: &mut ObservationLanes<Vec<Observation>>,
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
        .record(&GraphicsProgress::Ready, &progress, fields)?;
    }
    if let Some(words) = super::arrival::enemy_tiles_written(previous, current)? {
        fields.expected.push(enemy_upload_progress(words, cut)?);
        let uploaded = room.uploaded_enemy_tiles().unwrap_or_default();
        fields
            .actual
            .push(enemy_upload_progress(uploaded.len(), cut)?);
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
    play_span(&mut run, &mut rows, seed, 1..=1).unwrap();
    assert_eq!(run.view().unwrap().video.standard_bg3().iter().len(), 0);
    let prior = rows.record(1).unwrap();
    play_span(&mut run, &mut rows, prior, 2..=2).unwrap();
    let written = run.view().unwrap().video.standard_bg3().unwrap().to_vec();
    let sampled = rows.record(2).unwrap();
    assert!(
        written == sampled.vram.get(0x4000..0x4800).expect("native BG3 words"),
        "standard BG3 native words"
    );
    let video = run.view().unwrap().video;
    assert_eq!(video.standard_objects(), Some(StandardObjects::Loading));

    play_span(&mut run, &mut rows, sampled, 3..=85).unwrap();
    let active_video = run.view().unwrap().video;
    assert_eq!(
        active_video.standard_objects(),
        Some(StandardObjects::Published)
    );
    let prefix = 0x6000..0x7700;
    let retained = rows.record(85).unwrap();
    assert!(
        played_vram(&active_video.video, prefix.clone()) == native_vram(&retained, prefix),
        "ROM-backed object words carried to the next sprite writer"
    );
    play_span(&mut run, &mut rows, retained, 86..=222).unwrap();
    assert!(
        run.view().unwrap().video.standard_bg3() == Some(written.as_slice()),
        "standard BG3 retained"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_publishes_the_complete_shaft_sheet() -> Result<(), Outcome> {
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("chain-any-0010-DF8D", 0)?;
    play_span(&mut run, &mut rows, seed, 1..=220)?;
    let start = rows.record(220)?;
    let start_controller = seed_controller(&start)?;
    let mut replay = Replay::new(Playback::new(start, start_controller, 221..=278));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        let _ = turn.fields(&mut run)?;
        let room = run.view()?.video;
        if turn.cut <= 224 {
            assert!(
                played_vram(&room.video, 0..0x4000) == native_vram(&turn.current, 0..0x4000),
                "shaft tileset layout at hall cut {}",
                turn.cut
            );
        }
        let shadow = crate::source::BG2_TILEMAP_BUFFER
            .read(&turn.current.wram)
            .map_err(|_| super::data_failure(Some(turn.cut), "shaft BG2 shadow extent"))?;
        let (shadow_words, _) = shadow.as_chunks::<2>();
        let expected: Vec<u16> = shadow_words
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        assert!(
            room.shaft_bg2_shadow() == Some(expected.as_slice()),
            "shaft tileset shadow at hall cut {}",
            turn.cut
        );
    }
    Ok(())
}

#[cfg(test)]
const SHAFT_BACK_DISPLACEMENT: game::state::video::Scroll =
    game::state::video::Scroll { x: 512, y: 256 };

#[cfg(test)]
const fn shifted(scroll: game::state::video::Scroll) -> game::state::video::Scroll {
    game::state::video::Scroll {
        x: types::bounded::add_words(scroll.x, SHAFT_BACK_DISPLACEMENT.x)
            .value
            .get(),
        y: types::bounded::add_words(scroll.y, SHAFT_BACK_DISPLACEMENT.y)
            .value
            .get(),
    }
}

#[cfg(test)]
fn check_overrun_latch(
    turn: &super::rows::Turn,
    mut resumed: super::Run,
    run: &super::Run,
    direct: &super::TurnOutput,
) -> Result<(), Outcome> {
    let current = &turn.current;
    let cut = turn.cut;
    turn.check_continuation(&mut resumed, run, direct)?;
    assert_eq!(current.nmi().unwrap().kind, oracle_record::NmiKind::Overrun);
    assert_eq!(direct.outputs.serviced_vram.len(), 0);

    let mut wrapped = Video::clone(&run.view()?.video.video);
    wrapped
        .batch
        .registers
        .set_back_scroll(shifted(wrapped.batch.registers.scroll[1]));
    wrapped
        .committed
        .set_back_scroll(shifted(wrapped.committed.scroll[1]));
    compare_shaft_scroll(&wrapped, current, cut)?;

    let [x, y] = turn.previous.ppu.bg_scroll[1];
    wrapped
        .committed
        .set_back_scroll(game::state::video::Scroll { x, y });
    assert_eq!(
        compare_shaft_scroll(&wrapped, current, cut),
        Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-bg2-scroll".into()
        }),
        "a missed latch changes the back picture",
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_slide_latches_back_scroll_on_an_overrun() -> Result<(), super::Outcome> {
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("chain-any-0010-DF8D", 0)?;
    play_span(&mut run, &mut rows, seed, 1..=169)?;
    let previous = rows.record(169)?;
    let previous_controller = seed_controller(&previous)?;
    let mut cursor = super::RoomTurnCursor::new(previous, previous_controller);
    for cut in 170..=233 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        let restored = if cut == 172 {
            Some(run.restore_room(171)?)
        } else {
            None
        };
        let direct = run.step_with_outputs(&turn)?;
        let room = run.view()?.video;
        compare_shaft_scroll(&room.video, &turn.current, cut)?;
        let prepared = room.picture.prepared;
        assert_eq!(
            shaft_back_offset([prepared.x.0, prepared.y.0]),
            shaft_back_offset(prepared_back_scroll(&turn.current)?),
            "model-prepared back offset at {cut}",
        );
        if let Some(resumed) = restored {
            check_overrun_latch(&turn, resumed, &run, &direct)?;
        }
        cursor.finish(turn.current);
    }
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_publishes_common_sprites_when_the_load_resumes() {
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

    check_resumed_readiness(&prior, &interrupted, &finished);
    let mut video = RoomVideo::default();
    video.video.memory.vram.as_mut_slice().fill(0x1234);
    assert_eq!(video.standard_graphics(graphics), Ok(()));
    assert_eq!(first_written_from(&video, 0x6000), None);
    assert_eq!(video.finish_standard_objects(&graphics.sprites), Ok(()));
    let played_objects = video.video.memory.vram.as_slice().get(0x6000..0x7700);
    assert!(
        played_objects.expect("played objects")
            == finished.vram.get(0x6000..0x7700).expect("native objects"),
        "finished standard objects"
    );
    assert_eq!(first_written_from(&video, 0x7700), None);
}

#[cfg(test)]
fn check_resumed_readiness(prior: &FrameRecord, interrupted: &FrameRecord, finished: &FrameRecord) {
    assert_eq!(
        super::arrival::start(prior, interrupted),
        Ok(Readiness::StandardBackground)
    );
    assert_eq!(
        super::arrival::start(interrupted, finished),
        Ok(Readiness::StandardObjectsFinished)
    );
    let mut unrelated = finished.clone();
    unrelated.ppu.dma[1].fill(0);
    assert_eq!(
        super::arrival::start(interrupted, &unrelated),
        Ok(Readiness::StandardObjectsFinished)
    );
}

#[cfg(test)]
fn first_written_from(video: &RoomVideo, start: usize) -> Option<usize> {
    video
        .video
        .memory
        .vram
        .as_slice()
        .iter()
        .skip(start)
        .position(|&word| word != 0x1234)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_stages_enemy_tiles_before_publication() {
    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    check_boot_staging(&sources, &lock);

    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let seed = rows.record(0).unwrap();
    let content = super::ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = super::Run::from_record(&seed, &content, &witnesses).unwrap();
    play_span(&mut run, &mut rows, seed, 1..=105).unwrap();
    assert_eq!(
        run.view().unwrap().video.staged_enemy_tiles().iter().len(),
        0
    );

    let prior = rows.record(105).unwrap();
    play_span(&mut run, &mut rows, prior, 106..=106).unwrap();
    assert_ne!(run.view().unwrap().video.staged_enemy_tiles(), None);
    let before_turn = rows.record(106).unwrap();
    play_span(&mut run, &mut rows, before_turn, 107..=183).unwrap();
    assert_eq!(
        run.view()
            .unwrap()
            .video
            .uploaded_enemy_tiles()
            .map(<[_]>::len),
        Some(0)
    );
    resume_enemy_staging(&mut run, &mut rows);
}

#[cfg(test)]
fn resume_enemy_staging(run: &mut super::Run, rows: &mut super::rows::Rows) {
    let before_resume = rows.record(183).unwrap();
    let resume_controller = seed_controller(&before_resume).unwrap();
    let mut occupied = run.clone();
    occupied.edit_room(occupy_enemy_art);
    let mut restored = None;
    let mut replay = Replay::new(Playback::new(before_resume, resume_controller, 184..=188));
    for cut in replay.cuts() {
        let turn = replay.turn_at(rows, cut).unwrap();
        check_enemy_upload(run, &mut occupied, turn).unwrap();
        match (&mut restored, turn.cut) {
            (Some(reloaded), _) => check_reloaded_staging(reloaded, run, turn).unwrap(),
            (None, 185) => restored = Some(run.restore_room(turn.cut).unwrap()),
            (None, _) => {}
        }
    }
}

#[cfg(test)]
fn retained_platform(
    run: &super::Run,
    restored: &super::Run,
) -> game::production::blackout::Platform {
    let pending_platform = run.view().unwrap().video.pending_platform().unwrap();
    let restored_platform = restored.view().unwrap().video.pending_platform().unwrap();
    assert!(
        pending_platform == restored_platform,
        "restore retains the prepared platform look"
    );
    pending_platform
}

#[cfg(test)]
fn check_published_oam(
    video: &Video,
    mut finished: game::state::video::NmiBatch,
    completed_record: &FrameRecord,
    owned: core::ops::Range<usize>,
) {
    finished.finalise_oam().unwrap();
    assert!(
        video.memory.oam == finished.oam,
        "publish the interrupted OAM once"
    );
    assert_eq!(video.batch.sprites.used.0, 0);
    assert!(
        packed_oam(&oam_bytes(&video.memory.oam), owned.clone())
            == packed_oam(&completed_record.oam, owned),
        "complete published prefix at hall 240"
    );
}

#[cfg(test)]
fn check_prepared_prefix(
    pending: &game::state::video::NmiBatch,
    interrupted: &FrameRecord,
) -> core::ops::Range<usize> {
    let native_count = super::super::blackout::word(&interrupted.wram, 0x0590).unwrap();
    let render::budget::SlotsUsed(sprites) = pending.sprites.used;
    assert_eq!(sprites.strict_mul(4), native_count);
    let owned = 0..usize::from(sprites);
    let native = interrupted
        .wram
        .get(super::super::ridley_warning_native::SHADOW_OAM)
        .unwrap();
    assert!(
        packed_oam(&oam_bytes(&pending.oam), owned.clone()) == packed_oam(native, owned.clone()),
        "complete prepared prefix at hall 239"
    );
    owned
}

#[cfg(test)]
fn check_boot_staging(sources: &super::Sources, lock: &crate::lock::Lock) {
    use game::production::played::room_video::EnemyStaging;
    let mut boot = open_rows(sources, lock, "any-power-on").unwrap();
    assert_eq!(admit_enemy_staging(&boot.record(0).unwrap().wram), None);
    assert_eq!(
        admit_enemy_staging(&boot.record(257).unwrap().wram),
        Some(EnemyStaging::Cleared)
    );
}

#[cfg(test)]
fn occupy_enemy_art(
    game::production::RoomSnapshot { video: room, .. }: &mut game::production::RoomSnapshot,
) {
    room.video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(0x6c00..0x8000)
        .expect("occupied enemy art")
        .fill(u16::MAX);
}

#[cfg(test)]
fn check_enemy_upload(
    run: &mut super::Run,
    occupied: &mut super::Run,
    turn: &super::rows::Turn,
) -> Result<(), Outcome> {
    let _ = turn.fields(run)?;
    let _ = turn.fields(occupied)?;
    let end = usize::try_from(turn.cut.strict_sub(183))
        .unwrap()
        .strict_mul(0x400);
    let native = turn
        .current
        .vram
        .get(0x6c00..0x6c00_usize.strict_add(end))
        .expect("native enemy art");
    sampled_enemy_art(run, native, turn.cut)?;
    sampled_enemy_art(occupied, native, turn.cut)
}

#[cfg(test)]
fn sampled_enemy_art(candidate: &super::Run, native: &[u16], cut: u64) -> Result<(), Outcome> {
    let sampled = candidate.view()?.video.uploaded_enemy_tiles();
    assert!(sampled == Some(native), "encoded enemy art at cut {cut}");
    Ok(())
}

#[cfg(test)]
fn check_reloaded_staging(
    reloaded: &mut super::Run,
    run: &super::Run,
    turn: &super::rows::Turn,
) -> Result<(), Outcome> {
    let _ = turn.fields(reloaded)?;
    assert!(
        reloaded.room() == run.room(),
        "restore preserved the staged source"
    );
    Ok(())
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
    fields: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), super::Outcome> {
    let record = frame.current;
    let cut = frame.cut;
    let place = frame.place;
    if let Some(&picture) = trace.picture(place) {
        match shaft_draw(picture, trace.overlay_pieces) {
            ShaftPublication::OverlayTransfer { draw, platform } => {
                draw.compare(room, frame, fields)?;
                platform_publication(cut, platform, room, fields)?;
            }
            ShaftPublication::Sprites(sprites) => {
                sprites.compare(room, frame, fields)?;
            }
        }
    }
    if trace.platform.iter().any(|window| window.has(place)) {
        const FIELD: &str = "room-video.shaft-platform-look";
        fields.expected.push(Observation::encoded(
            FIELD,
            &platform_tiles(&record.vram, cut)?,
        )?);
        fields.actual.push(Observation::encoded(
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
                field: RoomVideoField::ShaftOverlayPrepared,
                lane: Lane::Prepared,
                kind: ShaftSprite::Overlay,
                slots: overlay_slots,
            },
            platform: PlatformPublication::Pending,
        },
        Picture::Publish => ShaftPublication::OverlayTransfer {
            draw: ShaftDraw {
                field: RoomVideoField::ShaftOverlayPublished,
                lane: Lane::Published,
                kind: ShaftSprite::Overlay,
                slots: overlay_slots,
            },
            platform: PlatformPublication::Clear,
        },
        Picture::FirstEffect { lane, slot } => ShaftPublication::Sprites(ShaftDraw {
            field: RoomVideoField::ShaftEffectsFirst,
            lane,
            kind: ShaftSprite::Effect,
            slots: usize::from(slot)..usize::from(slot).saturating_add(1),
        }),
        Picture::Overlay { slot } => ShaftPublication::Sprites(ShaftDraw {
            field: RoomVideoField::OverlayAfterEffects,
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
    fields: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    let pending = match room.pending_platform() {
        Some(_) => PlatformPublication::Pending,
        None => PlatformPublication::Clear,
    };
    let field = RoomVideoField::ShaftPlatformPending;
    ComparedField { cut, field }.record(&queued, &pending, fields)
}

struct ComparedField {
    cut: u64,
    field: RoomVideoField,
}

impl ComparedField {
    fn record<T: serde::Serialize>(
        &self,
        native: &T,
        played: &T,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        self.record_bytes(
            crate::replay::compare::framed(&self.field.to_string(), native)?,
            crate::replay::compare::framed(&self.field.to_string(), played)?,
            fields,
        )
    }

    fn record_bytes(
        &self,
        native: Vec<u8>,
        played: Vec<u8>,
        fields: &mut ObservationLanes<Vec<Observation>>,
    ) -> Result<(), Outcome> {
        let &Self { cut, field } = self;
        if native == played {
            fields.expected.push(Observation {
                field: field.to_string(),
                bytes: native,
            });
            fields.actual.push(Observation {
                field: field.to_string(),
                bytes: played,
            });
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: field.to_string(),
            })
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_prepares_then_publishes_the_shaft_picture() {
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start("chain-any-0010-DF8D", 0).unwrap();
    play_span(&mut run, &mut rows, seed, 1..=238).unwrap();
    let prior = rows.record(238).unwrap();
    let before = run.view().unwrap().video.video.memory.clone();
    play_span(&mut run, &mut rows, prior, 239..=239).unwrap();
    assert!(
        run.view().unwrap().video.video.memory == before,
        "the interrupted cut holds physical video"
    );

    let mut restored = run.restore_room(239).unwrap();
    let pending = run.view().unwrap().video.video.batch.clone();
    let clocks = |current: &super::Run| {
        super::shaft_native::clocks(&current.view().unwrap().state.station.actors)
    };
    let pending_platform = retained_platform(&run, &restored);
    let before_clocks = clocks(&run);
    let interrupted = rows.record(239).unwrap();
    let owned = check_prepared_prefix(&pending, &interrupted);
    play_span(&mut run, &mut rows, interrupted.clone(), 240..=240).unwrap();
    play_span(&mut restored, &mut rows, interrupted, 240..=240).unwrap();
    let video = &run.view().unwrap().video.video;
    let completed_record = rows.record(240).unwrap();
    check_published_oam(video, pending, &completed_record, owned);
    assert!(
        pending_platform.tiles == platform_tiles(&completed_record.vram, 240).unwrap(),
        "the next picture consumes the prepared platform look",
    );

    assert_eq!(clocks(&run), before_clocks);
    assert!(
        run.view().unwrap().video == restored.view().unwrap().video,
        "the restored pending picture publishes identically"
    );

    publish_passage_prefix(&mut run, &mut rows);
}

#[cfg(test)]
fn publish_passage_prefix(run: &mut super::Run, rows: &mut super::rows::Rows) {
    let completed = rows.record(240).unwrap();
    let completed_controller = seed_controller(&completed).unwrap();
    let passage = rows.record(278).unwrap();
    let reached = run.witness_through(
        rows,
        super::Witness {
            playback: Playback::new(completed, completed_controller, 241..=440),
            value: passage,
        },
        compare_passage_prefix,
    );
    assert_eq!(reached.unwrap().replay, ReplayStop::expected_end(200));
}

#[cfg(test)]
fn compare_passage_prefix(
    record: oracle_record::FrameRecord,
    current: &super::Run<'_>,
    super::WitnessedCut { cut, .. }: super::WitnessedCut,
) -> Result<oracle_record::FrameRecord, super::Outcome> {
    let room: &RoomVideo = current.view().unwrap().video;
    if cut == 278
        && packed_oam(&oam_bytes(&room.video.memory.oam), 0..22) != packed_oam(&record.oam, 0..22)
    {
        Err(super::Outcome::Difference {
            cut,
            field: "room-video.shaft-passage-prefix".into(),
        })
    } else {
        Ok(record)
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn locked_shaft_publishes_timer_then_standing() -> Result<(), super::Outcome> {
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let content = run.content;
    let controller = seed_controller(&seed)?;
    let previous = seed;
    let first_locked = 4922;
    let final_overrun = 4996;
    let mut retained = 24;
    let mut cursor = super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=final_overrun {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        let _ = run.step(&turn)?;
        let local = turn.place.local_cut;
        if cut == first_locked {
            flipped_objects_differ(run.view()?.video.video.as_ref(), &turn, content);
        }
        if cut >= first_locked {
            assert_eq!(turn.place.row, "chain-any-0011-DF45");
            assert_eq!(local, cut - first_locked + 165);
            retained = compare_locked(&run, &turn, content, retained)?;
        }
        cursor.finish(turn.current);
    }
    let phase = run
        .view()
        .unwrap()
        .state
        .blackout
        .as_ref()
        .map(LiveRoom::phase);
    assert_eq!(phase, Some(BlackoutPhase::AwaitBlank));
    super::tests::diagnostic(&format!(
        "LOCKED_SHAFT arrival=0..{final_overrun} shaft=165..239 cuts={}",
        final_overrun - first_locked + 1
    ));
    Ok(())
}

#[cfg(test)]
fn flipped_objects_differ(
    shown: &game::state::video::Video,
    turn: &super::rows::Turn,
    content: &crate::replay::ordinary::Content,
) {
    let local = turn.place.local_cut;
    let committed = shown.committed;
    let game::state::video::ObjectSelect(objects) = committed.objects;
    let wrong = game::state::video::Video {
        committed: game::state::video::Registers {
            objects: game::state::video::ObjectSelect(objects ^ 1),
            ..committed
        },
        ..shown.clone()
    };
    assert_eq!(
        super::super::blackout::standing::compare_live(&wrong, &turn.current, content, local),
        Err(super::Outcome::Difference {
            cut: local,
            field: "live-shaft.timer-published-oam".into()
        }),
    );
}

#[cfg(test)]
fn compare_locked(
    run: &super::Run,
    turn: &super::rows::Turn,
    content: &crate::replay::ordinary::Content,
    retained_before: usize,
) -> Result<usize, super::Outcome> {
    let local = turn.place.local_cut;
    let video = &run.view()?.video.video;
    super::super::blackout::standing::compare_live(video, &turn.current, content, local)?;
    let written = &run.view().unwrap().video.video;
    let retained = retained_before.max(super::steam::mounted_picture::live_end(
        &turn.previous,
        &turn.current,
        &content.assets.looks.shaft_vents.figures,
    )?);
    super::steam::mounted_picture::compare_live_written(&turn.current, written, retained)?;
    Ok(retained)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_scrolls_live_bg1() {
    assert_bg1("chain-any-0010-DF8D", 169, 224);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn horizontal_departure_exposes_the_recorded_front_columns() {
    assert_bg1("chain-any-0009-DFD7", 221, 286);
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
    let actual = played
        .as_slice()
        .get(0x5000..0x5800)
        .and_then(<[u16]>::as_array::<BG1_WORDS>)
        .expect("played BG1");
    let native = rows.record(end).unwrap();
    let expected = native
        .vram
        .get(0x5000..0x5800)
        .and_then(<[u16]>::as_array::<BG1_WORDS>)
        .expect("native BG1 page");
    let differs = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
    assert_eq!(differs, 0, "room-video.bg1 at hall endpoint");
}

#[cfg(test)]
const BG1_WORDS: usize = 0x800;

#[cfg(test)]
fn assert_bg1(row: &str, origin: u64, end: u64) {
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    play_span(&mut run, &mut rows, seed, 1..=origin).unwrap();

    let page = 0x5000..0x5800;
    let mut previous = rows.record(origin).unwrap();
    let mut native_page = run.room_snapshot();
    native_page
        .video
        .video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(page.clone())
        .expect("played BG1 page")
        .copy_from_slice(previous.vram.get(page.clone()).expect("native BG1 page"));
    run.admit_room(native_page);
    for cut in origin.saturating_add(1)..=end {
        let current = rows.record(cut).unwrap();
        play_span(&mut run, &mut rows, previous, cut..=cut).unwrap();
        let expected = current
            .vram
            .get(page.clone())
            .and_then(<[u16]>::as_array::<BG1_WORDS>)
            .expect("native BG1 page");
        let played = &run.view().unwrap().video.video.memory.vram;
        let actual = played
            .as_slice()
            .get(page.clone())
            .and_then(<[u16]>::as_array::<BG1_WORDS>)
            .expect("played BG1");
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

#[cfg(test)]
const ENEMY_SHEETS_START: usize = 0x6d00;

#[cfg(test)]
fn check_doorway_sheets(published: &Video, before: &[u16], current: &FrameRecord) {
    let published_words = published.memory.vram.as_slice();
    let (retained_words, enemy_sheets) = published_words
        .split_at_checked(ENEMY_SHEETS_START)
        .unwrap();
    let (before_retained_words, _) = before.split_at_checked(ENEMY_SHEETS_START).unwrap();
    assert!(
        retained_words == before_retained_words,
        "the doorway preserves the preceding VRAM"
    );
    assert!(
        Some(enemy_sheets) == current.vram.get(ENEMY_SHEETS_START..),
        "the doorway publishes both sheets"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ridley_doorway_publishes_the_selected_enemy_sheets() {
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start("chain-any-0005-E06B", 0).unwrap();
    play_span(&mut run, &mut rows, seed, 1..=177).unwrap();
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
    play_span(&mut run, &mut rows, prior, 178..=178).unwrap();
    let published = &run.view().unwrap().video.video;
    check_doorway_sheets(published, &before, &current);

    let restored: Box<Video> =
        canonical::from_bytes(&canonical::try_to_bytes(published).unwrap()).unwrap();
    assert!(
        restored.as_ref() == published.as_ref(),
        "the physical video checkpoint preserves both sheets"
    );
    run.edit_room(|snapshot| snapshot.video.restore_video(restored));
    play_span(&mut run, &mut rows, current, 179..=181).unwrap();
    let native = rows.record(181).unwrap();
    let vram = run.view().unwrap().video.video.memory.vram.as_slice();
    let (_, restored_enemy_sheets) = vram.split_at_checked(ENEMY_SHEETS_START).unwrap();
    assert!(
        Some(restored_enemy_sheets) == native.vram.get(ENEMY_SHEETS_START..),
        "the sheets carry through actor placement"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_object_upload_restores_the_live_video() {
    let row = "chain-any-0006-E0B5";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 1270).unwrap();
    play_span(&mut run, &mut rows, seed, 1271..=1271).unwrap();
    let previous = rows.record(1271).unwrap();
    let published = &run.view().unwrap().video.video;
    assert!(
        played_vram(published, 0x7e00..0x7f00) == native_vram(&previous, 0x7e00..0x7f00),
        "the first warning sheet reaches carried VRAM"
    );
    let mut restored = run.clone();
    let mut published_room = restored.room_snapshot();
    let video = canonical::from_bytes(&canonical::try_to_bytes(published).unwrap()).unwrap();
    published_room.video.restore_video(video);
    restored.admit_room(published_room);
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
    assert!(
        restored.view().unwrap().video == run.view().unwrap().video,
        "the remaining sheets match after restoring physical video"
    );
}

#[cfg(test)]
mod tests;
