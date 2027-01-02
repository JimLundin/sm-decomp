from hashlib import sha256
from json import dumps
from sys import executable
from typing import Final, final
lazy from collections.abc import Callable
lazy from pathlib import Path

import pytest
from std.codec import Json
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
)
from std.record import record
from std.result import Err, Ok, raised

from sm_tools.core import engine_runner
from sm_tools.core.engine_runner import (
    BuildContext,
    BuildRequest,
    CargoPackageId,
    CargoTarget,
    Result,
    Unselected,
    build_groups,
)
from sm_tools.shell.application.engine_runner import (
    Job,
    JobResult,
    Selection,
    inherited_flags,
    messages,
    run_selection,
    workspace_packages,
)
from tests.receipts import saved_receipt

type JobRun = Callable[[OrderedMapping[BuildRequest, Path], Path], JobResult]

CARGO_PRELUDE: Final = f"""#!{executable}
import json, os, sys
from pathlib import Path

environment = dict(
    entry.split("=", 1)
    for entry in Path("/proc/self/environ").read_text().split("\\0")
    if entry.startswith("CARGO_ENCODED_RUSTFLAGS=")
)
call = {{"command": sys.argv[1:], "cwd": os.getcwd(), "environment": environment}}
with Path(__file__).with_name("calls.jsonl").open("a") as calls:
    calls.write(json.dumps(call) + "\\n")
"""


@final
@record
class CargoCall:
    command: FrozenList[str]
    cwd: str
    environment: FrozenOrderedDict[str, str]


def quiet(_message: str) -> None:
    pass


def fake_cargo(
    folder: Path,
    *,
    stdout: str = "",
    status: int = 0,
    action: str = "",
) -> Path:
    folder.mkdir()
    cargo = folder / "cargo"
    _ = cargo.write_text(
        f"{CARGO_PRELUDE}{action}\nsys.stdout.write({stdout!r})\nsys.exit({status})\n",
        encoding="utf-8",
    )
    cargo.chmod(0o755)
    return cargo


def cargo_call(line: str) -> CargoCall:
    return raised(Json(CargoCall).parse(line))


def cargo_calls(cargo: Path) -> OrderedSequence[CargoCall]:
    log = cargo.with_name("calls.jsonl")
    return FrozenList.of(
        cargo_call(line)
        for line in log.read_text(encoding="utf-8").splitlines()
    )


def artifact(
    package: str,
    name: str,
    file: Path,
    *,
    test: bool = True,
    kind: str = "test",
) -> str:
    return dumps(
        FrozenOrderedDict.of({
            "reason": "compiler-artifact",
            "package_id": package,
            "profile": FrozenOrderedDict.of({"test": test}),
            "target": FrozenOrderedDict.of({
                "name": name,
                "kind": FrozenList(kind),
            }),
            "executable": str(file),
        }),
        default=dict,
    )


def compiler_error() -> str:
    span = FrozenOrderedDict.of({
        "is_primary": False,
        "file_name": "src/secondary.rs",
        "line_start": 2,
    })
    primary = FrozenOrderedDict.of({
        "is_primary": True,
        "file_name": "src/main.rs",
        "line_start": 8,
    })
    return dumps(
        FrozenOrderedDict.of({
            "reason": "compiler-message",
            "message": FrozenOrderedDict.of({
                "level": "error",
                "message": "compiler detail",
                "spans": FrozenList(span, primary),
            }),
        }),
        default=dict,
    )


def written_lines(path: Path) -> FrozenList[str]:
    return FrozenList.of(path.read_text(encoding="utf-8").splitlines())


def test_uses_the_package_id_target_kind_and_test_mode(tmp_path: Path) -> None:
    wanted = CargoTarget(
        package_id=CargoPackageId("example#1"),
        name="vectors",
        kind="test",
        test=True,
    )
    report = messages(
        "\n".join((
            "plain output from a build script",
            artifact("example#2", "vectors", tmp_path / "other-version"),
            artifact("example#1", "vectors", tmp_path / "bin", test=False),
            artifact("example#1", "other", tmp_path / "different-test"),
            artifact("example#1", "vectors", tmp_path / "test").replace(
                '"test"]', '"bin"]'
            ),
            artifact("example#1", "vectors", tmp_path / "wanted"),
        ))
    )
    assert engine_runner.executable(report, wanted) == Ok(
        str(tmp_path / "wanted")
    )
    assert engine_runner.executable(
        report,
        CargoTarget(
            package_id=CargoPackageId("absent"),
            name="vectors",
            kind="test",
            test=True,
        ),
    ) == Err(Unselected(target="vectors", found=0))


def pinned_job(built: Path, scratches: Path) -> JobRun:

    def run(
        paths: OrderedMapping[BuildRequest, Path],
        scratch: Path,
    ) -> JobResult:
        [saved] = paths.values()
        assert saved != built
        assert saved.read_bytes() == b"executable"
        with scratches.open("a", encoding="utf-8") as log:
            _ = log.write(f"{scratch}\n")
        output = scratch / "detail.toml"
        _ = output.write_bytes(b"passed = true\n")
        return JobResult(
            outcome="passed",
            receipts=FrozenList(output),
        )

    return run


@pytest.mark.parametrize("profile", FrozenList("verify", "test"))
def test_builds_compatible_targets_once_and_publishes_a_receipt(
    tmp_path: Path,
    profile: str,
) -> None:
    packages = FrozenList.of(
        f"path+{(tmp_path / package).as_uri()}#1" for package in ("one", "two")
    )
    built = tmp_path / "tests"
    _ = built.write_bytes(b"executable")
    cargo = fake_cargo(
        tmp_path / "fake",
        stdout="\n".join(
            artifact(package, "vectors", built) for package in packages
        ),
        action="""
from fcntl import LOCK_EX, LOCK_NB, flock
selected = sys.argv[sys.argv.index("--profile") + 1]
for profile, name in (("verify", ".engine-runner-verify.lock"), ("test", ".engine-runner.lock")):
    with Path("target", name).open("a") as lock:
        try:
            flock(lock, LOCK_EX | LOCK_NB)
        except BlockingIOError:
            assert profile == selected
        else:
            assert profile != selected
""",
    )
    context = BuildContext(
        checkout=tmp_path,
        target_dir=tmp_path / "target",
        profile=profile,
        rustflags=FrozenList("-Copt-level=2"),
        cargo=str(cargo),
    )
    first, second = (
        BuildRequest(
            context=context,
            target=CargoTarget(
                package_id=CargoPackageId(package),
                name="vectors",
                kind="test",
                test=True,
            ),
        )
        for package in packages
    )
    scratches = tmp_path / "scratches"
    run = pinned_job(built, scratches)
    choice = Selection(
        revision="revision",
        name="vectors",
        inputs=FrozenOrderedDict(("bundle", "pinned")),
        jobs=FrozenList(
            Job(
                name="first",
                builds=FrozenList(first),
                run=run,
            ),
            Job(
                name="second",
                builds=FrozenList(second),
                run=run,
            ),
        ),
    )
    output = tmp_path / "aggregate.toml"
    receipt = run_selection(
        choice,
        output=output,
        log=quiet,
        environment=FrozenOrderedDict[str, str](),
    )
    assert receipt.passed
    assert_built_together(cargo, tmp_path)
    paths = written_lines(scratches)
    scratch_dirs = FrozenList.of(map(Path, paths))
    assert len(FrozenOrderedSet.of(scratch_dirs)) == 2
    assert all(not scratch.exists() for scratch in scratch_dirs)
    assert_published(tmp_path, receipt.builds, output)


def assert_built_together(cargo: Path, tmp_path: Path) -> None:
    [call] = cargo_calls(cargo)
    assert call.cwd == str(tmp_path)
    assert "CARGO_ENCODED_RUSTFLAGS" in call.environment
    assert call.command.count("-p") == 2
    assert call.command.count("--test") == 1


def assert_published(
    tmp_path: Path,
    builds: OrderedSequence[Result],
    output: Path,
) -> None:
    digest = sha256(b"passed = true\n").hexdigest()
    detail = tmp_path / "aggregate.toml.details" / f"{digest}.toml"
    assert detail.read_bytes() == b"passed = true\n"
    [build] = builds
    published = saved_receipt(output)
    assert published.revision == "revision"
    assert published.selection == "vectors"
    assert published.passed
    assert published.inputs == FrozenOrderedDict.of({"bundle": "pinned"})
    [built] = published.build
    assert (built.name, built.outcome, FrozenList.of(built.receipts)) == (
        build.name,
        "passed",
        (),
    )
    jobs = FrozenList.of(
        (job.name, job.outcome, FrozenList.of(job.receipts))
        for job in published.job
    )
    assert jobs == (
        ("first", "passed", (digest,)),
        ("second", "passed", (digest,)),
    )


def dependent(
    _paths: OrderedMapping[BuildRequest, Path],
    _scratch: Path,
) -> JobResult:
    pytest.fail("failed builds must prevent their jobs")


def independent(
    _paths: OrderedMapping[BuildRequest, Path],
    scratch: Path,
) -> JobResult:
    detail = scratch / "observed.toml"
    detail.touch()
    return JobResult(
        outcome="failed",
        receipts=FrozenList(detail),
    )


def interrupted(
    _paths: OrderedMapping[BuildRequest, Path],
    _scratch: Path,
) -> JobResult:
    message = "raw test output"
    raise RuntimeError(message)


def failing_cargo(tmp_path: Path) -> Path:
    stale = tmp_path / "stale"
    stale.touch()
    return fake_cargo(
        tmp_path / "fake",
        stdout=artifact("mock#1", "vectors", stale) + "\n" + compiler_error(),
        status=101,
        action='sys.stdout.buffer.write(b"\\xff\\n")\nsys.stderr.write("raw compiler output")',
    )


def test_failed_build_prevents_its_jobs_and_other_jobs_finish(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    cargo = failing_cargo(tmp_path)
    context = BuildContext(
        checkout=tmp_path,
        target_dir=tmp_path / "target",
        profile="verify",
        cargo=str(cargo),
    )
    request = BuildRequest(
        context=context,
        target=CargoTarget(
            package_id=CargoPackageId("mock#1"),
            name="vectors",
            kind="test",
            test=True,
        ),
    )
    selection = Selection(
        revision="revision",
        name="vectors",
        inputs=FrozenOrderedDict[str, str](),
        jobs=FrozenList(
            Job(
                name="blocked",
                builds=FrozenList(request),
                run=dependent,
            ),
            Job(name="interrupted", builds=FrozenList(), run=interrupted),
            Job(name="independent", builds=FrozenList(), run=independent),
        ),
    )
    output = tmp_path / "aggregate.toml"
    receipt = run_selection(
        selection,
        output=output,
        log=print,
        environment=FrozenOrderedDict[str, str](),
    )
    log = capsys.readouterr().out.splitlines()
    [call] = cargo_calls(cargo)
    assert call.cwd == str(tmp_path)
    assert call.environment == FrozenOrderedDict()
    assert not receipt.passed
    assert FrozenList.of(row.outcome for row in receipt.jobs) == (
        "incomplete",
        "failed",
        "failed",
    )
    digest = sha256(b"").hexdigest()
    *_, last = receipt.jobs
    assert last.receipts == (digest,)
    assert (tmp_path / "aggregate.toml.details" / f"{digest}.toml").is_file()
    assert output.read_text(encoding="utf-8") == receipt.toml()
    assert any("src/main.rs:8" in line for line in log)
    assert all(
        "src/secondary.rs" not in line
        and "raw compiler output" not in line
        and "raw test output" not in line
        for line in log
    )


def feature_job(
    paths: OrderedMapping[BuildRequest, Path],
    _scratch: Path,
) -> JobResult:
    for request, path in paths.items():
        feature, *_ = request.context.features
        assert path.read_text(encoding="utf-8") == feature
    return JobResult(outcome="passed")


def overwriting_cargo(tmp_path: Path, binary: Path) -> Path:
    pending = tmp_path / "pending"
    report = artifact("mock#1", "vectors", binary)
    return fake_cargo(
        tmp_path / "fake",
        stdout=report,
        action=(
            'feature = sys.argv[sys.argv.index("--features") + 1]\n'
            f"pending = Path({str(pending)!r})\n"
            "pending.write_text(feature)\n"
            f"pending.replace({str(binary)!r})"
        ),
    )


def test_isolates_builds_that_write_the_same_executable(tmp_path: Path) -> None:
    target = CargoTarget(
        package_id=CargoPackageId("mock#1"),
        name="vectors",
        kind="test",
        test=True,
    )
    cargo = overwriting_cargo(tmp_path, tmp_path / "original")
    requests = FrozenList.of(
        BuildRequest(
            context=BuildContext(
                checkout=tmp_path,
                target_dir=tmp_path / "target",
                profile="verify",
                features=FrozenList(feature),
                cargo=str(cargo),
            ),
            target=target,
        )
        for feature in ("one", "two")
    )
    selection = Selection(
        revision="revision",
        name="vectors",
        inputs=FrozenOrderedDict[str, str](),
        jobs=FrozenList(Job(name="both", builds=requests, run=feature_job)),
    )
    receipt = run_selection(
        selection,
        output=tmp_path / "receipt.toml",
        log=quiet,
        environment=FrozenOrderedDict[str, str](),
    )
    assert receipt.passed
    assert len(FrozenOrderedSet.of(row.name for row in receipt.builds)) == len(
        requests
    )
    calls = cargo_calls(cargo)
    assert len(calls) == len(requests)
    assert all(call.cwd == str(tmp_path) for call in calls)
    assert all(not call.environment for call in calls)


def test_build_identity_distinguishes_cargo_flag_sources(
    tmp_path: Path,
) -> None:
    context = BuildContext(
        checkout=tmp_path, target_dir=tmp_path / "target", profile="verify"
    )
    target = CargoTarget(
        package_id=CargoPackageId("mock#1"),
        name="replay",
        kind="bin",
        test=False,
    )
    [group] = build_groups(
        FrozenList(BuildRequest(context=context, target=target))
    )
    value = "--cfg custom"
    environment = FrozenOrderedDict[str, str](("RUSTFLAGS", value))
    plain = FrozenList.of(inherited_flags(environment))
    encoded_environment = FrozenOrderedDict[str, str]((
        "CARGO_ENCODED_RUSTFLAGS",
        value,
    ))
    encoded = FrozenList.of(inherited_flags(encoded_environment))
    assert group.identity(plain) != group.identity(encoded)
    combined = FrozenOrderedDict(*plain, *encoded)
    both = FrozenList.of(inherited_flags(combined))
    assert group.identity(both) == group.identity(encoded)


def test_workspace_package_id_comes_from_cargo_metadata(tmp_path: Path) -> None:
    package = tmp_path / "nested package"
    identity = f"path+{package.as_uri()}#different_name@0.1.0"
    metadata = FrozenOrderedDict.of({
        "packages": FrozenList(
            FrozenOrderedDict.of({
                "name": "different_name",
                "manifest_path": str(package / "Cargo.toml"),
                "id": identity,
            })
        )
    })
    cargo = fake_cargo(tmp_path / "fake", stdout=dumps(metadata, default=dict))
    packages = workspace_packages(tmp_path, cargo=str(cargo))
    [call] = cargo_calls(cargo)
    assert call.cwd == str(tmp_path)
    assert FrozenList.of(call.command) == (
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version",
        "1",
    )
    context = BuildContext(
        checkout=tmp_path, target_dir=tmp_path / "target", profile="verify"
    )
    match packages.get(package):
        case None:
            pytest.fail("Cargo metadata omitted the workspace package")
        case package_id:
            pass
    target = CargoTarget(
        package_id=package_id,
        name="different_name",
        kind="lib",
        test=True,
    )
    [group] = build_groups(
        FrozenList(BuildRequest(context=context, target=target))
    )
    assert identity in group.command()
