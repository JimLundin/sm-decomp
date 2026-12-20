use super::{ExpectedCut, Outcome, data_failure, word};
use crate::replay::compare::Observation;
use data::assets::samus::body::StandingStripId;
use data::assets::samus::map::key_of;
use data::dma::GraphicsRef;
use data::pose::PoseId;
use game::production::Production;
use game::production::blackout::{Output, StandingFrame};
use game::state::video::{RomWords, StandingStrips};
use import::rom::{Lorom, RomAddress};
use import::samus::rom_tables::records::animation::AnimationFrame;
use import::samus::{StandingStripSources, clips::Clips};
use oracle_record::{Cut, FrameRecord, NmiKind};
use player::appearance::{ShaftView, Step};
use player::pose::Pose;
use types::Pair;

pub(crate) const RULE: &str = "samus-appearance/ElevatorStandingPicture";
const SEMANTIC_FIELDS: usize = 2;
const OUTPUT_FIELDS: usize = 6;

type NativeStrips = [Option<RomWords>; 4];

const OTHER_SUITS: u16 = 0x21;
const OAM_START: usize = 17;
const OAM_COUNT: usize = 7;
const OAM_END: usize = OAM_START + OAM_COUNT;

pub(crate) struct LockedLook {
    pose: Pose,
    step: Step,
    centre: Pair<i32>,
    pivot: Pair<i32>,
    camera_origin: Pair<i32>,
}

impl LockedLook {
    pub(crate) fn read(record: &FrameRecord, clips: &Clips) -> Result<Self, Outcome> {
        let r = &record.wram;
        let bad = || data_failure(Some(record.index), "shaft standing clip");
        let id = PoseId(word(r, 0xa1c)?);
        let pose = key_of(id).ok_or_else(bad)?;
        let frame = AnimationFrame(word(r, 0xa96)?);
        let step = clips
            .of(id)
            .and_then(|clip| clip.step_of(frame))
            .ok_or_else(bad)?;
        if word(r, 0x18a8)? != 0
            || word(r, 0x18aa)? != 0
            || word(r, 0x0a68)? != 0
            || word(r, 0x09a2)? & OTHER_SUITS != 0
        {
            return Err(bad());
        }
        let point = |x, y| {
            Ok(Pair {
                x: i32::from(word(r, x)?),
                y: i32::from(word(r, y)?),
            })
        };
        Ok(Self {
            pose,
            step,
            centre: point(0xaf6, 0xafa)?,
            pivot: point(0x80, 0x82)?,
            camera_origin: point(0x911, 0x915)?,
        })
    }

    pub(crate) fn drawing(&self, early: &FrameRecord) -> Result<StandingFrame, Outcome> {
        let ram = &early.wram;
        Ok(StandingFrame {
            pose: self.pose,
            step: self.step,
            projection: player::appearance::ElevatorProjection {
                centre: self.centre,
                pivot: self.pivot,
                camera_origin: self.camera_origin,
                carried_view: ShaftView {
                    diagonal: word(ram, 0x78)?.cast_signed(),
                    cross: word(ram, 0x7a)?.cast_signed(),
                },
            },
        })
    }
}

pub(crate) fn prepare_art(
    record: &FrameRecord,
    video: &mut game::state::video::Video,
    rom: Lorom<'_>,
    entry: super::Entry,
    sources: &StandingStripSources,
) -> Result<(), Outcome> {
    if entry == super::Entry::Suspended {
        let bad = || data_failure(Some(record.index), "carried standing body strip");
        let id = |source: Option<RomWords>| {
            source
                .map(|source| {
                    sources
                        .iter()
                        .find(|&(_, &candidate)| candidate == source)
                        .map(|(&id, _)| id)
                        .ok_or_else(bad)
                })
                .transpose()
        };
        let [upper_first, upper_second, lower_first, lower_second] = pending(record, rom)?;
        video.batch.standing_strips = StandingStrips {
            upper_first: id(upper_first)?,
            upper_second: id(upper_second)?,
            lower_first: id(lower_first)?,
            lower_second: id(lower_second)?,
        };
    }
    Ok(())
}

fn pending(record: &FrameRecord, rom: Lorom<'_>) -> Result<NativeStrips, Outcome> {
    let ram = &record.wram;
    let half = |flag, pointer| {
        let bad = || data_failure(Some(record.index), "standing body tile descriptor");
        if super::byte(ram, flag)? == 0 {
            return Ok((None, None));
        }
        let descriptor = RomAddress::new(0x92, word(ram, pointer)?);
        let bytes = rom
            .read(descriptor, 7)
            .ok()
            .and_then(<[u8]>::first_chunk::<7>)
            .ok_or_else(bad)?;
        let [
            low,
            high,
            bank,
            first_low,
            first_high,
            second_low,
            second_high,
        ] = *bytes;
        let source = GraphicsRef {
            bank,
            offset: u16::from_le_bytes([low, high]),
        };
        let first = u16::from_le_bytes([first_low, first_high]);
        let second = u16::from_le_bytes([second_low, second_high]);
        let strip = |from: GraphicsRef, size| RomWords {
            from,
            words: size / 2,
        };
        Ok((
            Some(strip(source, first)),
            if second == 0 {
                None
            } else {
                Some(strip(
                    GraphicsRef {
                        offset: source.offset.wrapping_add(first),
                        ..source
                    },
                    second,
                ))
            },
        ))
    };
    let (upper_first, upper_second) = half(0x71d, 0x71f)?;
    let (lower_first, lower_second) = half(0x71e, 0x721)?;
    Ok([upper_first, upper_second, lower_first, lower_second])
}

fn native_strips(
    strips: StandingStrips,
    sources: &StandingStripSources,
) -> Result<NativeStrips, Outcome> {
    let source = |id: Option<StandingStripId>| {
        id.map(|id| {
            sources
                .get(&id)
                .copied()
                .ok_or_else(|| data_failure(None, "standing body strip source"))
        })
        .transpose()
    };
    Ok([
        source(strips.upper_first)?,
        source(strips.upper_second)?,
        source(strips.lower_first)?,
        source(strips.lower_second)?,
    ])
}

fn strip_bytes(strips: NativeStrips) -> Vec<u8> {
    strips
        .into_iter()
        .flat_map(|strip| {
            strip
                .map(|strip| {
                    let [lo, hi] = strip.from.offset.to_le_bytes();
                    let [words_lo, words_hi] = strip.words.to_le_bytes();
                    [1, strip.from.bank, lo, hi, words_lo, words_hi]
                })
                .unwrap_or_default()
        })
        .collect()
}

pub(crate) fn packed_oam(raw: &[u8], slots: core::ops::Range<usize>) -> Option<Vec<u8>> {
    let (low, high) = raw.split_at_checked(512)?;
    let entries = low
        .get(slots.start.wrapping_mul(4)..slots.end.wrapping_mul(4))?
        .as_chunks::<4>()
        .0;
    entries
        .iter()
        .zip(slots)
        .flat_map(|(entry, slot)| {
            let bits = high
                .get(slot / 4)
                .map(|byte| (byte >> ((slot % 4).wrapping_mul(2))) & 3);
            entry.iter().copied().map(Some).chain([bits])
        })
        .collect()
}

#[derive(Clone, Copy)]
struct StandingVideo<'a> {
    oam: &'a [u8],
    strips: NativeStrips,
}

fn observe(
    pending: StandingVideo<'_>,
    published: StandingVideo<'_>,
    vram: &[u16],
) -> Result<Vec<Observation>, Outcome> {
    let bad = || data_failure(None, "standing body video");
    let field = |name, bytes| Observation {
        field: format!("standing-body.{name}"),
        bytes,
    };
    let mut observations = Vec::from([
        field(
            "pending-oam",
            packed_oam(pending.oam, OAM_START..OAM_END).ok_or_else(bad)?,
        ),
        field("pending-strips", strip_bytes(pending.strips)),
        field(
            "published-oam",
            packed_oam(published.oam, OAM_START..OAM_END).ok_or_else(bad)?,
        ),
        field("publication", strip_bytes(published.strips)),
    ]);
    for (name, start) in [
        ("upper-first", 0x6000_usize),
        ("upper-second", 0x6100),
        ("lower-first", 0x6080),
        ("lower-second", 0x6180),
    ] {
        let row = vram.get(start..start.wrapping_add(0x80)).ok_or_else(bad)?;
        observations.push(field(
            name,
            row.iter().flat_map(|word| word.to_le_bytes()).collect(),
        ));
    }
    Ok(observations)
}

pub(crate) fn actual(
    prod: &Production,
    out: &Output,
    sources: &StandingStripSources,
) -> Result<Vec<Observation>, Outcome> {
    let video = prod
        .video()
        .ok_or_else(|| data_failure(None, "standing body continuation"))?;
    observe(
        StandingVideo {
            oam: &super::observe::oam_bytes(&video.batch.oam),
            strips: native_strips(video.batch.standing_strips, sources)?,
        },
        StandingVideo {
            oam: &super::observe::oam_bytes(&video.memory.oam),
            strips: native_strips(out.standing_publication, sources)?,
        },
        &video.memory.vram,
    )
}

pub(crate) fn expected(record: &FrameRecord, rom: Lorom<'_>) -> Result<ExpectedCut, Outcome> {
    let pending = pending(record, rom)?;
    let serviced = if matches!(record.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested) {
        pending
    } else {
        NativeStrips::default()
    };
    let fields = observe(
        StandingVideo {
            oam: crate::source::OAM
                .read(&record.wram)
                .map_err(|_| data_failure(Some(record.index), "standing body OAM buffer"))?,
            strips: pending,
        },
        StandingVideo {
            oam: &record.oam,
            strips: serviced,
        },
        &record.vram,
    )?;
    Ok(ExpectedCut {
        semantics: fields.iter().take(SEMANTIC_FIELDS).cloned().collect(),
        fields,
        semantic_count: SEMANTIC_FIELDS,
        output_count: OUTPUT_FIELDS,
        replies: 0,
    })
}

#[cfg(test)]
pub(crate) fn compare_live(
    video: &game::state::video::Video,
    record: &FrameRecord,
    rom: Lorom<'_>,
    cut: u64,
    sources: &StandingStripSources,
) -> Result<(), Outcome> {
    let bad = || data_failure(Some(cut), "live locked OAM");
    let shadow = crate::source::OAM.read(&record.wram).map_err(|_| bad())?;
    let batch = super::observe::oam_bytes(&video.batch.oam);
    let live = super::observe::oam_bytes(&video.memory.oam);
    let different = |field: &str| Outcome::Difference {
        cut,
        field: field.into(),
    };
    for (stage, expected, actual) in [
        ("pending", shadow, batch.as_slice()),
        ("published", &record.oam[..], live.as_slice()),
    ] {
        compare_oam(expected, actual, stage, cut)?;
    }
    if super::word(&record.wram, 0x0590)? != video.batch.sprites.0.saturating_mul(4) {
        return Err(different("live-shaft.oam-cursor"));
    }
    let strips = pending(record, rom)?;
    if strips != native_strips(video.batch.standing_strips, sources)? {
        return Err(different("live-shaft.standing-strips"));
    }
    for ((name, start), strip) in [
        ("upper-first", 0x6000_usize),
        ("upper-second", 0x6100),
        ("lower-first", 0x6080),
        ("lower-second", 0x6180),
    ]
    .into_iter()
    .zip(strips)
    {
        let Some(strip) = strip else { continue };
        let end = start.wrapping_add(usize::from(strip.words));
        let range = start..end;
        if video.memory.vram.get(range.clone()) != record.vram.get(range) {
            return Err(different(&format!("live-shaft.standing-{name}")));
        }
    }
    let hud_rows = 0x5820..0x5880;
    if video.memory.vram.get(hud_rows.clone()) != record.vram.get(hud_rows) {
        return Err(different("live-shaft.hud-tilemap"));
    }
    Ok(())
}

#[cfg(test)]
fn compare_oam(expected: &[u8], actual: &[u8], stage: &str, cut: u64) -> Result<(), Outcome> {
    let bad = || data_failure(Some(cut), "live locked OAM");
    for (draw, slots) in [("timer", 0..OAM_START), ("standing", OAM_START..OAM_END)] {
        if packed_oam(expected, slots.clone()).ok_or_else(bad)?
            != packed_oam(actual, slots).ok_or_else(bad)?
        {
            return Err(Outcome::Difference {
                cut,
                field: format!("live-shaft.{draw}-{stage}-oam"),
            });
        }
    }
    Ok(())
}
