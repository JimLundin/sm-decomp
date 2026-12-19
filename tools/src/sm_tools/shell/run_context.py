from typing import final
lazy from pathlib import Path

from std.collections import (
    FrozenOrderedDict,
    OrderedMapping,
    ReadableMapping,
    ReadableSequence,
)
from std.record import record

from sm_tools.ci.core.replay_data import LOCK, PINS, ROM_LINK
from sm_tools.ci.shell.replay_data import current
from sm_tools.repository.shell.progress import read_played_movie
from sm_tools.shell.engine_runner import (
    Job,
    JobResult,
    Selection,
    run_selection,
)
from sm_tools.shell.git import git
from sm_tools.shell.repository_data import RepositoryDataError
lazy from sm_tools.core.engine_runner import BuildRequest, Receipt


@final
@record
class SourceIdentity:
    revision: str
    tree: str


def source_identity(root: Path) -> SourceIdentity | None:
    checkout = str(root)
    status = git(
        checkout,
        "status",
        "--porcelain=v1",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    )
    if status.returncode or any(
        line[1:2] != " " for line in status.stdout.splitlines()
    ):
        return None
    if has_hidden_paths(checkout):
        return None
    head = git(checkout, "rev-parse", "HEAD")
    tree = git(checkout, "write-tree")
    if head.returncode or tree.returncode:
        return None
    return SourceIdentity(
        revision=head.stdout.strip(), tree=tree.stdout.strip()
    )


def has_hidden_paths(checkout: str) -> bool:
    found = git(checkout, "ls-files", "-v", "-z")
    return bool(found.returncode) or any(
        entry.startswith("S ") or entry[:1].islower()
        for entry in found.stdout.split("\0")
    )


def installed_inputs(
    root: Path, environment: ReadableMapping[str, str]
) -> OrderedMapping[str, str]:
    cache = environment.get("SM_CACHE")
    if not cache:
        return FrozenOrderedDict()
    install = (root / cache).resolve().parent
    if current(install) is not None:
        return FrozenOrderedDict()
    rom = environment.get("SM_ROM")
    native = environment.get("SM_AUDIO_NATIVE")
    return FrozenOrderedDict(
        (key, pin)
        for key, pin, installed in (
            (
                "rom_sha256",
                PINS.rom,
                rom
                and (root / rom).resolve() == (install / ROM_LINK).resolve(),
            ),
            (
                "asset_sha256",
                PINS.asset,
                native and (root / native).resolve() == install / "native",
            ),
        )
        if installed
    )


def pinned_playback(inputs: ReadableMapping[str, str]) -> bool:
    return (
        inputs.get("rom_sha256") == PINS.rom
        and inputs.get("asset_sha256") == PINS.asset
    )


def played_movie(
    root: Path, environment: ReadableMapping[str, str]
) -> str | None:
    lock = environment.get("SM_LOCK")
    if lock is None or (root / lock).resolve() != (root / LOCK).resolve():
        return None
    try:
        return read_played_movie(root)
    except OSError, RepositoryDataError:
        return None


def guard_source(job: Job, *, root: Path, source: SourceIdentity) -> Job:
    def run(
        paths: ReadableMapping[BuildRequest, Path], scratch: Path
    ) -> JobResult:
        result = job.run(paths, scratch)
        if result.outcome != "passed" or source_identity(root) == source:
            return result
        return JobResult(outcome="incomplete", receipts=result.receipts)

    return Job(name=job.name, builds=job.builds, run=run)


def receipt_path(
    name: str, *, root: Path, environment: ReadableMapping[str, str]
) -> Path:
    folder = environment.get("SM_RUN_RECEIPTS") or "target/engine-runs"
    return root / (environment.get("SM_RUN_RECEIPT") or f"{folder}/{name}.toml")


def execute(
    name: str,
    jobs: ReadableSequence[Job],
    *,
    root: Path,
    environment: ReadableMapping[str, str],
    inputs: ReadableMapping[str, str] | None = None,
) -> Receipt:
    output = receipt_path(name, root=root, environment=environment)
    output.parent.mkdir(parents=True, exist_ok=True)
    head = git(str(root), "rev-parse", "HEAD")
    head.check_returncode()
    pins = (
        inputs
        if inputs is not None
        else installed_inputs(root, environment=environment)
    )
    revision = head.stdout.strip()
    reviewed = name == "played" and pins.get("mode") == "reviewed"
    source = (
        source_identity(root) if reviewed and pinned_playback(pins) else None
    )
    movie = played_movie(root, environment) if source is not None else None
    if movie is not None and source is not None and source.revision == revision:
        pins = FrozenOrderedDict.of({
            **pins,
            "movie": movie,
            "tree": source.tree,
        })
        jobs = tuple(
            guard_source(job, root=root, source=source) for job in jobs
        )
    selection = Selection(
        revision=revision,
        name=name,
        inputs=pins,
        jobs=jobs,
    )
    return run_selection(
        selection, output=output, log=print, environment=environment
    )
