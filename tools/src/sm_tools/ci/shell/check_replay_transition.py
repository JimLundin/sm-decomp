import argparse
import sys
from pathlib import Path

from sm_tools.ci.core.check_replay_transition import (
    DESCRIPTION,
    Outcome,
    checked,
    failed,
)
from sm_tools.shell.manifests import baseline

ROOT = Path(__file__).resolve().parents[5]


class Arguments(argparse.Namespace):
    root: Path = ROOT


def outcome(root: Path) -> Outcome:
    directory = root / "scenarios/replay"
    try:
        prior = (directory / "prior-claims.toml").read_bytes().decode()
        transition = (directory / "transition.toml").read_bytes().decode()
        cases = baseline(root, Path("scenarios/replay/baseline.toml"))
    except (OSError, ValueError, KeyError, TypeError) as error:
        return failed(error)
    return checked(prior, transition, cases)


def check(root: Path) -> int:
    result = outcome(root)
    print(
        result.line,
        file=sys.stderr if result.status else sys.stdout,
        flush=True,
    )
    return result.status


def main() -> int:
    parser = argparse.ArgumentParser(description=DESCRIPTION)
    _ = parser.add_argument("--root", type=Path, default=ROOT)
    return check(parser.parse_args(namespace=Arguments()).root)
