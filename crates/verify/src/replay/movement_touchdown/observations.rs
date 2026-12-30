use game::production::{Production, movement_touchdown::Publication};
use player::appearance::{Figure, TouchdownGraphics};
use player::movement::Samus;

use super::Outputs;
use player::movement::FloorResponseKind;
use player::movement::{TravelDistance, VerticalSpeed};
use player::pose::Action;
use serde::{Deserialize, Serialize};
use sound::{CueAllowance, CueId, SenderProgress, SoundGroup};
use std::num::Wrapping;
use types::Fixed;
use types::Heading;

fn fixed_fp16(Wrapping(raw): Fixed) -> i64 {
    i64::from(raw)
}

fn travelled_fp16(TravelDistance(distance): TravelDistance) -> i64 {
    fixed_fp16(distance)
}

fn speed_fp16(VerticalSpeed(speed): VerticalSpeed) -> i64 {
    fixed_fp16(speed)
}

use super::super::{
    audio::fixture_cue, compare::Observation, data_failure, readers::ExpectedCut, result::Outcome,
    sender_offer,
};

const CLIP: &str = "movement.touchdown.floor_clip";
const FIT: &str = "movement.touchdown.body_fit";
const RESPONSE: &str = "movement.touchdown.floor_response";
const OFFER: &str = "sender.touchdown_offer";
const GRAPHICS: &str = "appearance.touchdown_graphics";

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
enum SelectedAction {
    Landing,
    Other,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum GraphicsPlacement {
    #[serde(rename = "ClearAtmosphericSlots2And3")]
    ClearAtmosphericPair,
}

#[derive(Serialize)]
struct FloorEvidence {
    action: SelectedAction,
    response: FloorResponseKind,
    speed: i64,
}

#[derive(Serialize)]
struct ContactPublication {
    index: usize,
    cue: CueId,
    allowance: CueAllowance,
}

#[derive(Serialize)]
enum FigurePublication {
    MatchesShown,
    DifferentFigure,
}

#[derive(Serialize)]
struct GraphicsPublication {
    index: usize,
    figure: FigurePublication,
    placement: GraphicsPlacement,
}

#[derive(Deserialize)]
pub(crate) struct Captured {
    pub(crate) cut: u64,
    selected_action: SelectedAction,
    #[serde(rename = "movement_floor_clipped_down_fp16")]
    floor_clip_fp16: i64,
    #[serde(rename = "body_before_fit_x_fp16")]
    unfit_x_fp16: i64,
    #[serde(rename = "body_before_fit_y_fp16")]
    unfit_y_fp16: i64,
    #[serde(rename = "body_after_fit_x_fp16")]
    fitted_x_fp16: i64,
    #[serde(rename = "body_after_fit_y_fp16")]
    fitted_y_fp16: i64,
    accepted_floor: FloorResponseKind,
    #[serde(rename = "pulled_speed_before_response_fp16")]
    pulled_speed_fp16: i64,
    cue: fixture_cue::Cue,
    group: SoundGroup,
    allowance: CueAllowance,
    touchdown_graphics: TouchdownGraphics,
    graphics_placement: GraphicsPlacement,
    contact_service_queue: fixture_cue::Queue,
    contact_service_progress: fixture_cue::Progress,
    #[serde(rename = "contact_service_master_ticks")]
    service_master_ticks: u64,
    observed: Markers,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Markers {
    contact_ingress: Marker,
    graphics_opportunity: Marker,
    clear_graphics_slots: Marker,
    graphics_complete: Marker,
    clear_vertical_motion: Marker,
}

#[derive(Deserialize)]
struct Marker {
    master_ticks: u64,
}

impl Captured {
    pub(crate) fn compare_with(
        self,
        fifo: &sender_offer::ContactFifo,
    ) -> Result<ExpectedCut, Outcome> {
        if self.has_ordered_contact(fifo) {
            self.ordered_cut(fifo)
        } else {
            Err(data_failure(
                Some(self.cut),
                "touchdown independent consumer bracket",
            ))
        }
    }

    fn ordered_cut(&self, fifo: &sender_offer::ContactFifo) -> Result<ExpectedCut, Outcome> {
        let semantics = self.fields(fifo)?;
        let offer = Observation::encoded(
            OFFER,
            std::slice::from_ref(&ContactPublication {
                index: 0,
                cue: self.cue.id(),
                allowance: self.allowance,
            }),
        )?;
        let graphics = Observation::encoded(
            GRAPHICS,
            std::slice::from_ref(&GraphicsPublication {
                index: 1,
                figure: FigurePublication::MatchesShown,
                placement: self.graphics_placement,
            }),
        )?;
        Ok(ExpectedCut {
            fields: semantics.iter().cloned().chain([offer, graphics]).collect(),
            semantic_count: semantics.len(),
            semantics,
            output_count: 2,
            replies: 0,
        })
    }

    fn has_ordered_contact(&self, fifo: &sender_offer::ContactFifo) -> bool {
        self.selected_action == SelectedAction::Landing
            && self.touchdown_graphics == TouchdownGraphics::Published
            && self.group == SoundGroup::Contact
            && fifo.ingress_prefetch == self.observed.contact_ingress.master_ticks
            && self.observed.contact_ingress.master_ticks
                < self.observed.graphics_opportunity.master_ticks
            && self.observed.graphics_opportunity.master_ticks
                < self.observed.clear_graphics_slots.master_ticks
            && self.observed.clear_graphics_slots.master_ticks
                < self.observed.graphics_complete.master_ticks
            && self.observed.graphics_complete.master_ticks
                < self.observed.clear_vertical_motion.master_ticks
            && self.observed.clear_vertical_motion.master_ticks < self.service_master_ticks
            && fifo.service_master_ticks == self.service_master_ticks
            && fifo.queue == *self.contact_service_queue.cues()
            && fifo.progress == SenderProgress::from(self.contact_service_progress)
    }

    fn fields(&self, fifo: &sender_offer::ContactFifo) -> Result<Vec<Observation>, Outcome> {
        let mut fields = BodyEvidence {
            position: PositionEvidence {
                x_fp16: self.fitted_x_fp16,
                y_fp16: self.fitted_y_fp16,
            },
            downward_speed_fp16: 0,
        }
        .observations();
        fields.push(sequence(CLIP, &[self.floor_clip_fp16]));
        fields.push(
            PositionEvidence {
                x_fp16: self.unfit_x_fp16,
                y_fp16: self.unfit_y_fp16,
            }
            .before_fit(),
        );
        fields.push(Observation::encoded(
            RESPONSE,
            &Some(FloorEvidence {
                action: self.selected_action,
                response: self.accepted_floor,
                speed: self.pulled_speed_fp16,
            }),
        )?);
        fields.extend(sender_offer::observations(&fifo.queue, &fifo.progress)?);
        Ok(fields)
    }
}

struct PositionEvidence {
    x_fp16: i64,
    y_fp16: i64,
}

impl PositionEvidence {
    fn from_position(
        types::Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        }: types::Position,
    ) -> Self {
        Self {
            x_fp16: i64::from(x),
            y_fp16: i64::from(y),
        }
    }

    fn before_fit(self) -> Observation {
        sequence(FIT, &[self.x_fp16, self.y_fp16])
    }
}

struct BodyEvidence {
    position: PositionEvidence,
    downward_speed_fp16: i64,
}

impl BodyEvidence {
    fn observations(self) -> Vec<Observation> {
        Vec::from([
            Observation::quantity("movement.position.x", self.position.x_fp16),
            Observation::quantity("movement.position.y", self.position.y_fp16),
            Observation::quantity("movement.vertical_speed", self.downward_speed_fp16),
        ])
    }
}

fn sequence(field: &str, values: &[i64]) -> Observation {
    Observation {
        field: field.to_owned(),
        bytes: values.iter().copied().flat_map(i64::to_le_bytes).collect(),
    }
}

struct StateFields {
    shown_figure: Figure,
    fields: Vec<Observation>,
}

impl StateFields {
    fn read(owner: &Production) -> Result<Self, Outcome> {
        let missing = || data_failure(None, "touchdown projection scope");
        let world = owner.world();
        let samus = world.movement.as_ref().ok_or_else(missing)?;
        let shown_figure = world.figure.ok_or_else(missing)?;
        let audio = world.audio.as_deref().ok_or_else(missing)?;
        let fields = state_fields(samus, audio)?;
        Ok(Self {
            shown_figure,
            fields,
        })
    }
}

fn figure_publication(figure: Figure, shown: Figure) -> FigurePublication {
    if figure == shown {
        FigurePublication::MatchesShown
    } else {
        FigurePublication::DifferentFigure
    }
}

pub(crate) fn actual(owner: &Production, outputs: &Outputs) -> Result<Vec<Observation>, Outcome> {
    let StateFields {
        shown_figure,
        mut fields,
    } = StateFields::read(owner)?;
    let movement = &outputs.movement;
    fields.push(sequence(
        CLIP,
        &[travelled_fp16(movement.travelled[Heading::Down])],
    ));
    fields.push(PositionEvidence::from_position(movement.position_after_moves).before_fit());
    let response = movement.floor_response.map(|response| FloorEvidence {
        action: if matches!(shown_figure.pose.action, Action::Landing(_)) {
            SelectedAction::Landing
        } else {
            SelectedAction::Other
        },
        response: response.kind,
        speed: speed_fp16(response.speed),
    });
    fields.push(Observation::encoded(RESPONSE, &response)?);
    let calls = published_calls(&outputs.publications.ordered, shown_figure);
    fields.push(Observation::encoded(OFFER, &calls.offers)?);
    fields.push(Observation::encoded(GRAPHICS, &calls.graphics)?);
    Ok(fields)
}

struct PublishedCalls {
    graphics: Vec<GraphicsPublication>,
    offers: Vec<ContactPublication>,
}

fn published_calls(publications: &[Publication], shown_figure: Figure) -> PublishedCalls {
    let mut calls = PublishedCalls {
        offers: Vec::new(),
        graphics: Vec::new(),
    };
    for (index, publication) in publications.iter().copied().enumerate() {
        match publication {
            Publication::Effect(report) => calls.offers.push(ContactPublication {
                index,
                cue: report.cue,
                allowance: report.allowance,
            }),
            Publication::Graphics(player::appearance::LandingAtmosphereCleared(figure)) => {
                calls.graphics.push(GraphicsPublication {
                    index,
                    figure: figure_publication(figure, shown_figure),
                    placement: GraphicsPlacement::ClearAtmosphericPair,
                });
            }
        }
    }
    calls
}

pub(crate) fn initial(owner: &Production) -> Result<Vec<Observation>, Outcome> {
    let StateFields { mut fields, .. } = StateFields::read(owner)?;
    fields.extend([
        sequence(CLIP, &[]),
        sequence(FIT, &[]),
        Observation::encoded(RESPONSE, &None::<FloorEvidence>)?,
        Observation::encoded(OFFER, &Vec::<ContactPublication>::new())?,
        Observation::encoded(GRAPHICS, &Vec::<GraphicsPublication>::new())?,
    ]);
    Ok(fields)
}

fn state_fields(samus: &Samus, audio: &sound::State) -> Result<Vec<Observation>, Outcome> {
    let mut fields = BodyEvidence {
        position: PositionEvidence::from_position(samus.position),
        downward_speed_fp16: fixed_fp16(samus.vertical.speed),
    }
    .observations();
    let contact = &audio.sender.senders[SoundGroup::Contact];
    fields.extend(sender_offer::observations(
        contact.queue.cues(),
        &contact.progress,
    )?);
    Ok(fields)
}
