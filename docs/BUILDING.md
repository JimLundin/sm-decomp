# Building and checking

You need your own unheadered Super Metroid (Japan, USA) (En,Ja) ROM at rom/sm.smc, whose
SHA-256 is `ROM_SHA256` in the [replay data pins](../tools/src/sm_tools/ci/core/replay_data.py).
No ROM or game data is in this repository.
Credits and licences for the tools and data the project uses are [below](#credits-and-licence).

```sh
cargo build --release -p app             # the production application: target/release/super-metroid
cargo build --profile verify -p verify --bin replay  # indexed replay: target/verify/replay
uv run --locked --project tools ci-steps checks
uv run --locked --project tools ci-steps required
uv run --locked --project tools volume [REV] # the code lines in the app binary, and their change
```

## Reviewing design changes

Open the `codebase-report` job summary on a pull request to see which design counts rose
or fell. Run `uv run --locked --project tools design origin/main` to compare your working
tree with its merge base. The report shows added sites and flags totals above the provisional
thresholds in `tools/ledgers/design.toml`. Reviewers decide whether an increase is justified.
Every measured increase passes CI.

## The checks

The [standards](https://github.com/orchestra-dev/standards) runner reads the Rust and Python
parts and repository commands in [`checks.toml`](../checks.toml). The `checks` dependency in
`tools/pyproject.toml` pins its revision. `lane worktree add` fetches the checkout, and
`uv run --locked --project tools lane worktree standards` prints its path under
`$TEMP/sm-standards/<rev>`. Export `STANDARDS` with that checkout path. The repository wrappers
lock the worktree while checks build, so `lane worktree prune` keeps its target during the run.

Run a single part from the repository root while iterating:

```sh
uv run --locked --project tools ci-steps part .
uv run --locked --project tools ci-steps part tools
```

The Rust part runs format, lint, and tests with cargo-nextest at the `NEXTEST` pin, as well
as workflow and doc-link checks. The command checks include `cargo deny`, the crate and
clean-room rules, the [verifier importer list](../tools/src/sm_tools/ci/core/verify_imports.py),
the planted faults' manifest, the adjusted vectors, and engine size. Run the shared Rust
comment check directly with `uv run --locked --project tools rust-comments`.

Librarian keys each unit on the files it reads, the standards, and the tools, and shares its
passes through Git notes. Rust test keys also cover the installed ROM, checkout lock,
record cache, and native input trees. Install the replay data before running the Rust part
or checking recorded passes. The wrappers hold the installed generation through the run
and verification. `ci-steps checks` runs units without a pass, pushes their passes to
origin, and verifies the configured units. On GitHub HTTPS remotes the runner authenticates with
`GH_TOKEN` or `GITHUB_TOKEN`. The local `ci-steps` wrapper can obtain the token from
`gh auth token`.

`ci-steps required` runs the source guards for copies, literals, game boundaries, and shared
mechanisms against the remote main branch. It checks the installed ROM digest and every cache and
native fixture against the pinned file manifest written when the encrypted asset was installed.
It then runs the baseline, required replay witnesses, content tests, and planted faults using the
checkout's Rust toolchain and the standards' cargo-nextest pin. CI and landing use this command
even when every source check already has a recorded pass. Reinstall replay data
with `replay-data fetch` if the installation predates the file manifest.

Nightly CI reruns all configured source checks in a checkout with private temporary notes.
It also runs the full Rust suite including ignored tests with the fixture environment
and 1,024 proptest cases, detects new Rust clones, scans Python duplication, measures
Python mutations, and counts Python lines. The clone detector
covers Rust including tests and requires at least 70 tokens across eight lines. After fetching
origin/main, check a branch locally with:

```sh
uv run --locked --project tools ci-steps duplication origin/main
```

Fork pull requests run source checks with read-only repository access and private temporary
notes. They omit the Rust test check, which requires private inputs. Their fixture
acceptance requires a trusted landing run.

The application currently refuses power-on with an explicit missing-production-owner result.
Building it does not imply playable boot or whole-movie support. Use indexed scoped cases to
exercise available production entries; [STATUS](STATUS.md) gives selection and baseline commands.

Two profiles. `release` is the shipped game: one code generation unit and whole-program
link-time optimisation, slow to build. `verify` is the verifiers', their tests' and the
benchmarks': the same optimisation without link-time optimisation, incremental and in 16 units, so a
change rebuilds quickly. CI and every verifier command in [STATUS](STATUS.md) and
[ORACLE](ORACLE.md) build with `--profile verify`, whose output is in target/verify/.

The oracle drives lsnes rr2-beta23 as a separate process and links no emulator code. Set
`SM_LSNES` to its executable or put it on `PATH` as `lsnes` to capture
([ORACLE §2](ORACLE.md#2-toolchain-and-layout)); building and testing the oracle crate need neither.

`uv run --locked --project tools engine-size` builds `app` in its release profile and reports the
release binary's file size, its approximate stripped size and its section sizes against the
committed baseline, with the largest crates and functions by code bytes. It reads the binary with
binutils' `readelf` and `c++filt`. `--write` records the build
as the new baseline. The `engine-size` check runs it and prints the report into its log. No size
fails it.

[STATUS](STATUS.md) shows how to run individual replay cases locally.

## Run one verification check

Choose a pushed branch or tag in **Actions → CI → Run workflow** and enter an indexed case ID
or a fully qualified `verify` library test name. The same selection works from the command line:

```sh
gh workflow run ci.yml --ref BRANCH -f target=connected-ordinary/carried-running-camera
gh workflow run ci.yml --ref BRANCH -f target=replay::native_search::tests::native_search_contract
```

CI installs the pinned fixtures and checks the selected case against its reviewed baseline,
or runs exactly one matching library test, including ignored tests. A failing job prints the
command to rerun it on the same commit. An empty target runs full CI.
`uv run --locked --project tools run baseline target/replay-receipt.toml` runs
the required witnesses beside three shards of the indexed check. The runner merges the shard
receipts into the same TOML an unsharded check writes. Set `SM_REPLAY_SHARDS` to change the shard
count within the number of indexed cases.

Each selection writes its build and job outcomes under target/engine-runs/. Set
`SM_RUN_RECEIPTS` for a separate output directory or `SM_RUN_RECEIPT` to retain one run
at a chosen path. CI uploads receipts from its job's temporary directory. Detailed receipts
live beside each receipt in its `.details` directory, named by their SHA-256 digest.
CI on main uploads the receipts it writes as the `runner-receipts` artifact, and the dashboard
shows those from main's latest upload.

Locally, `uv run --locked --project tools run case ID` builds the verifier
from the checkout and checks the case. Use `--write FILE` to keep the observed case receipt,
including when baseline comparison fails. Set `SM_REPLAY_BIN` to use a prebuilt
`replay` binary. A raw diagnostic uses explicit sources.

```sh
uv run --locked --project tools run case ID --raw \
  --cache CACHE --rom ROM --native NATIVE --bundle BUNDLE
```

The command `uv run --locked --project tools run witnesses TEST` runs one library test. The
runner gives the test the [witness environment](#setting-up-on-linux).

## Run the replay faults

Run the full manifest locally with one build, on the replay data:

```sh
uv run --locked --project tools run faults
```

CI runs the same full manifest. The checker builds one executable in a private directory.
Run `uv run --locked --project tools check-mutants validate` to check manifest coverage and source
anchors without building or running replay, and `run faults build` to build the selectable
binary without running replay; a failed build names each fault whose edit doesn't compile. The
`faults-manifest` suite runs `check-mutants validate` and the `faults` suite `run faults`.
Tree-sitter finds the Rust function containing each edit. Every alternative starts with the original
function body and applies one manifest replacement. Cargo Gamma selects one
alternative at process startup. The checker counts the fault as killed when the case reports a
difference, a data failure or a failed checkpoint continuation, or when the replay crashes. It
then launches the same binary with the selector cleared and requires the full original receipt.
[Rust grammar](https://github.com/tree-sitter/tree-sitter-rust/tree/v0.24.2)
and [Cargo Gamma runtime](https://github.com/microsoft/ox-tools/blob/cargo-gamma-v0.8.0/crates/cargo-gamma-rt/src/lib.rs).

The manifest supplies the reviewed edits and the case each one must fail.
Gamma's CLI generates its own mutations, so the checker uses its runtime directly.
The played runner can exit successfully when it detects a fault. Its report line
names where it stopped. [Cargo Gamma mutation operators](https://github.com/microsoft/ox-tools/tree/cargo-gamma-v0.8.0/crates/cargo-gamma-engine/src/ops/registry)

Put each edit inside a gameplay or played-runner function. If a `const fn`
calls an instrumented function, list the caller in `runtime_callers`. Only the
private build evaluates those functions at runtime. Cargo checks the resulting
call chain and the worker checks that only the pinned Gamma runtime was added
to the replay build.

Each `RECEIPTS` line names the fault and gives the SHA-256 hashes of its
complete clean, faulty and restored receipts.

## Setting up on Linux

CI runs on Ubuntu 24.04. The following setup also supports local builds and replays.

**Tools.** Install rustup; the first `cargo` in the checkout installs the channel and
components of `rust-toolchain.toml` (`rustup show` does it at once). Install a C toolchain
(`build-essential`), git, [uv](https://docs.astral.sh/uv/) at the standards' `UV` pin,
Python 3.12 or later as `/usr/bin/python3`, the
[Claude Code CLI](https://docs.claude.com/en/docs/claude-code) as
`claude` on `PATH`, `gh` logged in (`gh auth login`), `openssl` and `xz-utils`, `cargo-deny`
0.22.0, which the `deny` suite runs, `cargo-nextest` at the standards' `NEXTEST` pin, which runs
the tests, and `scc` at the standards' `SCC` pin, which `volume` counts with. `volume` runs only
the pinned scc. Install it from its release, checked against the release's checksums, here for
the pin 4.1.0:

```sh
mkdir -p ~/.local/bin && cd "$(mktemp -d)"
gh release download v4.1.0 -R boyter/scc -p scc_Linux_x86_64.tar.gz -p checksums.txt
sha256sum --check --ignore-missing checksums.txt
tar -xzf scc_Linux_x86_64.tar.gz -C ~/.local/bin scc
```

**Folders.** The tools keep their scratch, the lanes' worktrees and the seed under `$TEMP`
(else `$TMPDIR`, else `/tmp`). `/tmp` is often a RAM file system and is cleared on reboot, and the
seed's hard links need the seed and the lanes on one file system, so point `TEMP` at a disk
folder in your shell's profile:

```sh
export TEMP=$HOME/scratch
mkdir -p "$TEMP/collab"
```

**The ROM** goes at rom/sm.smc (above; `sha256sum rom/sm.smc` checks it).

**The replay data** is CI's record cache and native fixtures, one encrypted asset that the
`replay-data` tool [pins](../tools/src/sm_tools/ci/core/replay_data.py) and decrypts with a key
made from the ROM. It lives outside `/tmp`, so it survives a reboot. Run this command to install
it, refresh an old install's manifest, or install a new pin:

```sh
uv run --locked --project tools replay-data fetch rom/sm.smc "$TEMP/collab/replay-data/current"
```

`current` is a symlink. Replay holds a shared lock on the install directory through its last use
of the files. Fetch takes an exclusive lock before any decryption, creates a generation with
its own verified ROM, and points `current` at that generation in one rename. It keeps the
generation it replaced and deletes older unused generations. Reinstall earlier replay data
whose ROM is a symlink to another file.

**The witness environment** is what the ROM suites and the replay tools read: the ROM, the
record cache, the native fixtures, the lsnes lock and the receipts' paths. The runner (`run`,
except `run vectors`, `run case --raw` and `run faults build`) supplies it
itself, every path taken from one install: `SM_REPLAY_DATA`, by default
$TEMP/collab/replay-data/current, which holds the ROM `fetch` linked beside the data, and the
lock of the tools' checkout. It resolves `current` when it starts, so one run reads one
install throughout, and it refuses an install that `replay-data check` finds stale or that links
no ROM. The stamp `fetch` writes holds the asset pin and the record cache's format, and `check`
refuses an install when either differs from the checkout's. One install serves every lane.

**Lanes and disk.** `lane worktree add` refuses a lane when the free space, less
`SM_LANE_RESERVE_GB` (20), is under one lane's build, `SM_LANE_BUILD_GB` (20), or when
`SM_LANE_MAX` (12) worktrees already hold a `target/`; `lane worktree prune` deletes the builds of
landed lanes, and `lane worktree status` shows each lane's issues, its last activity and
the work only it holds. `lane worktree add --issue N` claims the issue the lane works on
([PROCESS](cleanroom/PROCESS.md#work-items)).

**The seed** is the warm build new lanes start from. Run
`uv run --locked --project tools lane worktree seed` once, and again after big landings
([lane](../.agents/skills/lane/SKILL.md#resources)).

**The clean room.** A confined session runs Claude Code with Bash sandboxing, which needs
bubblewrap and socat (`sudo apt-get install bubblewrap socat`). On Ubuntu 24.04, AppArmor stops
bubblewrap until it has a profile; Claude Code's
[sandbox troubleshooting](https://code.claude.com/docs/en/sandbox-troubleshooting) gives the
profile for `/etc/apparmor.d/bwrap`. `bwrap --ro-bind / / --unshare-user --unshare-net true`
exits 0 once the sandbox can start. The settings `cleanroom launch` writes refuse to start a
session without it ([PROCESS](cleanroom/PROCESS.md#the-deny-list)).

Rebuild the salted scanner data with
`uv run --locked --project tools cleanroom lexicon LOGS_DIR... -- ROUTES`.

### First run

1. The two runners above pass, and `uv run --locked --project tools pytest tools/tests/lane`
   passes.
2. The played selection checks every run in `scenarios/replay/movie-progress.toml`. Each
   `PLAYED` line shows the observed and reviewed counts and stops. The command exits
   successfully when every declaration holds.

   ```sh
   uv run --locked --project tools run played
   ```

   Select reviewed runs by appending `ROW` or ROW/START-END. With `--diagnostic
   ROW/START-END`, the runner reports the observed cuts and stop for an explicit range,
   which may span adjacent lock rows. The receipt identifies diagnostic selections by mode.

## Project dashboard

CI publishes the dashboard to [GitHub Pages](https://jimlundin.github.io/sm-decomp/) on pushes
to `main`. Pull requests provide the React overview in the `project-dashboard` artifact.
Build the preview from the repository root with the pinned Node version on PATH:

```sh
npm ci --ignore-scripts --prefix dashboard
uv run --locked --project tools ci-steps part dashboard
uv run --locked --project tools replay-overview
```

Serve the contents of `dashboard/dist` at `/sm-decomp/` over HTTP. The build includes
the JavaScript, stylesheet and measured replay snapshot. To build the dashboard currently
published on main, run this command and open target/site/index.html in a browser.

```sh
uv run --locked --project tools codebase-report target/site
```

The report builds without compiling: the replay progress section comes from the committed
`scenarios/replay/movie-progress.toml`, the milestone in `docs/architecture/domains.toml` and
the room seeds, which verify's lock test checks against the lock.
The runner receipts section reads the receipts in the folder `--receipts` names. CI passes the
folder from main's latest `runner-receipts` artifact; without one the section says there are none.
The trend beneath the frontier walks the first-parent history of HEAD and reads the
`figures held=H alone=A decisions=D` line in each commit's note on refs/notes/checks. CI on
`main` is its only writer: on each push to `main` its `figures` job runs
`uv run --project tools --locked figures "$GITHUB_SHA"`, which appends the line to that commit's
note unless the note already holds one, and merges origin's notes before each push retry.
Pull requests and scheduled runs record nothing, and commits from before the first measured one
are not backfilled. The trend starts at the first commit with figures and shows a commit without
them as a gap; fetch the notes first to see it locally.

The report counts tracked text at HEAD. The pinned `scc` classifies lines, including prose and
configuration. Other UTF-8 text appears under `Other text` with each nonblank line counted as
content. The language view uses the repository total. The code map shows each child's share of
the selected directory.

The HTML embeds one JSON object in `script#repository`. It records the commit once. Each key in
`tree` is a basename. Directories contain their children and file arrays follow `fileFields`:
language, physical lines, code, comments and blanks. To try another presentation in a browser,
read the tree with `JSON.parse(document.getElementById("repository").textContent)`.

The replay progress reads the milestone in [domains.toml](architecture/domains.toml), the
reviewed played runs and stretches of [movie-progress.toml](../scenarios/replay/movie-progress.toml)
and the lock. The headline shows frames held from power-on, frames held from a later seed and
frames still open. A stretch earns a tick when a single run from power-on covers it. The verify
test `the_committed_runs_agree_with_the_lock` checks the played runs against the lock and seeds.

## Credits and licence

[lsnes](https://tasvideos.org/EmulatorResources/Lsnes) runs as a separate process; none of its
code is linked or copied. Registry dependencies carry their own licences.
Patrick Johnston's [bank logs](https://patrickjohnston.org/bank/) inform names
and behaviour. Original contributions are MIT ([LICENSE](../LICENSE)). Super Metroid is a trademark
of Nintendo; no ROM or game data is included.
