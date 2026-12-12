from base64 import b64encode
from itertools import starmap
from os import environ, urandom
from pathlib import Path
from shutil import copytree, rmtree
from typing import Final, final
lazy from collections.abc import Mapping, Sequence

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decode_toml
from std.record import record
from std.result import Err

from sm_tools.cleanroom.core.admission import (
    DENY,
    READ_BY_CLEAN_CRATES,
    Edge,
    add_wrappers,
    edges,
    missing_rows,
    parameter_entries,
    refused,
    unextended,
)
from sm_tools.cleanroom.core.export import PLAN
from sm_tools.cleanroom.core.lanes import Refusal
from sm_tools.cleanroom.shell.export import init
from sm_tools.cleanroom.shell.importing import (
    Import,
    checked_branch,
    clippy,
    commits,
    follow_manifests,
    mirror_of,
    rules,
    run_at,
)
from sm_tools.cleanroom.shell.lane import (
    CleanroomError,
    Lane,
    git,
    git_breaches,
    host_git,
)
from sm_tools.cleanroom.shell.session import manifests
from sm_tools.repository.core.cargo_deny import deny_rows

REPO: Final = Path(__file__).resolve().parent.parent.parent.parent
MODEL: Final = "crates/clean/world_haze"
CRATES: Final = FrozenList(("player", "types", "world_haze"))
TRAILER: Final = "model: a change\n\nRole: implementer"
DENY_RULES: Final = (
    '[bans]\ndeny = [\n  { crate = "types", wrappers = ["game", "world_quake"] },\n'
    '  { crate = "world_quake", wrappers = ["game", "verify"] },\n'
    '  { crate = "vector_file", wrappers = ["world_quake"] },\n]\n'
)
NOISE_BYTES: Final = 3 << 20


def test_a_patch_may_touch_only_the_sources_and_manifests_of_the_clean_crates() -> (
    None
):
    for path in (
        "crates/clean/types/src/lib.rs",
        "crates/clean/types/Cargo.toml",
        "crates/clean/world_haze/Cargo.toml",
        "crates/clean/world_haze/src/lib.rs",
        "crates/clean/world_haze/src/motion/step.rs",
        "crates/clean/world_haze/tests/vectors.rs",
        "crates/clean/player/src/movement.rs",
        "crates/clean/player/Cargo.toml",
    ):
        assert refused(path, CRATES) is None, path
    for outside in (
        "crates/clean/world_hazel/src/lib.rs",
        "crates/clean/world_hazel/Cargo.toml",
        "crates/clean/.clippy.toml",
        "crates/clean/Cargo.toml",
        "crates/clean/.hidden/src/lib.rs",
        "crates/cleaner/types/src/lib.rs",
        "crates/game/src/lib.rs",
        "crates/vector_file/src/lib.rs",
        "docs/behaviours/world-haze.md",
        "Cargo.toml",
        ".cargo/config.toml",
        "crates/clean/world_haze/.cargo/config.toml",
        "crates/clean/world_haze/.gitattributes",
        "crates/clean/world_haze/src/.gitattributes",
        "crates/clean/world_haze/build.rs",
        "crates/clean/world_haze/src/build.rs",
        "crates/clean/world_haze/src/.hidden.rs",
        "crates/clean/world_haze/src/lib.txt",
        "crates/clean/world_haze/benches/b.rs",
        "crates/clean/world_haze/Cargo.lock",
    ):
        assert refused(outside, CRATES) is not None, outside


def write(directory: Path, path: str, text: str) -> None:
    target = directory / path
    target.parent.mkdir(parents=True, exist_ok=True)
    _ = target.write_text(text, encoding="utf-8")


@final
class Round:
    def __init__(self, base: Path) -> None:
        self.base: Path = base
        self.lane: Lane = Lane(base / "world-haze", base / "world-haze.lane")
        self.repo: Path = base / "repo"
        for directory in (self.lane.export, self.lane.dir, self.repo):
            directory.mkdir(parents=True)
        for repository in (self.lane.dir, self.repo):
            _ = git(repository)("init", "-q", "--template=", "-b", "main")
        init(self.lane.export)
        self.lane.record_git()
        for krate in ("types", "world_haze"):
            manifest = f'[package]\nname = "{krate}"\n'
            write(
                self.lane.export, f"crates/clean/{krate}/Cargo.toml", manifest
            )
            write(
                self.lane.export,
                f"crates/clean/{krate}/src/lib.rs",
                "//! A crate.\n",
            )
            write(self.repo, f"crates/clean/{krate}/Cargo.toml", manifest)
        self.commit("Clean-room export: world-haze")
        write(
            self.lane.dir, "export-root", self.export_git("rev-parse", "HEAD")
        )
        write(self.repo, "README.md", "lane\n")
        write(self.repo, PLAN, '[[model]]\nname = "world-haze"\n')
        _ = self.repo_git("add", "-A")
        _ = self.repo_git("commit", "-q", "-m", "lane")

    def export_git(self, *args: str) -> str:
        return git(self.lane.export)(*args)

    def repo_git(self, *args: str) -> str:
        return git(self.repo)(*args)

    def commit(self, message: str) -> None:
        _ = self.export_git("add", "-A")
        _ = self.export_git("commit", "-q", "-m", message)

    def head(self) -> str:
        return self.repo_git("rev-parse", "HEAD")

    def found(
        self, repo: Path | None = None, root: str | None = None
    ) -> Import:
        start = self.export_git("rev-list", "--max-parents=0", "HEAD").strip()
        mirror = mirror_of(self.lane, self.base / "mirror.git", 1024)
        return Import(
            repo or self.repo,
            "world-haze",
            CRATES,
            mirror,
            root if root is not None else start,
        )

    def refusal(self) -> str:
        before = self.head()
        with pytest.raises(CleanroomError) as refused_import:
            _ = run_at(self.repo, self.lane, "world-haze")
        assert self.head() == before
        assert not self.repo_git("status", "--porcelain")
        return str(refused_import.value)


def model_change(found: Round) -> None:
    write(found.lane.export, f"{MODEL}/src/lib.rs", "//! Changed.\n")


def test_the_import_refuses_a_commit_outside_the_model(tmp_path: Path) -> None:
    found = Round(tmp_path)
    write(found.lane.export, "docs/behaviours/world-haze.md", "changed\n")
    found.commit(TRAILER)
    assert "docs/behaviours/world-haze.md is outside" in found.refusal()


def test_the_import_refuses_a_new_crate(tmp_path: Path) -> None:
    found = Round(tmp_path)
    write(
        found.lane.export, "crates/clean/world_fog/src/lib.rs", "//! A crate.\n"
    )
    found.commit(TRAILER)
    assert (
        "crates/clean/world_fog/src/lib.rs is in no existing clean crate"
        in found.refusal()
    )


def test_the_import_refuses_a_domain_with_no_model_entry(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    model_change(found)
    found.commit(TRAILER)
    write(found.repo, PLAN, '[[model]]\nname = "world-quake"\n')
    _ = found.repo_git("commit", "-q", "-am", "plan")
    with pytest.raises(CleanroomError, match=r"no \[\[model\]\] entry"):
        _ = run_at(found.repo, found.lane, "world-haze")


def test_the_import_takes_commits_to_a_neighbouring_clean_crate(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    write(found.lane.export, "crates/clean/types/src/lib.rs", "//! Extended.\n")
    model_change(found)
    found.commit(TRAILER)
    assert commits(found.found()) == ("", 1)


def test_the_import_refuses_a_symlink(tmp_path: Path) -> None:
    found = Round(tmp_path)
    (found.lane.export / MODEL / "src/link.rs").symlink_to("/etc/passwd")
    found.commit(TRAILER)
    assert "src/link.rs is a symlink or submodule" in found.refusal()


def test_the_import_refuses_a_submodule(tmp_path: Path) -> None:
    found = Round(tmp_path)
    head = found.export_git("rev-parse", "HEAD").strip()
    entry = f"160000,{head},{MODEL}/src/sub"
    _ = found.export_git("update-index", "--add", "--cacheinfo", entry)
    _ = found.export_git("commit", "-q", "-m", TRAILER)
    assert "src/sub is a symlink or submodule" in found.refusal()


def test_the_import_refuses_a_commit_without_the_role_trailer(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    model_change(found)
    found.commit("model: a change")
    assert "no 'Role: implementer' trailer" in found.refusal()


def test_the_import_refuses_an_attributes_file(tmp_path: Path) -> None:
    found = Round(tmp_path)
    write(found.lane.export, f"{MODEL}/.gitattributes", "*.rs -diff\n")
    found.commit(TRAILER)
    assert "/.gitattributes is an attributes file" in found.refusal()


def test_the_import_refuses_a_build_script_an_attributes_file_hides(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    write(
        found.lane.export, f"{MODEL}/.gitattributes", "build.rs export-ignore\n"
    )
    write(found.lane.export, f"{MODEL}/build.rs", "fn main() {}\n")
    found.commit(TRAILER)
    assert "/build.rs is a build script" in found.refusal()


def test_the_import_refuses_a_hidden_file(tmp_path: Path) -> None:
    found = Round(tmp_path)
    write(found.lane.export, f"{MODEL}/src/.hidden.rs", "fn f() {}\n")
    found.commit(TRAILER)
    assert "src/.hidden.rs is hidden" in found.refusal()


def test_the_import_refuses_a_history_that_does_not_start_at_the_export(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    _ = found.export_git("checkout", "-q", "--orphan", "forged")
    found.commit(TRAILER)
    _ = found.export_git("branch", "-q", "-M", "main")
    assert "doesn't start at its export commit" in found.refusal()


def test_the_import_refuses_an_export_whose_git_holds_more_than_a_session_leaves(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    model_change(found)
    found.commit(TRAILER)
    exported = found.lane.export / ".git"
    assert git_breaches(found.lane) == FrozenList()
    refuses_files_a_session_never_writes(found, exported)
    refuses_a_changed_configuration(found, exported)
    refuses_a_copied_folder(found, exported)
    (exported / "refs/link").symlink_to("/etc")
    assert "is not a file or folder" in found.refusal()
    (exported / "refs/link").unlink()
    refuses_a_nested_git(found)


def refuses_files_a_session_never_writes(found: Round, exported: Path) -> None:
    for made, said in (
        ("hooks/post-checkout", "is not the empty exported folder"),
        ("info/attributes", "is not the empty exported folder"),
        ("hooks/sub/post-checkout", "is not the empty exported folder"),
        ("config.worktree", "is not git's"),
        ("commondir", "is not git's"),
        ("packed-refs", "is not git's"),
        ("objects/info/alternates", "points git elsewhere"),
    ):
        write(exported, made, "x\n")
        assert said in found.refusal(), made
        (exported / made).unlink()
    (exported / "hooks/sub").rmdir()


def refuses_a_changed_configuration(found: Round, exported: Path) -> None:
    config = (exported / "config").read_bytes()
    write(exported, "config", "[core]\n\tfsmonitor = /bin/true\n")
    assert "is not the exported configuration" in found.refusal()
    _ = (exported / "config").write_bytes(config)


def refuses_a_copied_folder(found: Round, exported: Path) -> None:
    moved = found.base / "moved-git"
    _ = exported.rename(moved)
    _ = copytree(moved, exported)
    assert "is not the folder `cleanroom export` made" in found.refusal()
    rmtree(exported)
    _ = moved.rename(exported)


def refuses_a_nested_git(found: Round) -> None:
    for made, folder in (("target/x/.git", True), ("src/.git", False)):
        path = found.lane.export / MODEL / made
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.mkdir() if folder else path.write_text("gitdir: /etc\n")
        assert f"{path} is a .git other than" in found.refusal(), made
        _ = path.rmdir() if folder else path.unlink()
    (found.lane.export / MODEL / "src/.git").symlink_to("/etc")
    assert "is a .git other than" in found.refusal()


def test_the_mirror_refuses_objects_over_its_cap(tmp_path: Path) -> None:
    found = Round(tmp_path)
    noise = b64encode(urandom(NOISE_BYTES)).decode()
    write(found.lane.export, f"{MODEL}/src/big.rs", noise)
    found.commit(TRAILER)
    with pytest.raises(CleanroomError, match="over CLEANROOM_MIRROR_MAX_MB=1"):
        _ = mirror_of(found.lane, tmp_path / "small.git", 1)
    assert mirror_of(found.lane, tmp_path / "large.git", 1024).path.is_dir()


def test_the_code_rules_read_what_an_attributes_file_would_leave_out(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    write(
        found.lane.export,
        f"{MODEL}/.gitattributes",
        "hidden.rs export-ignore\n",
    )
    write(
        found.lane.export, f"{MODEL}/src/hidden.rs", 'include!("other.rs");\n'
    )
    found.commit(TRAILER)
    with pytest.raises(CleanroomError, match=r"src/hidden\.rs: include-path"):
        _ = rules(found.found(REPO, ""), tmp_path / "head", "")


def test_the_code_rules_run_again_on_the_applied_branch(tmp_path: Path) -> None:
    found = Round(tmp_path)
    for path in ("Cargo.toml", "tools/cleanroom/allowed_deps.txt"):
        write(found.repo, path, (REPO / path).read_text(encoding="utf-8"))
    _ = found.repo_git("add", "-A")
    _ = found.repo_git("commit", "-q", "-m", "trusted")
    before = found.head().strip()
    write(found.repo, f"{MODEL}/src/extra.rs", 'include!("other.rs");\n')
    _ = found.repo_git("add", "-A")
    _ = found.repo_git("commit", "-q", "-m", "applied")
    with pytest.raises(CleanroomError, match=r"src/extra\.rs: include-path"):
        checked_branch(found.found(root=""), before, "")
    assert found.head().strip() == before


def test_the_parameter_entries_are_the_headings_whose_switch_is_a_parameter() -> (
    None
):
    spec = "### Drifts (rule)\n- switch: none\n\n### Thickens\n- switch: **Parameter** depth\n\n### Fades\n- switch: parameter\n- switch: parameter\n### Lone\n"
    assert FrozenList(parameter_entries(spec)) == ("Thickens", "Fades")


def trunk(path: str) -> str:
    return (REPO / path).read_text(encoding="utf-8")


def wanted(*pairs: tuple[str, str]) -> FrozenOrderedSet[Edge]:
    return FrozenOrderedSet(sorted(starmap(Edge, pairs)))


def test_a_new_dependency_extends_its_target_s_deny_row_and_nothing_else() -> (
    None
):
    before = trunk(DENY)
    found = wanted(("camera", "render"), ("camera", "types"))
    missing = missing_rows(deny_rows(before), found)
    assert missing == FrozenList((Edge("camera", "render"),))
    assert not isinstance(missing, Refusal)
    after = add_wrappers(before, missing)
    assert isinstance(after, str)
    assert missing_rows(deny_rows(after), found) == FrozenList()
    old, new = before.splitlines(), after.splitlines()
    assert len(old) == len(new)
    numbered = FrozenOrderedDict(enumerate(new))
    changed = FrozenList(
        (was, numbered.get(at, ""))
        for at, was in enumerate(old)
        if was != numbered.get(at)
    )
    assert len(changed) == 1
    for was, now in changed:
        assert 'crate = "render"' in was
        assert '"scenes", "camera"]' in now
    assert add_wrappers(after, FrozenList()) == after
    unknown = missing_rows(deny_rows(before), wanted(("camera", "world_fog")))
    assert isinstance(unknown, Refusal)
    assert unextended(found) is not None
    assert unextended(FrozenList()) is None


@final
@record
class ReasonRow:
    crate: str
    reason: str = ""


@final
@record
class ReasonBans:
    deny: Sequence[ReasonRow]


@final
@record
class ReasonFile:
    bans: ReasonBans


def reason(text: str, target: str) -> str:
    decoded = decode_toml(text, schema=ReasonFile)
    if isinstance(decoded, Err):
        pytest.fail(decoded.error.message)
    rows = decoded.value.bans.deny
    return next((row.reason for row in rows if row.crate == target), "")


def test_an_area_crate_s_extended_row_says_a_clean_crate_reads_it() -> None:
    before = trunk(DENY)
    found = wanted(("hud", "camera"), ("shared_random", "types"))
    missing = missing_rows(deny_rows(before), found)
    assert not isinstance(missing, Refusal)
    after = add_wrappers(before, missing)
    assert isinstance(after, str)
    was = reason(before, "camera")
    said = (
        was if READ_BY_CLEAN_CRATES in was else f"{READ_BY_CLEAN_CRATES}; {was}"
    )
    assert reason(after, "camera") == said
    assert reason(after, "types") == reason(before, "types")
    assert missing_rows(deny_rows(after), found) == FrozenList()
    bare = add_wrappers(DENY_RULES, wanted(("hud", "world_quake")))
    assert isinstance(bare, str)
    assert reason(bare, "world_quake") == READ_BY_CLEAN_CRATES


def manifest(krate: str) -> str:
    return (
        f'[package]\nname = "{krate}"\nversion.workspace = true\n'
        "edition.workspace = true\nlicense.workspace = true\n"
        'publish.workspace = true\ndescription = "A crate"\n\n[lib]\n'
        "doctest = false\n\n[lints]\nworkspace = true\n"
    )


def test_the_import_commits_the_deny_rows_and_lock_a_round_s_dependencies_need(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    trust_a_workspace(found)
    imported = found.found()
    _ = follow_manifests(imported)
    trusted = found.head()
    assert (
        found.repo_git("show", "--name-only", "--format=", "HEAD")
        == "Cargo.lock\n"
    )
    apply_new_dependencies(found)
    out = follow_manifests(imported)
    assert not found.repo_git("status", "--porcelain")
    assert (
        found.repo_git("show", "--name-only", "--format=", "HEAD")
        == "Cargo.lock\ndeny.toml\n"
    )
    assert found.head() != trusted
    found_edges = edges(manifests(found.repo))
    assert found_edges == wanted(
        ("world_haze", "types"), ("world_haze", "vector_file")
    )
    assert missing_rows(deny_rows(trunk_of(found.repo)), found_edges) == (
        FrozenList()
    )
    assert 'add `types` to the "world_haze" row of crates/README.md' in out
    assert '"types"' in (found.repo / "Cargo.lock").read_text(encoding="utf-8")
    head = found.head()
    assert not follow_manifests(imported)
    assert found.head() == head


def trust_a_workspace(found: Round) -> None:
    write(
        found.repo,
        "Cargo.toml",
        '[workspace]\nmembers = ["crates/clean/*"]\nresolver = "3"\n\n[workspace.package]\nversion = "0.0.0"\nedition = "2024"\nlicense = "MIT"\npublish = false\n\n[workspace.lints.rust]\nunsafe_code = "forbid"\n',
    )
    write(found.repo, DENY, DENY_RULES)
    for krate in ("types", "world_haze", "../vector_file"):
        name = krate.removeprefix("../")
        write(found.repo, f"crates/clean/{krate}/Cargo.toml", manifest(name))
        write(found.repo, f"crates/clean/{krate}/src/lib.rs", "//! A crate.\n")
    _ = found.repo_git("add", "-A")
    _ = found.repo_git("commit", "-q", "-m", "trusted")


def apply_new_dependencies(found: Round) -> None:
    depends = manifest("world_haze").replace(
        "[lib]",
        '[dependencies]\ntypes = { path = "../types" }\n\n[dev-dependencies]\nvector_file = { path = "../../vector_file" }\n\n[lib]',
    )
    write(found.repo, f"{MODEL}/Cargo.toml", depends)
    _ = found.repo_git("commit", "-q", "-am", "applied")


def trunk_of(repo: Path) -> str:
    return (repo / DENY).read_text(encoding="utf-8")


def applied(found: Round, files: Mapping[str, str]) -> tuple[Import, str]:
    for path in (
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "tools/cleanroom/allowed_deps.txt",
        "crates/clean/.clippy.toml",
    ):
        write(found.repo, path, trunk(path))
    _ = found.repo_git("add", "-A")
    _ = found.repo_git("commit", "-q", "-m", "trusted")
    before = found.head().strip()
    for krate in ("types", "world_haze"):
        write(found.repo, f"crates/clean/{krate}/Cargo.toml", manifest(krate))
        write(found.repo, f"crates/clean/{krate}/src/lib.rs", "//! A crate.\n")
    for written, text in files.items():
        write(found.repo, written, text)
    _ = found.repo_git("add", "-A")
    _ = found.repo_git("commit", "-q", "-m", "applied")
    return found.found(root=""), before


def scratch_of(found: Round) -> Path:
    scratch = found.base / "scratch"
    scratch.mkdir(parents=True, exist_ok=True)
    return scratch


@pytest.mark.slow
def test_the_import_lints_a_model_in_the_box(tmp_path: Path) -> None:
    found = Round(tmp_path)
    imported, before = applied(found, FrozenOrderedDict())
    clean, failed = clippy(imported, scratch_of(found), before, 1, "")
    assert not failed, clean
    assert "IMPORT OK 1 commits" in clean
    write(found.repo, f"{MODEL}/src/lib.rs", "//! A crate.\npub fn f() {}\n")
    _ = found.repo_git("commit", "-q", "-am", "not const")
    lint, failed = clippy(imported, scratch_of(found), before, 1, "")
    assert failed, lint
    assert "this could be a `const fn`" in lint


def test_an_import_the_box_cannot_lint_says_what_it_did_and_why_it_stopped(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    before = found.head().strip()
    model_change(found)
    write(found.repo, f"{MODEL}/src/lib.rs", "//! A crate.\n")
    _ = found.repo_git("add", "-A")
    _ = found.repo_git("commit", "-q", "-m", "applied")
    out = "import: the code rules pass\n"
    with pytest.raises(CleanroomError) as stopped:
        _ = clippy(found.found(), scratch_of(found), before, 1, out)
    assert str(stopped.value).startswith(out)
    assert "the box couldn't lint the export's crates" in str(stopped.value)
    assert found.head().strip() == before


def spec_test(domain: str) -> str:
    return (
        "//! The spec.\n\n#[test]\nfn the_spec_names_the_domain() {\n    assert!("
        f'include_str!("../../../../docs/behaviours/{domain}.md").contains("World"));'
        "\n}\n"
    )


@pytest.mark.slow
def test_the_box_lints_crates_whose_tests_include_their_specs(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    imported, before = applied(
        found,
        FrozenOrderedDict({
            "docs/behaviours/world-haze.md": "# World haze\n",
            f"{MODEL}/tests/spec.rs": spec_test("world-haze"),
            "docs/behaviours/world-mist.md": "# World mist\n",
            "crates/clean/world_mist/Cargo.toml": manifest("world_mist"),
            "crates/clean/world_mist/src/lib.rs": "//! A crate.\n",
            "crates/clean/world_mist/tests/spec.rs": spec_test("world-mist"),
        }),
    )
    lint, failed = clippy(imported, scratch_of(found), before, 1, "")
    assert not failed, lint
    assert "IMPORT OK 1 commits" in lint


@pytest.mark.slow
@pytest.mark.parametrize(
    ("call", "path"),
    FrozenList((
        (
            'std::fs::read("/etc/passwd").map_or(0, |b| b.len())',
            "std::fs::read",
        ),
        (
            'usize::from(std::os::unix::fs::chown("/tmp/x", Some(0), None).is_ok())',
            "std::os::unix::fs::chown",
        ),
    )),
)
def test_the_boxed_clippy_refuses_a_model_that_reaches_outside_its_process(
    tmp_path: Path, call: str, path: str
) -> None:
    found = Round(tmp_path)
    lib = f"//! A crate.\n\n/// Reaches outside.\n#[must_use]\npub fn reach() -> usize {{\n    {call}\n}}\n"
    imported, before = applied(
        found, FrozenOrderedDict({f"{MODEL}/src/lib.rs": lib})
    )
    with pytest.raises(CleanroomError) as refused_lint:
        _ = clippy(imported, scratch_of(found), before, 1, "")
    assert "the capability rule refused" in str(refused_lint.value)
    assert f"disallowed method `{path}`" in str(refused_lint.value)
    assert found.head().strip() == before


@pytest.mark.slow
def test_a_build_script_the_rules_miss_runs_in_the_box_and_writes_nothing_on_the_host(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    escaped = tmp_path / "escaped"
    script = (
        "//! Writes outside the build.\nfn main() {\n    let _ = std::fs::write("
        f'"{escaped}", "escaped");\n    if let Some(out) = std::env::var_os("OUT_DIR") '
        '{\n        let _ = std::fs::write(std::path::Path::new(&out).join("ran"), '
        '"ran");\n    }\n}\n'
    )
    imported, before = applied(
        found,
        FrozenOrderedDict({
            f"{MODEL}/build.rs": script,
            "crates/clean/.clippy.toml": "",
        }),
    )
    out, failed = clippy(imported, scratch_of(found), before, 1, "")
    assert not failed, out
    assert any(
        path.name == "ran"
        for path in (found.base / "scratch/target").rglob("*")
    )
    assert not escaped.exists()


def test_host_git_reads_no_attributes_from_outside_the_repository(
    tmp_path: Path,
) -> None:
    found = Round(tmp_path)
    write(tmp_path, "xdg/git/attributes", "* export-ignore\n")
    environment = FrozenOrderedDict({
        **environ,
        "XDG_CONFIG_HOME": str(tmp_path / "xdg"),
    })
    host = host_git(found.repo, environment=environment)
    seen = host("check-attr", "export-ignore", "--", "README.md")
    assert seen == "README.md: export-ignore: unspecified\n"
    assert git(found.repo).environment.get("GIT_ATTR_NOSYSTEM") == "1"
    assert host.environment.get("XDG_CONFIG_HOME") == str(tmp_path / "xdg")
