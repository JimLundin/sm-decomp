import sys
from argparse import ArgumentParser
from pathlib import Path
from typing import final
from zipfile import ZipFile

from std.collections import FrozenList
from std.result import do, raised
lazy from std.collections import ReadableSequence
lazy from std.result import Steps

from sm_tools.oracle.core.movie_inputs import (
    BK2_INPUT,
    DESCRIPTION,
    LSMV_INPUT,
    check_bk2_members,
    check_frames,
    check_lsmv_game,
    check_lsmv_members,
    check_rom,
    imported,
    inputs_text,
    is_lsmv,
    parse_bk2,
    parse_lsmv,
)
from sm_tools.shell.io import perform_io


@final
class Arguments:
    movie: Path = Path()
    output: Path = Path()
    rom: Path = Path()


@do
def movie_text(
    movie: ZipFile,
    *,
    names: ReadableSequence[str],
    lsmv: bool,
    rom: Path,
) -> Steps[str, ValueError]:
    if lsmv:
        _ = yield from check_lsmv_members(names)
        _ = yield from check_lsmv_game(
            movie.read("gametype"), controls=movie.read("controlsversion")
        )
        _ = yield from check_rom(
            movie.read("rom.sha256"), rom=perform_io(rom.read_bytes)
        )
        return movie.read(LSMV_INPUT).decode()
    _ = yield from check_bk2_members(names)
    return movie.read(BK2_INPUT).decode()


def load(path: Path, *, rom: Path) -> FrozenList[int]:
    with ZipFile(path) as movie:
        names = FrozenList(movie.namelist())
        lsmv = is_lsmv(names)
        parser = parse_lsmv if lsmv else parse_bk2
        frames = movie_text(movie, names=names, lsmv=lsmv, rom=rom) >> parser
    return raised(frames.on_success(check_frames))


def run(argv: ReadableSequence[str]) -> int:
    parser = ArgumentParser(prog="oracle movie-inputs", description=DESCRIPTION)
    _ = parser.add_argument("movie", type=Path)
    _ = parser.add_argument("output", type=Path)
    _ = parser.add_argument("--rom", type=Path, required=True)
    args = parser.parse_args(argv, namespace=Arguments())
    frames = load(args.movie, rom=args.rom)
    _ = args.output.write_text(
        inputs_text(frames), encoding="ascii", newline="\r\n"
    )
    _ = sys.stdout.write(f"{imported(frames)}\n")
    return 0
