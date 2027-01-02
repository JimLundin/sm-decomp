from pathlib import Path
from sys import executable
from typing import Final

from std.collections import FrozenList

from sm_tools.shell.application.process import output

LEXICON_RUN: Final = """from sm_tools.shell.interfaces.cleanroom.cleanroom.cli import run
summary, failed = run(["lexicon", "logs", "--", "routes"], salt="fixture")
print(summary, end="")
raise SystemExit(int(failed))
"""


def test_lexicon_writes_salted_inputs_for_the_scanner(tmp_path: Path) -> None:
    for folder in (
        "logs",
        "crates/verify/src",
        "docs/behaviours/research/audio",
    ):
        (tmp_path / folder).mkdir(parents=True)
    (tmp_path / "crates/verify/src/source.rs").touch()
    _ = (tmp_path / "logs/fixture.txt").write_text(
        "$AA:9000\n;;; $9000: Synthetic Routine Marker\n", encoding="utf-8"
    )
    _ = (tmp_path / "routes").write_text("invented route\n", encoding="utf-8")

    notes = tmp_path / "docs/behaviours/research/audio"
    _ = (notes / "demo.decode.md").write_text("`1A2B`", encoding="utf-8")
    _ = (notes / "demo.gaps.md").write_text("`3C4D`", encoding="utf-8")

    ran = output(executable, "-c", LEXICON_RUN, cwd=tmp_path)

    assert not ran.returncode, ran.stderr.decode()
    assert ran.stdout.decode() == "lexicon: 3 addresses, 1 routes\n"
    lexicon = tmp_path / "tools/cleanroom/scan_lexicon"
    assert FrozenList.of(sorted(path.name for path in lexicon.iterdir())) == (
        "addresses",
        "routes",
        "salt",
    )
    assert FrozenList.of(
        (lexicon / "addresses").read_text(encoding="utf-8").splitlines()
    ) == (
        "7ccd69a354fa7cb1",
        "ceeb7687f3c9a80d",
        "e25c1cc6a1ad7fda",
    )
    assert (lexicon / "routes").read_text(
        encoding="utf-8"
    ) == "14 3c5a3e06825d1fea\n"
