use super::{
    DiscoveryOrder, DiscoveryState, EggStage, ExpectedCut, FrameRecord, HatchObservation,
    Observation, Pair, word,
};
use actors::clock::Participation;
use game::state::video::NmiBatch;
use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::{
    SpriteColourRow, SpriteDrawRequest, SpriteFigure, SpriteLayer, SpritePicture, SpritePiece,
    SpritePriority, SpriteSize,
};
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
    ) -> Option<Vec<Observation>> {
        self.semantic(current, &sounds(previous, current)?)
    }

    pub(crate) fn at(&mut self, prev: &FrameRecord, r: &FrameRecord) -> Option<ExpectedCut> {
        let finished = crate::replay::played::platform::finished(r);
        let offers = sounds(prev, r)?;
        let semantics = self.semantic(r, &offers)?;
        let mut fields = semantics.clone();
        let reply = if word(r, 0x1f51) == 0xb370 && word(prev, 0x1f51) != 0xb370 {
            DiscoveryReply::ReadyForPageThree
        } else {
            DiscoveryReply::Playing
        };
        let room = if finished && word(prev, 0x1a57) != 0 {
            Participation::Ran
        } else {
            Participation::Skipped
        };
        fields.extend(effects(offers.into_iter(), reply, room));
        fields.push(picture(if finished { Some(native_oam(r)?) } else { None }));
        Some(ExpectedCut {
            semantic_count: semantics.len(),
            output_count: fields.len().checked_sub(semantics.len())?,
            fields,
            semantics,
            replies: 0,
        })
    }

    fn semantic(&mut self, r: &FrameRecord, offers: &[(u16, u16)]) -> Option<Vec<Observation>> {
        if offers.iter().any(|(id, _)| *id == 0x0323) {
            self.slime = Slime::Shed;
        }
        let egg = self.egg(r)?.bytes();
        let [baby, pulse] = if word(r, 0x1b37) == 0 {
            [Vec::new(), Vec::new()]
        } else {
            hatchling(r, self.slime)?
        };
        let [fragments, droplets] = particles(r)?;
        let order = match word(r, 0x1a57) {
            0 => DiscoveryOrder::Hidden,
            1 => DiscoveryOrder::SceneFirst,
            0xffff => DiscoveryOrder::SamusFirst,
            _ => return None,
        };
        Some(semantic_fields(
            [egg, baby, pulse, fragments, droplets],
            order,
        ))
    }
    fn egg(&mut self, r: &FrameRecord) -> Option<EggStage> {
        if word(r, 0x1b39) == 0 {
            return Some(EggStage::Absent);
        }
        match word(r, 0x1b59) {
            0xa8e8 => Some(EggStage::Waiting),
            0x93d9 => {
                let completed = word(r, 0x05b6);
                let start = *self.hatch_start.get_or_insert(completed);
                Some(EggStage::Hatching(completed.wrapping_sub(start)))
            }
            0xa903 => Some(EggStage::Spent),
            _ => None,
        }
    }
}

impl EggStage {
    fn bytes(self) -> Vec<u8> {
        match self {
            Self::Absent => vec![0],
            Self::Waiting => vec![1],
            Self::Hatching(age) => hatching(age),
            Self::Spent => vec![3],
        }
    }
}

impl HatchObservation {
    pub(super) fn cut(self) -> ExpectedCut {
        let egg = field("egg", self.egg.bytes());
        ExpectedCut {
            fields: vec![egg.clone(), page_three(self.reply)],
            semantics: vec![egg],
            semantic_count: 1,
            output_count: 1,
            replies: 0,
        }
    }
}

fn hatchling(r: &FrameRecord, slime: Slime) -> Option<[Vec<u8>; 2]> {
    let motion = match word(r, 0x1b57) {
        0xba5e => BabyMotion::Inside,
        0xba73 => BabyMotion::Rising {
            vertical: speed(r, 0x1a4f)?,
            slime,
        },
        0xbb0d => BabyMotion::Hovering {
            left: u8::try_from(word(r, 0x1a4d)).ok()?,
        },
        0xbb24 => BabyMotion::Following {
            velocity: Pair {
                x: speed(r, 0x1a4d)?,
                y: speed(r, 0x1a4f)?,
            },
            cry: u8::try_from(word(r, 0x1b97)).ok()?,
        },
        _ => return None,
    };
    let pulse = match word(r, 0x1b37) {
        0xcc2b => None,
        ptr @ (0xcc2f | 0xcc33 | 0xcc37 | 0xcc3b) => Some(
            ((ptr.checked_sub(0xcc2f)? / 4).checked_mul(10)?)
                .checked_add(10)?
                .checked_sub(word(r, 0x1b77))?,
        ),
        _ => return None,
    };
    Some([baby(position(r, 13), motion), age_bytes(pulse)])
}

fn speed(record: &FrameRecord, at: usize) -> Option<Speed> {
    let value = word(record, at).cast_signed();
    if value % 32 != 0 {
        return None;
    }
    i8::try_from(value / 32).ok().map(Speed)
}

fn particles(r: &FrameRecord) -> Option<[Vec<u8>; 2]> {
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
                fragments.push(particle(identity, place, None, steps));
            }
            0x8fa8 => drops.push(particle(identity, place, Some(false), steps)),
            ptr @ (0x8faf | 0x8fb6 | 0x8fbd | 0x8fc4) => {
                let step = (ptr.checked_sub(0x8faf)? / 7).checked_mul(10)?;
                let age = step
                    .checked_add(10)?
                    .checked_sub(word(r, 0x1b5d_usize.saturating_add(at)))?;
                drops.push(particle(identity, place, Some(true), age));
            }
            _ => {}
        }
    }
    if fragments.len() > MOST_FRAGMENTS || drops.len() > MOST_DROPLETS {
        return None;
    }
    Some([fragments, drops].map(|mut pieces| {
        pieces.sort_by_key(|row| row.first().copied());
        pieces.into_iter().flatten().collect()
    }))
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
    library: u8,
    code: u8,
}

fn sounds(prev: &FrameRecord, r: &FrameRecord) -> Option<Vec<(u16, u16)>> {
    let mut events = Vec::new();
    for queue in [
        Queue {
            end: 0x647,
            slots: 0x666,
            library: 2,
            code: 11,
        },
        Queue {
            end: 0x648,
            slots: 0x676,
            library: 3,
            code: 35,
        },
    ] {
        collect_queue_sounds(prev, r, queue, &mut events)?;
    }
    Some(events)
}

fn collect_queue_sounds(
    previous: &FrameRecord,
    current: &FrameRecord,
    queue: Queue,
    events: &mut Vec<(u16, u16)>,
) -> Option<()> {
    let mut head = *previous.wram.get(queue.end)?;
    let stop = *current.wram.get(queue.end)?;
    if head >= 16 || stop >= 16 {
        return None;
    }
    while head != stop {
        if *current
            .wram
            .get(queue.slots.checked_add(usize::from(head))?)?
            == queue.code
        {
            events.push((u16::from_be_bytes([queue.library, queue.code]), 6));
        }
        head = head.wrapping_add(1) % 16;
    }
    Some(())
}

fn field(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("discovery.{name}"),
        bytes,
    }
}

fn point(place: RoomPoint, bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&place.x.0.to_le_bytes());
    bytes.extend_from_slice(&place.y.0.to_le_bytes());
}

const fn rank(order: DiscoveryOrder) -> u8 {
    match order {
        DiscoveryOrder::Hidden => 0,
        DiscoveryOrder::SceneFirst => 1,
        DiscoveryOrder::SamusFirst => 2,
    }
}

fn hatching(age: u16) -> Vec<u8> {
    let [lo, hi] = age.to_le_bytes();
    Vec::from([2, lo, hi])
}

pub(crate) fn state(
    owner: &DiscoveryState,
    scene: Option<&DiscoveryScene>,
) -> Option<Vec<Observation>> {
    let egg = match owner.egg {
        Egg::Absent => Vec::from([0]),
        Egg::Waiting => Vec::from([1]),
        Egg::Hatching { age, .. } => hatching(age),
        Egg::Spent => Vec::from([3]),
    };
    let [baby, pulse] = if let Some(hatchling) = owner.baby {
        let age = match hatchling.pulse {
            Pulse::Unseen => None,
            Pulse::Showing(cursor) => Some(clip::age(cursor, &scene?.baby)?),
        };
        [baby(hatchling.place, hatchling.motion), age_bytes(age)]
    } else {
        [Vec::new(), Vec::new()]
    };
    let fragments = owner
        .fragments
        .as_slice()
        .iter()
        .flat_map(|part| particle(part.identity.0, part.place, None, part.steps))
        .collect();
    let mut droplets = Vec::new();
    for drop in owner.droplets.as_slice() {
        let (splashing, age) = match drop.stage {
            DropletStage::Falling { steps } => (false, steps),
            DropletStage::Splashing { show } => (true, clip::age(show, &scene?.splash)?),
        };
        droplets.extend(particle(drop.identity.0, drop.place, Some(splashing), age));
    }
    Some(semantic_fields(
        [egg, baby, pulse, fragments, droplets],
        owner.order,
    ))
}

fn age_bytes(age: Option<u16>) -> Vec<u8> {
    age.into_iter().flat_map(u16::to_le_bytes).collect()
}

fn particle(identity: u8, place: RoomPoint, splashing: Option<bool>, age: u16) -> Vec<u8> {
    let mut bytes = Vec::from([identity]);
    point(place, &mut bytes);
    bytes.extend(splashing.map(u8::from));
    bytes.extend(age.to_le_bytes());
    bytes
}

fn baby(place: RoomPoint, motion: BabyMotion) -> Vec<u8> {
    let mut baby = Vec::new();
    point(place, &mut baby);
    match motion {
        BabyMotion::Inside => baby.push(0),
        BabyMotion::Rising { vertical, slime } => baby.extend([
            1,
            vertical.0.cast_unsigned(),
            u8::from(slime == Slime::Shed),
        ]),
        BabyMotion::Hovering { left } => baby.extend([2, left]),
        BabyMotion::Following { velocity, cry } => baby.extend([
            3,
            velocity.x.0.cast_unsigned(),
            velocity.y.0.cast_unsigned(),
            cry,
        ]),
    }
    baby
}

fn semantic_fields(bytes: [Vec<u8>; 5], order: DiscoveryOrder) -> Vec<Observation> {
    ["egg", "baby", "pulse", "fragments", "droplets"]
        .into_iter()
        .zip(bytes)
        .map(|(name, value)| field(name, value))
        .chain(core::iter::once(field("order", Vec::from([rank(order)]))))
        .collect()
}

pub(super) fn page_three(reply: DiscoveryReply) -> Observation {
    field(
        "page-three",
        vec![u8::from(reply == DiscoveryReply::ReadyForPageThree)],
    )
}

pub(crate) fn effects(
    sounds: impl Iterator<Item = (u16, u16)>,
    reply: DiscoveryReply,
    room: Participation,
) -> [Observation; 3] {
    let mut offers = Vec::new();
    for (sound, allowance) in sounds {
        offers.extend(sound.to_le_bytes());
        offers.extend(allowance.to_le_bytes());
    }
    [
        field("sounds", offers),
        page_three(reply),
        field(
            "room-turn",
            Vec::from([u8::from(room == Participation::Ran)]),
        ),
    ]
}

pub(crate) fn picture(oam: Option<(DiscoveryOrder, Vec<u8>)>) -> Observation {
    let mut bytes = Vec::new();
    if let Some((order, pieces)) = oam {
        bytes.push(rank(order));
        bytes.extend(pieces);
    }
    field("oam", bytes)
}

fn native_oam(r: &FrameRecord) -> Option<(DiscoveryOrder, Vec<u8>)> {
    let low = crate::source::OAM_LOW_TABLE
        .read(&r.wram)
        .ok()?
        .as_chunks::<4>()
        .0;
    visible(
        low.iter().copied(),
        crate::source::OAM_HIGH_TABLE.read(&r.wram).ok()?,
    )
}

fn visible(
    entries: impl Iterator<Item = [u8; 4]>,
    high: &[u8],
) -> Option<(DiscoveryOrder, Vec<u8>)> {
    let mut pieces = Vec::new();
    let mut last_scene = None;
    let mut first_scene = None;
    let mut first_room = None;
    let mut last_room = None;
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
                first_scene.get_or_insert(i);
                last_scene = Some(i);
            }
            6 => {}
            _ => {
                first_room.get_or_insert(i);
                last_room = Some(i);
            }
        }
    }
    let order = match (first_scene, last_scene, first_room, last_room) {
        (None, None, None, None) => DiscoveryOrder::Hidden,
        (Some(_), Some(scene), Some(room), Some(_)) if scene < room => DiscoveryOrder::SceneFirst,
        (Some(scene), Some(_), Some(_), Some(room)) if room < scene => DiscoveryOrder::SamusFirst,
        _ => return None,
    };
    Some((order, pieces))
}

pub(crate) fn draw(
    output: &super::Publication,
) -> Result<Option<(DiscoveryOrder, Vec<u8>)>, super::Outcome> {
    let Some(batch) = composed(output, None)? else {
        return Ok(None);
    };
    let entries = batch
        .oam
        .low
        .iter()
        .map(|e| [e.x, e.y, e.tile, e.attributes]);
    visible(entries, &batch.oam.high)
        .map(Some)
        .ok_or_else(|| super::data_failure(None, "discovery sprite groups"))
}

fn composed(
    output: &super::Publication,
    caret_figure: Option<&SpriteFigure>,
) -> Result<Option<NmiBatch>, super::Outcome> {
    let room_figure = SpriteFigure::new(
        vec![SpritePiece {
            offset: PieceOffset::new(0, 0)
                .ok_or_else(|| super::data_failure(None, "discovery room witness offset"))?,
            look: render::sprite::SpriteLook {
                size: SpriteSize::Small,
                picture: SpritePicture::FIRST,
                colour_row: SpriteColourRow::FIRST,
                priority: SpritePriority::BEHIND_ALL,
                flip: types::Flip::None,
            },
        }],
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
    let expected = caret_projection(native_low.as_chunks::<4>().0.iter().copied(), native_high);
    let written = batch
        .oam
        .low
        .iter()
        .map(|e| [e.x, e.y, e.tile, e.attributes]);
    let actual = caret_projection(written, &batch.oam.high);
    super::super::compared(cut, &expected, &actual)
}

#[cfg(test)]
fn caret_projection(entries: impl Iterator<Item = [u8; 4]>, high: &[u8]) -> [Observation; 2] {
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
                6
            }
            7 => 7,
            _ => 0,
        };
        if order.last() != Some(&cohort) {
            order.push(cohort);
        }
    }
    [field("caret", caret), field("caret-order", order)]
}
