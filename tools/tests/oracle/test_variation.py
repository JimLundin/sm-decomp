from hashlib import sha256
from pathlib import Path
from sys import executable

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from tomli_w import dumps
lazy from std.collections import OrderedSequence

from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.oracle.saved_replay import report, verified


def replay_case(folder: Path, cases: OrderedSequence[str]) -> None:
    reference = b"""reference_sha256 = "witness"
[[cuts]]
cut = 1
preceding_wram_sha256 = "predecessor"
observation_sha256 = "observed"
fields = 1
changes = {}
"""
    _ = (folder / "camera-reference.toml").write_bytes(reference)
    document = FrozenOrderedDict.of({
        "cases": cases,
        "input_sha256": "inputs",
        "recording_sha256": "capture",
        "files": FrozenOrderedDict.of({
            "camera-reference.toml": sha256(reference).hexdigest()
        }),
    })
    _ = (folder / "case.toml").write_text(
        dumps(document),
        encoding="utf-8",
    )


def reduce_saved(folder: Path, *args: str) -> tuple[int, bytes]:
    result = output(
        executable,
        "-m",
        "sm_tools.shell.interfaces.commands.oracle",
        "vary",
        "reduce",
        *args,
        cwd=ROOT / "tools" / "src",
        env=FrozenOrderedDict.of({"SM_REPLAY_DATA": str(folder / "data")}),
    )
    return (
        result.returncode,
        result.stderr if result.returncode else result.stdout,
    )


@pytest.mark.parametrize(
    ("ids", "reason"),
    FrozenList(
        ((), b"no replay cases"),
        (("one", "one"), b"duplicate id one"),
    ),
)
def test_saved_replay_checks_identity_before_a_build(
    tmp_path: Path,
    ids: OrderedSequence[str],
    reason: bytes,
) -> None:
    replay_case(tmp_path, ids)
    status, error = reduce_saved(tmp_path, "--replay-case", str(tmp_path))
    assert status == 1
    assert b"case.toml" in error
    assert reason in error


def test_explicit_saved_replay_does_not_require_cargo(tmp_path: Path) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    replay = tmp_path / "my replay"
    _ = replay.write_text(
        f"""#!{executable}
from pathlib import Path
from sys import argv
assert argv[argv.index("--case") + 1] == "one"
Path(argv[argv.index("--write") + 1]).write_text('''[[cases]]
id = "one"
end_cut = 1
observation_sha256 = "observed"
outcome = {{ status = "pass" }}
counts = {{ cuts = 1, fields = 1 }}
''')
""",
        encoding="utf-8",
    )
    replay.chmod(0o755)
    status, stdout = reduce_saved(
        tmp_path, f"--replay-case={tmp_path}", "--replay-bin", str(replay)
    )
    assert status == 0, stdout
    assert stdout.strip() == b"match"


@pytest.mark.parametrize(
    ("script", "reason"),
    FrozenList(
        (
            "raise SystemExit('replay: case index: Syntax')",
            b"case index: Syntax",
        ),
        ("", b"replay exited with status 0 without a receipt"),
    ),
)
def test_saved_replay_without_a_receipt_reports_the_cause(
    tmp_path: Path,
    script: str,
    reason: bytes,
) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    replay = tmp_path / "replay"
    _ = replay.write_text(f"#!{executable}\n{script}\n", encoding="utf-8")
    replay.chmod(0o755)
    status, error = reduce_saved(
        tmp_path, "--replay-case", str(tmp_path), "--replay-bin", str(replay)
    )
    assert status == 1
    assert reason in error
    assert b"receipt.toml" not in error


def write_receipt(folder: Path, change: str) -> Path:
    path = folder / "receipt.toml"
    key, _, _ = change.partition(" ")
    rows = FrozenList(
        'id = "one"',
        "end_cut = 1",
        'observation_sha256 = "observed"',
        'outcome = { status = "pass" }',
        "counts = { cuts = 1, fields = 1 }",
    )
    _ = path.write_text(
        "[[cases]]\n"
        + "\n".join(change if row.startswith(key) else row for row in rows),
        encoding="utf-8",
    )
    return path


@pytest.mark.parametrize(
    ("change", "reason"),
    FrozenList(
        ('id = "unexpected"', "case IDs"),
        ("end_cut = 2", "unexpected replay cut"),
        ('outcome = { status = "unsupported" }', "exit status"),
    ),
)
def test_receipt_must_describe_the_requested_run(
    tmp_path: Path,
    change: str,
    reason: str,
) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    path = write_receipt(tmp_path, change)
    with pytest.raises(ValueError, match=reason):
        _ = report(path, expected=verified(tmp_path), status=0)


@pytest.mark.parametrize(
    ("change", "exit_code", "expected"),
    FrozenList(
        ("counts = { cuts = 1, fields = 0 }", 0, 2),
        ('observation_sha256 = "different"', 0, 2),
        ('outcome = { status = "unsupported" }', 2, 2),
        ('outcome = { status = "checkpoint-failure" }', 1, 2),
        (
            'outcome = { status = "difference", cut = 1, field = "view.left" }',
            1,
            1,
        ),
    ),
)
def test_only_a_named_difference_is_a_counterexample(
    tmp_path: Path,
    change: str,
    exit_code: int,
    expected: int,
) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    path = write_receipt(tmp_path, change)
    assert (
        report(path, expected=verified(tmp_path), status=exit_code) == expected
    )


def test_recording_must_still_match_the_manifest(tmp_path: Path) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    _ = (tmp_path / "camera-reference.toml").write_bytes(b"changed")
    with pytest.raises(ValueError, match="recording pin differs"):
        _ = verified(tmp_path)


def test_saved_recording_rejects_a_different_pinned_cache(
    tmp_path: Path,
) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    cache = b"different recording"
    _ = (tmp_path / "lean.bin").write_bytes(cache)
    with (tmp_path / "case.toml").open("a", encoding="utf-8") as manifest:
        _ = manifest.write(f'"lean.bin" = "{sha256(cache).hexdigest()}"\n')
    with pytest.raises(ValueError, match="recording digest differs"):
        _ = verified(tmp_path)


def test_saved_recording_requires_an_input_identity(tmp_path: Path) -> None:
    replay_case(
        tmp_path,
        FrozenList("one"),
    )
    manifest = tmp_path / "case.toml"
    text = manifest.read_text(encoding="utf-8")
    _ = manifest.write_text(text.replace('"inputs"', '""'), encoding="utf-8")
    with pytest.raises(ValueError, match="missing recording identity"):
        _ = verified(tmp_path)
