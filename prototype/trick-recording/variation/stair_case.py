import subprocess
import sys
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import NotRequired, TypedDict

from msgspec.toml import decode
from sm_tools.ci.shell.replay_data import sha256 as file_hash
from sm_tools.oracle.core.record_caches import Recording, corpus_command
from sm_tools.oracle.shell.recording import LockRow, capture, write_lock
from tomli_w import dumps

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from plan import effective_pads
from run import require
from shorten import RECIPE, STOCK_LOCK

FIRST_CUT = 24
LAST_CUT = 57
MAX_HOLD = 6
CONTROL = "chain-any-0003-DFD7"
EDITED = "trial-magnet-stairs-early-landing"
CONTROL_PADS = "941772f39b9bcaf1ce239c2427c2d682a1d47b97ee93a5e3f122b7832c96f67d"
EDITED_PADS = "5dc834b43d9ab2b16dcd5b2467109d281fb8e9b61ce83325cf07039cffa5ce6c"
PREDECESSOR = "84922ec5c4e75f9e84960f04572eda4207c7d0637be85bcdf8a9c3031067aac1"
CONTROL_RECORD = "463a1bddf933be7d1d1efb7be544883062376a9bfcf4f8e37ad43c903b9deb9d"
CONTROL_HITS = "51b27c875283173fc24c7295f7a0fa166bc2bdd8b4f52e034a6d8175761b67b6"


class Lock(TypedDict):
    row: list[LockRow]


class LandingEvent(TypedDict):
    predicate: str
    watch: list[int]
    sequence: list[int]
    control_cut: int
    candidate_cut: int


class LandingRecipe(TypedDict):
    case: str
    control_row: str
    candidate_row: str
    event: LandingEvent


class Landing(TypedDict):
    cut: int


class Observation(TypedDict):
    checked_through_cut: NotRequired[int]
    landing: NotRequired[Landing]
    failure: NotRequired[str]


class Receipt(TypedDict):
    criterion_satisfied: bool
    control: Observation
    candidate: Observation


class Production(TypedDict):
    case: str
    row: str
    cut: int
    observation_sha256: str
    counts: dict[str, int]


class CaseResult(TypedDict):
    status: str
    reason: NotRequired[str]
    observation: str
    input_sha256: str
    recording_sha256: str
    watch_sha256: NotRequired[str]
    landing_frame: NotRequired[int]
    evidence_failure: NotRequired[str]
    production: NotRequired[Production]
    cut: NotRequired[int]
    field: NotRequired[str]


def inputs(source: Path) -> tuple[bytes, bytes]:
    stock = (source / "pads" / f"{CONTROL}.pads").read_bytes()
    edited = (source / "pads" / f"{EDITED}.pads").read_bytes()
    require(sha256(stock).hexdigest() == CONTROL_PADS, "stairs stock pads pin differs")
    require(sha256(edited).hexdigest() == EDITED_PADS, "stairs edited pads pin differs")
    return stock, edited


def record(tools: Path, data: Path, output: Path, row: str, watch: list[int]) -> None:
    command = corpus_command(
        [str(tools / "oracle")],
        recording=Recording(
            lock=str(output / "lsnes.toml"),
            bundle=str(output),
            rom=str(data / "sm.smc"),
        ),
        cache=str(output / "cache"),
        row=row,
        watches=",".join(f"{pc:x}" for pc in watch),
    )
    with TemporaryDirectory(dir=output) as temporary:
        capture(command, temp=Path(temporary), row=row)


def case_result(
    observation: Observation, candidate_cache: Path, input_hash: str, end: int
) -> CaseResult:
    result: CaseResult = {
        "status": "unsupported",
        "reason": "native_landing_fixture_for_short_row_missing",
        "observation": "insufficient",
        "input_sha256": input_hash,
        "recording_sha256": file_hash(candidate_cache / "lean.bin"),
    }
    hits = candidate_cache / "hits.txt"
    if hits.is_file():
        result["watch_sha256"] = file_hash(hits)
    failure = observation.get("failure")
    landing = observation.get("landing")
    if landing is not None and failure in (None, "unexpected_cut"):
        result["observation"] = "present"
        result["landing_frame"] = FIRST_CUT + landing["cut"]
    elif (
        failure == "upright_entry_absent"
        and observation.get("checked_through_cut") == end - FIRST_CUT
    ):
        result["observation"] = "absent"
    else:
        result["status"] = "insufficient-evidence"
        result["reason"] = "original_observation_unavailable"
        result["evidence_failure"] = failure or "cut_coverage"
    return result


def qualified_control(source: Path) -> tuple[LockRow, LandingRecipe]:
    seed = source / "seeds/short-landing/0000.lss"
    require(
        file_hash(seed.with_suffix(".record")) == PREDECESSOR,
        "stairs checkpoint predecessor pin differs",
    )
    lock = decode((source / "lsnes.toml").read_bytes(), type=Lock)
    control = next((row for row in lock["row"] if row["id"] == CONTROL), None)
    require(
        control
        == {
            "id": CONTROL,
            "start": "short-landing:0",
            "seed_record": file_hash(seed),
            "pads": CONTROL_PADS,
            "frames": LAST_CUT - FIRST_CUT + 1,
        },
        "stairs stock row lock differs",
    )
    recipe = decode((source / "recipe.toml").read_bytes(), type=LandingRecipe)
    qualified = decode(RECIPE.read_bytes(), type=LandingRecipe)
    event = qualified["event"]
    expected = {
        **qualified,
        "event": {
            **event,
            "control_cut": event["control_cut"] - FIRST_CUT,
            "candidate_cut": event["candidate_cut"] - FIRST_CUT,
        },
    }
    require(recipe == expected, "stairs landing recipe differs")
    if control is None:
        raise ValueError("stairs stock row missing")
    return control, recipe


@dataclass(frozen=True)
class Control:
    source: Path
    folder: Path
    stock: bytes
    edited: bytes
    row: LockRow
    recipe: LandingRecipe


def prepare_control(
    source: Path, folder: Path, data: Path, tools: Path, stock: bytes, edited: bytes
) -> Control:
    row, recipe = qualified_control(source)
    folder.mkdir()
    (folder / "seeds").symlink_to(source / "seeds", target_is_directory=True)
    (folder / "pads").mkdir()
    (folder / "pads" / f"{CONTROL}.pads").write_bytes(stock)
    write_lock(folder / "lsnes.toml", template=STOCK_LOCK, rows=[row])
    record(tools, data, folder, CONTROL, recipe["event"]["watch"])
    cache = folder / "cache" / CONTROL
    require(
        file_hash(cache / "lean.bin") == CONTROL_RECORD
        and file_hash(cache / "hits.txt") == CONTROL_HITS,
        "stairs recording does not reproduce the qualified stock control",
    )
    return Control(source, folder, stock, edited, row, recipe)


def validate_window(duration: int, start: int, end: int) -> None:
    require(start == FIRST_CUT <= end <= LAST_CUT, "stairs window outside pinned cuts")
    require(0 <= duration <= MAX_HOLD, "stairs duration outside pinned edit")


def check(
    control: Control,
    output: Path,
    data: Path,
    tools: Path,
    duration: int,
    start: int,
    end: int,
) -> CaseResult:
    validate_window(duration, start, end)
    pads = effective_pads(control.stock, control.edited, start=0, duration=duration)
    input_hash = sha256(pads).hexdigest()
    frames = end - start + 1
    captured = b"".join(pads.splitlines(keepends=True)[: frames + 1])
    reuse_stock = duration == 0 and end == LAST_CUT
    candidate = CONTROL if reuse_stock else f"hold-{duration}"
    rows = [control.row]
    if not reuse_stock:
        rows.append(
            {
                **control.row,
                "id": candidate,
                "pads": sha256(captured).hexdigest(),
                "frames": frames,
            }
        )
    recipe = {**control.recipe, "candidate_row": candidate}
    output.mkdir()
    (output / "seeds").symlink_to(control.source / "seeds", target_is_directory=True)
    (output / "pads").mkdir()
    stock_path = Path("pads") / f"{CONTROL}.pads"
    (output / stock_path).symlink_to(control.folder / stock_path)
    if not reuse_stock:
        (output / "pads" / f"{candidate}.pads").write_bytes(captured)
    lock_path = write_lock(output / "lsnes.toml", template=STOCK_LOCK, rows=rows)
    recipe_path = output / "recipe.toml"
    recipe_path.write_text(dumps(recipe))
    cache = output / "cache"
    cache.mkdir()
    stock_cache = Path("cache") / CONTROL
    (output / stock_cache).symlink_to(
        control.folder / stock_cache, target_is_directory=True
    )
    if not reuse_stock:
        record(tools, data, output, candidate, control.recipe["event"]["watch"])
    process = subprocess.run(
        [tools / "examples/landing_pair", recipe_path, lock_path, cache],
        capture_output=True,
        text=True,
        check=False,
    )
    require(bool(process.stdout), "stairs observation reader produced no receipt")
    receipt = decode(process.stdout, type=Receipt)
    require(
        process.returncode == int(not receipt["criterion_satisfied"]),
        "stairs observation exit differs from receipt",
    )
    require("failure" not in receipt["control"], "stairs control observation failed")
    return case_result(receipt["candidate"], cache / candidate, input_hash, end)
