from hashlib import sha256
from json import dumps
from sys import executable
from typing import Final, assert_never, final
lazy from collections.abc import Callable, Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decode_json
from std.record import record
from std.result import Err, Ok

from sm_tools.core import engine_runner
from sm_tools.core.engine_runner import (
    ArtifactSelectionError,
    BuildContext,
    BuildRequest,
    CargoTarget,
    build_groups,
)
from sm_tools.shell.engine_runner import (
    Job,
    JobResult,
    Selection,
    inherited_flags,
    messages,
    run_selection,
    workspace_packages,
)
from tests.receipts import SavedReceipt, SavedResult, saved_receipt

type JobRun = Callable[[Mapping[BuildRequest, Path], Path], JobResult]

CARGO_PRELUDE: Final = f"""#!{executable}
import json, os, sys
from pathlib import Path

environment = dict(
    entry.split("=", 1)
    for entry in Path("/proc/self/environ").read_text().split("\\0")
    if entry
)
call = {{"command": sys.argv[1:], "cwd": os.getcwd(), "environment": environment}}
with Path(__file__).with_name("calls.jsonl").open("a") as calls:
    calls.write(json.dumps(call) + "\\n")
"""


@final
@record
class CargoCall:
    command: tuple[str, ...]
    cwd: str
    environment: Mapping[str, str]


def fake_cargo(
    folder: Path, *, stdout: str = "", status: int = 0, action: str = ""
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
    match decoded := decode_json(line, schema=CargoCall):
        case Ok(value=value):
            return value
        case Err(error=error):
            raise ValueError(error.message)
        case _:
            assert_never(decoded)


def cargo_calls(cargo: Path) -> FrozenList[CargoCall]:
    log = cargo.with_name("calls.jsonl")
    return FrozenList(
        cargo_call(line)
        for line in log.read_text(encoding="utf-8").splitlines()
    )


def artifact(package: str, name: str, file: Path, *, test: bool = True) -> str:
    return dumps(
        FrozenOrderedDict({
            "reason": "compiler-artifact",
            "package_id": package,
            "profile": FrozenOrderedDict({"test": test}),
            "target": FrozenOrderedDict({
                "name": name,
                "kind": FrozenList(("test",)),
            }),
            "executable": str(file),
        }),
        default=dict,
    )


def compiler_error() -> str:
    span = FrozenOrderedDict({
        "is_primary": False,
        "file_name": "src/secondary.rs",
        "line_start": 2,
    })
    primary = FrozenOrderedDict({
        "is_primary": True,
        "file_name": "src/main.rs",
        "line_start": 8,
    })
    return dumps(
        FrozenOrderedDict({
            "reason": "compiler-message",
            "message": FrozenOrderedDict({
                "level": "error",
                "message": "compiler detail",
                "spans": FrozenList((span, primary)),
            }),
        }),
        default=dict,
    )


def written_lines(path: Path) -> FrozenList[str]:
    return FrozenList(path.read_text(encoding="utf-8").splitlines())


def test_uses_the_package_id_target_kind_and_test_mode(tmp_path: Path) -> None:
    wanted = CargoTarget("example#1", "vectors", "test", test=True)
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
    assert engine_runner.executable(report, wanted) == str(tmp_path / "wanted")
    with pytest.raises(ArtifactSelectionError):
        _ = engine_runner.executable(
            report, CargoTarget("absent", "vectors", "test", test=True)
        )


def pinned_job(built: Path, scratches: Path) -> JobRun:

    def run(paths: Mapping[BuildRequest, Path], scratch: Path) -> JobResult:
        (saved,) = paths.values()
        assert saved != built
        assert saved.read_bytes() == b"executable"
        with scratches.open("a", encoding="utf-8") as log:
            _ = log.write(f"{scratch}\n")
        output = scratch / "detail.toml"
        _ = output.write_bytes(b"passed = true\n")
        return JobResult("passed", FrozenList((output,)))

    return run


def test_builds_compatible_targets_once_and_publishes_a_receipt(
    tmp_path: Path,
) -> None:
    packages = FrozenList(
        f"path+{(tmp_path / package).as_uri()}#1" for package in ("one", "two")
    )
    built = tmp_path / "tests"
    _ = built.write_bytes(b"executable")
    cargo = fake_cargo(
        tmp_path / "fake",
        stdout="\n".join(
            artifact(package, "vectors", built) for package in packages
        ),
    )
    context = BuildContext(
        tmp_path,
        tmp_path / "target",
        "verify",
        rustflags=FrozenList(("-Copt-level=2",)),
        cargo=str(cargo),
    )
    first, second = (
        BuildRequest(
            context, CargoTarget(package, "vectors", "test", test=True)
        )
        for package in packages
    )
    scratches = tmp_path / "scratches"
    run = pinned_job(built, scratches)
    choice = Selection(
        "revision",
        "vectors",
        FrozenOrderedDict((("bundle", "pinned"),)),
        FrozenList((
            Job("first", FrozenList((first,)), run),
            Job("second", FrozenList((second,)), run),
        )),
    )
    output = tmp_path / "aggregate.toml"
    receipt = run_selection(
        choice, output, lambda _: None, environment=FrozenOrderedDict()
    )
    assert receipt.passed
    assert_built_together(cargo, tmp_path)
    scratch_dirs = FrozenList(map(Path, written_lines(scratches)))
    assert len(FrozenOrderedSet(scratch_dirs)) == 2
    assert all(not scratch.exists() for scratch in scratch_dirs)
    assert_published(tmp_path, receipt.builds, output)


def assert_built_together(cargo: Path, tmp_path: Path) -> None:
    (call,) = cargo_calls(cargo)
    assert call.cwd == str(tmp_path)
    assert "CARGO_ENCODED_RUSTFLAGS" in call.environment
    assert call.command.count("-p") == 2
    assert call.command.count("--test") == 1


def assert_published(
    tmp_path: Path, builds: Sequence[engine_runner.Result], output: Path
) -> None:
    digest = sha256(b"passed = true\n").hexdigest()
    detail = tmp_path / "aggregate.toml.details" / f"{digest}.toml"
    assert detail.read_bytes() == b"passed = true\n"
    (build,) = builds
    assert saved_receipt(output) == SavedReceipt(
        revision="revision",
        selection="vectors",
        passed=True,
        inputs=FrozenOrderedDict({"bundle": "pinned"}),
        build=FrozenList((
            SavedResult(name=build.name, outcome="passed", receipts=()),
        )),
        job=FrozenList(
            SavedResult(name=name, outcome="passed", receipts=(digest,))
            for name in ("first", "second")
        ),
    )


def dependent(_paths: Mapping[BuildRequest, Path], _scratch: Path) -> JobResult:
    pytest.fail("failed builds must prevent their jobs")


def independent(
    _paths: Mapping[BuildRequest, Path], scratch: Path
) -> JobResult:
    detail = scratch / "observed.toml"
    detail.touch()
    return JobResult("failed", FrozenList((detail,)))


def interrupted(
    _paths: Mapping[BuildRequest, Path], _scratch: Path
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
        action='sys.stderr.write("raw compiler output")',
    )


def test_failed_build_prevents_its_jobs_and_other_jobs_finish(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    cargo = failing_cargo(tmp_path)
    context = BuildContext(
        tmp_path, tmp_path / "target", "verify", cargo=str(cargo)
    )
    request = BuildRequest(
        context, CargoTarget("mock#1", "vectors", "test", test=True)
    )
    selection = Selection(
        "revision",
        "vectors",
        FrozenOrderedDict(),
        FrozenList((
            Job("blocked", FrozenList((request,)), dependent),
            Job("interrupted", FrozenList(), interrupted),
            Job("independent", FrozenList(), independent),
        )),
    )
    output = tmp_path / "aggregate.toml"
    receipt = run_selection(
        selection, output, print, environment=FrozenOrderedDict()
    )
    log = capsys.readouterr().out.splitlines()
    (call,) = cargo_calls(cargo)
    assert call.cwd == str(tmp_path)
    assert call.environment == FrozenOrderedDict()
    assert not receipt.passed
    assert [row.outcome for row in receipt.jobs] == [
        "incomplete",
        "failed",
        "failed",
    ]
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
    paths: Mapping[BuildRequest, Path], _scratch: Path
) -> JobResult:
    for request, path in paths.items():
        feature, *_ = request.context.features
        assert path.read_text(encoding="utf-8") == feature
    return JobResult("passed")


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
    target = CargoTarget("mock#1", "vectors", "test", test=True)
    cargo = overwriting_cargo(tmp_path, tmp_path / "original")
    requests = FrozenList(
        BuildRequest(
            BuildContext(
                tmp_path,
                tmp_path / "target",
                "verify",
                features=FrozenList((feature,)),
                cargo=str(cargo),
            ),
            target,
        )
        for feature in ("one", "two")
    )
    selection = Selection(
        "revision",
        "vectors",
        FrozenOrderedDict(),
        FrozenList((Job("both", requests, feature_job),)),
    )
    receipt = run_selection(
        selection,
        tmp_path / "receipt.toml",
        lambda _: None,
        environment=FrozenOrderedDict(),
    )
    assert receipt.passed
    assert len(FrozenOrderedSet(row.name for row in receipt.builds)) == len(
        requests
    )
    calls = cargo_calls(cargo)
    assert len(calls) == len(requests)
    assert all(call.cwd == str(tmp_path) for call in calls)
    assert all(not call.environment for call in calls)


def test_build_identity_distinguishes_cargo_flag_sources(
    tmp_path: Path,
) -> None:
    context = BuildContext(tmp_path, tmp_path / "target", "verify")
    target = CargoTarget("mock#1", "replay", "bin", test=False)
    (group,) = build_groups((BuildRequest(context, target),))
    value = "--cfg custom"
    plain = inherited_flags(FrozenOrderedDict((("RUSTFLAGS", value),)))
    encoded = inherited_flags(
        FrozenOrderedDict((("CARGO_ENCODED_RUSTFLAGS", value),))
    )
    assert group.identity(plain) != group.identity(encoded)
    both = inherited_flags(FrozenOrderedDict((*plain, *encoded)))
    assert group.identity(both) == group.identity(encoded)


def test_workspace_package_id_comes_from_cargo_metadata(tmp_path: Path) -> None:
    package = tmp_path / "nested package"
    identity = f"path+{package.as_uri()}#different_name@0.1.0"
    metadata = FrozenOrderedDict({
        "packages": FrozenList((
            FrozenOrderedDict({
                "manifest_path": str(package / "Cargo.toml"),
                "id": identity,
            }),
        ))
    })
    cargo = fake_cargo(tmp_path / "fake", stdout=dumps(metadata, default=dict))
    packages = workspace_packages(tmp_path, str(cargo))
    (call,) = cargo_calls(cargo)
    assert call.cwd == str(tmp_path)
    assert call.command == (
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version",
        "1",
    )
    context = BuildContext(tmp_path, tmp_path / "target", "verify")
    target = CargoTarget(
        packages.get(package, ""), "different_name", "lib", test=True
    )
    (group,) = build_groups((BuildRequest(context, target),))
    assert identity in group.command()
