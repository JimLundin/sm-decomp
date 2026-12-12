# Tooling design

Draft for Jim's review. The commands below are proposed names. The current commands and gates
are in [BUILDING](../BUILDING.md) and [RULES](../RULES.md).

## Repository model

A caller selects a working tree or a Git revision and asks for the files, crates, syntax or data
it needs. All results in a query come from that selection. A report names the commit it describes.
A lane checking its edits includes changed and untracked source. Comparing two revisions builds a
model for each revision, including its own Cargo graph. A path is relative to the selected root.

| Python record | Fields and meaning |
| --- | --- |
| `File` | `path`, owning workspace package or `None`, `role`, `language`, and optional `counts`. `Counts` holds scc's `lines`, `code`, `comments` and `blanks`. An uncounted file has no counts. |
| `Crate` | The standards' package ID, name, directory, targets and dependency edges. Project policy maps each workspace package to its kind, including clean model, shared clean types, platform, observer and tools. External packages keep their Cargo IDs. |
| `Repository` | The selected revision or working tree, files by path and packages by ID. Queries select files by role, crate or language, and follow dependencies by edge kind. Syntax and manifest queries take a path in the same selection. |

Use `TypedDict` for the file and data records that Python owns. Reuse the package types the
standards publish. Use the roles `src`, `test`, `doc`, `data` and `tooling`. Test target paths,
`tests/`, `tests.rs` and
`*_tests.rs` are tests. Tool sources are tooling, Markdown is documentation, and game manifests,
movies and vectors are data. Production Rust under a crate's `src/` is source. Use the enclosing
package with the longest matching directory. Repo-level documents have no crate. Classify tests
before production source so the dashboard and `volume` agree on the files in the app.

One pinned `scc --by-file` run covers the selected files, including unsupported text where scc
can count it. Join counts to the inventory by path. List binary or uncounted paths with absent
counts. This retires `codebase.inventory`'s `other_text` counter and `volume.counts`'s second scc
invocation. Volume sums Rust production `code` in the app's local normal and build dependency
closure, with the existing source-path and test exclusions. A report groups the same rows by
crate, language or role. Compare per-file inventory, per-crate totals and app reachability at a
fixed commit. For files that only the fallback counter includes, configure scc to count the
relevant text or present the affected files and exact change in totals for review before cutover.

The standards own Cargo metadata. Volume and `clones::engine` ask for the app closure. Crate rules
ask for the full graph, including sources, custom build targets and transitive registry packages.
The fault builder compares normal and instrumented dependencies and enabled features. Only the
selector may change the graph. These queries replace four package listings and their path parsers.
A clean-room check starts with the actual files in its supplied directory and a
trusted policy from outside that directory. It must see unexpected files, malformed manifests and
symlinks before invoking Cargo on an export.

Use one tree-sitter Rust parser for item paths, attributes, tokens, comments, module declarations
and source ranges. The fault anchor finder, comment marker check, literal lexer and clean-room
rule lexer all need these facts. Preserve the spelling and position needed for diagnostics. The
clean-room scan also reads ordinary text, including comments. Markdown-it supplies headings,
inline code, links, tables and fenced blocks for prereview, spec entries and the report renderer.
Use the standards' link resolver for link targets. One shell reader per data format exposes the
fields a tool consumes. Reading a case, a lock or the list of models takes no engine build.

## Rules and exceptions

A rule takes the selected model and its crate policy. It returns findings with a rule ID, relative
path, line or range when available, a reason and a rule-specific identity. A finding comparing two
files can name its source. The command sorts findings by path, position and rule for a repeatable
report. It distinguishes a clean result, findings, and an unreadable input or failed query.

An absolute rule checks the selected files. A ratcheted rule also takes the merge base and compares
multisets using its own identity. A move within a file should not create a new finding merely
because a line number changed. Count game decisions per module and literals at their reviewed item
and spelling.

### What a kept rule needs

A rule or sub-rule stays only with a real catch: a past failure it found that was then fixed in
code or prose, or a planted fault it alone detects among the guards that run today. Those guards
are clippy with the workspace lints, the touched crates' tests, `cargo deny` and every other suite
of `checks.toml`. An adoption sweep when a rule landed, a ledger edit, and the rule's own fixtures
are not catches. Each fault below was planted at `8a0d343dd`, run against every guard, reverted,
and then planted again by a second reviewer who tried to show another guard also caught it. A rule
without that evidence is deleted, and its issue among #1313 to #1321 becomes a deletion. The
planted fault is also the fault its replacement must fail on.

### Verdicts

| Check | Verdict | Evidence |
| --- | --- | --- |
| `crate-rules` | Keep in part: observer names in engine crates (rule 4), SNES address literals and split `BusAddress` or raw WRAM parameters in game and app (rule 5), routine labels (K9), the crate inventory against `crates/README.md`, and `Colour` declared only by its two owners. Keep K8 (no `#[expect]` in data, game and app) until the standards' exceptions unit runs here, then use that unit. Delete rule 6, the `serde_json` route and the build-script rule. | No logged past catch. Planted, each failing crate-rules alone: `pub const fn probe` in game's video state; `0x2100` in game state; `BusAddress { bank: 0x7E, .. }` in exact tilemap code; a slice parameter renamed `wram`; `pub const fn func_80_8b4a`; a new workspace crate without a README row; `pub struct Colour` in data; `#[expect(..., reason)]` in game, which clippy permits. The standards' exceptions unit also flags the `#[expect]`, but the project deselects it while it reports 132 other findings. Rule 6 is subsumed: `rust-comments` refuses every doc comment in data. `deny` bans `serde_json` outside its wrapper, and a `tools` route cannot exist because `tools` has no library. `deny`'s `[bans.build]` refuses a workspace build script, but only once the `deny` suite's paths include `**/build.rs`: today a new build.rs in an existing crate skips that suite. Rule 5's raw-WRAM part matches the parameter name only. |
| `game-boundary` | Keep the per-module decision counts, including zero, and the refusal of a new module outside the platform. Delete the leak descriptions. | No past catch: every ledger change only lowered counts. Planted `if state.count.0 == 0 { return None; }` in the enemy-interactions bridge, and a new `pub mod haze_bridge;` in game: each fails game-boundary alone, and the first still fails after `--write` because the base comparison holds. No code reads the leak strings; the issues under #1205 track each leak. |
| `literals` | Keep both comparisons: the working ledger per item and spelling, and the per-spelling total against the base. | No past catch; #1207 records a miss that widened the scope. Planted `state.count.0.min(5)` in the enemy-interactions bridge fails literals alone, and still fails after `--write`. |
| `copies` | Keep in part: non-test production code under game. Delete the data and app scope and test files. | No past catch: the five historical flags (`90f6f4890`, `5cc2e9a7b`, `83daef663`, `2e59f1674`, `0c93dd9d2`) all landed unchanged as false positives. Planted: verify's decision-free `unseen_hud` moved into game's HUD production. Copies alone fails, the standards' duplication unit included. Game-boundary already catches a copy that carries decisions. |
| `clones` | Gone. The standards' duplication unit runs against the base. | Nothing in the project refers to the deleted check. |
| `mechanisms` | Keep in part: the types modules and the `MECHANISMS.md` list match both ways, domain modules only shrink, a changed spec has exactly one `Mechanisms:` line, and each item names a listed mechanism. Delete the duplicate-row and missing-file branches. | Planted, each failing mechanisms alone: `pub mod departure_wait` in types with no row; a new domain module with its row; a second `Mechanisms:` line; an unknown mechanism name. One past catch is likely but unproven: `8bc3744ac` gave a spec both `none` and `types::sprite_budget`, and `4fd6c7333` fixed it in the check's own words. The other pairs at landing are split changes, not catches. The weakest kept part is the presence of the line, with a planted fault only. `cargo cleanroom export` already refuses a missing list, and a duplicate row is harmless. |
| `doc-links` | Gone. The standards' doc-links unit owns it; CI, the landing and the observer select it. | A planted missing target and a missing anchor fail that unit alone: prereview reads backticked paths, not link targets. |
| Clean-room code and manifest rules | Keep in part: the registry list in `allowed_deps.txt`, the `[lints] workspace = true` key, `#[expect]` naming a workspace-denied lint, the out-of-domain read family (include, macro and attribute paths, std aliases, vector reads), magic literals, layering and variant imports. Delete dep-path, the build and extra-file rules, doctest, argument objects, and the manifest key, section, target, crate-type, proc-macro and edition rules, with their fixtures. | Past catch: layering refused a module-reference cycle at import in an implementer session (#759, #739). Magic-literal and variant-import catches are adoption sweeps. Planted, each failing only this check: an unlisted `sha2` registry dependency (`deny` and crate-rules pass); a removed lints key, after which clippy silently stops applying workspace lints; a reasoned `#[expect]` on a denied lint; an `include!` of another domain's file; a bare number with its named const deleted (with the const kept, dead code fails clippy); a module cycle; a glob variant import. `deny`'s bans cover path dependencies and build scripts, and the import's own path and mode refusal covers extra files. `rust-comments` catches a doc example. The others have neither a catch nor a plant. |
| Clean-room scan | Keep in part: the known-address and address-form classes and route markers. Delete the name, enum-order and RAM-field classes, and shrink the lexicon to addresses, routes and salt. | Planted: a known address and a route marker in a clean crate's source fail only the scan; crate-rules' address rule covers game and app only. The deleted classes have a record of false positives and no catch (#926, #1139, `844436a2e`, `fdb464ad0`). |
| Clean-room mirror | Delete, with the import's entry-point refusal and the scan's mirror classes. | Its two findings were resolved without a model change: one by restoring the old row order (`7896835ed`), one by adding a second decode source (`4dd8a58cd`). |
| `rust-comments` | Keep. It calls the standards' comment rule and adds the project query that permits `// Spec: <Entry>.` at the start of a visible function and requires that marker for a `comment` exception. Use the standards' exceptions unit for the shared rule once that unit can run here. | Past catches after the rule landed, removed from code, not excepted: `885f5c6f4` says it removes flagged comments; `cac6819b7`, `d9bd0c392`, `2b65bb539`, `51a15a901` and `f76078338` follow the same pattern without saying so. Planted: the doc comment `51a15a901` removed from world_doors, and an ordinary comment inside a marker file's function. Both fail rust-comments alone, and the second passes the shared rule and the standards' unit. |
| `prereview` | Keep the 100-column width, the backticked repository path rule with its planned-path marker, and the Markdown dash rule. Delete the commit-message dash rule. | Width: `d968e5cb8`, `c95dcaa65` and `2bfe207c8` each record prereview refusing long lines, and `b4df5f368` names the width and path rules. Path: `02d35bc42` fixed a backticked path to a removed file, which doc-links cannot see. Planted: a 153-column line, a stale backticked path and an em dash each fail prereview alone. The Markdown dash rule has only the plant. No commit message has carried a dash since well before the rule, so its rule shows no catch. |
| `check-replay-transition` | Keep in part: a claim's named witness case must still be in the baseline. Delete the passing-witness, snapshot pin and count, classification, disposition vocabulary and internal rules. Transition and prior-claim ledgers shrink to the claims that name witness cases. | No past catch. Planted: sender-offer/deny-at-six retired from the index and baseline without a transition row fails this check alone. A witness turned from pass to unsupported is likely also caught by the replay suite, so it is not shown sole. The rest has neither. Shrinking the record changes what MODEL decisions 32 and 33 keep, which is Jim's decision. |
| `faults-manifest` | Keep in part: each fault's anchor matches its file exactly once. Keep one copy, the commit-tier suite, and drop the pytest duplicate. Delete the witness, catalogue-rule, required-owner and admissible-source rules. | Real anchor repairs (`9285b2759`, `33ba4bdff`, `4a0286e1c`), though none records which copy found them. Planted: a behaviour-preserving edit to the anchored line in weapons production fails the suite at the commit tier while clippy, game's tests and every other suite pass. The witness and catalogue rules are also run by the step-tier faults suite, so they are not sole. The rest has no evidence. |
| `adjusted-missing` | Keep. | Planted: a world-camera entry switched to Parameter with no vector fails this check alone; the adjusted-vectors suite lists it and passes. The world-blocks gap (#949) came from the same rule while it only listed, and was fixed with eight vectors. |

| Current ledger | Owner |
| --- | --- |
| `game_boundary.toml` | Keep the module counts, including zero-decision modules, with the exact match and the base shrink. Drop the leak strings. |
| `literals.toml` | Keep the path, item, spelling and count table and its base comparison. |
| Root and `tools/` exception files | Use one root `exceptions.toml` in the standards' format, with paths from the repo root. Keep the `comment` rows for marker files and fixtures. Rows for deleted rules go with them. |
| `allowed_deps.txt` | Keep as the trusted list of clean crates' registry dependencies, read by the check and the import. |
| `deny.toml` | Keep its build-script and wrapper bans as the only guard for those, once the `deny` suite keys on `**/build.rs`. |
| The lexicon | Shrink to addresses, routes and salt. |
| `tools/cleanroom/adjusted_rule_owners/` | Unchanged by these verdicts: `adjusted-missing` does not read it. Its evidence belongs to the adjusted-vectors suite. |
| `MECHANISMS.md` domain modules | Keep as a shrink-only list. |

For each replacement, replay its existing positive and negative fixtures and the planted fault
above. Compare rule, location, exit status and scope. Remove a local command and update its suite,
CI callers and role instructions in the change that installs its replacement or deletes it.

## Engine runner

A verification run takes a selection, the selected checkout and, where required, a pinned replay
installation. Python resolves the inputs, asks Cargo for the required artifacts, runs the selected
jobs and records their results. Rust in `verify` compares engine observations. The existing case
receipt
records scopes, outcomes, observation digests, counts and first differences.

Build once for all jobs that share a checkout, target directory, profile, features and compiler
flags. Combine compatible packages and targets in a Cargo invocation. The existing Cargo JSON reader
in `sm_tools.core.cargo_messages` serves the witnesses, adjusted vectors and fault builds. Move the
choice of executable there too. Match Cargo's package ID, target name and kind and test mode.
Report a missing or ambiguous executable, failed build or missing required test as a failed run.
A binary left over from an earlier build cannot answer any of those failures.

| Selection or mode | Execution and proof |
| --- | --- |
| Replay baseline | Check the transition and installed data. List the indexed cases, split them into bounded shards, and run the required witnesses alongside them. Wait for every child and collect its status. Publish the merged baseline receipt only when all parts pass. It must equal the existing unsharded check's receipt byte for byte. |
| Replay case | Run the selected ID through the same Rust verifier. A checked case runs the transition preflight and compares with its reviewed outcome, which can be Unsupported. A raw diagnostic uses the operator's explicit sources and reports the observation without comparing to a floor. A baseline mismatch still yields its observed receipt at the requested output path. |
| Played | Select all declarations or specific rows and cut ranges. Reject an unknown selector. Compare held cuts and stop to each declaration, including expected stops before the end. A power-on claim requires no borrowed seed. An explicit diagnostic range can continue across adjacent lock rows. Keep the distinction in the receipt so a diagnostic cannot extend the reviewed frontier. |
| Required witnesses | Run every ignored witness in the manifest, or one named verify library test. The manifest selects ignored tests. An explicit name may also select an ordinary test. Verify that exactly one test ran per name, distinguish a test failure from an incomplete run, and retain the existing redaction of test output. |
| Faults | Build the selectable faults in their own scratch source and target with their own flags. Use that executable with the selector off, on and off again. Reuse the baseline per case. Keep the detected difference and restored receipt equality. Attribute build errors to their primary span. A build-only selection serves fault authors. |
| Adjusted vectors | Select domains and their `vectors` integration test or library test. Run the committed vector and a renamed control successfully. The reference probe removes only the owned overrides and must fail the intended assertion. For a linked case, run both probes through the declared exact direct test. |
| Content | Run the current locked nextest selection for `data` and `import` against their pinned fixtures. Retain failures from both packages. |
| Seed build | `lane worktree seed` requests just the targets its lanes reuse. It owns preparation, copying and dating of the seed. Match both the profile it warms and the directories imported by new lanes. |

Fetch verifies the ROM and bundle digests and checks cache headers before stamping an install.
At run time, resolve the symlink once, check the stamp against the pinned inputs and require the
ROM. Use the checkout's lock. Pass the resolved install and per-run writable receipt locations to
all children. A concurrent install can then switch the symlink without mixing bundles in a run.
Fetch, check and pack remain operations of the oracle tooling. The release build used for binary
size also has its own profile. A size report does not need replay data.

The runner receipt records the revision, build identities, selection, pinned input identities,
job outcomes and references to detailed receipts by digest. Keep machine paths and elapsed time
in the run log. A partial run records which jobs failed or did not finish. Only a complete success
can produce a passing aggregate receipt. Concurrent runs write under separate temporary
directories. Publish each requested output by rename after its writer closes it. The baseline
compares Rust case receipts. The dashboard reads aggregate receipts for the selected
revision. A missing receipt is unmeasured and a failed run shows its failure.

## Command surface

Use six Python entry points under `tools/`. `check` evaluates rules, `run` executes verification,
`report` reads measurements, `lane` manages worktrees and landing, `cleanroom` runs the confined
workflow, and `oracle` prepares captures and replay data. Rust owns the game, the verification
that executes it, and native access to lsnes. The Python commands select and call those binaries.

| Existing Python script | Destination and caller |
| --- | --- |
| `adjusted-vectors-run` | `run vectors [DOMAIN ...]` for the step suite. Move `--missing` to `check adjusted-missing [DOMAIN ...]` for the suite and observer. Validate owner and probe selection in `run vectors`. The ownership-only query stays private unless a caller needs it. |
| `box-relay` | Private cleanroom process for the launcher. Keep its host and confined process roles and request policy. Only the launcher supplies its transport and scan arguments. |
| `check-mutants` | `run faults`, `run faults build`, `check faults-manifest`, and `report rule-coverage [LOG ...]` for the step suite, fault authors, commit suite and evidence report respectively. |
| `check-replay-transition` | `check replay-transition` for replay preflight. Select the model root in the caller and pass a fixture root directly in tests. Drop the public `--root` override. |
| `ci-steps` | `run ci STEP` for the workflow's run steps (#1416): `verify`, `gate rust` and `gate python`, `summary`, `receipts`, `current` and `prune-caches`, so each step runs one command. |
| `codebase-report` | `report dashboard DEST` writes the Pages artifact for CI using the same report document as the other views. |
| `land` | `lane land NAME LANES...` for the root. `--title` and `--body-file` describe the PR, `--after` orders stacked landings and `--dry-run` proves a batch locally. |
| `movie-inputs` | `oracle movie-inputs MOVIE OUTPUT --rom ROM` for the capture operator, who supplies the ROM against which the movie is checked. |
| `mtimes` | Delete. The Cargo save and restore actions use the standards' `rust-target-cache` action, which runs `checks mtimes record` and `restore` (#1332, JimLundin/standards#193). |
| `played` | `run played [ROW[/START-END] ...]` for lanes running reviewed rows. CI can request a diagnostic row and explicit cuts. |
| `prereview` | `check prereview [BASE]` for lane and landing checks, including stacked work with a different base. |
| `record-caches` | `oracle record-caches ROWS BUNDLE ROM CACHE [JOBS]` for capture operators. Preserve cached-row checks and the watch selection. |
| `relock` | `oracle relock plan`, `cut` and `ppu-recut` for the oracle operator. Keep its phase, window and row selections for resuming a capture. |
| `replay` | `run baseline RECEIPT` for the suite and `run case ID` for local or CI reproduction. CI uses `--write FILE` to retain the observed receipt. |
| `replay-data` | `oracle data fetch`, `check` and `pack`. CI uses `--sealed-rom` for installation and capture operators can supply a local pinned asset. Move all `run COMMAND` callers to typed selections that consume the data provider. |
| `required-witnesses` | `run witnesses [TEST]` for the baseline and the workflow's exact-test target. |
| `rust-comments` | `check rust-comments` for the commit suite, with shared comment policy and the local marker rule. |
| `volume` | `report volume [REV]` for a lane or session comparing its working tree with a revision. The landing consumes the signed engine delta. |
| `worktree` | `lane worktree add`, `status`, `usage`, `prune` and `seed`. The coordinator supplies `--issue` or `--no-issue`, records the reason for `--unblocked`, and uses `prune --dry-run` to inspect the result. |

| Existing Rust command | Destination and caller |
| --- | --- |
| `tools replay` | Move its native CLI with its arguments to a `verify` binary. The runner calls `run`, `check`, `played`, `list` and `merge`. `--all`, repeated `--case`, `--rule`, source paths, `--baseline`, `--shard`, `--receipt` and `--write` serve selection, comparison and receipt merging. The Python report reads model and floor data directly for the STATUS list and map queries by case, rule and code path. Keep the existing native CLI intact for the binary move. After caller migration, drop benchmark and the list scope flag unless a caller is identified. Shard and merge options are internal to the runner. |
| `tools cache-check` | Native reader in `oracle` with the same arguments and output. Update the recorder's build and default executable together. Retain its documented reader and lock overrides, lock-only count and row lookup, including `--carry-watches` on reuse. |
| `tools engine-size` | `report size` reads the release binary and the reviewed size reference. Keep `--write` for the operator recording a new reference. The engine-size suite uses the same reader. A valid measurement reports the delta regardless of its sign. |
| `tools manifest` | Delete the `baseline`, `index`, `domains` and `lock` projections. The Python data reader replaces the cargo subprocess for all four. |
| `cargo checks copies`, `mechanisms` | Two `check` rules as described above. `crate-rules`, `literals` and `game-boundary` are Python commands in `tools/`, the latter two with their ledgers in `tools/ledgers/`. The lane supplies a base where the rule compares history. Keep a ledger writer only for the reviewed count data it maintains. |
| `cargo checks clones`, `doc-links` | Standards' clone and Markdown checks. The reviewer can list clones. The observer can check an explicit draft file and CI checks tracked Markdown by default. The base checkout dispatches four named `cargo checks` commands in total. |
| `cargo cleanroom export`, `launch`, `run`, `import`, `test` | Python cleanroom commands with the same roles. The root supplies `--commit` for an amended spec, `--review` for a blind export, and `run --probe` before a confined session. `test` stays available inside the export. |
| `cargo cleanroom check`, `scan` | `check cleanroom` applies trusted policy to the supplied root. `cleanroom scan PATH...` calls the address and route rules on files or stdin. Pass fixture lexicons through the test interface. |
| `cargo cleanroom lexicon`, `names` | Keep a Python `cleanroom lexicon` for the maintainer rebuilding the salted data. The mirror is deleted, per its verdict above. Make `names` private to the host relay. The confined user receives the existing scan result. |

Update CI, the suite commands, their input paths and role instructions with each move. Keep the
public Cargo aliases until their last caller moves. Remove the `tools` package once every command
and the tests that prove it have an owner.

## Data formats

The following inventory groups the 264 tracked TOML files at `b34936b5c` by reader and purpose.
A Rust consumer can keep its native type while a Python tool reads a typed projection of the same
file. Those readers must agree on units, defaults, identities and the distinction between a missing
value and zero. A captured example or a generated receipt cannot become its own acceptance floor.

| Current files or family | Readers today | Disposition |
| --- | --- | --- |
| Movie catalogue in `movies/manifest.toml` | Capture operators through ORACLE | Keep the source movie identity, provenance and digests in the catalogue. |
| Ten `room-seeds-*.toml` tables in `movies/` | Rust `oracle_record::room_seeds` for oracle and verify progress, Python `relock.table_seeds` | Four files, one per movie, with shared room and movie-frame rows and a column for each capture. Preserve each capture's index, order, membership and optional NMI. |
| `scenarios/locks/lsnes.toml` and `crates/verify/src/lock/format2.toml` | Rust `oracle_record::lock`, verify and oracle tests, Python relock via `tools manifest lock` | One lock format. Keep the small test fixture separate from the production pin. |
| Replay `index.toml`, borrowed-inputs.toml | Rust replay `Index` and `borrowed` readers, Python fault checks via `tools manifest index` | Put reusable borrowed input definitions alongside the index fixtures. Replace the compiled-in borrowed table. List, map and run resolve cases by ID from the same selected index snapshot. The checked runner verifies that snapshot against the independent baseline pin. |
| Replay `baseline.toml` | Rust replay baseline reader, Python transition and fault checks via `tools manifest baseline` | Keep the independent reviewed floor with its index digest. The checked runner and shard merge require a matching index digest and case floors. Join by ID for display only after checking the pin. |
| Replay `code-map.toml` | Rust `tools replay map` | Keep the rule-to-code mapping in a report input. Rules can map to several paths and cases. The report joins them to the index and repository model. |
| Replay played.toml, stretches.toml | Rust played declarations, verify progress and its stretch reader | One movie progress document with separate run and stretch tables. A run declares proof over cuts. A stretch names a display interval. Only observed continuous runs from power-on advance the frontier. |
| Replay `prior-claims.toml`, `transition.toml`, `held-state-transition.toml` | Python transition check reads the frozen source and reviewed dispositions. STATUS links the held-state comparison for people. | Keep independent historical inputs. The 35,181-line transition records 2,905 claim dispositions. Share a claim identity and counts type across source and dispositions. Retain the separate held-state evidence with its before and after receipt pins. |
| `crates/verify/required-witnesses.toml` | Python required-witness selector | Keep the grouped exact libtest names as the runner's witness selection. The Rust replay index has its own played-witness declarations. |
| `docs/architecture/domains.toml` | Rust progress milestone reader and cleanroom import, Python fault coverage via `tools manifest domains` | Keep model registration and milestone membership together. Report and rules query the typed model list. |
| `scenarios/vectors/`, 42 files, and one adjusted-vector fixture | Domain Rust tests, `vector_file`, verify readers, Python adjusted-vector tools | Keep vectors with their domains and use the same typed header for rule, field and probe selection. Domain payloads retain their own types and invented content. |
| `tools/cleanroom/adjusted_rule_owners/`, 22 files, and adjusted_probe_tests.toml | Python adjusted-vector checker. Rust cleanroom import checks whether the owner's file exists and reports when one must be written | Use one per-domain format for override-key or terminal-mechanism ownership by Parameter entries and for probe test selection. Keep reviewed owner choices when a probe changes. |
| `tools/mutants.toml` | Python fault builder, coverage check and runner | Keep fault identity, source edit, runtime owner and witness together. The runner receipt references the fault ID. |
| `docs/behaviours/play-time-ceres.sources.toml`, `world_blocks_writers.toml` in verify observation | Rust `play_time::continuous` reads the first. The world-blocks decode notes link the second. | Keep observer evidence in its own format for each observation. These mappings have different fields and visibility from clean vectors. |
| `scenarios/engine-size.toml` | Rust `tools engine-size` reads and writes the reviewed reference | Move the ELF measurement and reference writer to one Python reader for `report size`. Compare its outputs to the Rust reader on the same release ELF before removing it. Per-crate code bytes and source lines are separate measures. |
| Game-boundary and literal count tables | Rust `checks` rules and their `--write` modes | Apply the ledger decisions above. Keep reviewable decision and literal counts. |
| Root and tools exception tables, `checks.toml` | Standards runners and the local Rust comment adapter | One exception file, one suite manifest. Suites describe commands and inputs. Exceptions describe reviewed waivers. |
| 51 Cargo manifests, Cargo config, nextest config, both Clippy configs, `rustfmt.toml`, `rust-toolchain.toml`, `deny.toml`, `tools/pyproject.toml` | Cargo, nextest, Clippy, rustfmt, rustup, cargo-deny, uv and their configured tools. Cleanroom checks also read manifests as submitted. | Keep each tool's format. A model consumer uses the standards' Cargo graph. The cleanroom admission check inspects manifests before build. |
| 87 clean-room rule fixture TOMLs | Rust cleanroom fixture tests | Keep the 87 sample Cargo manifests as test inputs, including intentionally invalid examples. |

**Room-seed equivalence.** `movies/` contains eleven TOMLs including the catalogue. Three 100%
captures share the same 331 ordered index, room and movie-frame keys. The 336-row phase capture
has a different set and the credits capture has one row. The any% pair shares 197 keys and its
opening capture has seven rows. A shared row can therefore have an absent capture or a present
capture without an NMI. Use a capture entry with its own `room_index` and optional `nmi` to express
that difference. Group only matching room and movie-frame identities and preserve distinct rows
when a capture needs them. Before replacing the tables, compare every ordered `(capture, index,
room, movie_frame, nmi)` projection in both languages, then run the replay suite. Only the IDs,
counts and digests needed for review belong in the receipt.

Apply merges independently. For the replay index change, compare all resolved cases, borrowed
inputs, scopes and floors, update the reviewed index pin and exercise the merged baseline. For
movie progress, compare every row, stop and stretch total and exercise the lock check with a
wrong seed frame. For adjustment metadata, compare probe ownership and selection per domain and
run the missing and adjusted checks. Each conversion updates writers, readers, tests and references
together. Frozen historical snapshots keep their original bytes and pins.

## Data validation

Load TOML with `tomllib` in the shell. One `TypedDict` per input shape names the fields Python
uses. Project tools can read a subset of a Rust-owned document. Use `NotRequired` where absence
has meaning, for example the NMI of an opening capture. The core receives typed rows and decides
what result to report. It does not parse files or inspect generic dictionaries for their shape.

Use `msgspec.convert` with a `TypedDict` and `strict=True` at the shell boundary where a named
failure needs runtime checking. The package has a CPython 3.15 Linux wheel. In a Python 3.15
probe, version 0.23.0 accepted an integer frame count and rejected a missing count, a Boolean and
a numeric string. Use a typed projection for the fields a reader owns. A format that must reject
unknown fields needs an explicit closed schema at its boundary. The relay must check its allowed
keys and reject duplicate members before projecting a request.
Keep those protocol checks at the receiving boundary.

| Replace | Keep at the caller that needs the result |
| --- | --- |
| `sm_tools.core.decoded` table, string, list and integer extractors. `sm_tools.core.manifests` and the cargo-backed `sm_tools.shell.manifests` adapter. | Read index, baseline, domains and lock directly. Refuse a malformed field at the path that supplied it. Compare the projections and rejections with the Rust index snapshot reader, lock parser and baseline reader. A checked run still enforces its index pin and floor. |
| TOML and nested-row decoding in `ci.core.check_replay_transition`, `ci.core.required_witnesses` and `faults.core.check_mutants`. | Reject malformed or duplicate exact test names. A fault anchor must identify its intended edit. The transition compares every historical digest and count with the reviewed source. These are rule verdicts on typed values. |
| Primitive decoding of room seeds in `oracle.core.relock` and of adjusted owners, probe tests and vector metadata in `cleanroom.core.adjusted_vectors_run`. | The capture planner resolves a capture and seed index. Adjusted probes require a declared owner and an observable test result. Both report a missing reference by identity. |
| Uses of the shared decoder on Cargo messages, GitHub responses, fault receipts and cleanroom relay requests. | Declare separate wire types in the shells that receive these payloads. Share the Cargo adapter. Preserve the relay's field allowlist, size limits and rejection of duplicate JSON members before interpreting a request. |

For the transition, check format, status and SHA-256 syntax in the shell. The rule compares
the complete set of historical identities and rejects duplicate IDs, changed counts or digests,
absent or nonpassing witnesses, undisclosed losses and internal checks without proof.

Decode malformed data once and report its file or producer and field. Use a schema constraint
only when it names an existing failure, such as a non-integer count. Keep independent evidence
checks on typed values: a well-formed SHA-256 can still pin the wrong receipt, and a syntactically
valid case ID can still leave a historical claim uncovered. Exercise both with changed fixtures
before removing the old code.

## Shared standards

At pin `055a7fa79763809581e7402bf783be0cb33b0391`, `checks.core.cargo` exposes workspace packages,
ownership and dependency traversal. Its `Package` holds name, path and local dependency names.
`checks.git` wraps Git execution. `checks.core.exceptions` reads the standards' exception format,
and the project's Rust comment suite already calls `checks.core.comment_rule`.

| Shared capability | Standards deliverable | Project cutover |
| --- | --- | --- |
| Git and processes | Publish and test the supported Git, subprocess and metadata imports. Use the process helper for gh. Cover argument vectors, cwd, environment, stdin, exit status and separate output streams. | Landing keeps its retry and fast-forward decisions. Worktree keeps claim and seed policy. The clean-room caller retains its explicit trusted working directory and environment. Remove local wrappers after these callers can preserve their failure semantics. |
| Cargo model | Expose resolved IDs, package source, targets and dependency kinds as needed by callers. Test the normal/build closure with a dev-only dependency and an external transitive package. | Replace `cargo tree` in volume, clone selection and fault builds, and the project crate-rule metadata reader. Compare packages and selected features in the normal and instrumented builds, as well as the app closure. |
| Clone detection | Add base-relative reporting to the standards' jscpd check. Compare a clean base, a new occurrence in an existing family and a deletion. | Select the app closure in sm-decomp. Compare against the current normalized-token rule, including occurrences inside longer blocks, renamed identifiers, numeric spellings and the existing test-path filter. Record any coverage difference for review before retiring `checks clones`. |
| Document links | Publish a Markdown check that resolves relative paths and anchors. Test a missing file and missing anchor and check the standards' own docs. | Point the doc-links suite and observer at it. Compare fenced code, duplicate headings and relative paths. Review changed findings before deleting `checks doc-links`. |
| Exceptions and comments | Use the shared `rule`, `path`, `reason`, optional `names` and stale-path checks. Support the Python tools subproject reading paths relative to the single repo root. | Move the tools entries with their paths rebased and compare covered files for each rule. Keep spec marker interpretation in sm-decomp. |

Land and test the public helpers in standards issue 201, base-relative clones in 202 and Markdown
links in 203. Update both package pins and the uv lock together. Verify that worktree setup and
the CI tools action select that same pin. Check the local type stubs against the public API. Run
the consumer fixtures against that pin before switching each suite. A change in measured coverage
needs a reviewed disposition. The current suite supplies the landing proof until cutover.
