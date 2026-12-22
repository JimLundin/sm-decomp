from zipfile import BadZipFile, ZipFile
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping

from sm_tools.core.oracle.movie_inputs import BK2_INPUT, BUTTON_BITS, LSMV_INPUT
from sm_tools.shell.interfaces.cli import oracle


def bk2_movie(path: Path, *frames: str) -> Path:
    key = "".join(f"P1 {name}|" for name in BUTTON_BITS)
    log = "\n".join((f"LogKey:#{key}", *(f"|{frame}|" for frame in frames)))
    with ZipFile(path, "w") as movie:
        movie.writestr(BK2_INPUT, f"[Input]\n{log}\n[/Input]\n")
    return path


def test_import_keeps_crlf_hex_bytes(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    movie = bk2_movie(
        tmp_path / "movie.bk2", "............", ".......R....", "BYsSudlrAXLR"
    )
    output = tmp_path / "inputs"
    arguments = FrozenList((
        "movie-inputs",
        str(movie),
        str(output),
        "--rom",
        str(tmp_path / "rom"),
    ))
    assert oracle.dispatch(arguments) == 0
    _ = capsys.readouterr()
    assert output.read_bytes() == b"0000\r\n0100\r\nFFF0\r\n"


@pytest.mark.parametrize(
    ("members", "failure"),
    FrozenList((
        (None, BadZipFile),
        (FrozenOrderedDict.of({"Core.bin": ""}), ValueError),
        (FrozenOrderedDict.of({LSMV_INPUT: "", "savestate": ""}), ValueError),
        (FrozenOrderedDict.of({BK2_INPUT: "[Input]"}), StopIteration),
        (FrozenOrderedDict.of({BK2_INPUT: "LogKey:#P1 B|"}), ValueError),
    )),
)
def test_invalid_movie_fails_before_writing(
    tmp_path: Path,
    members: OrderedMapping[str, str] | None,
    failure: type[Exception],
) -> None:
    movie = tmp_path / "movie"
    if members is None:
        _ = movie.write_text("not an archive", encoding="utf-8")
    else:
        with ZipFile(movie, "w") as archive:
            for name, data in members.items():
                archive.writestr(name, data)
    output = tmp_path / "inputs"
    arguments = FrozenList((
        "movie-inputs",
        str(movie),
        str(output),
        "--rom",
        str(tmp_path / "rom"),
    ))
    with pytest.raises(failure):
        _ = oracle.dispatch(arguments)
    assert not output.exists()
