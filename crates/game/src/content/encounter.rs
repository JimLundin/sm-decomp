use crate::production::{AdmissionFault, RoomAdmission, played};
use actors::bosses::ridley::outcome::AreaBoss;
use actors::population::encounter::{
    REFERENCE_WARNING, WarningCandidate, WarningCountdownInput, WarningDefinition,
    WarningEncounter, WarningMusic, WarningRefusal, WarningResource, WarningSuccessorFamily,
    WarningTimingChoice,
};
use actors::population::roster::StationActors;
use actors::population::stage::Stage;
use actors::warning::WarningRules;
use data::assets::art::Tile;
use played::warning::Content;
use rooms::loader::{RoomId, RoomVersion};
use serde::Serialize;
use session::progress::{Progress, Version};

#[derive(Clone, Copy)]
pub struct Definition<'a> {
    pub name: &'a str,
    pub family: WarningSuccessorFamily,
    pub immediate_successor: Option<&'a str>,
    pub art: &'a Content,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Binding {
    room: RoomId,
    version: Version,
    successor: String,
    definition: Option<NamedWarning>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct NamedWarning {
    name: String,
    art: Content,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    timing: Option<WarningTimingChoice>,
    music: Option<WarningMusic>,
    countdown: Option<WarningCountdownInput>,
    key: Option<AreaBoss>,
}

#[derive(Serialize)]
enum ReplacementTiming {
    WhenReady,
    NextEligibleTurn,
}

#[derive(Serialize)]
struct RuleIdentity<'a> {
    timing: ReplacementTiming,
    track: &'a sound::MusicTrack,
    minutes: u8,
    seconds: u8,
    defeat: actors::bosses::ridley::outcome::CeresDefeat,
}

impl Serialize for Settings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let rules = self
            .candidate()
            .warning_rules()
            .map_err(|_| serde::ser::Error::custom("unadmitted warning"))?;
        let start = rules.activation();
        let timing = match self.timing {
            None | Some(WarningTimingChoice::WhenReady) => Some(ReplacementTiming::WhenReady),
            Some(WarningTimingChoice::NextEligibleTurn) => {
                Some(ReplacementTiming::NextEligibleTurn)
            }
            Some(WarningTimingChoice::Unsupported) => None,
        }
        .ok_or_else(|| serde::ser::Error::custom("unadmitted timing"))?;
        RuleIdentity {
            timing,
            track: rules.track(),
            minutes: start.countdown.minutes,
            seconds: start.countdown.seconds,
            defeat: start.defeat,
        }
        .serialize(serializer)
    }
}

impl Settings {
    fn check_unbound(self) -> Result<(), AdmissionFault> {
        if self.timing == Some(WarningTimingChoice::NextEligibleTurn)
            || self.warning().map_err(AdmissionFault::Played)? != WarningRules::REFERENCE
        {
            return Err(refused(WarningRefusal::MissingDefinition));
        }
        Ok(())
    }

    fn candidate(self) -> WarningCandidate<'static> {
        WarningCandidate {
            replacement_timing: self.timing,
            music: self.music,
            countdown_seconds: self.countdown,
            progress_key: self.key,
            ..WarningCandidate::default()
        }
    }

    pub(crate) fn warning(self) -> Result<WarningRules, played::Fault> {
        self.candidate()
            .warning_rules()
            .map_err(played::Fault::Encounter)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Encounter<'a> {
    pub candidate: WarningCandidate<'a>,
    pub definition: Option<Definition<'a>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Sources<'a> {
    pub content: &'a played::Content,
    pub rules: &'a played::Rules,
}

struct WarningModels<'a> {
    reference: &'a Content,
    base: &'a actors::warning::picture::WarningContent<'a, Tile>,
    definitions: &'a [WarningDefinition<'a, Tile>],
}

fn with_admitted<R>(
    reference: &Content,
    request: Encounter<'_>,
    available: impl Fn(WarningResource<'_>) -> bool,
    run: impl FnOnce(&WarningEncounter<'_, Tile>, &Content) -> Result<R, played::Fault>,
) -> Result<R, played::Fault> {
    reference.with_model(|base| match request.definition {
        None => request.admit(
            WarningModels {
                reference,
                base,
                definitions: &[],
            },
            available,
            run,
        ),
        Some(entry) => entry.art.with_model(|model| {
            request.admit(
                WarningModels {
                    reference,
                    base,
                    definitions: &[WarningDefinition {
                        name: entry.name,
                        family: entry.family,
                        immediate_successor: entry.immediate_successor,
                        content: model,
                    }],
                },
                available,
                run,
            )
        }),
    })
}

impl RoomAdmission {
    pub fn with_encounter(
        &self,
        destination: RoomVersion,
        encounter: Encounter<'_>,
        music: &sound::MusicBank,
    ) -> Result<Self, AdmissionFault> {
        let content = self.content();
        let reference = content
            .warning
            .as_ref()
            .ok_or_else(|| refused(WarningRefusal::MissingDefinition))?;
        let head = available(content, destination)?;
        let successor = with_admitted(
            reference,
            encounter,
            |resource| match resource {
                WarningResource::HeadSlot => {
                    head.as_ref().and_then(StationActors::ridley).is_some()
                }
                WarningResource::Track(track) => music.resolve_track(track).is_some(),
            },
            |selected, _| Ok(selected.successor().to_owned()),
        )
        .map_err(AdmissionFault::Played)?;
        let settings = encounter.settings();
        let binding = encounter.bind(destination, successor, settings)?;
        let rules = played::Rules {
            encounter: binding.as_ref().map(|_| settings).unwrap_or_default(),
            ..self.rules().clone()
        };
        Self::new(
            played::Content {
                encounter: binding,
                ..content.clone()
            },
            rules,
        )
    }
}

impl Encounter<'_> {
    fn admit<R>(
        self,
        WarningModels {
            reference,
            base,
            definitions,
        }: WarningModels<'_>,
        available: impl Fn(WarningResource<'_>) -> bool,
        run: impl FnOnce(&WarningEncounter<'_, Tile>, &Content) -> Result<R, played::Fault>,
    ) -> Result<R, played::Fault> {
        let selected = WarningEncounter::admit(self.candidate, base, definitions, available)
            .map_err(played::Fault::Encounter)?;
        let source = self
            .definition
            .filter(|entry| entry.name == selected.successor())
            .map(|entry| entry.art)
            .unwrap_or(reference);
        run(&selected, source)
    }

    const fn settings(self) -> Settings {
        Settings {
            timing: self.candidate.replacement_timing,
            music: self.candidate.music,
            countdown: self.candidate.countdown_seconds,
            key: self.candidate.progress_key,
        }
    }
    fn bind(
        self,
        destination: RoomVersion,
        successor: String,
        settings: Settings,
    ) -> Result<Option<Binding>, AdmissionFault> {
        if self.definition.is_none()
            && successor == REFERENCE_WARNING
            && settings.warning().map_err(AdmissionFault::Played)? == WarningRules::REFERENCE
            && settings.timing != Some(WarningTimingChoice::NextEligibleTurn)
        {
            return Ok(None);
        }
        let definition = self.definition.map(|item| NamedWarning {
            name: item.name.to_owned(),
            art: item.art.clone(),
        });
        Ok(Some(Binding {
            room: destination.room,
            version: destination.version,
            successor,
            definition,
        }))
    }
}

const fn refused(reason: WarningRefusal) -> AdmissionFault {
    AdmissionFault::Played(played::Fault::Encounter(reason))
}

fn available(
    content: &played::Content,
    destination: RoomVersion,
) -> Result<Option<StationActors>, AdmissionFault> {
    let plan = content
        .loader
        .version_plan(destination)
        .map_err(played::Fault::RoomLoad)
        .map_err(AdmissionFault::Played)?;
    let population = actors::Population {
        entries: plan.population.clone(),
        random: shared_random::RandomNumber(0),
    };
    let progress = WarningRules::REFERENCE.progress(Stage::Calm, &Progress::default().defeated);
    Ok(actors::answer_population(
        &population,
        progress,
        &content.ceres_colours,
        &content.door_program,
    )
    .map(|result| result.placement.actors))
}

impl Binding {
    const fn destination(&self) -> RoomVersion {
        RoomVersion {
            room: self.room,
            version: self.version,
        }
    }
}

impl played::Content {
    pub(crate) fn check_encounter(&self, rules: &played::Rules) -> Result<(), AdmissionFault> {
        let settings = rules.encounter;
        let Some(binding) = &self.encounter else {
            return settings.check_unbound();
        };
        let head = available(self, binding.destination())?;
        Sources {
            content: self,
            rules,
        }
        .selected(binding.destination(), head.as_ref(), |_, _| Ok(()))
        .map_err(AdmissionFault::Played)
    }
}

impl<'a> Sources<'a> {
    fn for_room(self, destination: RoomVersion, settings: Settings) -> Encounter<'a> {
        let binding = self
            .content
            .encounter
            .as_ref()
            .filter(|entry| entry.destination() == destination);
        let candidate = match binding {
            None => WarningCandidate {
                progress_key: settings.key,
                ..WarningCandidate::default()
            },
            Some(entry) => WarningCandidate {
                successor: Some(&entry.successor),
                ..settings.candidate()
            },
        };
        let alternate = binding
            .and_then(|entry| entry.definition.as_ref())
            .map(|stored| Definition {
                name: &stored.name,
                family: WarningSuccessorFamily::Warning,
                immediate_successor: None,
                art: &stored.art,
            });
        Encounter {
            candidate,
            definition: alternate,
        }
    }
    pub(crate) fn selected<R>(
        self,
        destination: RoomVersion,
        occupants: Option<&StationActors>,
        run: impl FnOnce(&WarningEncounter<'_, Tile>, &Content) -> Result<R, played::Fault>,
    ) -> Result<R, played::Fault> {
        let settings = self.rules.encounter;
        let reference = self
            .content
            .warning
            .as_ref()
            .ok_or(played::Fault::Encounter(WarningRefusal::MissingDefinition))?;
        with_admitted(
            reference,
            self.for_room(destination, settings),
            |resource| match resource {
                WarningResource::HeadSlot => {
                    occupants.and_then(StationActors::last_ridley).is_some()
                }
                WarningResource::Track(track) => {
                    data::assets::music::named_track_number(track).is_some()
                }
            },
            run,
        )
    }
}

pub(crate) fn checked_art(
    art: data::assets::ridley_warning::Art,
) -> Option<data::assets::ridley_warning::Art> {
    if !art.has_prepared_glyphs() {
        return None;
    }
    let patches = art
        .sprites
        .iter()
        .chain(art.foreground.iter().map(|item| &item.patch));
    for patch in patches {
        let _ = crate::exact::encode::tiles::warning_sheet_span(patch)
            .filter(|span| span.end <= crate::state::video::VRAM_WORDS)?;
    }
    Some(art)
}
