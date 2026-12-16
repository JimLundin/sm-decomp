import argparse
import os
import subprocess
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from hashlib import sha256
from tomli_w import dumps

from sm_tools.ci.shell.replay_data import installed
from sm_tools.oracle.shell.record_case import capture

repo = Path.cwd()

os.umask(0o077)
parser = argparse.ArgumentParser(
    description="Measure the first soft landing for seven durations of the same input edit."
)
parser.add_argument("short_pair", type=Path, help="directory produced by shorten.py")
parser.add_argument(
    "--tools",
    type=Path,
    default=repo / "target/verify",
    help="built oracle and examples/landing_pair directory",
)
args = parser.parse_args()
source = args.short_pair.resolve()
tools = args.tools.resolve()
recipe = tomllib.loads((source / "recipe.toml").read_text())
lock = (source / "lsnes.toml").read_text()
rows = tomllib.loads(lock)["row"]
base, edited = rows
control = base["id"]


def pads(row):
    b = (source / "pads" / (row["id"] + ".pads")).read_bytes()
    assert sha256(b).hexdigest() == row["pads"]
    return b.splitlines(keepends=True)


stock, branch = pads(base), pads(edited)
assert all(
    int(a, 16) != int(b, 16) and (int(a, 16) ^ int(b, 16)) & ~0x300 == 0
    for a, b in zip(stock[:6], branch[:6])
)
root = repo / "target/variation-issue"
root.mkdir(parents=True, exist_ok=True)
out = Path(tempfile.mkdtemp(prefix="sweep-", dir=root))
rom = installed() / "sm.smc"
watch = ",".join(f"{pc:x}" for pc in recipe["event"]["watch"])
offset = tomllib.loads((source / "equivalence.toml").read_text())["first_original_cut"]


assert offset == 24 and len(stock) == 35 and len(branch) >= 7


def run(duration, label):
    row = f"hold-{duration}"
    d = out / label / row
    (d / "pads").mkdir(parents=True)
    (d / "seeds").symlink_to(source / "seeds", target_is_directory=True)
    (d / "cache").mkdir()
    (d / "cache" / control).symlink_to(
        source / "cache" / control, target_is_directory=True
    )
    data = b"".join(branch[:duration] + stock[duration:])
    (d / "pads" / (row + ".pads")).write_bytes(data)
    newrow = f'[[row]]\nid = "{row}"\nstart = "{base["start"]}"\nseed_record = "{base["seed_record"]}"\npads = "{sha256(data).hexdigest()}"\nframes = {base["frames"]}\n'
    (d / "lsnes.toml").write_text(
        lock.split("[[row]]")[0] + "[[row]]" + lock.split("[[row]]")[1] + newrow
    )
    capture(
        [
            str(tools / "oracle"),
            "corpus",
            str(rom),
            str(d / "lsnes.toml"),
            str(d),
            "--only",
            row,
            "--cache",
            str(d / "cache"),
            "--watch-pcs",
            watch,
        ],
        temp=d,
        row=row,
    )
    changed = {**recipe, "candidate_row": row}
    (d / "recipe.toml").write_text(dumps(changed))
    p = subprocess.run(
        [
            tools / "examples/landing_pair",
            d / "recipe.toml",
            d / "lsnes.toml",
            d / "cache",
        ],
        stdout=subprocess.PIPE,
        check=False,
    )
    r = tomllib.loads(p.stdout.decode())
    cand = r["candidate"]
    assert r["control"]["landing"]["cut"] == recipe["event"]["control_cut"]
    assert cand["watched"] == recipe["event"]["watch"]
    assert (p.returncode == 0) == r["criterion_satisfied"]
    landing = cand.get("landing")
    if landing is None:
        assert cand["failure"] == "upright_entry_absent"
        first = None
    else:
        assert landing["requested"] and landing["events"] == recipe["event"]["sequence"]
        first = landing["cut"] + offset
    return (
        duration,
        first,
        sha256(data).hexdigest(),
        sha256((d / "cache" / row / "lean.bin").read_bytes()).hexdigest(),
    )


def sweep(jobs, label):
    with ThreadPoolExecutor(jobs) as pool:
        return list(pool.map(lambda n: run(n, label), range(7)))


parallel = sweep(3, "parallel")
serial = sweep(1, "serial")
assert parallel == serial
for duration, first_landing, *_ in serial:
    print(duration, first_landing)
print("serial_equals_parallel=true")
print("Receipt directory:", out)
(out / "safe.toml").write_text(
    dumps(
        {
            "samples": list(range(7)),
            "first_landing_frame": [f if f is not None else -1 for _, f, *_ in serial],
            "horizon": 57,
            "equal_record_hashes": True,
        }
    )
)
