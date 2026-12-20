from hashlib import sha256
from pathlib import Path
from sys import executable
lazy from subprocess import CompletedProcess

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from tomli_w import dumps

from sm_tools.shell.process import output


def replay_case(folder: Path, cases: tuple[str, ...]) -> None:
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
        dumps({
            "cases": cases,
            "input_sha256": "inputs",
            "recording_sha256": "capture",
            "files": {"camera-reference.toml": sha256(reference).hexdigest()},
        }),
        encoding="utf-8",
    )


def reduce_saved(folder: Path, *args: str) -> CompletedProcess[bytes]:
    return output(
        executable,
        "-m",
        "sm_tools.commands.oracle",
        "vary",
        "reduce",
        *args,
        cwd=Path(__file__).parents[2] / "src",
        env=FrozenOrderedDict.of({"SM_REPLAY_DATA": str(folder / "data")}),
    )


@pytest.mark.parametrize(
    ("ids", "reason"),
    FrozenList((
        ((), b"no replay cases"),
        (("one", "one"), b"duplicate id one"),
    )),
)
def test_saved_replay_checks_identity_before_a_build(
    tmp_path: Path, ids: tuple[str, ...], reason: bytes
) -> None:
    replay_case(tmp_path, ids)
    result = reduce_saved(tmp_path, "--replay-case", str(tmp_path))
    assert result.returncode == 1
    assert b"case.toml" in result.stderr
    assert reason in result.stderr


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
    result = reduce_saved(
        tmp_path, f"--replay-case={tmp_path}", "--replay-bin", str(replay)
    )
    assert result.returncode == 0, result.stderr
    assert result.stdout.strip() == b"match"
