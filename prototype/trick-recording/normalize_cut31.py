from argparse import ArgumentParser, Namespace
from pathlib import Path
from struct import unpack_from
from subprocess import DEVNULL, run
from tempfile import TemporaryDirectory
from typing import TypedDict, cast
import tarfile
import tomllib

from tomli_w import dumps
from sm_tools.ci.core.replay_data import decrypting
from sm_tools.ci.shell.replay_data import cipher_env, sha256

from check_cut31_timing import ContactOffer, QualifiedTrace, qualify, require

HERE = Path(__file__).resolve().parent
CASE_ID = "movement/soft-touchdown-31"
ROW = "trial-magnet-stairs-early-landing"
CUT = 31
ALIAS_SHA256 = "66a68bccfb3ad0dc8068ca2c5d9a29a4ac35bed87872016f1f7fd66b255a8257"

MARKERS = {
    "ContactIngress": 0x80914D,
    "GraphicsOpportunity": 0x91F0A1,
    "ClearGraphicsSlots": 0x91F0BE,
    "GraphicsComplete": 0x91F0AD,
    "ClearVerticalMotion": 0x91F1EC,
}


class Alias(TypedDict):
    group: int
    original_request: int
    name: str


class Aliases(TypedDict):
    cue: list[Alias]


class Evidence(TypedDict):
    cuts_sha256: str
    observation_sha256: str
    counts: dict[str, int]


class LandingReceipt(TypedDict):
    recording: list[dict[str, str]]


class Motion(TypedDict):
    x_fp16: int
    y_fp16: int
    vertical_speed_fp16: int


class Preceding(TypedDict):
    held: int
    pressed: int
    pose: int
    previous_action: int
    motion: Motion


class Reference(TypedDict):
    preceding: Preceding
    endpoint: Motion


class FilePin(TypedDict):
    path: str
    sha256: str


class FixturePair(TypedDict):
    inputs: FilePin
    expected: FilePin


class SenderPacket(FixturePair):
    capture_sha256: str


class Case(TypedDict):
    id: str
    row: str
    fixture: FixturePair
    native_packet: SenderPacket


class CaseFile(TypedDict):
    case: list[Case]


class Result(TypedDict):
    status: str


class ObservedCase(TypedDict):
    id: str
    observation_sha256: str
    counts: dict[str, int]
    outcome: Result


class Receipt(TypedDict):
    cases: list[ObservedCase]


def word(memory: bytes, at: int) -> int:
    return unpack_from("<H", memory, at)[0]


def fixed(memory: bytes, at: int) -> int:
    return (word(memory, at) << 16) | word(memory, at + 2)


def centre(memory: bytes) -> tuple[int, int]:
    return fixed(memory, 0x0AF6), fixed(memory, 0x0AFA)


def vertical_speed(memory: bytes) -> int:
    return (word(memory, 0x0B2E) << 16) | word(memory, 0x0B2C)


def facing(memory: bytes) -> str:
    names = {4: "Left", 8: "Right"}
    direction = word(memory, 0x0A1E) & 255
    require(direction in names, "Movement entry direction")
    return names[direction]


def solid_actors(memory: bytes) -> list[dict[str, object]]:
    actors = []
    for occurrence in range(33):
        index = word(memory, 0x17EC + 2 * occurrence)
        if index == 0xFFFF:
            return actors
        require(index < 2048 and index % 64 == 0, "actor roster slot alignment or range")
        slot = 0x0F78 + index
        require(word(memory, slot) != 0, "unoccupied actor roster slot")
        if word(memory, slot + 0x0E) & 0x8000 or word(memory, slot + 0x26):
            actors.append({
                "roster_slot": index // 64,
                "centre_px": [word(memory, slot + 2), word(memory, slot + 6)],
                "radius_px": [word(memory, slot + 10), word(memory, slot + 12)],
            })
    raise ValueError("Unterminated native actor roster")


def movement_inputs(preceding: Preceding, entry: bytes, contact: ContactOffer) -> dict[str, object]:
    require(
        (preceding["held"], preceding["pressed"]) == (0x0400, 0),
        "cut-30 held and pressed controls",
    )
    require(
        word(entry, 0x1F51) == 0 and word(entry, 0x0B36) == 2,
        "Movement entry vertical phase or cinematic state",
    )
    require(
        word(entry, 0x0A1E) >> 8 == preceding["previous_action"] == 2,
        "current and prior pose actions",
    )
    require(preceding["pose"] == word(entry, 0x0A1C), "predecessor and Movement entry pose")
    motion = preceding["motion"]
    require(
        (motion["x_fp16"], motion["y_fp16"]) == centre(entry),
        "predecessor and Movement entry position",
    )
    require(
        motion["vertical_speed_fp16"] == vertical_speed(entry),
        "predecessor and Movement entry speed",
    )
    actors = solid_actors(entry)
    require(len(actors) == 2, "live solid actor count")
    x, y = centre(entry)
    return {
        "cut": CUT,
        "movement_seed_cut": CUT - 1,
        "room_terrain_source_cut": CUT - 1,
        "held": ["Down"],
        "pressed": [],
        "facing": facing(entry),
        "current_action": "NormalJumping",
        "previous_action": "NormalJumping",
        "prior_selected_sprite": "Plain",
        "movement_entry_x_fp16": x,
        "movement_entry_y_fp16": y,
        "movement_entry_downward_speed_fp16": vertical_speed(entry),
        "cinematic_active": False,
        "contact_offer_permission": "Enabled",
        "contact_seed_queue": [],
        "contact_seed_progress": "Ready",
        "contact_seed_master_ticks": contact.seed_tick,
        "current_solid_actors": actors,
    }


def movement_expected(
    capture: Path, trace: QualifiedTrace, endpoint: Motion, entry: bytes, contact: ContactOffer
) -> dict[str, object]:
    offsets = [int(value) for value in (capture / "event-fields.txt").read_text().split()]
    require(len(offsets) == len(set(offsets)), "duplicate event field")
    events = [(event, ticks) for event, ticks in zip(trace.events, trace.times) if event.cut == CUT]

    def at(pc: int, *words: int) -> tuple[int, ...]:
        [(event, ticks)] = [(event, ticks) for event, ticks in events if event.pc == pc]
        require(len(event.words) == len(offsets), "event field count")
        return (ticks, *(event.words[offsets.index(word)] for word in words))

    prefit = (capture / "owner-31-91fdae.bin").read_bytes()
    before_x, before_y = centre(prefit)
    clip, whole_y, sub_y = at(0x949763, 0x0AFA, 0x0AFC)
    moved, moved_y, moved_sub_y = at(0x90E61B, 0x0AFA, 0x0AFC)
    require(clip < moved < at(0x91FDAE)[0], "floor clip and pose fit order")
    require(((whole_y << 16) | sub_y) == centre(entry)[1], "floor clip starting position")
    require(((moved_y << 16) | moved_sub_y) == before_y, "floor clip ending position")
    _, x, sub_x, y, sub_y = at(0x91F010, 0x0AF6, 0x0AF8, 0x0AFA, 0x0AFC)
    after_x, after_y = (x << 16) | sub_x, (y << 16) | sub_y
    require(
        (after_x, after_y) == (endpoint["x_fp16"], endpoint["y_fp16"]),
        "accepted position and native endpoint",
    )
    require(endpoint["vertical_speed_fp16"] == 0, "native endpoint vertical speed")
    _, whole, fraction = at(0x91F078, 0x0B2E, 0x0B2C)
    require(whole < 5 and fraction != 0, "soft landing speed")
    require(at(0x91F0AD, 0x0AF0, 0x0AF2)[1:] == (0, 0), "dry graphics slots")
    return {
        "cut": CUT,
        "selected_action": "Landing",
        "movement_floor_clipped_down_fp16": before_y - centre(entry)[1],
        "body_before_fit_x_fp16": before_x,
        "body_before_fit_y_fp16": before_y,
        "body_after_fit_x_fp16": after_x,
        "body_after_fit_y_fp16": after_y,
        "accepted_floor": "UprightTouchdown",
        "pulled_speed_before_response_fp16": (whole << 16) | fraction,
        "cue": "Land",
        "group": "Contact",
        "allowance": "Six",
        "touchdown_graphics": True,
        "graphics_placement": "ClearAtmosphericSlots2And3",
        "contact_service_queue": ["Land"],
        "contact_service_progress": "Ready",
        "contact_service_master_ticks": contact.service_entry,
        "observed": {name: {"master_ticks": at(pc)[0]} for name, pc in MARKERS.items()},
    }


def sender_fixtures(
    trace: QualifiedTrace, aliases_path: Path, origin: str
) -> tuple[dict[str, object], dict[str, object]]:
    require(sha256(aliases_path) == ALIAS_SHA256, "Contact cue alias pin")
    aliases = cast(Aliases, tomllib.loads(aliases_path.read_text()))
    names = {"Footstep": "Footstep", "SamusLandedOrWallJumped": "Land"}
    kinds = {
        alias["original_request"]: names[alias["name"]]
        for alias in aliases["cue"]
        if alias["group"] == 3 and alias["name"] in names
    }
    require(
        [kinds.get(row.cue) for row in trace.offers] == ["Footstep", "Footstep", "Land"],
        "observed Contact cues",
    )
    header = {
        "schema": 1,
        "source_row": ROW,
        "source_ciphertext_sha256": origin,
        "time_unit": "CpuMasterTicks",
        "origin": "LockedRoomEntry",
        "scope": "ScopedSingleOffer",
    }
    inputs = []
    expected = []
    for source_id, observed in enumerate(trace.offers):
        cue = kinds[observed.cue]
        seed = {
            "now_master_ticks": observed.seed_tick,
            "boundary": "PrecedingCut" if observed.cut else "LockedLoad",
            "service_pending": False,
            "queue": [],
            "progress": "Ready",
        }
        order = {}
        if observed.cut:
            seed["cut"] = observed.cut - 1
            order = {
                "previous_group_service_id": observed.previous_service_id,
                "previous_group_service_end_master_ticks": observed.previous_service_end,
            }
        inputs.append({
            "source_id": source_id,
            "cut": observed.cut,
            "group": "Contact",
            "cue": cue,
            "allowance": "Six",
            "permission": "Enabled",
            "prefetch_master_ticks": observed.prefetch,
            "exec_master_ticks": observed.execute,
            "disabled": False,
            "demo": False,
            "exploding": False,
            **order,
            "seed": seed,
        })
        expected.append({
            "source_id": source_id,
            "boundary": "NextSelectedGroupServiceEntry",
            "group_service_id": observed.service_id,
            "master_ticks": observed.service_entry,
            "queue": [cue],
            "progress": "Ready",
        })
    return {**header, "offer": inputs}, {**header, "fifo": expected}


def fixture_payloads(
    args: Namespace, recorded: Path, aliases: Path, capture_sha256: str, scratch: Path
) -> dict[str, dict[str, object]]:
    trace = qualify(recorded)
    [contact] = [row for row in trace.offers if row.cut == CUT]
    row_cache = args.pair / "cache" / ROW
    receipt = cast(LandingReceipt, tomllib.loads((HERE / "evidence/landing.toml").read_text()))
    [recording] = [row for row in receipt["recording"] if row["row"] == ROW]
    for name in ("lean.bin", "lean.txt", "hits.txt"):
        require(sha256(row_cache / name) == recording[name], f"candidate cache pin: {name}")
    reference = scratch / "reference.toml"
    run(
        [
            args.replay.resolve(), "touchdown-reference", args.pair / "lsnes.toml",
            args.pair / "cache", ROW, str(CUT), "--write", reference,
        ],
        check=True,
    )
    boundaries = cast(Reference, tomllib.loads(reference.read_text()))
    entry = (recorded / "owner-31-90a337.bin").read_bytes()
    borrowed = movement_inputs(boundaries["preceding"], entry, contact)
    movement = movement_expected(recorded, trace, boundaries["endpoint"], entry, contact)
    sender_input, sender_expected = sender_fixtures(trace, aliases, capture_sha256)
    header = {"schema": 1, "row": ROW}
    return {
        "movement-borrowed.toml": {**header, "window": [borrowed]},
        "movement-expected.toml": {**header, "window": [movement]},
        "sender-inputs.toml": sender_input,
        "sender-expected.toml": sender_expected,
    }


def install(args: Namespace, recorded: Path, aliases: Path, case: Case, scratch: Path) -> None:
    sender = case["native_packet"]
    payloads = fixture_payloads(args, recorded, aliases, sender["capture_sha256"], scratch)
    output = args.out / "native" / "cut31"
    output.mkdir(mode=0o700, parents=True)
    for pair in (case["fixture"], sender):
        for pin in (pair["inputs"], pair["expected"]):
            name = Path(pin["path"]).name
            path = output / name
            path.write_text(dumps(payloads[name]))
            require(sha256(path) == pin["sha256"], f"fixture file pin: {name}")


def write_index(args: Namespace, declaration: str) -> None:
    index = (HERE.parent.parent / "scenarios/replay/index.toml").read_text()
    lock = (args.pair / "lsnes.toml").resolve()
    index = index.replace(
        'lock = "scenarios/locks/lsnes.toml"', dumps({"lock": str(lock)}).strip(), 1
    )
    (args.out / "index.toml").write_text(index + "\n" + declaration)


def replay(args: Namespace, evidence: Evidence) -> None:
    result = args.out / "receipt.toml"
    run(
        [
            args.replay.resolve(), "run", args.out / "index.toml", "--case", CASE_ID,
            "--cache", args.pair / "cache", "--rom", args.rom, "--native", args.out / "native",
            "--bundle", args.pair, "--write", result,
        ],
        stdout=DEVNULL,
        check=True,
    )
    [observed] = cast(Receipt, tomllib.loads(result.read_text()))["cases"]
    require(
        observed["id"] == CASE_ID and observed["outcome"]["status"] == "pass",
        "candidate replay outcome",
    )
    require(
        observed["observation_sha256"] == evidence["observation_sha256"],
        "candidate observation digest",
    )
    require(
        all(observed["counts"][name] == count for name, count in evidence["counts"].items()),
        "candidate comparison counts",
    )
    print(f"{CASE_ID} passed, receipt at {result}")


def main() -> None:
    parser = ArgumentParser()
    for name in ("pair", "archive", "rom", "out"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    parser.add_argument("--fresh-capture", type=Path)
    parser.add_argument("--replay", type=Path, default=Path("target/verify/replay"))
    args = parser.parse_args()
    declaration = (HERE / "cut31-case.toml").read_text()
    [case] = cast(CaseFile, tomllib.loads(declaration))["case"]
    require(case["id"] == CASE_ID and case["row"] == ROW, "candidate case ID or row")
    evidence = cast(Evidence, tomllib.loads((HERE / "evidence/cut31.toml").read_text()))
    require(sha256(args.archive) == case["native_packet"]["capture_sha256"], "cut-31 archive pin")
    args.out.mkdir(mode=0o700)
    with TemporaryDirectory(dir=args.out) as directory:
        scratch = Path(directory)
        tar_path = scratch / "capture.tar.xz"
        run(decrypting(str(args.archive), str(tar_path)), env=cipher_env(args.rom), check=True)
        with tarfile.open(tar_path) as archive:
            archive.extractall(scratch, filter="data")
        pinned_capture = scratch / "cut31-native"
        recorded = args.fresh_capture or pinned_capture
        require(sha256(recorded / "cuts.sha256") == evidence["cuts_sha256"], "native cut digest")
        install(args, recorded, pinned_capture / "effect-aliases.local.toml", case, scratch)
    write_index(args, declaration)
    replay(args, evidence)


if __name__ == "__main__":
    main()
