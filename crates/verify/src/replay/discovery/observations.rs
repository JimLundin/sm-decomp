use super::{
    DiscoveryOrder, DiscoveryState, EggStage, ExpectedCut, FrameRecord, HatchObservation,
    Observation, Pair, word,
};
use crate::replay::result::Outcome;
use crate::replay::sender_offer::OpeningCue;
use actors::clock::Participation;
use game::state::video::NmiBatch;
use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::{
    SpriteColourRow, SpriteDrawRequest, SpriteFigure, SpriteLayer, SpritePicture, SpritePiece,
    SpritePriority, SpriteSize,
};
use rooms::doors::PassagePublication;
use scenes::clip;
use scenes::discovery::{
    DiscoveryReply,
    scene::DiscoveryScene,
    state::{
        BabyMotion, Coord, DropletStage, Egg, MOST_DROPLETS, MOST_FRAGMENTS, Pulse, RoomPoint,
        Slime, Speed,
    },
};

#[derive(Clone)]
pub(crate) struct Native {
    hatch_start: Option<u16>,
    slime: Slime,
}

impl Default for Native {
    fn default() -> Self {
        Self {
            hatch_start: None,
            slime: Slime::Clinging,
        }
    }
}

impl Native {
    pub(crate) fn compared_state(
        &mut self,
        previous: &FrameRecord,
        current: &FrameRecord,
    ) -> Option<Snapshot> {
        self.semantic(current, &sounds(previous, current)?)
    }

    pub(crate) fn at(
        &mut self,
        prev: &FrameRecord,
        r: &FrameRecord,
    ) -> Option<Result<ExpectedCut, Outcome>> {
        let publication = if crate::replay::played::platform::finished(r) {
            PassagePublication::Publishes
        } else {
            PassagePublication::Held
        };
        let offers = sounds(prev, r)?;
        let semantics = self.semantic(r, &offers)?;
        let reply = if word(r, 0x1f51) == 0xb370 && word(prev, 0x1f51) != 0xb370 {
            DiscoveryReply::ReadyForPageThree
        } else {
            DiscoveryReply::Playing
        };
        let room = if publication == PassagePublication::Publishes && word(prev, 0x1a57) != 0 {
            Participation::Ran
        } else {
            Participation::Skipped
        };
        let drawing = match publication {
            PassagePublication::Publishes => Some(native_oam(r)?),
            PassagePublication::Held => None,
        };
        Some(
            effects(offers.into_iter(), reply, room).and_then(|effects| {
                let semantic_fields = semantics.fields()?;
                let output_count = effects.len().saturating_add(1);
                let mut fields = semantic_fields.clone();
                fields.extend(effects);
                fields.push(picture(drawing.as_ref())?);
                Ok(ExpectedCut {
                    semantic_count: semantic_fields.len(),
                    output_count,
                    fields,
                    semantics: semantic_fields,
                    replies: 0,
                })
            }),
        )
    }

    fn semantic(&mut self, r: &FrameRecord, offers: &[OpeningCue]) -> Option<Snapshot> {
        if offers
            .iter()
            .any(|cue| cue.group == sound::SoundGroup::Contact && cue.byte == 35)
        {
            self.slime = Slime::Shed;
        }
        let egg = self.egg(r)?;
        let baby = if word(r, 0x1b37) == 0 {
            None
        } else {
            Some(hatchling(r, self.slime)?)
        };
        let particles = particles(r)?;
        let order = match word(r, 0x1a57) {
            0 => Some(DiscoveryOrder::Hidden),
            1 => Some(DiscoveryOrder::SceneFirst),
            0xffff => Some(DiscoveryOrder::SamusFirst),
            _ => None,
        }?;
        Some(Snapshot {
            egg,
            baby,
            particles,
            order,
        })
    }
    fn egg(&mut self, r: &FrameRecord) -> Option<EggStage> {
        match (word(r, 0x1b39), word(r, 0x1b59)) {
            (0, _) => Some(EggStage::Absent),
            (_, 0xa8e8) => Some(EggStage::Waiting),
            (_, 0x93d9) => {
                let completed = word(r, 0x05b6);
                let start = self.hatch_start.unwrap_or(completed);
                self.hatch_start = Some(start);
                Some(EggStage::Hatching(completed.wrapping_sub(start)))
            }
            (_, 0xa903) => Some(EggStage::Spent),
            _ => None,
        }
    }
}

impl HatchObservation {
    pub(super) fn cut(self) -> Result<ExpectedCut, Outcome> {
        let egg = Observation::encoded("discovery.egg", &self.egg)?;
        Ok(ExpectedCut {
            fields: Vec::from([egg.clone(), page_three(self.reply)?]),
            semantics: ::std::vec::Vec::from([egg]),
            semantic_count: 1,
            output_count: 1,
            replies: 0,
        })
    }
}

fn hatchling(r: &FrameRecord, slime: Slime) -> Option<Baby> {
    let motion = match word(r, 0x1b57) {
        0xba5e => Some(BabyMotion::Inside),
        0xba73 => Some(BabyMotion::Rising {
            vertical: speed(r, 0x1a4f)?,
            slime,
        }),
        0xbb0d => Some(BabyMotion::Hovering {
            left: u8::try_from(word(r, 0x1a4d)).ok()?,
        }),
        0xbb24 => Some(BabyMotion::Following {
            velocity: Pair {
                x: speed(r, 0x1a4d)?,
                y: speed(r, 0x1a4f)?,
            },
            cry: u8::try_from(word(r, 0x1b97)).ok()?,
        }),
        _ => None,
    }?;
    let pulse = match word(r, 0x1b37) {
        0xcc2b => None,
        ptr @ (0xcc2f | 0xcc33 | 0xcc37 | 0xcc3b) => Some(
            ((ptr.checked_sub(0xcc2f)? / 4).checked_mul(10)?)
                .checked_add(10)?
                .checked_sub(word(r, 0x1b77))?,
        ),
        _ => return None,
    };
    Some(Baby {
        hatchling: Hatchling {
            place: position(r, 13),
            motion,
        },
        pulse,
    })
}

fn speed(record: &FrameRecord, at: usize) -> Option<Speed> {
    let value = word(record, at).cast_signed();
    if value % 32 != 0 {
        None
    } else {
        i8::try_from(value / 32).ok().map(Speed)
    }
}

struct Particles {
    fragments: Vec<Particle>,
    droplets: Vec<Particle>,
}

fn particles(r: &FrameRecord) -> Option<Particles> {
    let mut fragments = Vec::new();
    let mut drops = Vec::new();
    for slot in 0_usize..13 {
        let at = slot.saturating_mul(2);
        let tag = word(r, 0x1b7d_usize.saturating_add(at));
        let identity = tag.to_le_bytes()[0];
        let steps = tag >> 8;
        let place = position(r, slot);
        match word(r, 0x1a5d_usize.saturating_add(at)) {
            0x8f7e | 0x8f85 | 0x8f8c | 0x8f93 | 0x8f9a | 0x8fa1 if steps <= 38 => {
                fragments.push(particle(identity, place, ParticleAge::Fragment(steps)));
            }
            0x8fa8 => drops.push(particle(identity, place, ParticleAge::Falling(steps))),
            ptr @ (0x8faf | 0x8fb6 | 0x8fbd | 0x8fc4) => {
                let step = (ptr.checked_sub(0x8faf)? / 7).checked_mul(10)?;
                let age = step
                    .checked_add(10)?
                    .checked_sub(word(r, 0x1b5d_usize.saturating_add(at)))?;
                drops.push(particle(identity, place, ParticleAge::Splashing(age)));
            }
            _ => {}
        }
    }
    if fragments.len() > MOST_FRAGMENTS || drops.len() > MOST_DROPLETS {
        None
    } else {
        fragments.sort_by_key(|part| part.identity);
        drops.sort_by_key(|part| part.identity);
        Some(Particles {
            fragments,
            droplets: drops,
        })
    }
}

fn position(r: &FrameRecord, slot: usize) -> RoomPoint {
    let axis = |high: usize, low: usize| {
        let at = slot.saturating_mul(2);
        Coord(
            (i32::from(word(r, high.saturating_add(at)).cast_signed()) << 16)
                | i32::from(word(r, low.saturating_add(at))),
        )
    };
    Pair {
        x: axis(0x1a7d, 0x1add),
        y: axis(0x1a9d, 0x1afd),
    }
}

#[derive(Clone, Copy)]
struct Queue {
    end: usize,
    slots: usize,
    library: sound::SoundGroup,
    code: u8,
}

fn sounds(prev: &FrameRecord, r: &FrameRecord) -> Option<Vec<OpeningCue>> {
    let queues = [
        Queue {
            end: 0x647,
            slots: 0x666,
            library: sound::SoundGroup::Ambient,
            code: 11,
        },
        Queue {
            end: 0x648,
            slots: 0x676,
            library: sound::SoundGroup::Contact,
            code: 35,
        },
    ];
    let events = queues
        .into_iter()
        .map(|queue| queue_sounds(prev, r, queue))
        .collect::<Option<Vec<Vec<OpeningCue>>>>()?;
    Some(events.into_iter().flatten().collect())
}

fn queue_sounds(
    previous: &FrameRecord,
    current: &FrameRecord,
    queue: Queue,
) -> Option<Vec<OpeningCue>> {
    let head = previous.wram.get(queue.end).copied()?;
    let stop = current.wram.get(queue.end).copied()?;
    if head >= 16 || stop >= 16 {
        None
    } else {
        let bytes = super::super::ring_span(
            usize::from(head),
            usize::from(stop),
            const { core::num::NonZeroUsize::new(16).unwrap() },
            1,
        )
        .map(|slot| current.wram.get(queue.slots.checked_add(slot)?).copied())
        .collect::<Option<Vec<u8>>>()?;
        Some(
            bytes
                .into_iter()
                .filter(|&byte| byte == queue.code)
                .map(|_| OpeningCue {
                    group: queue.library,
                    byte: queue.code,
                    allowance: sound::CueAllowance::Six,
                })
                .collect(),
        )
    }
}

pub(super) struct Snapshot {
    egg: EggStage,
    baby: Option<Baby>,
    particles: Particles,
    order: DiscoveryOrder,
}

struct Baby {
    hatchling: Hatchling,
    pulse: Option<u16>,
}

#[derive(serde::Serialize)]
struct Hatchling {
    place: RoomPoint,
    motion: BabyMotion,
}

impl Snapshot {
    pub(super) fn fields(self) -> Result<Vec<Observation>, Outcome> {
        let pulse = self.baby.as_ref().and_then(|baby| baby.pulse);
        let baby = self.baby.map(|baby| baby.hatchling);
        Ok(Vec::from([
            Observation::encoded("discovery.egg", &self.egg)?,
            Observation::encoded("discovery.baby", &baby)?,
            Observation::encoded("discovery.pulse", &pulse)?,
            Observation::encoded("discovery.fragments", &self.particles.fragments)?,
            Observation::encoded("discovery.droplets", &self.particles.droplets)?,
            Observation::encoded("discovery.order", &self.order)?,
        ]))
    }
}

pub(crate) fn state(owner: &DiscoveryState, scene: Option<&DiscoveryScene>) -> Option<Snapshot> {
    let egg = match owner.egg {
        Egg::Absent => EggStage::Absent,
        Egg::Waiting => EggStage::Waiting,
        Egg::Hatching { age, .. } => EggStage::Hatching(age),
        Egg::Spent => EggStage::Spent,
    };
    let baby = match owner.baby {
        Some(hatchling) => {
            let pulse = match hatchling.pulse {
                Pulse::Unseen => None,
                Pulse::Showing(cursor) => Some(clip::age(cursor, &scene?.baby)?),
            };
            Some(Baby {
                hatchling: Hatchling {
                    place: hatchling.place,
                    motion: hatchling.motion,
                },
                pulse,
            })
        }
        None => None,
    };
    let fragments = owner
        .fragments
        .as_slice()
        .iter()
        .map(|part| {
            particle(
                part.identity.0,
                part.place,
                ParticleAge::Fragment(part.steps),
            )
        })
        .collect();
    let droplets = owner
        .droplets
        .as_slice()
        .iter()
        .map(|drop| {
            let age = match drop.stage {
                DropletStage::Falling { steps } => ParticleAge::Falling(steps),
                DropletStage::Splashing { show } => {
                    ParticleAge::Splashing(clip::age(show, &scene?.splash)?)
                }
            };
            Some(particle(drop.identity.0, drop.place, age))
        })
        .collect::<Option<Vec<Particle>>>()?;
    Some(Snapshot {
        egg,
        baby,
        particles: Particles {
            fragments,
            droplets,
        },
        order: owner.order,
    })
}

#[derive(serde::Serialize)]
enum ParticleAge {
    Fragment(u16),
    Falling(u16),
    Splashing(u16),
}

#[derive(serde::Serialize)]
struct Particle {
    identity: u8,
    place: RoomPoint,
    age: ParticleAge,
}

const fn particle(identity: u8, place: RoomPoint, age: ParticleAge) -> Particle {
    Particle {
        identity,
        place,
        age,
    }
}

pub(super) fn page_three(reply: DiscoveryReply) -> Result<Observation, Outcome> {
    Observation::encoded("discovery.page-three", &reply)
}

pub(crate) fn effects(
    sounds: impl Iterator<Item = OpeningCue>,
    reply: DiscoveryReply,
    room: Participation,
) -> Result<[Observation; 3], Outcome> {
    Ok([
        Observation::encoded("discovery.sounds", &sounds.collect::<Vec<_>>())?,
        page_three(reply)?,
        Observation::encoded("discovery.room-turn", &room)?,
    ])
}

#[derive(serde::Serialize)]
struct OamPicture {
    order: DiscoveryOrder,
    entries: Vec<u8>,
}

fn picture(oam: Option<&OamPicture>) -> Result<Observation, Outcome> {
    Observation::encoded("discovery.oam", &oam)
}

fn native_oam(r: &FrameRecord) -> Option<OamPicture> {
    let (low, _) = crate::source::OAM_LOW_TABLE
        .read(&r.wram)
        .ok()?
        .as_chunks::<4>();
    visible(
        low.iter().copied(),
        crate::source::OAM_HIGH_TABLE.read(&r.wram).ok()?,
    )
}

enum SpriteGroups {
    Empty,
    Scene,
    Room,
    SceneFirst,
    RoomFirst,
    Interleaved,
}

impl SpriteGroups {
    const fn scene(self) -> Self {
        match self {
            Self::Empty | Self::Scene => Self::Scene,
            Self::Room | Self::RoomFirst => Self::RoomFirst,
            Self::SceneFirst | Self::Interleaved => Self::Interleaved,
        }
    }

    const fn room(self) -> Self {
        match self {
            Self::Empty | Self::Room => Self::Room,
            Self::Scene | Self::SceneFirst => Self::SceneFirst,
            Self::RoomFirst | Self::Interleaved => Self::Interleaved,
        }
    }

    const fn order(self) -> Option<DiscoveryOrder> {
        match self {
            Self::Empty => Some(DiscoveryOrder::Hidden),
            Self::SceneFirst => Some(DiscoveryOrder::SceneFirst),
            Self::RoomFirst => Some(DiscoveryOrder::SamusFirst),
            Self::Scene | Self::Room | Self::Interleaved => None,
        }
    }
}

fn visible(entries: impl Iterator<Item = [u8; 4]>, high: &[u8]) -> Option<OamPicture> {
    let mut pieces = Vec::new();
    let mut groups = SpriteGroups::Empty;
    for (i, sprite) in entries.enumerate() {
        let [_, y, _, attr] = sprite;
        if matches!(y, 224 | 240) {
            continue;
        }
        match (attr >> 1) & 7 {
            7 => {
                pieces.extend(sprite);
                let upper = high.get(i / 4)? >> ((i % 4).checked_mul(2)?);
                pieces.push(upper & 3);
                groups = groups.scene();
            }
            6 => {}
            _ => groups = groups.room(),
        }
    }
    let order = groups.order()?;
    Some(OamPicture {
        order,
        entries: pieces,
    })
}

pub(crate) fn drawn_picture(output: Option<&super::Publication>) -> Result<Observation, Outcome> {
    let composed_batch = output
        .map(|publication| composed(publication, None))
        .transpose()?
        .flatten();
    let drawing = match composed_batch {
        Some(batch) => {
            let entries = batch
                .oam
                .low
                .iter()
                .map(|e| [e.x, e.y, e.tile, e.attributes]);
            Some(
                visible(entries, &batch.oam.high)
                    .ok_or_else(|| super::data_failure(None, "discovery sprite groups"))?,
            )
        }
        None => None,
    };
    picture(drawing.as_ref())
}

fn composed(
    output: &super::Publication,
    caret_figure: Option<&SpriteFigure>,
) -> Result<Option<NmiBatch>, super::Outcome> {
    let room_figure = SpriteFigure::new(
        Vec::from([SpritePiece {
            offset: PieceOffset::new(0, 0)
                .ok_or_else(|| super::data_failure(None, "discovery room witness offset"))?,
            look: render::sprite::SpriteLook {
                size: SpriteSize::Small,
                picture: SpritePicture::FIRST,
                colour_row: SpriteColourRow::FIRST,
                priority: SpritePriority::BEHIND_ALL,
                flip: types::Flip::None,
            },
        }]),
        Vec::new(),
    )
    .ok_or_else(|| super::data_failure(None, "discovery room witness figure"))?;
    let room = SpriteDrawRequest::unclipped(
        SpriteLayer::Samus,
        &room_figure,
        Pair { x: 0, y: 0 },
        Placing::Lone,
    );
    let Some(draw) = output.sprites(&[room], caret_figure) else {
        return Ok(None);
    };
    let mut batch = NmiBatch::default();
    batch
        .write_sprite_frame(&draw)
        .map_err(super::super::sprite_refusal(None))?;
    Ok(Some(batch))
}

#[cfg(test)]
pub(crate) fn check_caret(
    cut: u64,
    native: &FrameRecord,
    output: &super::Publication,
    art: &SpriteFigure,
) -> Result<(), super::Outcome> {
    let Some(batch) = composed(output, Some(art))? else {
        return Ok(());
    };
    let native_low = crate::source::OAM_LOW_TABLE
        .read(&native.wram)
        .map_err(|_| super::data_failure(Some(cut), "native discovery caret entries"))?;
    let native_high = crate::source::OAM_HIGH_TABLE
        .read(&native.wram)
        .map_err(|_| super::data_failure(Some(cut), "native discovery caret settings"))?;
    let (entries, _) = native_low.as_chunks::<4>();
    let expected = caret_projection(entries.iter().copied(), native_high)?;
    let written = batch
        .oam
        .low
        .iter()
        .map(|e| [e.x, e.y, e.tile, e.attributes]);
    let actual = caret_projection(written, &batch.oam.high)?;
    super::super::compared(cut, &expected, &actual)
}

#[cfg(test)]
fn caret_projection(
    entries: impl Iterator<Item = [u8; 4]>,
    high: &[u8],
) -> Result<[Observation; 2], Outcome> {
    #[derive(PartialEq, serde::Serialize)]
    enum Layer {
        Caret,
        Scene,
        Room,
    }
    let mut caret = Vec::new();
    let mut order = Vec::new();
    for (slot, sprite) in entries.enumerate() {
        let [_, y, _, attributes] = sprite;
        if matches!(y, 224 | 240) {
            continue;
        }
        let cohort = match (attributes >> 1) & 7 {
            6 => {
                caret.extend(sprite);
                let settings = high[slot / 4] >> (slot % 4).strict_mul(2);
                caret.push(settings & 3);
                Layer::Caret
            }
            7 => Layer::Scene,
            _ => Layer::Room,
        };
        if order.last() != Some(&cohort) {
            order.push(cohort);
        }
    }
    Ok([
        Observation {
            field: "discovery.caret".to_owned(),
            bytes: caret,
        },
        Observation::encoded("discovery.caret-order", &order)?,
    ])
}
