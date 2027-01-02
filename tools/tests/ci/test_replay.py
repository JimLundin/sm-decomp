from hashlib import sha256
from os import environ, pathsep
from sys import executable
from typing import Final
lazy from collections.abc import Iterator
lazy from pathlib import Path

import pytest
from checks.runtime.process import ProcessResult, run
from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import INSTALLED, PINS, stamp
from sm_tools.core.ci.replay_selection import shards
from tests.receipts import SavedResult, saved_receipt
from tests.test_report_map import CATALOG, MAP

SEPARATOR: Final = "\x1f"
FAKE: Final = f"""#!{executable}
import json
import os
import sys
lazy from pathlib import Path

role = Path(sys.argv[0]).name
args = sys.argv[1:]
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write({SEPARATOR!r}.join([role, *args]) + "\\n")


def status(name):
    return int(os.environ.get(name, "0"))


def after(flag):
    return args[args.index(flag) + 1]


if role == "cargo":
    package = "verify"
    if args[0] == "metadata":
        print(json.dumps({{"packages": [{{
            "name": "verify",
            "manifest_path": str(Path.cwd() / "crates/verify/Cargo.toml"),
            "id": package,
        }}]}}))
    else:
        witness = args[0] == "test"
        print(json.dumps({{
            "reason": "compiler-artifact",
            "package_id": package,
            "executable": str(Path.cwd() / ("required-witnesses" if witness else "replay")),
            "target": {{"name": "verify" if witness else "replay", "kind": ["lib" if witness else "bin"]}},
            "profile": {{"test": witness}},
        }}))
    sys.exit(0)

if role == "required-witnesses":
    if args[0] == "--list":
        print("test::first: test\\n1 test, 0 benchmarks")
        sys.exit(0)
    if status("WITNESS_STATUS"):
        print("thread 'test::first' panicked at crates/verify/src/replay/first.rs:3:5:")
        print("test test::first ... FAILED")
        print("test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out;")
        sys.exit(101)
    print("test test::first ... ok")
    print("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;")
    sys.exit(0)
if args[0] == "list":
    print("\\n".join(f"case-{{n}}" for n in range(int(os.environ["FAKE_CASES"]))))
    sys.exit(status("LIST_STATUS"))
if args[0] == "catalog":
    sys.stdout.buffer.write(Path("catalog.toml").read_bytes())
    sys.exit(0)
if args[0] == "check" and "--shard" in args:
    shard = after("--shard")
    Path(after("--write")).write_text(shard + "\\n")
    print(f"shard {{shard}} log")
    sys.exit(17 if shard == os.environ.get("FAILING_SHARD") else 0)
if args[0] in ("check", "run"):
    if "--write" in args:
        Path(after("--write")).write_text("observed\\n")
    sys.exit(status("REPLAY_STATUS"))
if args[0] == "merge":
    receipts = [Path(args[i + 1]).read_text() for i, arg in enumerate(args) if arg == "--receipt"]
    Path(after("--write")).write_text("".join(receipts))
    sys.exit(0)
sys.exit(87)
"""
CONSOLE: Final = (
    "from sys import argv; "
    "from sm_tools.shell.interfaces.ci.replay_selection import baseline, case, selected; "
    "from os import environ; "
    "action, *arguments = argv[1:]; "
    "raise SystemExit(selected(arguments, environment=environ) if action == 'selected' "
    "else (case if action == 'case' else baseline)(arguments))"
)
INDEX: Final = "scenarios/replay/index.toml"
CHECK: Final = FrozenList("replay", "check", INDEX)
MERGE: Final = FrozenList(
    "replay",
    "merge",
    INDEX,
    "--all",
    "--baseline",
    "scenarios/replay/baseline.toml",
)
CASE: Final = "blocks/missing-requests"


def after(words: OrderedSequence[str], flag: str) -> str:
    held = FrozenList.of(words)
    match held[held.index(flag) + 1 :]:
        case (value, *_):
            return value
        case _:
            raise ValueError(flag)


def inputs(root: Path) -> FrozenList[str]:
    return FrozenList(
        "--baseline",
        "scenarios/replay/baseline.toml",
        "--cache",
        str(root / "recorded-cache"),
        "--rom",
        "player-rom",
        "--native",
        "recorded-native",
        "--bundle",
        "",
    )


def installed_fakes(root: Path) -> Path:
    for role in ("replay", "required-witnesses", "cargo"):
        fake = root / role
        _ = fake.write_text(FAKE, encoding="utf-8")
        fake.chmod(0o755)
    log = root / "calls"
    log.touch()
    _ = (root / INSTALLED).write_text(stamp(PINS), encoding="utf-8")
    verify = root / "crates/verify"
    verify.mkdir(parents=True)
    _ = (verify / "required-witnesses.toml").write_text(
        'fixtures = ["test::first"]\n', encoding="utf-8"
    )
    scenarios = root / "scenarios/replay"
    scenarios.mkdir(parents=True)
    _ = (scenarios / "baseline.toml").write_text(
        "format = 1\ncase = []\n", encoding="utf-8"
    )
    initialized = run("git", "init", "-q", cwd=str(root))
    assert initialized.returncode == 0, initialized.stderr
    committed = run(
        "git",
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@invalid",
        "commit",
        "--allow-empty",
        "-qm",
        "fixture",
        cwd=str(root),
    )
    assert committed.returncode == 0, committed.stderr
    return log


def replay(
    root: Path,
    *arguments: str,
    overrides: OrderedMapping[str, str] | None = None,
    actual_build: bool = False,
    cached: bool = True,
) -> ProcessResult:
    removed = (
        "SM_BUNDLE",
        *(("SM_REPLAY_BIN",) if actual_build else ()),
        *(("SM_CACHE",) if not cached else ()),
    )
    environment = FrozenOrderedDict.of({
        **FrozenOrderedDict.of_pairs(
            (name, value)
            for name, value in environ.items()
            if name not in removed
        ),
        "PATH": pathsep.join((str(root), environ.get("PATH", ""))),
        **(
            FrozenOrderedDict()
            if actual_build
            else FrozenOrderedDict.of({"SM_REPLAY_BIN": str(root / "replay")})
        ),
        **(
            FrozenOrderedDict.of({"SM_CACHE": str(root / "recorded-cache")})
            if cached
            else FrozenOrderedDict()
        ),
        "FAKE_LOG": str(root / "calls"),
        "SM_ROM": "player-rom",
        "SM_AUDIO_NATIVE": "recorded-native",
        "FAKE_CASES": "77",
        "FAILING_SHARD": "",
        "LIST_STATUS": "0",
        "REPLAY_STATUS": "0",
        "WITNESS_STATUS": "0",
        "SM_REPLAY_SHARDS": "",
        "SM_RUN_RECEIPT": str(root / "run.toml"),
        "CARGO": str(root / "cargo"),
        "CARGO_TARGET_DIR": str(root / "build"),
        **(overrides or FrozenOrderedDict()),
    })
    entry = (
        ("-m", "sm_tools.shell.interfaces.commands.run")
        if "--raw" in arguments
        else ("-c", CONSOLE)
    )
    return run(executable, *entry, *arguments, cwd=str(root), env=environment)


def calls(log: Path) -> Iterator[FrozenList[str]]:
    return (
        FrozenList.of(line.split(SEPARATOR))
        for line in log.read_text(encoding="utf-8").splitlines()
    )


def test_checks_one_case_against_the_reviewed_baseline(tmp_path: Path) -> None:
    log = installed_fakes(tmp_path)
    done = replay(tmp_path, "case", CASE)
    assert done.returncode == 0, done.stderr
    [check] = calls(log)
    assert check[:-1] == (*CHECK, "--case", CASE, *inputs(tmp_path), "--write")


def test_propagates_the_check_status(tmp_path: Path) -> None:
    _ = installed_fakes(tmp_path)
    assert (
        replay(
            tmp_path,
            "case",
            CASE,
            overrides=FrozenOrderedDict.of({"REPLAY_STATUS": "19"}),
        ).returncode
        == 19
    )


def test_merges_every_checked_shard(tmp_path: Path) -> None:
    log = installed_fakes(tmp_path)
    receipt = tmp_path / "receipt"
    done = replay(tmp_path, "baseline", str(receipt))
    assert done.returncode == 0, done.stderr
    assert receipt.read_text() == "0/3\n1/3\n2/3\n"
    made = FrozenList.of(calls(log))
    checks = FrozenList.of(call for call in made if call[:3] == CHECK[:3])
    shards = sorted(after(call, "--shard") for call in checks)
    assert FrozenList.of(shards) == ("0/3", "1/3", "2/3")
    arguments = inputs(tmp_path)
    for call in checks:
        assert call[: len(CHECK) + 1 + len(arguments)] == (
            *CHECK,
            "--all",
            *arguments,
        )
    [merge] = FrozenList.of(call for call in made if call[:3] == MERGE[:3])
    assert merge[: merge.index("--receipt")] == MERGE


@pytest.mark.parametrize(
    ("cached", "stamped", "status"),
    FrozenList(
        (False, None, 2),
        (True, None, 3),
        (True, "asset_sha256 = 'old'\n", 3),
    ),
)
def test_baseline_refuses_missing_or_stale_cache_before_running(
    tmp_path: Path,
    *,
    cached: bool,
    stamped: str | None,
    status: int,
) -> None:
    log = installed_fakes(tmp_path)
    if stamped is None:
        (tmp_path / INSTALLED).unlink()
    else:
        _ = (tmp_path / INSTALLED).write_text(stamped, encoding="utf-8")
    receipt = tmp_path / "receipt"
    assert (
        replay(tmp_path, "baseline", str(receipt), cached=cached).returncode
        == status
    )
    assert not FrozenList.of(calls(log))
    assert not receipt.exists()


def test_a_failed_shard_fails_before_merging(
    tmp_path: Path,
) -> None:
    _ = installed_fakes(tmp_path)
    receipt = tmp_path / "receipt"
    done = replay(
        tmp_path,
        "baseline",
        str(receipt),
        overrides=FrozenOrderedDict.of({"FAILING_SHARD": "1/3"}),
    )
    assert done.returncode != 0
    lines = done.stdout.splitlines()
    assert "::error::shard-1 failed with exit 17" in lines
    assert "shard 1/3 log" in lines
    *_, last = lines
    assert last == "Failed 1: shard-1: shard 1/3 log"
    assert not receipt.exists()


def test_rule_selection_builds_once_and_merges_the_same_cases(
    tmp_path: Path,
) -> None:
    log = installed_fakes(tmp_path)
    receipt = tmp_path / "receipt.toml"
    selection = ("--rule", "world-camera/FollowingSamus")
    done = replay(
        tmp_path,
        "selected",
        *selection,
        "--jobs",
        "8",
        "--write",
        str(receipt),
        actual_build=True,
        overrides=FrozenOrderedDict.of({"FAKE_CASES": "3"}),
    )
    assert done.returncode == 0, done.stderr
    made = FrozenList.of(calls(log))
    metadata, build, listed = made[:3]
    *rest, merged = made[3:]
    assert metadata[:2] == ("cargo", "metadata")
    assert build[:2] == ("cargo", "build")
    assert listed == ("replay", "list", INDEX, *selection)
    assert FrozenList.of(sorted(after(call, "--shard") for call in rest)) == (
        "0/3",
        "1/3",
        "2/3",
    )
    assert all(call[:5] == (*CHECK, *selection) for call in rest)
    assert merged[:5] == ("replay", "merge", INDEX, *selection)
    assert receipt.read_text() == "0/3\n1/3\n2/3\n"


def test_path_selection_uses_the_built_catalog(tmp_path: Path) -> None:
    log = installed_fakes(tmp_path)
    _ = (tmp_path / "catalog.toml").write_bytes(CATALOG.read_bytes())
    _ = (tmp_path / "scenarios/replay/code-map.toml").write_text(MAP)
    for target in (
        "src/travel.rs",
        "src/contact.rs",
        "src/adapter.rs",
        "docs/contact.md",
    ):
        path = tmp_path / target
        path.parent.mkdir(exist_ok=True)
        path.touch()
    done = replay(
        tmp_path, "selected", "--path", "src/travel.rs", actual_build=True
    )
    assert done.returncode == 0, done.stderr
    made = FrozenList.of(calls(log))
    metadata, build, catalog = made[:3]
    listed, checked, merged = made[3:]
    assert metadata[:2] == ("cargo", "metadata")
    assert build[:2] == ("cargo", "build")
    assert catalog == (
        "replay",
        "catalog",
        INDEX,
        "scenarios/replay/baseline.toml",
    )
    selection = ("--case", "scoped/travel", "--case", "integrated/held")
    assert listed == ("replay", "list", INDEX, *selection)
    assert checked[:7] == (*CHECK, *selection)
    assert merged[:7] == ("replay", "merge", INDEX, *selection)


def test_a_failed_witness_fails_with_its_log(
    tmp_path: Path,
) -> None:
    _ = installed_fakes(tmp_path)
    receipt = tmp_path / "receipt"
    done = replay(
        tmp_path,
        "baseline",
        str(receipt),
        overrides=FrozenOrderedDict.of({"WITNESS_STATUS": "101"}),
    )
    assert done.returncode != 0
    lines = done.stdout.splitlines()
    assert any(line.startswith("::error::witnesses ") for line in lines)
    assert "Required witnesses passed: 0/1" in lines
    *_, last = lines
    assert last == (
        "Failed 1: TEST FAILURE test::first at crates/verify/src/replay/first.rs:3:5"
    )
    assert not receipt.exists()


@pytest.mark.parametrize(
    ("chosen", "cases", "expected"),
    FrozenList(
        ("", 77, 3),
        ("", 2, 2),
        ("5", 77, 5),
        ("0", 77, 3),
        ("many", 77, 3),
    ),
)
def test_three_shards_run_unless_chosen_and_never_more_than_the_cases(
    chosen: str,
    cases: int,
    expected: int,
) -> None:
    assert (
        shards(FrozenOrderedDict.of({"SM_REPLAY_SHARDS": chosen}), cases=cases)
        == expected
    )


@pytest.mark.parametrize(
    ("chosen", "count"), FrozenList(("1", 1), ("8", 8), ("300", 77))
)
def test_every_shard_is_checked_and_merged_in_order(
    tmp_path: Path,
    chosen: str,
    count: int,
) -> None:
    _ = installed_fakes(tmp_path)
    receipt = tmp_path / "receipt"
    done = replay(
        tmp_path,
        "baseline",
        str(receipt),
        overrides=FrozenOrderedDict.of({"SM_REPLAY_SHARDS": chosen}),
    )
    assert done.returncode == 0, done.stderr
    assert receipt.read_text() == "".join(
        f"{shard}/{count}\n" for shard in range(count)
    )


def test_a_failed_listing_starts_nothing(tmp_path: Path) -> None:
    log = installed_fakes(tmp_path)
    receipt = tmp_path / "receipt"
    assert (
        replay(
            tmp_path,
            "baseline",
            str(receipt),
            overrides=FrozenOrderedDict.of({"LIST_STATUS": "29"}),
        ).returncode
        == 29
    )
    assert not any(
        command[:2] != ("cargo", "metadata")
        and command[:2] != ("cargo", "test")
        and command != ("replay", "list", INDEX)
        for command in FrozenList.of(calls(log))
    )
    assert ("replay", "list", INDEX) in FrozenList.of(calls(log))
    assert not receipt.exists()


def test_runner_retains_a_failing_cases_observed_receipt(
    tmp_path: Path,
) -> None:
    _ = installed_fakes(tmp_path)
    observed = tmp_path / "observed.toml"
    receipt = tmp_path / "run.toml"
    assert (
        replay(
            tmp_path,
            "case",
            CASE,
            "--write",
            str(observed),
            overrides=FrozenOrderedDict.of({"REPLAY_STATUS": "19"}),
        ).returncode
        == 19
    )
    assert observed.read_text() == "observed\n"
    aggregate = saved_receipt(receipt)
    assert not aggregate.passed
    digest = sha256(b"observed\n").hexdigest()
    assert aggregate.job == FrozenList(
        SavedResult(
            name=CASE,
            outcome="failed",
            receipts=FrozenList(digest),
        )
    )
    assert (
        tmp_path / "run.toml.details" / f"{digest}.toml"
    ).read_text() == "observed\n"


def test_raw_case_uses_explicit_sources_without_the_reviewed_baseline(
    tmp_path: Path,
) -> None:
    log = installed_fakes(tmp_path)
    options = FrozenList(
        "--cache",
        "debug-cache",
        "--rom",
        "debug-rom",
        "--native",
        "debug-native",
        "--bundle",
        "debug-bundle",
    )
    done = replay(tmp_path, "case", CASE, "--raw", *options)
    assert done.returncode == 0, done.stderr
    assert "TIMING run case seconds=" in done.stderr
    assert "TIMING" not in done.stdout
    assert "TIMING" not in (tmp_path / "run.toml").read_text(encoding="utf-8")
    [command] = calls(log)
    *head, flag, _ = command
    assert FrozenList.of(head) == (
        "replay",
        "run",
        INDEX,
        "--case",
        CASE,
        *options,
    )
    assert flag == "--write"


def test_case_builds_and_uses_the_selected_artifact(tmp_path: Path) -> None:
    log = installed_fakes(tmp_path)
    done = replay(tmp_path, "case", CASE, actual_build=True)
    assert done.returncode == 0, done.stderr
    metadata, build, check = calls(log)
    assert metadata[:2] == ("cargo", "metadata")
    assert build[:2] == ("cargo", "build")
    assert after(build, "--profile") == "verify"
    assert after(build, "--bin") == "replay"
    assert check[:5] == (*CHECK, "--case", CASE)
    assert saved_receipt(tmp_path / "run.toml").passed
