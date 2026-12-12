from typing import Final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.cleanroom.core.lexicon import lines

BRIEF: Final = "refusal-brief.md"
SCAN: Final = "scan: "


def redacted(line: str) -> tuple[str, str] | None:
    if not line.startswith(SCAN):
        return None
    place, _, rest = line.removeprefix(SCAN).partition(": ")
    kind, _, _ = rest.partition(": ")
    path, colon, number = place.rpartition(":")
    if not colon:
        return None
    return path, f"{SCAN}{path}:{number}: {kind or 'hit'}"


def finding(line: str) -> str:
    found = redacted(line)
    if found is not None:
        _, shown = found
        return f"- {shown}\n"
    if line.startswith(SCAN):
        return "- scan: a clean-room scan hit\n"
    return f"- {line}\n"


def brief(domain: str, *, export_commit: str, head: str, refused: str) -> str:
    said = FrozenList(line for line in lines(refused) if line.strip())
    paths = FrozenList(
        path
        for line in said
        if (found := redacted(line))
        for path, _ in (found,)
    )
    hits = FrozenOrderedDict(
        (path, paths.count(path)) for path in sorted(FrozenOrderedSet(paths))
    )
    by_file = "".join(f"- {path}: {count}\n" for path, count in hits.items())
    counted = (
        f"\nThe clean-room scan's hits, by file (remove what each line holds so `cleanroom test` reports none):\n\n{by_file}"
        if hits
        else ""
    )
    return (
        f"# Follow-up for {domain}\n\nThe import of the export at `{export_commit}` (head `{head}`) was refused. Fix each finding below in the model, then end the session; the import runs again.\n\n## Findings\n\n"
        + "".join(map(finding, said))
        + counted
        + f"\nRoot: send this file unedited with `cleanroom run {domain} <this file>`.\n"
    )
