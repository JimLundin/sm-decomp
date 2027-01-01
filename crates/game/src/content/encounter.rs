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
    definition: Option<(String, Content)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    timing: Option<WarningTimingChoice>,
    music: Option<WarningMusic>,
    countdown: Option<WarningCountdownInput>,
    key: Option<AreaBoss>,
}

impl Serialize for Settings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let rules = self
            .candidate()
            .warning_rules()
            .map_err(|_| serde::ser::Error::custom("unadmitted warning"))?;
        let start = rules.activation();
        (
            u8::from(self.timing == Some(WarningTimingChoice::NextEligibleTurn)),
            rules.track(),
            start.countdown.minutes,
            start.countdown.seconds,
            start.defeat,
        )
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

fn with_admitted<R>(
    reference: &Content,
    Encounter {
        candidate,
        definition,
    }: Encounter<'_>,
    available: impl Fn(WarningResource<'_>) -> bool,
    run: impl FnOnce(&WarningEncounter<'_, Tile>, &Content) -> Result<R, played::Fault>,
) -> Result<R, played::Fault> {
    reference.with_model(|base| {
        let admit = |definitions: &[WarningDefinition<'_, Tile>]| {
            let selected = WarningEncounter::admit(candidate, base, definitions, available)
                .map_err(played::Fault::Encounter)?;
            let source = definition
                .filter(|entry| entry.name == selected.successor())
                .map(|entry| entry.art)
                .unwrap_or(reference);
            run(&selected, source)
        };
        match definition {
            None => admit(&[]),
            Some(entry) => entry.art.with_model(|model| {
                admit(&[WarningDefinition {
                    name: entry.name,
                    family: entry.family,
                    immediate_successor: entry.immediate_successor,
                    content: model,
                }])
            }),
        }
    })
}

impl RoomAdmission {
    pub fn with_encounter(
        &self,
        destination: RoomVersion,
        encounter: Encounter<'_>,
        music: &sound::MusicBank,
    ) -> Result<Self, AdmissionFault> {
        let Encounter {
            candidate,
            definition,
        } = encounter;
        let mut content = self.content().clone();
        let mut rules = self.rules().clone();
        let reference = content
            .warning
            .as_ref()
            .ok_or_else(|| refused(WarningRefusal::MissingDefinition))?;
        let head = available(&content, destination)?;
        let check = |resource: WarningResource<'_>| match resource {
            WarningResource::HeadSlot => head.as_ref().and_then(StationActors::ridley).is_some(),
            WarningResource::Track(track) => music.resolve_track(track).is_some(),
        };
        let successor = with_admitted(reference, encounter, check, |selected, _| {
            Ok(selected.successor().to_owned())
        })
        .map_err(AdmissionFault::Played)?;
        rules.encounter = Settings {
            timing: candidate.replacement_timing,
            music: candidate.music,
            countdown: candidate.countdown_seconds,
            key: candidate.progress_key,
        };
        content.encounter = if definition.is_none()
            && successor == REFERENCE_WARNING
            && rules.encounter.warning().map_err(AdmissionFault::Played)? == WarningRules::REFERENCE
            && candidate.replacement_timing != Some(WarningTimingChoice::NextEligibleTurn)
        {
            rules.encounter = Settings::default();
            None
        } else {
            Some(Binding {
                room: destination.room,
                version: destination.version,
                successor,
                definition: definition.map(|item| (item.name.to_owned(), item.art.clone())),
            })
        };
        Self::new(content, rules)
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

impl Sources<'_> {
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
            .map(|(name, art)| Definition {
                name,
                family: WarningSuccessorFamily::Warning,
                immediate_successor: None,
                art,
            });
        with_admitted(
            reference,
            Encounter {
                candidate,
                definition: alternate,
            },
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

pub(crate) fn check_patches(art: &data::assets::ridley_warning::Art) -> Option<()> {
    let patches = art
        .sprites
        .iter()
        .chain(art.foreground.iter().map(|item| &item.patch));
    for patch in patches {
        let _ = crate::exact::encode::tiles::warning_sheet_span(patch)
            .filter(|span| span.end <= crate::state::video::VRAM_WORDS)?;
    }
    Some(())
}
