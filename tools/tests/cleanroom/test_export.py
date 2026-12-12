from pathlib import Path
lazy from collections.abc import Mapping

import pytest
from std.collections import FrozenList

from sm_tools.cleanroom.core.export import (
    CLEAN,
    MECHANISMS,
    VECTOR_FILE,
    Export,
    Role,
    carried_files,
    cleanroom_md,
    entries,
    export_args,
    review_refusal,
    reviewed_crates,
)
from sm_tools.cleanroom.core.lanes import name_refusal
from sm_tools.cleanroom.core.toml_text import toml_text
from sm_tools.cleanroom.shell.export import area_of, init, leave_out
from sm_tools.cleanroom.shell.lane import CleanroomError, git, host_git

REPO = Path(__file__).resolve().parent.parent.parent.parent
SPEC = (
    'const SPEC: &str = include_str!("../../../../docs/behaviours/demo.md");\n'
)
RUN = 'fn vectors() -> String { vector_file::read("demo").unwrap() }\n'
MIN_SPECS = 20


def test_the_export_s_git_never_packs_on_its_own(tmp_path: Path) -> None:
    init(tmp_path)
    exported = git(tmp_path)
    assert exported("config", "--get", "gc.auto") == "0\n"
    assert exported("config", "--get", "maintenance.auto") == "false\n"
    assert (tmp_path / ".git/info").is_dir()
    assert (tmp_path / ".git/hooks").is_dir()


def review_copy(
    root: Path,
    files: Mapping[str, str],
    brief: str = "Review crates/clean/demo/tests/vectors.rs.",
) -> list[str]:
    tests = root / "crates/clean/demo/tests"
    tests.mkdir(parents=True)
    _ = (root / "crates/clean/demo/Cargo.toml").write_text("[package]\n")
    for name, text in files.items():
        (tests / name).parent.mkdir(parents=True, exist_ok=True)
        _ = (tests / name).write_text(text)
    leave_out(root, reviewed=reviewed_crates(brief))
    return sorted(path.name for path in tests.iterdir())


def test_the_review_copy_keeps_a_test_that_runs_the_vectors(
    tmp_path: Path,
) -> None:
    both = f"{SPEC}{RUN}"
    with pytest.raises(
        CleanroomError, match="every test target that runs vectors reads docs/"
    ):
        _ = review_copy(tmp_path / "combined", {"vectors.rs": both})
    split = {"spec.rs": SPEC, "vectors.rs": RUN}
    assert review_copy(tmp_path / "split", split) == ["vectors.rs"]
    checked = {"spec.rs": both, "vectors.rs": RUN}
    assert review_copy(tmp_path / "checked", checked) == ["vectors.rs"]
    harness = {"vectors.rs": f"{SPEC}mod support;\n", "support/mod.rs": RUN}
    with pytest.raises(CleanroomError):
        _ = review_copy(tmp_path / "module", harness)
    elsewhere = review_copy(
        tmp_path / "elsewhere",
        {"vectors.rs": both},
        "Review crates/clean/player/src/lib.rs.",
    )
    assert elsewhere == []


def test_a_source_that_reads_docs_cannot_be_left_out(tmp_path: Path) -> None:
    source = tmp_path / "crates/clean/demo/src"
    source.mkdir(parents=True)
    _ = (source / "lib.rs").write_text(SPEC)
    with pytest.raises(
        CleanroomError, match="reads docs/ and can't be left out"
    ):
        leave_out(
            tmp_path, reviewed=reviewed_crates("crates/clean/demo/src/lib.rs")
        )


def test_the_crates_under_review_are_the_clean_crates_the_brief_names() -> None:
    brief = "Read crates/clean/player/src/movement.rs and crates/clean/types/src/lib.rs,\nthen crates/clean/player/tests/x.rs; not crates/vector_file/src/lib.rs, crates/clean/README or crates/clean/../game/src."
    assert list(reviewed_crates(brief)) == ["player", "types"]
    named = reviewed_crates("Review the change.")
    assert not named
    assert review_refusal(Role.REVIEWER, reviewed=named) is not None
    assert review_refusal(Role.IMPLEMENTER, reviewed=named) is None
    assert (
        review_refusal(Role.REVIEWER, reviewed=reviewed_crates(brief)) is None
    )


def test_the_export_carries_specs_and_vector_files_but_no_note_beside_them() -> (
    None
):
    listing = "\0".join(
        FrozenList((
            "crates/clean/player/src/lib.rs",
            "crates/clean/.clippy.toml",
            "crates/vector_file/src/lib.rs",
            "docs/behaviours/samus-movement.md",
            "docs/behaviours/samus-movement.decode.md",
            "docs/behaviours/screens-explosion.gaps.md",
            "docs/behaviours/ceres-escape.survey.md",
            "docs/behaviours/play-time-ceres.sources.toml",
            "docs/behaviours/notes/old.md",
            "docs/behaviours/.md",
            "scenarios/vectors/samus-movement.toml",
            "scenarios/vectors/samus-movement.md",
            "scenarios/vectors/held/samus-movement.toml",
            "docs/cleanroom/DESIGN.md",
        ))
    )
    assert list(carried_files(listing)) == [
        "crates/clean/player/src/lib.rs",
        "crates/clean/.clippy.toml",
        "crates/vector_file/src/lib.rs",
        "docs/behaviours/samus-movement.md",
        "scenarios/vectors/samus-movement.toml",
        "docs/cleanroom/DESIGN.md",
    ]


def test_the_export_lists_the_clean_workspace_and_nothing_of_the_engine() -> (
    None
):
    for role in Role:
        for entry in entries(role):
            assert not entry.startswith("crates/") or entry in {
                CLEAN,
                VECTOR_FILE,
            }
            assert not entry.startswith(("docs/architecture", "tools"))
    assert not any(
        entry.startswith("docs/") for entry in entries(Role.REVIEWER)
    )


def test_the_export_of_the_trunk_holds_every_clean_crate_spec_and_vector_file() -> (
    None
):
    roots = entries(Role.IMPLEMENTER)
    trunk = host_git(REPO)
    files = carried_files(
        trunk("ls-tree", "-r", "-z", "--name-only", "HEAD", "--", *roots)
    )
    every = [
        path
        for path in trunk("ls-tree", "-r", "-z", "--name-only", "HEAD").split(
            "\0"
        )
        if path
    ]
    specs = [
        path
        for path in every
        if path.startswith("docs/behaviours/")
        and path.endswith(".md")
        and "." not in path.removeprefix("docs/behaviours/").removesuffix(".md")
        and "/" not in path.removeprefix("docs/behaviours/")
    ]
    wanted = [
        path
        for path in every
        if path.startswith(("crates/clean/", "crates/vector_file/"))
        or path in specs
        or (path.startswith("scenarios/vectors/") and path.endswith(".toml"))
        or path in roots
    ]
    assert list(files) == wanted
    assert len(specs) > MIN_SPECS
    notes = (".decode.md", ".gaps.md", ".survey.md", ".sources.toml")
    engine = tuple(
        f"crates/{name}/"
        for name in ("game", "verify", "data", "import", "oracle", "app")
    )
    assert not any(
        path.endswith(notes) or path.startswith(engine) for path in files
    )


def test_a_domain_exports_from_the_area_crate_its_model_entry_names() -> None:
    head = host_git(REPO)("rev-parse", "HEAD").strip()
    assert area_of(REPO, commit=head, domain="samus-movement") == "player"
    assert area_of(REPO, commit=head, domain="shared-random") == "shared_random"
    with pytest.raises(CleanroomError, match=r"no \[\[model\]\] entry"):
        _ = area_of(REPO, commit=head, domain="world-fog")


def test_the_implementer_s_export_carries_the_shared_mechanisms() -> None:
    assert MECHANISMS in entries(Role.IMPLEMENTER)
    assert MECHANISMS not in entries(Role.REVIEWER)
    template = cleanroom_md("screens-title", area="scenes")
    assert MECHANISMS in template
    assert "`crates/clean/scenes`" in template


def test_the_export_arguments_take_a_commit_and_a_review_in_any_order() -> None:
    assert export_args(["d", "b.md"]) == (
        Export(domain="d", commit="HEAD", role=Role.IMPLEMENTER),
        "b.md",
    )
    assert export_args(["--review", "--commit", "c", "d", "b.md"]) == (
        Export(domain="d", commit="c", role=Role.REVIEWER),
        "b.md",
    )
    assert export_args(["--commit", "c"]) is None
    assert export_args(["d"]) is None


def test_a_name_is_lowercase_letters_digits_and_inner_dashes() -> None:
    for plain in ("world-haze", "a", "a1-b2"):
        assert name_refusal(plain) is None
    for odd in ("", "-a", "a-", "A", "a_b", "a/b", "types"):
        assert name_refusal(odd) is not None


def test_the_exported_manifest_reads_as_cargo_writes_it() -> None:
    text = toml_text({
        "workspace": {
            "dependencies": {
                "serde": "=1.0.0",
                "toml": {"version": "=1", "features": ["a"]},
            },
            "lints": {
                "clippy": {
                    "pedantic": {"level": "deny", "priority": -1},
                    "panic": "deny",
                }
            },
            "members": ["crates/clean/a", "crates/clean/b"],
            "package": {"publish": False},
            "resolver": "3",
        },
        "file": [{"path": "a.rs", "head": 'say "hi"\n\x01'}],
    })
    assert text == (
        "[workspace]\n"
        'members = ["crates/clean/a", "crates/clean/b"]\n'
        'resolver = "3"\n\n'
        "[workspace.dependencies]\n"
        'serde = "=1.0.0"\n\n'
        "[workspace.dependencies.toml]\n"
        'version = "=1"\n'
        'features = ["a"]\n\n'
        "[workspace.lints.clippy]\n"
        'panic = "deny"\n\n'
        "[workspace.lints.clippy.pedantic]\n"
        'level = "deny"\n'
        "priority = -1\n\n[workspace.package]\npublish = false\n\n[[file]]\n"
        'path = "a.rs"\n'
        'head = "say \\"hi\\"\\n\\u0001"\n'
    )
