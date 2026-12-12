import hashlib
import json
lazy from collections.abc import Callable, Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.core.engine_runner import (
    ArtifactSelectionError,
    BuildContext,
    BuildRequest,
    CargoTarget,
    Result,
    build_groups,
    executable,
)
from sm_tools.shell import process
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


def artifact(package: str, name: str, file: Path, *, test: bool = True) -> str:
    return json.dumps({
        "reason": "compiler-artifact",
        "package_id": package,
        "profile": {"test": test},
        "target": {"name": name, "kind": ["test"]},
        "executable": str(file),
    })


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
    assert executable(report, wanted) == str(tmp_path / "wanted")
    with pytest.raises(ArtifactSelectionError):
        _ = executable(
            report, CargoTarget("absent", "vectors", "test", test=True)
        )


def test_builds_compatible_targets_once_and_publishes_a_receipt(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first, second = compatible_requests(tmp_path)
    built = tmp_path / "tests"
    _ = built.write_bytes(b"executable")
    commands: list[Sequence[str]] = []

    def cargo(
        command: Sequence[str], *, cwd: Path, environment: Mapping[str, str]
    ) -> process.Finished:
        assert cwd == tmp_path
        assert "CARGO_ENCODED_RUSTFLAGS" in environment
        commands.append(command)
        output = "\n".join(
            artifact(request.target.package_id, "vectors", built)
            for request in (first, second)
        )
        return process.Finished(0, output.encode(), b"")

    scratch_dirs: list[Path] = []
    run = saving_job(built, scratch_dirs)
    monkeypatch.setattr(process, "run", cargo)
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
    (command,) = commands
    assert command.count("-p") == 2
    assert command.count("--test") == 1
    assert_published(tmp_path, scratch_dirs, receipt.builds)


def compatible_requests(tmp_path: Path) -> tuple[BuildRequest, BuildRequest]:
    context = BuildContext(
        tmp_path,
        tmp_path / "target",
        "verify",
        rustflags=FrozenList(("-Copt-level=2",)),
    )
    first, second = (
        BuildRequest(
            context,
            CargoTarget(
                f"path+{(tmp_path / package).as_uri()}#1",
                "vectors",
                "test",
                test=True,
            ),
        )
        for package in ("one", "two")
    )
    return first, second


def saving_job(
    built: Path, scratch_dirs: list[Path]
) -> Callable[[Mapping[BuildRequest, Path], Path], JobResult]:
    def run(paths: Mapping[BuildRequest, Path], scratch: Path) -> JobResult:
        (saved,) = paths.values()
        assert saved != built
        assert saved.read_bytes() == b"executable"
        scratch_dirs.append(scratch)
        output = scratch / "detail.toml"
        _ = output.write_bytes(b"passed = true\n")
        return JobResult("passed", FrozenList((output,)))

    return run


def assert_published(
    tmp_path: Path, scratch_dirs: Sequence[Path], builds: Sequence[Result]
) -> None:
    output = tmp_path / "aggregate.toml"
    assert len(FrozenOrderedSet(scratch_dirs)) == 2
    digest = hashlib.sha256(b"passed = true\n").hexdigest()
    assert all(not scratch.exists() for scratch in scratch_dirs)
    detail = tmp_path / "aggregate.toml.details" / f"{digest}.toml"
    assert detail.read_bytes() == b"passed = true\n"
    (build,) = builds
    assert saved_receipt(output) == SavedReceipt(
        revision="revision",
        selection="vectors",
        passed=True,
        inputs={"bundle": "pinned"},
        build=[SavedResult(build.name, "passed", [])],
        job=[
            SavedResult(name, "passed", [digest])
            for name in ("first", "second")
        ],
    )


def failed_build(stale: Path) -> process.Finished:
    diagnostic = json.dumps({
        "reason": "compiler-message",
        "message": {
            "level": "error",
            "message": "compiler detail",
            "spans": [
                {
                    "is_primary": False,
                    "file_name": "src/secondary.rs",
                    "line_start": 2,
                },
                {
                    "is_primary": True,
                    "file_name": "src/main.rs",
                    "line_start": 8,
                },
            ],
        },
    })
    output = artifact("mock#1", "vectors", stale) + "\n" + diagnostic
    return process.Finished(101, output.encode(), b"raw compiler output")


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


def selection_after_a_failed_build(request: BuildRequest) -> Selection:
    return Selection(
        "revision",
        "vectors",
        FrozenOrderedDict(),
        FrozenList((
            Job("blocked", FrozenList((request,)), dependent),
            Job("interrupted", FrozenList(), interrupted),
            Job("independent", FrozenList(), independent),
        )),
    )


def test_failed_build_prevents_its_jobs_and_other_jobs_finish(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    context = BuildContext(tmp_path, tmp_path / "target", "verify")
    target = CargoTarget("mock#1", "vectors", "test", test=True)
    request = BuildRequest(context, target)
    stale = tmp_path / "stale"
    stale.touch()

    def cargo(
        _command: Sequence[str], *, cwd: Path, environment: Mapping[str, str]
    ) -> process.Finished:
        assert cwd == tmp_path
        assert isinstance(environment, dict)
        return failed_build(stale)

    monkeypatch.setattr(process, "run", cargo)
    output = tmp_path / "aggregate.toml"
    log: list[str] = []
    receipt = run_selection(
        selection_after_a_failed_build(request),
        output,
        log.append,
        environment=FrozenOrderedDict(),
    )
    assert not receipt.passed
    assert [row.outcome for row in receipt.jobs] == [
        "incomplete",
        "failed",
        "failed",
    ]
    digest = hashlib.sha256(b"").hexdigest()
    *_, last = receipt.jobs
    assert tuple(last.receipts) == (digest,)
    assert (tmp_path / "aggregate.toml.details" / f"{digest}.toml").is_file()
    assert output.read_text(encoding="utf-8") == receipt.toml()
    assert_log_names_only_the_primary_span(log)


def assert_log_names_only_the_primary_span(log: Sequence[str]) -> None:
    assert any("src/main.rs:8" in line for line in log)
    assert all(
        "src/secondary.rs" not in line
        and "raw compiler output" not in line
        and "raw test output" not in line
        for line in log
    )


def test_isolates_builds_that_write_the_same_executable(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    target = CargoTarget("mock#1", "vectors", "test", test=True)
    binary = tmp_path / "original"
    requests = FrozenList(
        BuildRequest(
            BuildContext(
                tmp_path,
                tmp_path / "target",
                "verify",
                features=FrozenList((feature,)),
            ),
            target,
        )
        for feature in ("one", "two")
    )

    def cargo(
        command: Sequence[str], *, cwd: Path, environment: Mapping[str, str]
    ) -> process.Finished:
        assert cwd == tmp_path
        assert not environment
        pending = tmp_path / "pending"
        _, feature = command[command.index("--features") :][:2]
        _ = pending.write_text(feature, encoding="utf-8")
        _ = pending.replace(binary)
        report = artifact(target.package_id, target.name, binary)
        return process.Finished(0, report.encode(), b"")

    def run(paths: Mapping[BuildRequest, Path], _scratch: Path) -> JobResult:
        for request, path in paths.items():
            feature, *_ = request.context.features
            assert path.read_text(encoding="utf-8") == feature
        return JobResult("passed")

    monkeypatch.setattr(process, "run", cargo)
    selection = Selection(
        "revision",
        "vectors",
        FrozenOrderedDict(),
        FrozenList((Job("both", requests, run),)),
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


def test_workspace_package_id_comes_from_cargo_metadata(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    package = tmp_path / "nested package"
    identity = f"path+{package.as_uri()}#different_name@0.1.0"

    def metadata(command: Sequence[str], *, cwd: Path) -> process.Finished:
        assert cwd == tmp_path
        assert tuple(command) == (
            "cargo",
            "metadata",
            "--locked",
            "--no-deps",
            "--format-version",
            "1",
        )
        output = json.dumps({
            "packages": [
                {"manifest_path": str(package / "Cargo.toml"), "id": identity}
            ]
        })
        return process.Finished(0, output.encode(), b"")

    monkeypatch.setattr(process, "run", metadata)
    packages = workspace_packages(tmp_path)
    context = BuildContext(tmp_path, tmp_path / "target", "verify")
    target = CargoTarget(
        packages.get(package, ""), "different_name", "lib", test=True
    )
    (group,) = build_groups((BuildRequest(context, target),))
    assert identity in group.command()
