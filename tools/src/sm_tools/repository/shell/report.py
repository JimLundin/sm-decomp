import os
import sys
from pathlib import Path
from subprocess import CalledProcessError
from tempfile import TemporaryDirectory
lazy from collections.abc import Sequence

from std.collections import FrozenOrderedSet
from std.decode import decoded_toml
from tomli_w import dumps

from sm_tools.core.engine_runner import build_groups
from sm_tools.repository.core.report import (
    MISSING,
    Catalog,
    CodeMap,
    MapError,
    Options,
    map_report,
    mapped_paths,
    options,
    relative_target,
    validate_mapping,
)
from sm_tools.shell import repository_data
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.decoding import decoded
from sm_tools.shell.engine_runner import (
    CargoBuildError,
    build_and_pin,
    report_build_failure,
)
from sm_tools.shell.process import output
from sm_tools.shell.replay_binary import replay_build, verify_package

USAGE = (
    "usage: report map INDEX [--mapping FILE] [--baseline FILE] [--repo ROOT] "
    "[--case ID ...] [--rule RULE] [--path FILE]"
)
HELP = (("-h",), ("--help",))


def resolve_root(root: str) -> Path:
    try:
        resolved = Path(root).resolve(strict=True)
    except (OSError, ValueError) as error:
        raise MapError(MISSING) from error
    if root.endswith(("/", "/.")) and not resolved.is_dir():
        raise MapError(MISSING)
    return resolved


def target_exists(root: Path, path: str) -> bool:
    try:
        target = (root / path).resolve(strict=True)
        return target.is_relative_to(root) and target.is_file()
    except OSError, ValueError:
        return False


def valid_paths(root: Path, mapping: CodeMap) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(
        path
        for path in mapped_paths(mapping)
        if relative_target(path) and target_exists(root, path)
    )


def read_mapping(path: str) -> CodeMap:
    if path.endswith(("/", "/.")):
        raise MapError(MISSING)
    try:
        text = Path(path).read_text(encoding="utf-8", newline="")
    except (OSError, ValueError) as error:
        raise MapError(MISSING) from error
    try:
        return decoded(decoded_toml(text, schema=CodeMap), path)
    except ValueError as error:
        message = "Syntax"
        raise MapError(message) from error


def read_catalog(index: str, baseline: str) -> Catalog:
    environment = dict(os.environ)
    with TemporaryDirectory(prefix="replay-catalog-") as directory:
        binary = environment.get("SM_REPLAY_BIN")
        if not binary:
            package = verify_package(ROOT, environment)
            (group,) = build_groups(replay_build(ROOT, package, environment))
            try:
                (artifact,) = build_and_pin(group, environment, Path(directory))
            except CargoBuildError as error:
                messages = [str(error)]
                report_build_failure(error, messages.append)
                raise MapError("\n".join(messages)) from error
            binary = str(artifact)
        return query_catalog(binary, index, baseline)


def query_catalog(binary: str, index: str, baseline: str) -> Catalog:
    command = (binary, "catalog", index, baseline)
    result = output(*command)
    if result.returncode:
        detail = result.stderr.decode(errors="replace").rstrip()
        raise MapError(
            detail.removeprefix("replay: ")
            or f"replay catalog exited {result.returncode}"
        )
    return repository_data.decoded("replay catalog", result.stdout, Catalog)


def source_file(index: str, named: str | None, default: str) -> str:
    return named if named is not None else str(Path(index).parent / default)


def render(query: Options) -> str:
    root = resolve_root(query.repo)
    baseline_path = source_file(query.index, query.baseline, "baseline.toml")
    catalog = read_catalog(query.index, baseline_path)
    mapping_path = source_file(query.index, query.mapping, "code-map.toml")
    mapping = read_mapping(mapping_path)
    validate_mapping(mapping, catalog.get("case"), valid_paths(root, mapping))
    report = map_report(catalog, mapping, query.selection)
    try:
        return dumps(report)
    except (TypeError, ValueError) as error:
        message = "report: Invalid TOML value"
        raise MapError(message) from error


def main(argv: Sequence[str] | None = None) -> int:
    arguments = tuple(argv) if argv is not None else tuple(sys.argv)[1:]
    if arguments in HELP:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    try:
        text = render(options(arguments))
    except (ValueError, OSError, KeyError, CalledProcessError) as error:
        _ = sys.stderr.write(f"map: {error}\n")
        return 1
    _ = sys.stdout.write(text)
    return 0
