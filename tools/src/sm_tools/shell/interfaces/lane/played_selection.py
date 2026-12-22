import sys
from os import environ
from pathlib import Path
from typing import Annotated, Final, Literal, final

import standards_cli.arguments
from standards_cli.schema import Flag, Positional
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err, Ok, catching
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import (
    CACHE_FOLDER,
    LOCK,
    NATIVE_FOLDER,
    ROM_LINK,
)
from sm_tools.core.ci.replay_selection import PLAYED_TEST, played_window
from sm_tools.core.ci.witnesses import single_test
from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application.engine_runner import (
    Job,
    JobResult,
    Selection,
    workspace_packages,
)
from sm_tools.shell.application.io import is_directory, is_file, resolved
from sm_tools.shell.application.repository.progress import read_played_movie
from sm_tools.shell.application.repository_data import ReplayLock, read
from sm_tools.shell.interfaces import run_context
from sm_tools.shell.interfaces.ci.played_evidence import reviewed_files
from sm_tools.shell.interfaces.ci.witnesses import witness_completion
from sm_tools.shell.interfaces.console import tee
from sm_tools.shell.interfaces.git import git
lazy from sm_tools.core.engine_runner import CargoPackageId, Receipt
lazy from sm_tools.shell.interfaces.run_context import SourceIdentity

REQUIRED: Final = ("SM_CACHE", "SM_ROM")


@final
@record
class Arguments:
    mode: Annotated[
        Literal["reviewed", "diagnostic"],
        Flag(
            spelling="--diagnostic",
            value="diagnostic",
            text="play explicit ROW/START-END cuts without a reviewed claim",
        ),
    ] = "reviewed"
    selectors: Annotated[
        FrozenList[str], Positional(metavar="ROW[/START-END]")
    ] = FrozenList[str]()

    @property
    def diagnostic(self) -> bool:
        return self.mode == "diagnostic"


def workspace_package(
    root: Path,
    *,
    manifest: Path,
    cargo: str,
) -> CargoPackageId:
    match workspace_packages(root, cargo).get(manifest):
        case None:
            message = f"{manifest} is not a workspace package"
            raise ValueError(message)
        case package:
            return package


def artifact(
    paths: OrderedMapping[BuildRequest, Path],
    *,
    request: BuildRequest,
) -> str:
    match paths.get(request):
        case None:
            message = f"no artifact for {request.target.name}"
            raise ValueError(message)
        case path:
            return str(path)


def reviewed_job(
    request: BuildRequest,
    *,
    verify: Path,
    selectors: OrderedSequence[str],
    environment: OrderedMapping[str, str],
    source: SourceIdentity | None,
) -> Job:
    root = Path(request.context.checkout)

    def reviewed(
        paths: OrderedMapping[BuildRequest, Path],
        scratch: Path,
    ) -> JobResult:
        if source is not None and run_context.source_identity(root) != source:
            return JobResult(outcome="incomplete")
        detail = scratch / "reviewed.toml"
        test_environment = FrozenOrderedDict.of({
            **environment,
            "SM_PLAYED": " ".join(selectors),
            "SM_PLAYED_RECEIPT": str(detail),
        })
        status, text = tee(
            artifact(paths, request=request),
            *single_test(PLAYED_TEST, "--ignored"),
            "--nocapture",
            cwd=verify,
            env=test_environment,
        )
        result = catching(ValueError)(witness_completion)(
            PLAYED_TEST, status, stdout=text
        )
        match result:
            case Err():
                _ = sys.stderr.write(
                    f"played: {PLAYED_TEST} did not complete as the one test\n"
                )
                return JobResult(outcome="incomplete")
            case _:
                pass
        has_receipt = is_file(detail)
        if result.value.passed and not has_receipt:
            _ = sys.stderr.write("played: the reviewed test wrote no receipt\n")
            return JobResult(outcome="incomplete")
        receipts = FrozenList((detail,)) if has_receipt else FrozenList[Path]()
        if not result.value.passed:
            return JobResult(outcome="failed", receipts=receipts)
        changed = (
            source is not None and run_context.source_identity(root) != source
        )
        return JobResult(
            outcome="incomplete" if changed else "passed",
            receipts=receipts,
        )

    return Job(
        name="reviewed",
        builds=FrozenList((request,)),
        run=reviewed,
    )


def diagnostic_job(
    request: BuildRequest,
    *,
    root: Path,
    selector: str,
    environment: OrderedMapping[str, str],
) -> Job:
    window = played_window(selector)
    if window is None:
        message = "a diagnostic selector must be ROW/START-END"
        raise ValueError(message)
    arguments = window.arguments(
        environment, lock=environment.get("SM_LOCK", "")
    )

    def diagnostic(
        paths: OrderedMapping[BuildRequest, Path],
        _scratch: Path,
    ) -> JobResult:
        status, _ = tee(
            artifact(paths, request=request),
            *arguments,
            cwd=root,
            env=environment,
        )
        return JobResult(outcome="failed" if status else "passed")

    return Job(
        name=f"diagnostic {selector}",
        builds=FrozenList((request,)),
        run=diagnostic,
    )


def played_jobs(
    root: Path,
    *,
    selectors: OrderedSequence[str],
    environment: OrderedMapping[str, str],
    diagnostic: bool,
    source: SourceIdentity | None = None,
) -> OrderedSequence[Job]:
    verify = root / "crates/verify"
    cargo = environment.get("CARGO") or "cargo"
    package = workspace_package(root, manifest=verify, cargo=cargo)
    context = BuildContext(
        checkout=root,
        target_dir=root / (environment.get("CARGO_TARGET_DIR") or "target"),
        profile="verify",
        cargo=cargo,
    )
    if diagnostic:
        request = BuildRequest(
            context=context,
            target=CargoTarget(
                package_id=package, name="replay", kind="bin", test=False
            ),
        )
        return FrozenList(
            diagnostic_job(
                request, root=root, selector=selector, environment=environment
            )
            for selector in selectors
        )
    request = BuildRequest(
        context=context,
        target=CargoTarget(
            package_id=package, name="verify", kind="lib", test=True
        ),
    )
    return FrozenList((
        reviewed_job(
            request,
            verify=verify,
            selectors=selectors,
            environment=environment,
            source=source,
        ),
    ))


def reviewed_paths(
    root: Path,
    *,
    environment: OrderedMapping[str, str],
) -> bool:
    cache = environment.get("SM_CACHE")
    rom = environment.get("SM_ROM")
    native = environment.get("SM_AUDIO_NATIVE")
    lock = environment.get("SM_LOCK")
    if not cache or not rom or not native or not lock:
        return False
    cache_path = Path(cache)
    install = cache_path.parent
    return (
        cache_path.name == CACHE_FOLDER
        and is_directory(cache_path)
        and Path(rom) == install / ROM_LINK
        and is_file(Path(rom))
        and Path(native) == install / NATIVE_FOLDER
        and is_directory(Path(native))
        and Path(lock) == root / LOCK
    )


@catching(OSError, RepositoryDataError, UnicodeError)
def reviewed_binding(
    root: Path,
    *,
    environment: OrderedMapping[str, str],
) -> tuple[SourceIdentity, str] | None:
    if not reviewed_paths(root, environment=environment):
        return None
    source = run_context.source_identity(root)
    if (
        source is None
        or not reviewed_files(root, source=source)
        or not read(root / LOCK, schema=ReplayLock).get("row")
    ):
        return None
    return source, read_played_movie(root)


def run(
    arguments: OrderedSequence[str],
    *,
    environment: OrderedMapping[str, str] | None = None,
) -> int:
    inherited = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(environ)
    )
    parser = standards_cli.arguments.build(
        Arguments,
        program="run played",
        description="Compare played runs with their declarations or play explicit cuts.",
    )
    args = parser.parse(arguments)
    if args.diagnostic and not explicit_cuts(args.selectors):
        parser.program.error(
            "--diagnostic requires one or more ROW/START-END selectors"
        )
    if missing := next(
        (name for name in REQUIRED if not inherited.get(name)), None
    ):
        _ = sys.stderr.write(f"played: set {missing}\n")
        return 2
    top = git(".", "rev-parse", "--show-toplevel")
    top.check_returncode()
    root = Path(top.stdout.strip())
    settings = FrozenOrderedDict.of({
        **inherited,
        "SM_LOCK": inherited.get("SM_LOCK") or str(root / LOCK),
    })
    receipt = play(root, args, environment=settings)
    return exit_status(receipt, diagnostic=args.diagnostic)


def play(
    root: Path,
    arguments: Arguments,
    *,
    environment: OrderedMapping[str, str],
) -> Receipt:
    settings = FrozenOrderedDict.of({
        **environment,
        **FrozenOrderedDict(
            (name, str(resolved(root / value)))
            for name in (*REQUIRED, "SM_AUDIO_NATIVE", "SM_LOCK")
            if not arguments.diagnostic and (value := environment.get(name))
        ),
    })
    inputs = FrozenOrderedDict.of({
        **run_context.installed_inputs(root, settings),
        "mode": arguments.mode,
        "selectors": " ".join(arguments.selectors),
    })
    match (
        reviewed_binding(root, environment=settings)
        if not arguments.diagnostic and run_context.pinned_playback(inputs)
        else None
    ):
        case Ok((source, movie)):
            proof = FrozenOrderedDict.of({"movie": movie, "tree": source.tree})
        case _:
            source = None
            proof = FrozenOrderedDict[str, str]()
    jobs = played_jobs(
        root,
        selectors=arguments.selectors,
        environment=settings,
        diagnostic=arguments.diagnostic,
        source=source,
    )
    selection = Selection(
        name="played",
        jobs=jobs,
        inputs=inputs | proof,
        revision=source.revision
        if source is not None
        else run_context.revision_of(root),
    )
    return run_context.execute_selection(
        selection, root=root, environment=settings
    )


def explicit_cuts(selectors: OrderedSequence[str]) -> bool:
    return bool(selectors) and all(played_window(row) for row in selectors)


def exit_status(receipt: Receipt, *, diagnostic: bool) -> int:
    if receipt.passed:
        return 0
    if (
        not diagnostic
        and any(job.outcome == "incomplete" for job in receipt.jobs[:1])
        and all(result.outcome == "passed" for result in receipt.builds)
    ):
        return 4
    return 1 if diagnostic else 101
