"""Bind a short landing capture to a production case on the qualified full pair."""

import subprocess
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
from typing import Self, TypedDict

import msgspec
from msgspec.toml import decode
from shorten import RECIPE, require, verified_inputs
from sm_tools.ci.shell.replay_data import sha256 as file_hash
from sm_tools.oracle.shell.native_pair import NativePair
from sm_tools.oracle.shell.recording import BASELINE, INDEX
from sm_tools.shell.checkout import ROOT
from stair_case import (
    CONTROL,
    EDITED,
    FIRST_CUT,
    PREDECESSOR,
    CaseResult,
    Lock,
    LockRow,
)
from tomli_w import dumps

TRIAL = RECIPE.parent
CANDIDATE = "movement/soft-touchdown-31"
STOCK = "movement/soft-touchdown-57"
SEED = Path("seeds/short-landing/0000.lss")
TARGETS = {0: (CONTROL, STOCK, 57), 6: (EDITED, CANDIDATE, 31)}


class GeneratedIndex(msgspec.Struct, frozen=True):
    lock: str


class Event(TypedDict):
    watch: list[int]


class FullPair(NativePair):
    control_row: str
    event: Event


class FullRecordingPins(msgspec.Struct, frozen=True):
    recording: list[dict[str, str]]


class LandingFloor(msgspec.Struct, frozen=True):
    observation_sha256: str
    counts: dict[str, int]


class BaselineCase(LandingFloor):
    id: str


class BaselineFile(msgspec.Struct, frozen=True):
    case: list[BaselineCase]


class Outcome(msgspec.Struct, frozen=True):
    status: str
    cut: int | None = None
    field: str | None = None
    dependency: str | None = None
    source: str | None = None


class NativeCase(LandingFloor):
    id: str
    row: str
    start_cut: int
    end_cut: int
    outcome: Outcome


class NativeReceipt(msgspec.Struct, frozen=True):
    cases: list[NativeCase]


def build_comparator(tools: Path) -> None:
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--profile",
            "verify",
            "--target-dir",
            tools.parent,
            "-p",
            "oracle",
            "--example",
            "compare_rebased",
        ],
        cwd=ROOT,
        check=True,
    )


@dataclass(frozen=True)
class Evidence:
    pair: Path
    fixtures: Path
    pads: dict[str, bytes]
    watch: str

    @classmethod
    def from_generated(cls, directory: Path) -> Self:
        source = decode((directory / "index.toml").read_bytes(), type=GeneratedIndex)
        lock = Path(source.lock)
        require(
            lock.is_absolute() and lock.name == "lsnes.toml",
            "expected full-pair lock path",
        )
        pair = lock.parent
        recipe = decode(RECIPE.read_bytes(), type=FullPair)
        _, pads = verified_inputs(pair, recipe)
        ledger = TRIAL / "evidence/landing.toml"
        landing = decode(ledger.read_bytes(), type=FullRecordingPins)
        for row in landing.recording:
            for name in ("lean.bin", "lean.txt", "hits.txt"):
                require(
                    file_hash(pair / "cache" / row["row"] / name) == row[name],
                    f"full landing cache pin differs: {name}",
                )
        return cls(
            pair,
            directory / "native",
            pads,
            ",".join(f"{pc:x}" for pc in recipe["event"]["watch"]),
        )

    def compare(
        self,
        folder: Path,
        result: CaseResult,
        duration: int,
        end: int,
        data: Path,
        tools: Path,
        replay: Path,
    ) -> CaseResult:
        target = TARGETS.get(duration)
        if target is None or result["status"] != "unsupported":
            return result
        full_row, case, cut = target
        if end < cut or result.get("landing_frame") != cut:
            return result
        short_row = CONTROL if duration == 0 else f"hold-{duration}"
        lock = decode((folder / "lsnes.toml").read_bytes(), type=Lock)
        row = next(row for row in lock["row"] if row["id"] == short_row)
        verify_window(
            row,
            folder / "pads" / f"{short_row}.pads",
            folder / SEED,
            self.pads[full_row],
            end,
        )
        require(
            file_hash(folder / SEED.with_suffix(".record")) == PREDECESSOR,
            "short predecessor pin differs",
        )
        proof = folder / "equivalence.log"
        flags = (
            ("--stock-only",)
            if short_row == CONTROL
            else ("--short-candidate", short_row)
        )
        with proof.open("x") as stream:
            subprocess.run(
                [
                    tools / "examples/compare_rebased",
                    self.pair,
                    folder,
                    str(FIRST_CUT),
                    folder / SEED.with_suffix(".record"),
                    CONTROL,
                    EDITED,
                    self.watch,
                    *flags,
                ],
                stdout=stream,
                check=True,
            )
        return self.replay_case(folder, result, case, full_row, cut, data, replay)

    def replay_case(
        self,
        folder: Path,
        result: CaseResult,
        case: str,
        row: str,
        cut: int,
        data: Path,
        replay: Path,
    ) -> CaseResult:
        index = folder / "production-index.toml"
        lock = dumps({"lock": str(self.pair / "lsnes.toml")}).strip()
        index.write_text(
            INDEX.read_text(encoding="utf-8").replace(
                'lock = "scenarios/locks/lsnes.toml"', lock, 1
            )
            + "\n"
            + (TRIAL / "cut31-case.toml").read_text(encoding="utf-8")
        )
        receipt = folder / "production.toml"
        fixtures = self.fixtures if case == CANDIDATE else data / "native"
        process = subprocess.run(
            [
                replay,
                "run",
                index,
                "--case",
                case,
                "--cache",
                self.pair / "cache",
                "--rom",
                data / "sm.smc",
                "--native",
                fixtures,
                "--bundle",
                self.pair,
                "--write",
                receipt,
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        if not receipt.is_file():
            return {
                **result,
                "status": "insufficient-evidence",
                "reason": "native landing receipt missing",
            }
        [observed] = decode(receipt.read_bytes(), type=NativeReceipt).cases
        require(
            observed.id == case
            and observed.row == row
            and observed.start_cut == cut - 1
            and observed.end_cut == cut,
            "native landing receipt origin differs",
        )
        require(
            (process.returncode == 0) == (observed.outcome.status == "pass"),
            "native landing exit differs from receipt",
        )
        return landing_verdict(result, observed)


def known_floor(case: str) -> LandingFloor:
    if case == CANDIDATE:
        return decode((TRIAL / "evidence/cut31.toml").read_bytes(), type=LandingFloor)
    baseline = decode(BASELINE.read_bytes(), type=BaselineFile)
    return next(item for item in baseline.case if item.id == STOCK)


def landing_verdict(result: CaseResult, observed: NativeCase) -> CaseResult:
    result = {
        **result,
        "production": {
            "case": observed.id,
            "row": observed.row,
            "cut": observed.end_cut,
            "observation_sha256": observed.observation_sha256,
            "counts": observed.counts,
        },
    }
    outcome = observed.outcome
    match outcome.status:
        case "pass":
            expected = known_floor(observed.id)
            require(
                observed.observation_sha256 == expected.observation_sha256
                and all(
                    observed.counts.get(key) == count
                    for key, count in expected.counts.items()
                ),
                "native landing receipt coverage differs",
            )
            result["status"] = "match"
            result.pop("reason", None)
        case "difference":
            require(
                outcome.cut is not None and outcome.field is not None,
                "native landing difference missing its cut or field",
            )
            result.update(status="difference", cut=outcome.cut, field=outcome.field)
            result.pop("reason", None)
        case "unsupported":
            result["reason"] = (
                outcome.dependency or "native landing dependency unavailable"
            )
        case _:
            result.update(
                status="insufficient-evidence", reason=outcome.source or outcome.status
            )
    return result


def verify_window(row: LockRow, pads: Path, seed: Path, full: bytes, end: int) -> None:
    expected = b"".join(full.splitlines(keepends=True)[FIRST_CUT : end + 2])
    effective = pads.read_bytes()
    require(
        row["frames"] == end - FIRST_CUT + 1
        and len(expected.splitlines()) == row["frames"] + 1
        and row["pads"] == sha256(effective).hexdigest()
        and effective == expected,
        "short landing stream differs from the full pair including preview",
    )
    require(
        row["start"] == "short-landing:0" and row["seed_record"] == file_hash(seed),
        "short landing checkpoint pin differs",
    )
