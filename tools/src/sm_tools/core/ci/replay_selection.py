import re
from typing import Final, final
lazy from pathlib import PurePath

from std.collections import FrozenList
from std.record import record
from std.result import Ok, catching
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import DEFAULT_ROM, ROW

INDEX: Final = "scenarios/replay/index.toml"
BASELINE: Final = "scenarios/replay/baseline.toml"
PLAYED_TEST: Final = "replay::played::tests::reviewed_runs_hold"
SHARDS: Final = 3
REQUIRED: Final = FrozenList(("SM_CACHE", "SM_ROM", "SM_AUDIO_NATIVE"))


WINDOW: Final = re.compile(rf"({ROW.pattern})/([0-9]{{1,20}})-([0-9]{{1,20}})")
LAST_CUT: Final = (1 << 64) - 1


@final
@record
class PlayedWindow:
    row: str
    start: int
    end: int

    def arguments(
        self,
        environment: OrderedMapping[str, str],
        *,
        lock: str,
    ) -> FrozenList[str]:
        return FrozenList((
            "played",
            self.row,
            str(self.start),
            str(self.end),
            "--cache",
            environment.get("SM_CACHE", ""),
            "--rom",
            environment.get("SM_ROM", ""),
            "--lock",
            lock,
        ))


def played_window(selector: str) -> PlayedWindow | None:
    if found := WINDOW.fullmatch(selector):
        row, start, end = found.groups()
        window = PlayedWindow(row=row, start=int(start), end=int(end))
        if window.start <= window.end <= LAST_CUT:
            return window
    return None


def compare(
    env: OrderedMapping[str, str],
    *,
    binary: str,
    selection: OrderedSequence[str],
    extra: OrderedSequence[str],
    raw: bool = False,
) -> FrozenList[str]:
    if raw:
        return FrozenList((binary, "run", INDEX, *selection, *extra))
    return FrozenList((
        binary,
        "check",
        INDEX,
        *selection,
        "--baseline",
        BASELINE,
        *sources(env),
        *extra,
    ))


def sources(env: OrderedMapping[str, str]) -> FrozenList[str]:
    return FrozenList((
        "--cache",
        env.get("SM_CACHE", ""),
        "--rom",
        env.get("SM_ROM") or DEFAULT_ROM,
        "--native",
        env.get("SM_AUDIO_NATIVE", ""),
        "--bundle",
        env.get("SM_BUNDLE", ""),
    ))


def missing_input(env: OrderedMapping[str, str]) -> str | None:
    return next(
        (
            f"replay: {name} is required"
            for name in REQUIRED
            if not env.get(name)
        ),
        None,
    )


def shard_receipt(logs: PurePath, *, shard: int) -> str:
    return str(logs / f"shard-{shard}.toml")


@catching(ValueError)
def _parse_shards(chosen: str) -> int:
    return int(chosen)


def shards(env: OrderedMapping[str, str], *, cases: int) -> int:
    chosen = env.get("SM_REPLAY_SHARDS", "")
    if not chosen.isdecimal():
        return min(SHARDS, cases)
    match _parse_shards(chosen):
        case Ok(count):
            return min(count or SHARDS, cases)
        case _:
            return min(SHARDS, cases)


def part_report(label: str, *, status: int, log: str) -> str:
    lines = log.splitlines()
    if status == 0:
        return "\n".join((f"::group::{label} passed", *lines, "::endgroup::"))
    return "\n".join((f"::error::{label} failed with exit {status}", *lines))


def last_line(label: str, *, log: str) -> str:
    *_, last = ("no output", *filter(str.strip, log.splitlines()))
    return f"{label}: {last.strip()}"


def merge(
    binary: str,
    *,
    logs: PurePath,
    receipt: str,
    count: int,
    selection: OrderedSequence[str],
) -> FrozenList[str]:
    receipts = FrozenList(
        argument
        for shard in range(count)
        for argument in ("--receipt", shard_receipt(logs, shard=shard))
    )
    return FrozenList((
        binary,
        "merge",
        INDEX,
        *selection,
        "--baseline",
        BASELINE,
        *receipts,
        "--write",
        receipt,
    ))
