import sys
lazy from collections.abc import Sequence

import msgspec
from ordered import FrozenList, FrozenOrderedSet

from sm_tools.cleanroom.core import mirror
from sm_tools.cleanroom.shell.cleanroom import (
    LEXICON,
    load_routines,
    visible_models,
)


class ImportScan(msgspec.Struct, frozen=True, forbid_unknown_fields=True):
    spec_path: str
    spec: str
    decode: str
    before: Sequence[tuple[str, str]]
    after: Sequence[tuple[str, str]]


def entry_points(
    scan: ImportScan,
    models: Sequence[tuple[str, str]],
    vocabulary: mirror.Vocabulary,
) -> FrozenList[tuple[str, str]]:
    findings, _, _ = mirror.check(
        scan.spec_path,
        scan.spec,
        scan.decode,
        FrozenList(visible_models(models)),
        vocabulary,
    )
    return FrozenList(
        (finding.path, finding.detail)
        for finding in findings
        if finding.kind == "entry-point"
    )


def main() -> int:
    try:
        scan = msgspec.json.decode(sys.stdin.buffer.read(), type=ImportScan)
        vocabulary = load_routines(LEXICON)
        before = FrozenOrderedSet(entry_points(scan, scan.before, vocabulary))
        new = [
            finding
            for finding in entry_points(scan, scan.after, vocabulary)
            if finding not in before
        ]
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 2
    _ = sys.stdout.buffer.write(msgspec.json.encode(new))
    return 0


if __name__ == "__main__":
    sys.exit(main())
