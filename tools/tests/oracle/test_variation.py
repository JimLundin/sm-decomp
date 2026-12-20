from hashlib import sha256
from pathlib import Path
from sys import executable

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from tomli_w import dumps
lazy from std.collections import ReadableSequence

from sm_tools.shell.checkout import ROOT
from sm_tools.shell.process import output


def replay_case(folder: Path, cases: ReadableSequence[str]) -> None:
    reference = b"""reference_sha256 = "witness"
[[cuts]]
cut = 1
preceding_wram_sha256 = "predecessor"
observation_sha256 = "observed"
fields = 1
changes = {}
"""
    _ = (folder / "camera-reference.toml").write_bytes(reference)
    _ = (folder / "case.toml").write_text(
        dumps(
            FrozenOrderedDict.of({
                "cases": cases,
                "input_sha256": "inputs",
                "recording_sha256": "capture",
                "files": FrozenOrderedDict.of({
                    "camera-reference.toml": sha256(reference).hexdigest()
                }),
            })
        ),
        encoding="utf-8",
    )


def reduce_saved(folder: Path, *args: str) -> tuple[int, bytes]:
    result = output(
        executable,
        "-m",
        "sm_tools.commands.oracle",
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
    FrozenList((
        ((), b"no replay cases"),
        (("one", "one"), b"duplicate id one"),
    )),
)
def test_saved_replay_checks_identity_before_a_build(
    tmp_path: Path, ids: ReadableSequence[str], reason: bytes
) -> None:
    replay_case(tmp_path, ids)
    status, error = reduce_saved(tmp_path, "--replay-case", str(tmp_path))
    assert status == 1
    assert b"case.toml" in error
    assert reason in error


def test_explicit_saved_replay_does_not_require_cargo(tmp_path: Path) -> None:
    replay_case(tmp_path, ("one",))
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
