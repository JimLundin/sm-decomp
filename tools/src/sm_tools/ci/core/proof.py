import tomllib
from dataclasses import dataclass
lazy from collections.abc import Mapping

from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.decoded import table, text

VERSION = 1
JOBS = FrozenList((
    "rules",
    "rust",
    "python",
    "adjusted",
    "engine-size",
    "replay",
    "faults",
))
STATUS = "local/{job}"
FIELDS = FrozenList((
    "version",
    "commit",
    "tree",
    "base",
    "base_tree",
    "tools",
    "recorded",
    "jobs",
))
CONTROL = 0x20
DELETE = 0x7F


class ProofError(ValueError):
    pass


@dataclass(frozen=True, slots=True)
class JobProof:
    seconds: int
    summary: str


@dataclass(frozen=True, slots=True)
class Proof:
    commit: str
    tree: str
    base: str
    base_tree: str
    tools: str
    recorded: str
    jobs: FrozenOrderedDict[str, JobProof]


def quoted(value: str) -> str:
    escaped = "".join(
        f"\\u{ord(char):04x}"
        if ord(char) < CONTROL or ord(char) == DELETE
        else "\\" + char
        if char in '"\\'
        else char
        for char in value
    )
    return f'"{escaped}"'


def to_toml(proof: Proof) -> str:
    head = (
        f"version = {VERSION}",
        *(
            f"{name} = {quoted(value)}"
            for name, value in (
                ("commit", proof.commit),
                ("tree", proof.tree),
                ("base", proof.base),
                ("base_tree", proof.base_tree),
                ("tools", proof.tools),
                ("recorded", proof.recorded),
            )
        ),
    )
    jobs = (
        line
        for name, job in proof.jobs.items()
        for line in (
            "",
            f"[jobs.{name}]",
            f"seconds = {job.seconds}",
            f"summary = {quoted(job.summary)}",
        )
    )
    return "\n".join((*head, *jobs)) + "\n"


def required(fields: Mapping[str, object], name: str) -> object:
    if name not in fields:
        message = f"proof: no {name}"
        raise ProofError(message)
    return fields[name]


def string(fields: Mapping[str, object], name: str) -> str:
    try:
        return text(required(fields, name))
    except TypeError as error:
        message = f"proof: {name}: {error}"
        raise ProofError(message) from error


def job_of(name: str, value: object) -> JobProof:
    try:
        fields = table(value)
    except TypeError as error:
        message = f"proof: jobs.{name}: {error}"
        raise ProofError(message) from error
    seconds = required(fields, "seconds")
    if isinstance(seconds, bool) or not isinstance(seconds, int) or seconds < 0:
        message = f"proof: jobs.{name}.seconds is not a count of seconds"
        raise ProofError(message)
    return JobProof(seconds, string(fields, "summary"))


def jobs_of(fields: Mapping[str, object]) -> FrozenOrderedDict[str, JobProof]:
    try:
        found = table(fields.get("jobs", {}))
    except TypeError as error:
        message = f"proof: jobs: {error}"
        raise ProofError(message) from error
    if unknown := FrozenList(name for name in found if name not in JOBS):
        message = f"proof: jobs outside {', '.join(JOBS)}: {', '.join(unknown)}"
        raise ProofError(message)
    return FrozenOrderedDict(
        (name, job_of(name, found[name])) for name in JOBS if name in found
    )


def from_toml(source: str) -> Proof:
    try:
        fields = tomllib.loads(source)
    except tomllib.TOMLDecodeError as error:
        message = f"proof: not TOML: {error}"
        raise ProofError(message) from error
    if unknown := FrozenList(name for name in fields if name not in FIELDS):
        message = f"proof: unknown fields {', '.join(unknown)}"
        raise ProofError(message)
    if required(fields, "version") != VERSION:
        message = f"proof: version {fields['version']!r}, not {VERSION}"
        raise ProofError(message)
    return Proof(
        commit=string(fields, "commit"),
        tree=string(fields, "tree"),
        base=string(fields, "base"),
        base_tree=string(fields, "base_tree"),
        tools=string(fields, "tools"),
        recorded=string(fields, "recorded"),
        jobs=jobs_of(fields),
    )


def status_context(job: str) -> str:
    return STATUS.format(job=job)
