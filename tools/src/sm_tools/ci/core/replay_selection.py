from typing import Final
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import PurePath

from std.collections import FrozenList

INDEX: Final = "scenarios/replay/index.toml"
BASELINE: Final = "scenarios/replay/baseline.toml"
SHARDS: Final = 3
DEFAULT_ROM: Final = "rom/sm.smc"
REQUIRED: Final = FrozenList(("SM_CACHE", "SM_ROM", "SM_AUDIO_NATIVE"))


def compare(
    env: Mapping[str, str],
    *,
    binary: str,
    selection: Sequence[str],
    extra: Sequence[str],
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
        "--cache",
        env.get("SM_CACHE", ""),
        "--rom",
        env.get("SM_ROM") or DEFAULT_ROM,
        "--native",
        env.get("SM_AUDIO_NATIVE", ""),
        "--bundle",
        env.get("SM_BUNDLE", ""),
        *extra,
    ))


def missing_input(env: Mapping[str, str]) -> str | None:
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


def shards(env: Mapping[str, str], *, cases: int) -> int:
    chosen = env.get("SM_REPLAY_SHARDS", "")
    try:
        count = int(chosen) if chosen.isdecimal() else SHARDS
        return min(count or SHARDS, cases)
    except ValueError:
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
    binary: str, *, logs: PurePath, receipt: str, count: int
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
        "--all",
        "--baseline",
        BASELINE,
        *receipts,
        "--write",
        receipt,
    ))
