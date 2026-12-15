use super::compare::{Observation, framed};
use super::readers::{
    ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, record,
};
use super::{appearance, camera, hud};
use crate::cache::Cache;
use game::production::{
    AdvanceInput, Content as WorldContent, FrameInput, Production, ProductionContent,
    ProductionOutputs, ProductionRules, ProductionSeed,
    connected::{self as production, early_map as map},
};

use super::{
    Sources, connected, data_failure,
    index::{Case, Window},
    movement,
    result::Outcome,
};
use crate::lock::Sha256;
use game::production::played::{CameraInputs, FrameActivity, Inputs};
use serde::Deserialize;
use std::num::Wrapping;
use types::{Buttons, Hitbox, Item, Pair, Parity, Parts};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Borrowed {
    format: String,
    repository: String,
    row: String,
    initial_cut: u64,
    terrain_source_cut: u64,
    initial_wram_sha256: String,
    opportunity: [Opportunity; 2],
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
enum OrdinaryGuards {
    Clear,
    Suppressed,
}

impl From<bool> for OrdinaryGuards {
    fn from(clear: bool) -> Self {
        if clear { Self::Clear } else { Self::Suppressed }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    end_cut: u64,
    locked_held_index: u64,
    locked_edge_before_index: u64,
    held: u16,
    pressed: u16,
    equipped_items: Vec<Item>,
    parity: Parity,
    energy: u16,
    liquid: Dry,
    sounds_waiting: u8,
    contact_suppressors: Vec<ContactSuppressor>,
    cinematic: movement::Cinematic,
    elevator_moving: movement::Elevator,
    ordinary_guards_clear: OrdinaryGuards,
    solid_actor: Vec<Actor>,
    camera: CameraInputs,
    map: SourceMap,
}

#[derive(Deserialize)]
enum Dry {
    None,
}

#[derive(Clone, Copy, Deserialize)]
enum ContactSuppressor {
    Cinematic,
    Boss,
    SpecialColours,
}

impl ContactSuppressor {
    const fn activity(self) -> player::appearance::Activity {
        match self {
            Self::Cinematic => player::appearance::Activity::Cinematic,
            Self::Boss => player::appearance::Activity::Boss,
            Self::SpecialColours => player::appearance::Activity::SpecialColourTime,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Actor {
    centre: [u16; 2],
    radius: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent source map activity and events"
)]
struct SourceMap {
    enabled: bool,
    room_origin: [u16; 2],
    room_size_blocks: [u16; 2],
    area: u8,
    map_collected: bool,
    frame_count: u8,
    turned_on: bool,
    mother_brain_falls: bool,
}

#[derive(Clone, Copy)]
struct SeedContext<'a> {
    record: &'a [u8],
    content: &'a connected::Content,
}

#[derive(Clone, Copy)]
struct ReviewedOrigin<'a> {
    window: &'a Window<'a>,
    repository: Option<&'a str>,
    seed: SeedContext<'a>,
}

fn inputs(
    source: Borrowed,
    origin: ReviewedOrigin<'_>,
    [prior, first_pad, second_pad]: [u16; 3],
) -> Result<[Current; 2], Outcome> {
    let ReviewedOrigin {
        window,
        repository,
        seed,
    } = origin;
    if source.format != "scoped-movement-map-input-v1"
        || Some(source.repository.as_str()) != repository
        || source.row != window.row
        || source.initial_cut != window.origin
        || source.terrain_source_cut != window.origin
        || source.initial_wram_sha256 != Sha256::of(seed.record).to_string()
    {
        return Err(data_failure(
            Some(window.origin),
            "early Map source and seed alignment",
        ));
    }
    let [first, second] = source.opportunity;
    Ok([
        first.inputs(*window.cuts.start(), seed, [prior, first_pad])?,
        second.inputs(*window.cuts.end(), seed, [first_pad, second_pad])?,
    ])
}

impl Opportunity {
    fn inputs(
        self,
        cut: u64,
        seed: SeedContext<'_>,
        [previous, held]: [u16; 2],
    ) -> Result<Current, Outcome> {
        let SeedContext {
            record: seed,
            content,
        } = seed;
        let pressed = held & !previous;
        if self.end_cut != cut
            || self.locked_held_index != cut.saturating_sub(1)
            || self.locked_edge_before_index != cut.saturating_sub(2)
            || movement::pad(held).0 != self.held
            || movement::pad(pressed).0 != self.pressed
            || held & 0x4000 != 0
            || pressed & 0x2000 != 0
            || self.map.turned_on
            || self.map.mother_brain_falls
            || self.elevator_moving == movement::Elevator::Moving
            || !matches!(self.ordinary_guards_clear, OrdinaryGuards::Clear)
        {
            return Err(data_failure(Some(cut), "early Map ordinary ingress"));
        }
        let Dry::None = self.liquid;
        let pair = |[x, y]: [u16; 2]| Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        };
        let actors = self
            .solid_actor
            .into_iter()
            .map(|actor| Hitbox {
                centre: pair(actor.centre),
                radius: pair(actor.radius),
            })
            .collect();
        let mut items = types::Set::default();
        for item in self.equipped_items {
            items[item] = true;
        }
        let mut activities = types::Set::default();
        for suppressor in self.contact_suppressors {
            activities[suppressor.activity()] = true;
        }
        if activities[player::appearance::Activity::Cinematic]
            != (self.cinematic == movement::Cinematic::Active)
        {
            return Err(data_failure(Some(cut), "early Map cinematic lifetime"));
        }
        let (suit, grapple) = super::appearance::suit_and_grapple(seed)?;
        let movement = Inputs {
            held: Buttons(self.held),
            pressed: Buttons(self.pressed),
            items,
            parity: self.parity,
            energy: types::WholeEnergy::new(self.energy)
                .ok_or_else(|| data_failure(Some(cut), "early Map energy"))?,
            liquid: player::appearance::Liquid::NONE,
            sounds_waiting: player::appearance::SoundsWaiting::new(self.sounds_waiting)
                .ok_or_else(|| data_failure(Some(cut), "early Map queue occupancy"))?,
            activities,
            charge: super::appearance::charge(seed)?,
            suit,
            grapple,
            geometry: movement::level_world(seed, &content.movement, actors)?,
            camera: self.camera,
            camera_frame: super::connected::camera_frame(seed, seed)?,
            activity: FrameActivity::Inactive,
        };
        Ok(Current {
            cut,
            movement,
            map: self.map,
        })
    }
}

struct Current {
    cut: u64,
    movement: Inputs,
    map: SourceMap,
}

#[derive(Clone, Copy)]
struct HudNeighbours {
    stock_at_start: ::hud::StockAtStart,
    status: (types::WholeEnergy, types::supplies::Supplies),
    muted_by: Option<::hud::Mute>,
    moved_by: ::hud::MovedBy,
    facing: types::Facing,
    position: Pair<u16>,
    countdown: ::hud::CountdownInputs,
}

impl HudNeighbours {
    fn read(cache: &mut Cache, cut: u64) -> Result<Self, Outcome> {
        let start = record(cache, cut.saturating_sub(1))?;
        let end = record(cache, cut)?;
        Ok(Self {
            stock_at_start: hud::stock_at_start(&start.wram)?,
            status: hud::status(&end.wram)?,
            muted_by: hud::muted_by(&end.wram)?,
            moved_by: hud::moved_by(&start.wram)?,
            facing: hud::facing(&start.wram)?,
            position: hud::position(&start.wram)?,
            countdown: hud::countdown_inputs(&start.wram, &end.wram)?,
        })
    }
}

pub(crate) struct InputTape {
    current: [Current; 2],
    neighbours: [HudNeighbours; 2],
    hud: hud::Content,
    rules: ::hud::Rules,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    format: String,
    row: String,
    required_carried_owner_cut: u64,
    second_consumer_cut: u64,
    opportunity: [CapturedMap; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapturedMap {
    end_cut: u64,
    early_whole: [u16; 2],
    early_fraction: [u16; 2],
    explored: String,
    map_words: [u16; 15],
    carried: Option<Carried>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Carried {
    late_whole: [u16; 2],
    late_fraction: [u16; 2],
    complete_movement_appearance_camera_expected_source_cut: u64,
}

pub(crate) struct Expectations {
    captured: Expected,
    carry: Vec<Observation>,
}

const EARLY_FIELDS: usize = 4;

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let window = case.cache_window()?;
    let (first, second) = (*window.cuts.start(), *window.cuts.end());
    let mut cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let origin = record(&mut cache, window.origin)?;
    let content = connected::Content {
        movement: movement::Content::load(&sources.rom)?,
        appearance: appearance::Content::load(&sources.rom)?,
    };
    let pads = [
        record(
            &mut cache,
            window
                .origin
                .checked_sub(1)
                .ok_or_else(|| data_failure(Some(window.origin), "early Map preceding input"))?,
        )?
        .pad
        .0,
        origin.pad.0,
        record(&mut cache, first)?.pad.0,
    ];
    let read_word = |offset: usize| {
        origin
            .wram
            .get(offset..offset.saturating_add(2))
            .and_then(|bytes| bytes.try_into().ok())
            .map(u16::from_le_bytes)
    };
    if read_word(0x09b8) != Some(0x4000) || read_word(0x09ba) != Some(0x2000) {
        return Err(data_failure(
            Some(window.origin),
            "early Map locked HUD control bindings",
        ));
    }
    let files = case.fixture_pair()?;
    let current = inputs(
        files.inputs.read(&sources.native)?,
        ReviewedOrigin {
            window: &window,
            repository: files.repository.as_deref(),
            seed: SeedContext {
                record: &origin.wram,
                content: &content,
            },
        },
        pads,
    )?;
    let neighbours = [
        HudNeighbours::read(&mut cache, first)?,
        HudNeighbours::read(&mut cache, second)?,
    ];
    let hud = hud::Content::load(&sources.rom)?;
    let seed_hud = hud::decode_state(&origin.wram)?;
    let expected = Expectations::load(
        &window,
        files.expected.read(&sources.native)?,
        &mut cache,
        &content,
    )?;
    let (appearance, playing) = appearance::running_owner(&origin.wram, &content.appearance)?;
    let mut seed = production::seed(
        movement::seed(&origin.wram)?,
        appearance,
        playing,
        camera::seed(&origin.wram, &camera::Content)?,
    )
    .map_err(|_| data_failure(Some(window.origin), "early Map admitted owner state"))?;
    seed.hud = Some(seed_hud);
    let content = ProductionContent::Systems(Box::new(WorldContent {
        movement: Some(Box::new(content.movement.movement)),
        appearance: Some(Box::new(content.appearance.appearance)),
    }));
    let rules = ProductionRules::Systems(Box::default());
    let production = Production::admit(
        ProductionSeed::Systems(Box::new(seed), production::selection(true)),
        content.clone(),
        rules.clone(),
    )
    .map_err(|_| data_failure(Some(window.origin), "early Map production admission"))?;
    Ok(AdmittedCase {
        production,
        content,
        rules,
        inputs: InputReader::EarlyMap(Box::new(InputTape {
            current,
            neighbours,
            hud,
            rules: ::hud::Rules::reference(),
        })),
        expected: ExpectedReader::EarlyMap(Box::new(expected)),
        actual: ActualReader::EarlyMap { carry_cut: first },
        schedule: Vec::from([first, second]),
    })
}

impl InputTape {
    fn input(&self, cut: u64) -> Result<AdvanceInput<'_>, Outcome> {
        let (current, neighbours) = self
            .current
            .iter()
            .zip(&self.neighbours)
            .find(|(current, _)| current.cut == cut)
            .ok_or_else(|| data_failure(Some(cut), "early Map input opportunity"))?;
        let map = &current.map;
        Ok(AdvanceInput::Systems(FrameInput {
            borrowed: game::production::Borrowed {
                connected: Some(production::FrameInput {
                    inputs: &current.movement,
                    map: Some(map::MapFrame {
                        hud: ::hud::FrameInputs {
                            frame: ::hud::FrameCount(map.frame_count),
                            stock_at_start: neighbours.stock_at_start,
                            moved_by: neighbours.moved_by,
                            controls: ::hud::Controls {
                                select: ::hud::SelectButton::NotPressed,
                                cancel: ::hud::CancelButton::NotPressed,
                                facing: neighbours.facing,
                            },
                            mini_map: ::hud::MiniMapInputs {
                                runs: ::hud::MiniMapTurn::Runs,
                                turned_on: map.turned_on.into(),
                                position: neighbours.position,
                                room: hud::room_from_words(map.room_origin, map.room_size_blocks),
                                map_collected: map.map_collected.into(),
                            },
                            mother_brain_falls: map.mother_brain_falls.into(),
                            energy: neighbours.status.0,
                            supplies: neighbours.status.1,
                            collected: None,
                            muted_by: neighbours.muted_by,
                            dropped_before_status_bar: ::hud::Dropped::Nothing,
                            dropped_after_status_bar: ::hud::Dropped::Nothing,
                            countdown: neighbours.countdown,
                        },
                        enabled: map.enabled,
                        map: self.hud.map_area(map.area)?,
                        pictures: &self.hud.pictures,
                        rules: &self.rules,
                    }),
                }),
                ..game::production::Borrowed::default()
            },
        }))
    }

    pub fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        production
            .advance(self.input(cut)?)
            .map_err(|fault| super::production_failure(cut, fault))
    }
}

impl Expectations {
    pub(crate) fn for_played(
        file: &super::index::FixtureFile,
        window: &Window<'_>,
        sources: &Sources,
        content: &connected::Content,
    ) -> Result<Self, Outcome> {
        let mut cache = super::row_cache(sources, window.row, *window.cuts.end())?;
        Self::load(window, file.read(&sources.native)?, &mut cache, content)
    }

    pub(crate) fn played_actual(
        &self,
        state: &game::production::played::State,
        position: types::Position,
        cut: u64,
    ) -> Result<Vec<Observation>, Outcome> {
        map_actual(
            &state.hud,
            CompletedOwners {
                movement: &state.samus.movement,
                appearance: state.samus.appearance.animation,
                playing: state.samus.figure,
                camera: state.camera,
            },
            [position.x.0, position.y.0],
            Some(cut),
            cut == self.captured.required_carried_owner_cut,
        )
    }

    fn load(
        window: &Window<'_>,
        captured: Expected,
        cache: &mut Cache,
        content: &connected::Content,
    ) -> Result<Self, Outcome> {
        let (carry_cut, map_cut) = (*window.cuts.start(), *window.cuts.end());
        let [first, second] = &captured.opportunity;
        let Some(carried) = &first.carried else {
            return Err(data_failure(
                Some(carry_cut),
                "early Map carry record locator",
            ));
        };
        if captured.format != "scoped-movement-map-expected-v1"
            || captured.row != window.row
            || captured.required_carried_owner_cut != carry_cut
            || captured.second_consumer_cut != map_cut
            || first.end_cut != carry_cut
            || second.end_cut != map_cut
            || second.carried.is_some()
            || carried.complete_movement_appearance_camera_expected_source_cut != carry_cut
        {
            return Err(data_failure(
                None,
                "early Map expected opportunity alignment",
            ));
        }
        let record = record(cache, carry_cut)?;
        let movement = movement::seed(&record.wram)?;
        let position = movement.position;
        if [position.x.words(), position.y.words()] != {
            let [x, y] = carried.late_whole;
            let [sub_x, sub_y] = carried.late_fraction;
            [(x, sub_x), (y, sub_y)]
        } {
            return Err(data_failure(
                Some(carry_cut),
                "early Map independent carry alignment",
            ));
        }
        let (state, playing) = appearance::running_animation(&record.wram, &content.appearance)?;
        let camera = camera::seed(&record.wram, &camera::Content)?;
        let carry = carry(CompletedOwners {
            movement: &movement,
            appearance: state,
            playing,
            camera,
        });
        Ok(Self { captured, carry })
    }

    pub fn read(&self, cut: u64) -> Result<ExpectedCut, Outcome> {
        let each = self
            .captured
            .opportunity
            .iter()
            .find(|each| each.end_cut == cut)
            .ok_or_else(|| data_failure(Some(cut), "early Map comparison opportunity"))?;
        let [x, y] = each.early_whole;
        let [sub_x, sub_y] = each.early_fraction;
        let position = [
            types::fixed(Wrapping(x), sub_x).0,
            types::fixed(Wrapping(y), sub_y).0,
        ];
        let explore_hex = each.explored.as_bytes();
        if explore_hex.len() != 512 {
            return Err(data_failure(Some(cut), "early Map explored extent"));
        }
        let explored = explore_hex
            .as_chunks::<2>()
            .0
            .iter()
            .map(|digits| {
                let hex = core::str::from_utf8(digits).ok()?;
                u8::from_str_radix(hex, 16).ok()
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| data_failure(Some(cut), "early Map bitmap encoding"))?;
        let mut fields = Vec::from(map_observations(
            position,
            explored,
            each.map_words
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect(),
        ));
        if cut == self.captured.required_carried_owner_cut {
            fields.extend(self.carry.iter().cloned());
        }
        Ok(ExpectedCut {
            semantic_count: fields.len(),
            semantics: fields.clone(),
            fields,
            output_count: 0,
            replies: 0,
        })
    }
}

fn map_observations(
    position: [u32; 2],
    explored: Vec<u8>,
    window: Vec<u8>,
) -> [Observation; EARLY_FIELDS] {
    let [x, y] = position;
    [
        Observation {
            field: "hud.explored".to_owned(),
            bytes: explored,
        },
        Observation {
            field: "hud.map-window".to_owned(),
            bytes: window,
        },
        Observation::quantity("movement.position.x", i64::from(x)),
        Observation::quantity("movement.position.y", i64::from(y)),
    ]
}

struct CompletedOwners<'a> {
    movement: &'a player::movement::Samus,
    appearance: player::appearance::Animation,
    playing: player::appearance::Figure,
    camera: ::camera::Camera,
}

fn carry(
    CompletedOwners {
        movement,
        appearance,
        playing,
        camera,
    }: CompletedOwners<'_>,
) -> Vec<Observation> {
    let movement = connected::state_observation(movement).bytes;
    let appearance = canonical::to_bytes(&Vec::from([framed(&appearance), framed(&playing)]));
    let camera = framed(&camera);
    [
        ("movement.ordinary-completion", movement),
        ("appearance.ordinary-completion", appearance),
        ("camera.ordinary-completion", camera),
    ]
    .into_iter()
    .map(|(field, bytes)| Observation {
        field: field.to_owned(),
        bytes,
    })
    .collect()
}

#[derive(Clone, Copy)]
pub(crate) enum CarryProjection {
    Include,
    Omit,
}

impl From<bool> for CarryProjection {
    fn from(compare: bool) -> Self {
        if compare { Self::Include } else { Self::Omit }
    }
}

pub(crate) fn actual(
    production: &Production,
    cut: Option<u64>,
    compare_carry: CarryProjection,
) -> Result<Vec<Observation>, Outcome> {
    let Some(state) = production.world() else {
        return Err(data_failure(None, "early Map production world"));
    };
    let (Some(hud), Some(movement), Some(appearance), Some(playing), Some(camera)) = (
        &state.hud,
        &state.movement,
        &state.appearance,
        state.playing,
        state.camera,
    ) else {
        return Err(data_failure(None, "early Map owners"));
    };
    let position = match (state.early_map_position, cut) {
        (Some(position), _) => position,
        (None, None) => [movement.position.x.0, movement.position.y.0],
        (None, Some(cut)) => return Err(data_failure(Some(cut), "early Map publication")),
    };
    map_actual(
        hud,
        CompletedOwners {
            movement,
            appearance: appearance.animation,
            playing,
            camera,
        },
        position,
        cut,
        matches!(compare_carry, CarryProjection::Include),
    )
}

fn map_actual(
    hud: &::hud::HudState,
    owners: CompletedOwners<'_>,
    position: [u32; 2],
    cut: Option<u64>,
    compare_carry: bool,
) -> Result<Vec<Observation>, Outcome> {
    let grid =
        super::hud::tilemap(hud).map_err(|_| data_failure(cut, "early Map tile encoding"))?;
    let window = grid
        .as_chunks::<64>()
        .0
        .iter()
        .flat_map(|row| row.iter().skip(52).take(10).copied())
        .collect();
    let mut fields = Vec::from(map_observations(
        position,
        hud::explored_bitmap(hud),
        window,
    ));
    if compare_carry {
        fields.extend(carry(owners));
    }
    Ok(fields)
}

#[cfg(test)]
mod tests;
