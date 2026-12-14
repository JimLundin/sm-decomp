import contextlib
import hashlib
import io
import lzma
import os
import re
import tarfile
from concurrent.futures import Future, ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path
lazy from collections.abc import Mapping, Sequence

import pytest
from sm_tools.ci.core.replay_data import (
    CACHE_FORMAT,
    INSTALLED,
    ROM_CIPHER,
    ROW_INDEX,
    Pins,
    encrypting,
)
from sm_tools.ci.shell import replay_data
from sm_tools.ci.shell.replay_data import cipher_env, fetch, pack, sha256
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.process import streamed
from std.result import Err, Ok

ROM = b"a test ROM, not the game"
PINS = Pins(rom=hashlib.sha256(ROM).hexdigest(), asset="")
LEAN = ROOT / "crates/oracle_record/src/lean.rs"


@dataclass(frozen=True, slots=True)
class Layout:
    root: Path
    rom: Path
    destination: Path

    def packed(
        self, record: str = "a record", head: str = CACHE_FORMAT
    ) -> Path:
        source = self.root / record.replace(" ", "-")
        for part, text in (("cache", record), ("native", "a fixture")):
            (source / part / "nested").mkdir(parents=True)
            _ = (source / part / "nested" / "file.txt").write_text(text)
        _ = (source / "cache/nested" / ROW_INDEX).write_text(f"{head}\n")
        out = source / "out"
        pack(source, self.rom, out, PINS)
        [asset] = out.iterdir()
        return asset

    def encrypted(self, members: Sequence[tarfile.TarInfo]) -> Path:
        plain = self.root / "plain.tar.xz"
        with (
            lzma.open(plain, "wb") as xz,
            tarfile.open(fileobj=xz, mode="w") as archive,
        ):
            for member in members:
                data = b"x" * member.size if member.isfile() else b""
                archive.addfile(member, io.BytesIO(data) if data else None)
        asset = self.root / "asset.enc"
        _ = streamed(
            *encrypting(str(plain), str(asset)),
            env=cipher_env(self.rom, PINS.rom),
            check=True,
        )
        return asset

    def fetch(self, asset: Path, sealed: Path | None = None) -> None:
        pins = Pins(PINS.rom, sha256(asset))
        fetch(self.rom, self.destination, asset, sealed, pins)

    def installs(self) -> list[Path]:
        return [
            path
            for path in self.destination.parent.iterdir()
            if path.is_dir() and not path.is_symlink()
        ]


def layout(tmp_path: Path) -> Layout:
    rom = tmp_path / "sm.smc"
    _ = rom.write_bytes(ROM)
    return Layout(tmp_path, rom, tmp_path / "installed" / "replay-data")


def forbid_tools(monkeypatch: pytest.MonkeyPatch) -> list[Sequence[str]]:
    ran: list[Sequence[str]] = []

    def record(*command: str, **_: Mapping[str, str] | bool) -> int:
        ran.append(command)
        return 0

    monkeypatch.setattr(replay_data, "streamed", record)
    return ran


def member(name: str, source: Path) -> tarfile.TarInfo:
    with tarfile.open(fileobj=io.BytesIO(), mode="w") as archive:
        return archive.gettarinfo(str(source)).replace(name=name)


def test_good_asset_installs_its_trees(tmp_path: Path) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    installed = files.destination
    assert (installed / "cache/nested/file.txt").read_text() == "a record"
    assert (installed / "native/nested/file.txt").read_text() == "a fixture"
    assert installed.is_symlink()
    assert files.installs() == [installed.resolve()]


@pytest.mark.parametrize(
    "change", ["rom", "record", "native", "manifest", "rewritten-manifest"]
)
def test_verified_inputs_reject_a_changed_install(
    tmp_path: Path, change: str
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    installed = files.destination
    manifest = installed / replay_data.FILE_DIGESTS
    pins = Pins(PINS.rom, sha256(asset), files=sha256(manifest))
    assert replay_data.verified_inputs(installed, pins) is None

    match change:
        case "rom":
            _ = files.rom.write_bytes(b"a changed ROM")
        case "record":
            _ = (installed / "cache/nested/file.txt").write_text("changed")
        case "native":
            (installed / "native/nested/file.txt").unlink()
        case "manifest":
            manifest.unlink()
        case "rewritten-manifest":
            _ = (installed / "cache/nested/file.txt").write_text("changed")
            _ = manifest.write_text(replay_data.file_digests(installed))
    assert replay_data.verified_inputs(installed, pins)


def test_pack_reports_the_canonical_manifest_pin(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    reported = dict(
        line.split(maxsplit=1) for line in capsys.readouterr().out.splitlines()
    )
    pins = Pins(PINS.rom, sha256(asset), files=reported["files"])
    fetch(files.rom, files.destination, asset, None, pins)
    assert replay_data.verified_inputs(files.destination, pins) is None


def test_sealed_rom_is_decrypted_with_its_key_before_the_install(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    sealed = tmp_path / "payload.enc"
    monkeypatch.setenv("SM_ROM_KEY", "a test key")
    seal = (*ROM_CIPHER, "-salt", "-in", str(files.rom))
    _ = streamed(
        *seal, "-out", str(sealed), env={"SM_ROM_KEY": "a test key"}, check=True
    )
    files.rom.unlink()
    files.fetch(asset, sealed)
    assert files.rom.read_bytes() == ROM
    installed = files.destination
    assert (installed / "cache/nested/file.txt").read_text() == "a record"


def test_wrong_rom_is_refused_before_any_key_use(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    _ = files.rom.write_bytes(b"another ROM")
    ran = forbid_tools(monkeypatch)
    with pytest.raises(SystemExit, match="not the expected ROM"):
        files.fetch(asset)
    assert not ran
    assert not files.destination.exists()


def test_wrong_asset_is_refused_before_decrypting(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    ran = forbid_tools(monkeypatch)
    with pytest.raises(SystemExit, match="differs from the pin"):
        fetch(files.rom, files.destination, asset, None, PINS)
    assert not ran
    assert not files.destination.exists()


def test_unsafe_members_are_refused(tmp_path: Path) -> None:
    files = layout(tmp_path)
    plain = tmp_path / "plain"
    _ = plain.write_bytes(b"x")
    link = tmp_path / "link"
    link.symlink_to(plain.name)
    unsafe = (
        member("cache/../../escaped", plain),
        member("/escaped", plain),
        member("cache/link", link),
        member("native/device", Path(os.devnull)),
    )
    for refused in unsafe:
        asset = files.encrypted((
            member("cache", tmp_path),
            member("cache/file", plain),
            refused,
        ))
        with pytest.raises(SystemExit, match="not a plain relative file"):
            files.fetch(asset)
        assert not files.destination.exists()
        assert files.installs() == []


def test_failed_extract_leaves_no_destination(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    extract = tarfile.TarFile.extractall

    def fail_after_writing(
        archive: tarfile.TarFile, path: Path, **_options: object
    ) -> None:
        extract(archive, path, filter="data")
        message = "disk full"
        raise OSError(message)

    monkeypatch.setattr(tarfile.TarFile, "extractall", fail_after_writing)
    with pytest.raises(OSError, match="disk full"):
        files.fetch(asset)
    assert not files.destination.exists()
    assert files.installs() == []


def test_check_reads_the_install_through_the_symlink(tmp_path: Path) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    pins = Pins(PINS.rom, sha256(asset))
    files.fetch(asset)
    assert files.destination.is_symlink()
    assert replay_data.check(files.destination, pins) == 0
    files.fetch(files.packed("a new record"))
    assert replay_data.check(files.destination, pins) == 3


def test_a_fetch_over_an_install_swaps_the_symlink_and_keeps_the_old_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    old = files.destination.resolve()
    record = files.destination / "cache/nested/file.txt"
    seen: list[str] = []
    original = Path.replace

    def reading(self: Path, target: Path) -> Path:
        seen.append(record.read_text())
        return original(self, target)

    with monkeypatch.context() as patched:
        patched.setattr(Path, "replace", reading)
        files.fetch(files.packed("a new record"))
    assert seen == ["a record"]
    assert record.read_text() == "a new record"
    assert (old / "cache/nested/file.txt").read_text() == "a record"
    files.fetch(files.packed("a third record"))
    assert not old.exists()
    assert len(files.installs()) == 2


def test_two_fetches_at_once_both_end_with_a_valid_install(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    first, second = files.packed(), files.packed("a second record")
    extract = tarfile.TarFile.extractall
    started: list[Future[None]] = []

    with ThreadPoolExecutor(max_workers=1) as pool:

        def overlapping(
            archive: tarfile.TarFile, path: Path, **_options: object
        ) -> None:
            if not started:
                started.append(pool.submit(files.fetch, second))
                with contextlib.suppress(TimeoutError):
                    for future in started:
                        future.result(timeout=1)
            extract(archive, path, filter="data")

        monkeypatch.setattr(tarfile.TarFile, "extractall", overlapping)
        files.fetch(first)
        for future in started:
            future.result()
    newest = Pins(PINS.rom, sha256(second))
    assert replay_data.check(files.destination, newest) == 0
    record = files.destination / "cache/nested/file.txt"
    assert record.read_text() == "a second record"


def test_a_new_pin_or_cache_format_makes_an_install_stale(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    for pins in (
        Pins(PINS.rom, "f" * 64),
        Pins(PINS.rom, sha256(asset), "# another cache format"),
    ):
        assert replay_data.check(files.destination, pins) == 3
    out = capsys.readouterr().out
    assert f"replay-data fetch ROM {files.destination}" in out


def test_an_unstamped_install_is_stale(tmp_path: Path) -> None:
    files = layout(tmp_path)
    (files.destination / "cache").mkdir(parents=True)
    assert replay_data.check(files.destination, Pins(PINS.rom, "a" * 64)) == 3


def test_an_asset_in_another_cache_format_is_not_installed(
    tmp_path: Path,
) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    installed = files.destination.resolve()
    with pytest.raises(SystemExit):
        files.fetch(files.packed("an old record", "# an old cache format"))
    assert files.installs() == [installed]


def test_the_cache_format_pin_is_the_record_cache_format() -> None:
    found = re.search(r'LEAN_HEAD: &str = "([^"]+)"', LEAN.read_text())
    assert found
    assert found.group(1) == CACHE_FORMAT


def test_an_install_links_its_rom(tmp_path: Path) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    assert (files.destination / "sm.smc").read_bytes() == ROM


def test_the_runner_reads_the_witness_environment_from_the_install(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    monkeypatch.setenv("SM_REPLAY_DATA", str(files.destination))
    receipts = tmp_path / "receipts"
    pins = Pins(PINS.rom, sha256(asset))
    found = replay_data.witnessed(receipts, pins)
    assert isinstance(found, Ok)
    env = found.value
    assert env.get("SM_CACHE") == str(files.destination.resolve() / "cache")
    assert env.get("SM_LOCK") == str(ROOT / "scenarios/locks/lsnes.toml")
    assert env.get("SM_TOUCH_RECEIPT") == str(
        receipts / "sm_touch_receipt.toml"
    )
    assert isinstance(replay_data.witnessed(receipts, PINS), Err)
    (files.destination / "sm.smc").unlink()
    assert isinstance(replay_data.witnessed(receipts, pins), Err)


def test_the_runner_refuses_a_stale_install_without_running(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    files = layout(tmp_path)
    files.fetch(files.packed())
    monkeypatch.setenv("SM_REPLAY_DATA", str(files.destination))
    ran: list[bool] = []

    def command() -> int:
        ran.append(True)
        return 0

    _ = capfd.readouterr()
    assert replay_data.supplied(command, PINS) == 3
    assert not ran
    assert "is not stamped" in capfd.readouterr().out


def test_the_runner_reads_the_install_it_checked(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    files = layout(tmp_path)
    asset = files.packed()
    files.fetch(asset)
    checked = files.destination.resolve()
    next_install = checked.with_name("another-install")
    next_install.mkdir()
    monkeypatch.setenv("SM_REPLAY_DATA", str(files.destination))
    original = replay_data.stamped

    def switch_after_reading(destination: Path) -> str | None:
        value = original(destination)
        link = files.destination.with_suffix(".new")
        link.symlink_to(next_install.name)
        _ = link.replace(files.destination)
        return value

    monkeypatch.setattr(replay_data, "stamped", switch_after_reading)
    _ = capfd.readouterr()
    pins = Pins(PINS.rom, sha256(asset))
    found = replay_data.witnessed(tmp_path / "receipts", pins)
    assert isinstance(found, Ok)
    assert found.value.get("SM_CACHE") == str(checked / "cache")
    assert files.destination.resolve() == next_install


def test_an_unreadable_stamp_is_stale(tmp_path: Path) -> None:
    files = layout(tmp_path)
    files.destination.mkdir(parents=True)
    _ = (files.destination / INSTALLED).write_bytes(b"\xff")
    assert replay_data.check(files.destination, PINS) == 3
