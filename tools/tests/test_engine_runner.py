import hashlib
import json
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, Ok

from sm_tools.core.engine_runner import (
    BuildContext,
    BuildRequest,
    CargoTarget,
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
    wanted = CargoTarget(
        package_id="example#1", name="vectors", kind="test", test=True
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
    assert executable(report, target=wanted) == Ok(str(tmp_path / "wanted"))
    assert isinstance(
        executable(
            report,
            target=CargoTarget(
                package_id="absent", name="vectors", kind="test", test=True
            ),
        ),
        Err,
    )


def test_builds_compatible_targets_once_and_publishes_a_receipt(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    context = BuildContext(
        checkout=tmp_path,
        target_dir=tmp_path / "target",
        profile="verify",
        rustflags=FrozenList(("-Copt-level=2",)),
    )
    first, second = (
        BuildRequest(
            context=context,
            target=CargoTarget(
                package_id=f"path+{(tmp_path / package).as_uri()}#1",
                name="vectors",
                kind="test",
                test=True,
            ),
        )
        for package in ("one", "two")
    )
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
        return process.Finished(status=0, stdout=output.encode(), stderr=b"")

    scratch_dirs: list[Path] = []

    def run(paths: Mapping[BuildRequest, Path], *, scratch: Path) -> JobResult:
        (saved,) = paths.values()
        assert saved != built
        assert saved.read_bytes() == b"executable"
        scratch_dirs.append(scratch)
        output = scratch / "detail.toml"
        _ = output.write_bytes(b"passed = true\n")
        return JobResult(outcome="passed", receipts=FrozenList((output,)))

    monkeypatch.setattr(process, "run", cargo)
    choice = Selection(
        revision="revision",
        name="vectors",
        inputs=FrozenOrderedDict((("bundle", "pinned"),)),
        jobs=FrozenList((
            Job(name="first", builds=FrozenList((first,)), run=run),
            Job(name="second", builds=FrozenList((second,)), run=run),
        )),
    )
    output = tmp_path / "aggregate.toml"
    receipt = run_selection(
        choice,
        output=output,
        log=lambda _: None,
        environment=FrozenOrderedDict(),
    )
    assert receipt.passed
    (command,) = commands
    assert command.count("-p") == 2
    assert command.count("--test") == 1
    assert len(FrozenOrderedSet(scratch_dirs)) == 2
    digest = hashlib.sha256(b"passed = true\n").hexdigest()
    assert all(not scratch.exists() for scratch in scratch_dirs)
    detail = tmp_path / "aggregate.toml.details" / f"{digest}.toml"
    assert detail.read_bytes() == b"passed = true\n"
    (build,) = receipt.builds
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


def test_failed_build_prevents_its_jobs_and_other_jobs_finish(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    context = BuildContext(
        checkout=tmp_path, target_dir=tmp_path / "target", profile="verify"
    )
    target = CargoTarget(
        package_id="mock#1", name="vectors", kind="test", test=True
    )
    request = BuildRequest(context=context, target=target)
    stale = tmp_path / "stale"
    stale.touch()

    def cargo(
        _command: Sequence[str], *, cwd: Path, environment: Mapping[str, str]
    ) -> process.Finished:
        assert cwd == tmp_path
        assert isinstance(environment, FrozenOrderedDict)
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
        return process.Finished(
            status=101, stdout=output.encode(), stderr=b"raw compiler output"
        )

    def dependent(_paths: Mapping[BuildRequest, Path], **_: Path) -> JobResult:
        pytest.fail("failed builds must prevent their jobs")

    def independent(
        _paths: Mapping[BuildRequest, Path], *, scratch: Path
    ) -> JobResult:
        detail = scratch / "observed.toml"
        detail.touch()
        return JobResult(outcome="failed", receipts=FrozenList((detail,)))

    def interrupted(
        _paths: Mapping[BuildRequest, Path], **_: Path
    ) -> JobResult:
        message = "raw test output"
        raise RuntimeError(message)

    monkeypatch.setattr(process, "run", cargo)
    selection = Selection(
        revision="revision",
        name="vectors",
        inputs=FrozenOrderedDict(),
        jobs=FrozenList((
            Job(name="blocked", builds=FrozenList((request,)), run=dependent),
            Job(name="interrupted", builds=FrozenList(), run=interrupted),
            Job(name="independent", builds=FrozenList(), run=independent),
        )),
    )
    output = tmp_path / "aggregate.toml"
    log: list[str] = []
    receipt = run_selection(
        selection,
        output=output,
        log=log.append,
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
    target = CargoTarget(
        package_id="mock#1", name="vectors", kind="test", test=True
    )
    binary = tmp_path / "original"
    requests = FrozenList(
        BuildRequest(
            context=BuildContext(
                checkout=tmp_path,
                target_dir=tmp_path / "target",
                profile="verify",
                features=FrozenList((feature,)),
            ),
            target=target,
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
        return process.Finished(status=0, stdout=report.encode(), stderr=b"")

    def run(paths: Mapping[BuildRequest, Path], **_unused: Path) -> JobResult:
        for request, path in paths.items():
            feature, *_ = request.context.features
            assert path.read_text(encoding="utf-8") == feature
        return JobResult(outcome="passed")

    monkeypatch.setattr(process, "run", cargo)
    selection = Selection(
        revision="revision",
        name="vectors",
        inputs=FrozenOrderedDict(),
        jobs=FrozenList((Job(name="both", builds=requests, run=run),)),
    )
    receipt = run_selection(
        selection,
        output=tmp_path / "receipt.toml",
        log=lambda _: None,
        environment=FrozenOrderedDict(),
    )
    assert receipt.passed
    assert len(FrozenOrderedSet(row.name for row in receipt.builds)) == len(
        requests
    )


def test_build_identity_distinguishes_cargo_flag_sources(
    tmp_path: Path,
) -> None:
    context = BuildContext(
        checkout=tmp_path, target_dir=tmp_path / "target", profile="verify"
    )
    target = CargoTarget(
        package_id="mock#1", name="replay", kind="bin", test=False
    )
    (group,) = build_groups((BuildRequest(context=context, target=target),))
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
        return process.Finished(status=0, stdout=output.encode(), stderr=b"")

    monkeypatch.setattr(process, "run", metadata)
    packages = workspace_packages(tmp_path)
    context = BuildContext(
        checkout=tmp_path, target_dir=tmp_path / "target", profile="verify"
    )
    target = CargoTarget(
        package_id=packages.get(package, ""),
        name="different_name",
        kind="lib",
        test=True,
    )
    (group,) = build_groups((BuildRequest(context=context, target=target),))
    assert identity in group.command()
