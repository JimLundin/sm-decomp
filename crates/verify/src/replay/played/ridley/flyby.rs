mod native;
mod plane;
use self::plane::{Plane, publish_tiles};
use super::super::played;
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use actors::ceres::ceres_getaway::{FlybyBabyBeat, FlybyWingBeat, GetawayState};
use actors::ceres::{GetawayEffects, GetawayView, RidleyPhase};
use data::assets::ridley_flyby::Flyby;
use oracle_record::FrameRecord;

pub(in crate::replay::played) use self::native::expected;

#[derive(Clone)]
pub(in crate::replay::played) struct Drawing {
    pub(in crate::replay::played) art: Flyby,
    plane: Plane,
    vram: Vec<u16>,
}

impl Drawing {
    pub(in crate::replay::played) fn unpublished(art: Flyby) -> Self {
        Self {
            art,
            plane: Plane::default(),
            vram: vec![0; game::state::video::VRAM_WORDS],
        }
    }

    pub(in crate::replay::played) fn new(art: Flyby, seed: &FrameRecord) -> Self {
        use game::state::video::{Mode7, Mode7Select, Scroll};
        let [aa, bb, cc, dd, pivot_x, pivot_y] = seed.ppu.m7;
        let [scroll_x, scroll_y] = seed.ppu.bg_scroll.first().copied().unwrap_or_default();
        Self {
            art,
            plane: Plane {
                transform: Mode7 {
                    matrix: [aa, bb, cc, dd],
                    centre: [pivot_x, pivot_y],
                    select: Mode7Select(seed.ppu.m7sel),
                },
                scroll: Scroll {
                    x: scroll_x,
                    y: scroll_y,
                },
            },
            vram: seed.vram.to_vec(),
        }
    }

    #[cfg(test)]
    pub(in crate::replay::played) fn retained(&self) -> Result<(Plane, Vec<Observation>), Outcome> {
        Ok((self.plane, native::tile_fields(&self.vram)?))
    }

    pub(in crate::replay::played) fn actual(
        &mut self,
        room: &played::State,
        effects: GetawayEffects,
    ) -> Result<Vec<Observation>, Outcome> {
        let bad = || data_failure(None, "Ridley flyby publication");
        let RidleyPhase::Getaway(state) = room.station.ridley.ok_or_else(bad)?.phase else {
            return Err(bad());
        };
        let mut fields = native::owned(owned(state));
        let transform = effects.view.transform();
        let mut matrix = [0; 4];
        for (coefficient, bits) in matrix.iter_mut().zip(transform.matrix) {
            *coefficient = i16::try_from(bits).map_err(|_| bad())?;
        }
        let pivot = [transform.pivot.x, transform.pivot.y];
        let scroll = [transform.scroll.x, transform.scroll.y];
        let active = observe_view(effects.view, room, self, &mut fields)?;
        self.plane.publish(if active {
            Some((matrix, pivot, scroll))
        } else {
            None
        });
        fields.extend(native::geometry(
            if active { 7 } else { 9 },
            if active { 0x80 } else { 0 },
            scroll,
            packed(matrix, pivot),
        ));
        fields.extend(self.published()?);
        fields.push(Observation::quantity(
            "ridley.flyby.sound",
            i64::from(effects.sound.is_some()),
        ));
        fields.push(Observation::quantity(
            "ridley.flyby.push",
            i64::from(effects.push.is_some()),
        ));
        Ok(fields)
    }
    fn published(&self) -> Result<Vec<Observation>, Outcome> {
        let mut fields = Vec::from(native::physical(
            9,
            self.plane.transform.select.0,
            [self.plane.scroll.x, self.plane.scroll.y],
            packed(self.plane.transform.matrix, self.plane.transform.centre),
        ));
        fields.extend(native::tile_fields(&self.vram)?);
        Ok(fields)
    }

    pub(in crate::replay::played) fn origin(
        &self,
        room: &played::State,
    ) -> Result<Vec<Observation>, Outcome> {
        let mut fields = self.published()?;
        if let Some(RidleyPhase::Getaway(state)) = room.station.ridley.map(|ridley| ridley.phase) {
            fields.extend(native::owned(owned(state)));
        }
        Ok(fields)
    }
}

fn observe_view(
    view: GetawayView,
    room: &played::State,
    drawing: &mut Drawing,
    fields: &mut Vec<Observation>,
) -> Result<bool, Outcome> {
    let GetawayView::Flyby {
        zoom,
        baby_look,
        wing_look,
        ..
    } = view
    else {
        return Ok(false);
    };
    let looks = [
        (baby_look, drawing.art.baby.as_slice()),
        (wing_look, drawing.art.wings.as_slice()),
    ];
    let batches = looks.into_iter().filter_map(|(look, table)| {
        look.map(|look| table.get(usize::from(look.index())).map(Vec::as_slice))
    });
    publish_batches(&mut drawing.vram, batches)?;
    let shades = room
        .palette
        .current
        .0
        .get(81..96)
        .ok_or_else(|| data_failure(None, "Ridley flyby publication"))?;
    fields.push(Observation::quantity(
        "ridley.flyby.zoom",
        i64::from(zoom.units()),
    ));
    fields.extend(
        ["ridley.flyby.body.current", "ridley.flyby.body.cgram"]
            .map(|field| native::words(field, shades.iter().map(|colour| colour.bits()))),
    );
    Ok(true)
}

fn publish_batches<'a>(
    vram: &mut [u16],
    batches: impl IntoIterator<Item = Option<&'a [data::assets::ridley_flyby::Tiles]>>,
) -> Result<(), Outcome> {
    let bad = || data_failure(None, "Ridley flyby publication");
    for batch in batches {
        let uploads = batch.ok_or_else(bad)?;
        publish_tiles(vram, uploads).ok_or_else(bad)?;
    }
    Ok(())
}

const fn packed([aa, bb, cc, dd]: [i16; 4], [pivot_x, pivot_y]: [i16; 2]) -> [i16; 6] {
    [aa, bb, cc, dd, pivot_x, pivot_y]
}

fn owned(state: GetawayState) -> native::State {
    let beats = |beats: actors::ceres::ceres_getaway::FlybyBeats| {
        let baby = match beats.baby {
            FlybyBabyBeat::First => 0,
            FlybyBabyBeat::ToThird => 1,
            FlybyBabyBeat::Third => 2,
            FlybyBabyBeat::ToFirst => 3,
        };
        let wings = match beats.wings {
            FlybyWingBeat::First => 0,
            FlybyWingBeat::Second => 1,
        };
        (baby, wings)
    };
    match state {
        GetawayState::GetawayReady(state) => {
            let (baby, wings) = beats(state);
            native::State::Ready { baby, wings }
        }
        GetawayState::FlyingPast(state) => {
            let (baby, wings) = beats(state.beats);
            native::State::Flying {
                shown: u16::try_from(state.shown.get()).unwrap_or(u16::MAX),
                scroll: [state.scroll.x, state.scroll.y],
                turn: state.turn.0,
                baby,
                wings,
            }
        }
        GetawayState::WarningReady => native::State::Warning,
    }
}
