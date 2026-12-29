use super::compare::{Observation, framed};
use super::readers::{ExpectedCut, record};
use super::{
    Sources, appearance, camera, data_failure, hud,
    index::{FixtureFile, Window},
    movement, ordinary,
    result::Outcome,
};
use crate::cache::Cache;
use serde::Deserialize;
use std::num::Wrapping;
use types::{Pair, Position};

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

fn check_alignment(
    window: &Window<'_>,
    captured: &Expected,
    carried: &Carried,
) -> Result<(), Outcome> {
    let &carry_cut = window.cuts.start();
    let &map_cut = window.cuts.end();
    let [first, second] = &captured.opportunity;
    if captured.format != "scoped-movement-map-expected-v1"
        || captured.row != window.row
        || captured.required_carried_owner_cut != carry_cut
        || captured.second_consumer_cut != map_cut
        || first.end_cut != carry_cut
        || second.end_cut != map_cut
        || second.carried.is_some()
        || carried.complete_movement_appearance_camera_expected_source_cut != carry_cut
    {
        Err(data_failure(
            None,
            "early Map expected opportunity alignment",
        ))
    } else {
        Ok(())
    }
}

fn check_carry(
    movement: &player::movement::Samus,
    carried: &Carried,
    carry_cut: u64,
) -> Result<(), Outcome> {
    let [x, y] = carried.late_whole;
    let [sub_x, sub_y] = carried.late_fraction;
    if movement.position
        == (Pair {
            x: types::fixed(Wrapping(x), sub_x),
            y: types::fixed(Wrapping(y), sub_y),
        })
    {
        Ok(())
    } else {
        Err(data_failure(
            Some(carry_cut),
            "early Map independent carry alignment",
        ))
    }
}

impl Expectations {
    pub(crate) fn for_played(
        file: &FixtureFile,
        window: &Window<'_>,
        sources: &Sources,
        content: &ordinary::Content,
    ) -> Result<Self, Outcome> {
        let &last = window.cuts.end();
        let mut cache = super::row_cache(sources, window.row, last)?;
        Self::load(window, file.read(&sources.native)?, &mut cache, content)
    }

    pub(crate) fn played_actual(
        &self,
        state: &game::production::played::State,
        position: Position,
        cut: u64,
    ) -> Result<Vec<Observation>, Outcome> {
        let mapped = map_actual(&state.hud, position, cut)?;
        let carried = if cut == self.captured.required_carried_owner_cut {
            carry(
                &state.samus.movement,
                CompletedPicture {
                    appearance: state.samus.appearance.animation,
                    playing: state.samus.figure,
                    camera: state.camera,
                },
            )?
        } else {
            Vec::new()
        };
        Ok(mapped.into_iter().chain(carried).collect())
    }

    fn load(
        window: &Window<'_>,
        captured: Expected,
        cache: &mut Cache,
        content: &ordinary::Content,
    ) -> Result<Self, Outcome> {
        let &carry_cut = window.cuts.start();
        let [first, _] = &captured.opportunity;
        let Some(carried) = &first.carried else {
            return Err(data_failure(
                Some(carry_cut),
                "early Map carry record locator",
            ));
        };
        check_alignment(window, &captured, carried)?;
        let record = record(cache, carry_cut)?;
        let movement = movement::seed(&record.wram)?;
        check_carry(&movement, carried, carry_cut)?;
        let drawn = appearance::running_animation(&record.wram, &content.appearance)?;
        let camera = camera::seed(&record.wram)?;
        let carry = carry(
            &movement,
            CompletedPicture {
                appearance: drawn.animation,
                playing: drawn.figure,
                camera,
            },
        )?;
        Ok(Self { captured, carry })
    }

    pub(crate) fn read(&self, cut: u64) -> Result<ExpectedCut, Outcome> {
        let each = self
            .captured
            .opportunity
            .iter()
            .find(|each| each.end_cut == cut)
            .ok_or_else(|| data_failure(Some(cut), "early Map comparison opportunity"))?;
        let [x, y] = each.early_whole;
        let [sub_x, sub_y] = each.early_fraction;
        let position = Pair {
            x: types::fixed(Wrapping(x), sub_x),
            y: types::fixed(Wrapping(y), sub_y),
        };
        let explored = explored_bytes(each.explored.as_bytes(), cut)?;
        let mapped = Vec::from(map_observations(
            position,
            explored,
            each.map_words
                .iter()
                .flat_map(|coordinate| coordinate.to_le_bytes())
                .collect(),
        ));
        let carried = if cut == self.captured.required_carried_owner_cut {
            self.carry.clone()
        } else {
            Vec::new()
        };
        let fields: Vec<Observation> = mapped.into_iter().chain(carried).collect();
        Ok(ExpectedCut {
            semantic_count: fields.len(),
            semantics: fields.clone(),
            fields,
            output_count: 0,
            replies: 0,
        })
    }
}

fn explored_bytes(explore_hex: &[u8], cut: u64) -> Result<Vec<u8>, Outcome> {
    if explore_hex.len() == 512 {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "early Map explored extent"))
    }?;
    match explore_hex.as_chunks::<2>() {
        (chunks, []) => chunks
            .iter()
            .copied()
            .map(hex_byte)
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(|| data_failure(Some(cut), "early Map bitmap encoding")),
        (_, [_, ..]) => Err(data_failure(Some(cut), "early Map explored extent")),
    }
}

fn map_observations(
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }: Position,
    explored: Vec<u8>,
    window: Vec<u8>,
) -> [Observation; EARLY_FIELDS] {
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

struct CompletedPicture {
    appearance: player::appearance::Animation,
    playing: player::appearance::Figure,
    camera: ::camera::Camera,
}

fn carry(
    movement: &player::movement::Samus,
    CompletedPicture {
        appearance,
        playing,
        camera,
    }: CompletedPicture,
) -> Result<Vec<Observation>, Outcome> {
    let movement_observation =
        ordinary::state_observation("movement.ordinary-completion", movement)?;
    let appearance_field = "appearance.ordinary-completion";
    let appearance_observation = Observation::unframed(
        appearance_field,
        &Vec::from([
            framed(appearance_field, &appearance)?,
            framed(appearance_field, &playing)?,
        ]),
    )?;
    let camera_observation = Observation::encoded("camera.ordinary-completion", &camera)?;
    Ok(Vec::from([
        movement_observation,
        appearance_observation,
        camera_observation,
    ]))
}

fn map_actual(
    hud: &::hud::HudState,
    position: Position,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let grid =
        super::hud::tilemap(hud).map_err(|_| data_failure(Some(cut), "early Map tile encoding"))?;
    let (chunks, _) = grid.as_chunks::<64>();
    let window = chunks
        .iter()
        .flat_map(|row| row.iter().skip(52).take(10).copied())
        .collect();
    Ok(Vec::from(map_observations(
        position,
        hud::explored_bitmap(hud),
        window,
    )))
}

fn hex_byte(digits: [u8; 2]) -> Option<u8> {
    u8::from_str_radix(core::str::from_utf8(&digits).ok()?, 16).ok()
}
