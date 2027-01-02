import sys
from pathlib import Path
from typing import Annotated, final
from zipfile import ZipFile

import standards_cli.arguments
from standards_cli.schema import Positional
from std.collections import FrozenList
from std.record import record
from std.result import do, raised
lazy from std.collections import OrderedSequence
lazy from std.result import Steps

from sm_tools.core.oracle.movie_inputs import (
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
from sm_tools.shell.application.io import read_bytes


@final
@record
class Arguments:
    movie: Annotated[Path, Positional()]
    output: Annotated[Path, Positional()]
    rom: Path


@do
def movie_text(
    movie: ZipFile,
    *,
    names: OrderedSequence[str],
    lsmv: bool,
    rom: Path,
) -> Steps[str, ValueError]:
    if lsmv:
        _ = yield from check_lsmv_members(names)
        _ = yield from check_lsmv_game(
            movie.read("gametype"), controls=movie.read("controlsversion")
        )
        _ = yield from check_rom(movie.read("rom.sha256"), rom=read_bytes(rom))
        return movie.read(LSMV_INPUT).decode()
    _ = yield from check_bk2_members(names)
    return movie.read(BK2_INPUT).decode()


def load(path: Path, *, rom: Path) -> FrozenList[int]:
    with ZipFile(path) as movie:
        names = FrozenList.of(movie.namelist())
        lsmv = is_lsmv(names)
        parser = parse_lsmv if lsmv else parse_bk2
        text = raised(movie_text(movie, names=names, lsmv=lsmv, rom=rom))
        frames = parser(text)
    return raised(frames.on_success(check_frames))


def run(argv: OrderedSequence[str]) -> int:
    parser = standards_cli.arguments.build(
        Arguments, program="oracle movie-inputs", description=DESCRIPTION
    )
    args = parser.parse(argv)
    frames = load(args.movie, rom=args.rom)
    _ = args.output.write_text(
        inputs_text(frames), encoding="ascii", newline="\r\n"
    )
    _ = sys.stdout.write(f"{imported(frames)}\n")
    return 0
