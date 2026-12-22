import re
from hashlib import sha256
from pathlib import PurePath, PurePosixPath
from shlex import join
from typing import Final, NewType, final

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err, Ok, Result
lazy from std.collections import OrderedSequence

ROW: Final = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]*")
DEFAULT_ROM: Final = "rom/sm.smc"
ASSET: Final = "replay-data-26d6661431deb759.tar.xz.enc"
ASSET_SHA256: Final = (
    "fe2fcb74ad01679297895c9a13d12fd535575c8cbb52335108248a32aaae0ee4"
)
FILE_MANIFEST_SHA256: Final = (
    "365e91d843f6c17f4b15080090b5af84cf1a84a23c269e182254973ea6b0477b"
)
ROM_SHA256: Final = (
    "12b77c4bc9c1832cee8881244659065ee1d84c70c3d29e6eaf92e6798cc2ca72"
)
CACHE_FORMAT: Final = "# sm-decomp record cache lean 3"
RELEASE: Final = (
    "https://github.com/JimLundin/sm-decomp/releases/download/ci-data/"
)
CACHE_FOLDER: Final = "cache"
NATIVE_FOLDER: Final = "native"
PARTS: Final = FrozenList((CACHE_FOLDER, NATIVE_FOLDER))
PLAIN: Final = "replay-data.tar.xz"
SEED_SALT: Final = b"sm-decomp-seeds-v1"
CIPHER: Final = FrozenList((
    "openssl",
    "enc",
    "-aes-256-cbc",
    "-pbkdf2",
    "-iter",
    "200000",
    "-md",
    "sha256",
    "-pass",
    "env:SM_SEED_PASSPHRASE",
))
ROM_CIPHER: Final = FrozenList((
    "openssl",
    "enc",
    "-aes-256-cbc",
    "-pbkdf2",
    "-iter",
    "600000",
    "-pass",
    "env:SM_ROM_KEY",
))
DESCRIPTION: Final = "Fetch or pack the one encrypted asset of the record cache and native fixtures"
FETCH_HELP: Final = (
    "install the pinned asset beside DEST and point the symlink DEST at it,"
    " so DEST/cache and DEST/native hold it"
)
ASSET_HELP: Final = "a local copy instead of the ci-data release's"
SEALED_HELP: Final = "decrypt this with SM_ROM_KEY into ROM first"
PACK_HELP: Final = "encrypt SOURCE/cache and SOURCE/native into OUT"
CHECK_HELP: Final = "exit 0 when DEST holds the pinned replay data, 3 when it is stale or unstamped"
INSTALLED: Final = "installed.toml"
ROM_LINK: Final = "sm.smc"
LOCK: Final = "scenarios/locks/lsnes.toml"
WITNESS: Final = FrozenOrderedDict.of({
    "SM_ROM": ROM_LINK,
    "SM_CACHE": CACHE_FOLDER,
    "SM_AUDIO_NATIVE": NATIVE_FOLDER,
    "SM_CONNECTED_SOURCE": NATIVE_FOLDER,
    "SM_SEARCH_PACKET": "native/native-search-inputs-v1",
    "SM_TOUCH_PACKET": "native/native-search-order-v1",
})
RECEIPTS: Final = FrozenList((
    "SM_SEARCH_RECEIPT",
    "SM_SEARCH_FAULT_RECEIPT",
    "SM_TOUCH_RECEIPT",
))
ROW_INDEX: Final = "lean.txt"


ManifestDigest = NewType("ManifestDigest", str)


@final
@record
class Pins:
    rom: str = ROM_SHA256
    asset: str = ASSET_SHA256
    cache: str = CACHE_FORMAT
    files: ManifestDigest | None = None


PINS: Final = Pins(files=ManifestDigest(FILE_MANIFEST_SHA256))


def passphrase(image: bytes, pin: str) -> Result[str, None]:
    if sha256(image).hexdigest() != pin:
        return Err(None)
    return Ok(sha256(SEED_SALT + image).hexdigest())


def not_the_rom(rom: str) -> str:
    return f"{rom}: not the expected ROM"


def encrypting(plain: str, asset: str) -> FrozenList[str]:
    return FrozenList((*CIPHER, "-salt", "-in", plain, "-out", asset))


def decrypting(asset: str, plain: str) -> FrozenList[str]:
    return FrozenList((*CIPHER, "-d", "-in", asset, "-out", plain))


def unsealing(sealed: str, rom: str) -> FrozenList[str]:
    return FrozenList((*ROM_CIPHER, "-d", "-in", sealed, "-out", rom))


def downloading(asset: str) -> FrozenList[str]:
    return FrozenList((
        "curl",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--retry",
        "8",
        "--retry-delay",
        "15",
        "--retry-all-errors",
        "--retry-max-time",
        "600",
        "--output",
        asset,
        RELEASE + ASSET,
    ))


def asset_name(plain_digest: str) -> str:
    return f"replay-data-{plain_digest[:16]}.tar.xz.enc"


def manifest(entries: OrderedSequence[tuple[PurePosixPath, str]]) -> str:
    return "".join(
        f"{digest}  {path.as_posix()}\n" for path, digest in sorted(entries)
    )


def manifest_digest(text: str) -> str:
    return sha256(text.encode("utf-8")).hexdigest()


def packed(
    name: str,
    digest: str,
    *,
    size: int,
    path_text: str,
    file_digest: str,
) -> FrozenList[str]:
    return FrozenList((
        f"name   {name}",
        f"sha256 {digest}",
        f"files  {file_digest}",
        f"bytes  {size}",
        f"path   {path_text}",
    ))


def unsafe_member(name: str, *, plain: bool) -> str | None:
    path = PurePosixPath(name)
    if path.is_absolute() or ".." in path.parts or not plain:
        return f"replay data member {name!r} is not a plain relative file or folder"
    return None


def asset_refusal(asset: str, digest: str, *, pin: str) -> str | None:
    if digest != pin:
        return f"{asset}: SHA-256 differs from the pin {pin}"
    return None


def other_format(heads: OrderedSequence[str], pin: str) -> str | None:
    if any(head != pin for head in heads):
        return f"the replay data's record cache is not in the format {pin!r}"
    return None


def stamp(pins: Pins) -> str:
    return f'asset_sha256 = "{pins.asset}"\ncache_format = "{pins.cache}"\n'


def fetch_command(destination: str) -> str:
    return join((
        "uv",
        "run",
        "--locked",
        "--project",
        "tools",
        "replay-data",
        "fetch",
        DEFAULT_ROM,
        destination,
    ))


def stale(destination: str, stamped: str | None, *, pins: Pins) -> str | None:
    if stamped == stamp(pins):
        return None
    return (
        f"replay data at {destination} is not stamped with the asset"
        f" {pins.asset[:12]} and the cache format {pins.cache!r}\n{fetch_command(destination)}"
    )


def witness(
    install: PurePath,
    top: PurePath,
    *,
    receipts: PurePath,
) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict((
        *((name, str(install / part)) for name, part in WITNESS.items()),
        ("SM_LOCK", str(top / LOCK)),
        *((name, str(receipts / f"{name.lower()}.toml")) for name in RECEIPTS),
    ))


def no_rom(destination: str) -> str:
    return f"Missing replay data or ROM at {destination}\n{fetch_command(destination)}"
