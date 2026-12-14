# Crates

The rebuild's crates, as planned in
[ARCHITECTURE §4](../docs/architecture/ARCHITECTURE.md#4-packages-and-ownership) (D1).

| Crate | Owns | Workspace dependencies |
| --- | --- | --- |
| `data` | Imported records, IDs and platform types. | `actors`, `canonical`, `session`, `player`, `scenes`, `sound`, `render`, `types`, `tilemap`, `rooms` |
| `game` | production admission, complete owned clean State, concrete selected recipes and their adapters. No pixels, samples, files, devices or addresses. | `actors`, `canonical`, `collision`, `data`, `session`, `shared_random`, `render`, `hud`, `player`, `save_files`, `scenes`, `sound`, `types`, `projectiles`, `tilemap`, `camera`, `rooms`, `effects` |
| `app` | `super-metroid` currently returns `UnsupportedPowerOn`. Application admission and effect delivery are the target. | `data`, `game` |
| `import` | the importers ([assets.md §5](../docs/architecture/assets.md#5-the-importers)): the only code that knows the ROM's layout of the content it writes, into `data`'s formats, and the content cache, which it writes with the shared codec ([assets.md §6](../docs/architecture/assets.md#6-loading-at-runtime)). `game` never reaches it. | `canonical`, `data`, `player`, `scenes`, `types`, `tilemap` |
| `oracle` | the lsnes adapter, seeds, the record cache writer and the cache checker. It re-exports `oracle_record` as `oracle::record`. | `data`, `oracle_record` |
| `oracle_record` | `FrameRecord` and the types in it, the lsnes raw record decoder, the wait sites, the pad file reader, the record cache reader, the oracle lock's reader and the movies' room-seed tables, with no emulator, so `verify` reads records without `oracle`. | none |
| `verify` | Independent record and input admission, observation projections and the indexed production replay runner, its baseline and the `replay` command. It imports ROM content and uses the shared codec and model types to compare State. | `actors`, `canonical`, `collision`, `data`, `game`, `session`, `import`, `hud`, `oracle_record`, `player`, `save_files`, `scenes`, `sound`, `shared_random`, `render`, `types`, `projectiles`, `tilemap`, `camera`, `rooms`, `effects` |
| `canonical` | the one binary codec of every State and `data` type, over serde: `to_bytes`, `from_bytes` and `DecodeError` (MODEL §1 decision 29). Its own crate so `data` uses it without depending on `game`. | none |
| `vector_file` | a clean model's vector file, which its vector test reads when it runs: the file `SM_VECTOR_FILE` names, or else `scenarios/vectors/<domain>.toml` (MODEL §4), and `vector_file::spec`, the one reader of a behaviour spec's entries, which each clean model's tests/spec.rs holds to the names its vectors cite (MODEL §3). Only the clean models' tests depend on it. | none |
| `types` | the clean room's shared domain types (`crates/clean/types`, MODEL §5): `P.S` quantities, poses, cells, the `World` trait. No address or original name. | none |
| `player` | Samus, the player's character (`crates/clean/player`), a domain per module: `movement`, Samus moving through the world (samus-movement); `appearance`, her animation's timing, part 1 of how Samus looks: the clip's steps, the pose's start, her moves' writes and the run's boost stages (samus-appearance); `health`, current energy, periodic loss and low-energy warning requests (samus-health); `intro_entry`, Samus's creation for the played intro scenes and the application of the intro's equipment loan and return (samus-intro-entry); `intro_turns`, Samus's pose history and visible actions during and after recorded control in the intro fight (samus-intro-turns). Each is built from its spec in the clean room. | `render`, `types`, `vector_file` |
| `tilemap` | the blocks that break and come back, and the scroll cells (`crates/clean/tilemap`, the world-blocks model): the places reactions run in, their scripts, the starts by family and the room's stand-ins, built from its spec in the clean room. | `types`, `vector_file` |
| `camera` | the camera following Samus (`crates/clean/camera`, the world-camera model), built from its spec in the clean room. | `types`, `vector_file` |
| `hud` | the HUD (`crates/clean/hud`, the interface-hud model): the status bar, the selected item and the mini-map, built from its spec in the clean room. | `render`, `types`, `vector_file` |
| `projectiles` | the uncharged power beam (`crates/clean/projectiles`, the weapons-projectiles model): firing, inherited motion, contact, lifetime and picture intents, built from its spec in the clean room. | `collision`, `types`, `vector_file` |
| `actors` | a room's live things (`crates/clean/actors`), each family and mechanism a module: `ceres`, the Ceres station's actors: Ridley, the doors, the vents, the overlay, the shaft's rotation, the pad, the lights, the warning and the baby (boss-ceres-ridley), with `ceres::picture`, the return shaft's picture order and composition (enemy-interactions); `actor`, the shaft actors' clocks, their turn participation and drawing visit, and `effect`, the room's slots of stationary bursts (enemy-interactions). Each is built from its spec in the clean room. | `render`, `shared_random`, `sound`, `types`, `vector_file` |
| `collision` | who touches whom (`crates/clean/collision`): ordinary power-shot contact with single-box Ceres doors, stateless eligibility, overlap and stable shot consumption (contact), built from its spec in the clean room. | `types`, `vector_file` |
| `rooms` | entering and loading a room (`crates/clean/rooms`), a domain per module: `doors`, admitted door travel (world-doors); `intro_rooms`, the collision grids and Samus's placement for the intro's fight and discovery rooms (world-intro-rooms); `landing_load`, the Landing Site load after the flight to Zebes: Crateria's selection, the blank view, the landed view's settings and prepared maps, and the HUD and sprite uploads up to `Ready` (world-landing-load); `loader`, a room load of each kind, passage, start or flashback, as a script of `types::program` steps (world-room-loader); `shaft_entry`, the passage, collision cells and first view when Samus enters the Ceres escape shaft, and the view when she leaves (world-shaft-entry). Each is built from its spec in the clean room. | `actors`, `camera`, `hud`, `render`, `session`, `shared_random`, `sound`, `types`, `tilemap`, `vector_file` |
| `sound` | what the game asks of sound (`crates/clean/sound`, the audio-transport model): admitted request delivery, resident music/effect progress and timed physical reply publications, built from its spec in the clean room. | `types`, `vector_file` |
| `session` | the session: the scene the game is in, the clock and what the run remembers (`crates/clean/session`), a domain per module: `mode`, the next scene selected by the current scene's handover report (game-mode); `play_time`, elapsed play time and advancement at qualified gameplay opportunities (play-time); `progress`, what the game remembers of a run: the reports that change it, the questions it answers and the room states it picks (run-progress). Each is built from its spec in the clean room. | `types`, `vector_file` |
| `effects` | the room and scene effects (`crates/clean/effects`), three domains as modules: `quake`, room quake duration and phase, quiet-room advancement and displacement (world-quake); `haze`, Ceres backdrop haze fade, intensity and band intents (world-haze), which no crate depends on yet; `palette`, the colour effects: starting and stopping effects, each finished frame's samples, an effect's end or start over, and which write shows (world-palette-effects). Each is built from its spec in the clean room. | `render`, `types`, `vector_file` |
| `shared_random` | the carried random sequence and the value returned by each completed draw. | `vector_file` |
| `render` | the frame in game terms (`crates/clean/render`), shared by every model that draws: `Colour`, `Palette` and `RowColours`, a colour, a palette and a row of one; `light`, the screen's light, blank or lit at a level, and the fade rows that change it (screen-light and every screen's fades); `colour_effects`, runs of colours stepped through timed samples and the places that hold the running ones (world-palette-effects and the scenes' colour effects); `piece`, a sprite piece's offset from its picture's origin; `plane`, the turning plane's pose and its transform (plane); `budget`, the frame's sprite budget and table, where each piece a frame draws goes, the wrap, the cap, the lone sprite past the end and the slots that show nothing (sprite-budget), built from its spec in the clean room. | `types`, `vector_file` |
| `scenes` | the front-end menus and the cut-scenes (`crates/clean/scenes`), a domain per module: `boot`, the console's power-on: the logo brightening, held and dimming, the sound driver's load and the settle until the title (screens-boot); `title`, the title: the load, the skipped opening, the title screen fading in, counting down and left for file select (screens-title); `file_select`, file select: the load, the menu fading in, the cursor, a file chosen and its helmet turning, and the fade to the options menu (screens-file-select); `options`, the options menu: the load, the cursor, the language, the special settings and their dissolves, and start game's hand-offs (screens-options); `playback`, the recorded pad and control handoffs for the intro's battle and discovery (screens-playback); `discovery`, the egg and baby in the played discovery scene, including the hatch, their movement and sounds, sprite order and the cue for page three (screens-discovery); `flashback`, encounter state, Mother Brain, missiles, rings and bursts in the intro's Zebes fight, and the cue for page two (screens-flashback); `intro`, the opening and six pages of intro text, with the dissolves, cues for the played scenes and the handoff to the flight to Ceres (screens-intro); `flight`, the gunship's flight to Ceres, including its views, sprites, flash and the station caption (screens-flight); `arrival`, her arrival at Ceres as a new game begins: the dark wait, the arrival and the fade in up to play (screens-arrival); `explosion`, the Ceres station explosion scene, from the opening wait through the final blank and handoff to flight (screens-explosion); `zebes`, the flight to Zebes, from the station explosion's last cut to the request to load the Landing Site (screens-zebes); `departure`, state and scheduling for the station explosion and flight to Zebes, including their random draws and the run context passed to the Landing Site load (screens-departure); `blackout`, the Ceres escape elevator's wait, fade to black and handoff after saving (screens-blackout). Each is built from its spec in the clean room. | `render`, `rooms`, `sound`, `types`, `vector_file` |
| `save_files` | Cartridge checks, the three save files and last selection, and the timed saves at Ceres arrival and escape. | `types`, `vector_file` |

The clean crates are the folders of `crates/clean/`, one level deep, each a workspace member
(`crates/clean/*`). Every one but `types` is an area crate
([MODEL §1 decision 43](../docs/architecture/MODEL.md#1-the-goal-and-what-is-exact)), and a new
one needs a design issue Jim approves. A domain is a module of its area crate, which the `crate`
of its `[[model]]` entry in `docs/architecture/domains.toml` names; with no `crate`, the crate
is the domain's name with dashes as underscores (`save_files`, `shared_random`). Each domain
keeps its own spec, its own vector file and its own test targets, `tests/<domain>_spec.rs` and
`tests/<domain>_vectors.rs` with the domain's dashes as underscores, or tests/spec.rs beside its
vector test in a crate that holds one domain under its own name. The shared types are `types`.

The dependency column lists direct workspace dependencies, including optional, build and test
dependencies. The `crate-rules` suite compares the table with Cargo metadata. A separate
importer will prepare the [startup cache](../docs/architecture/assets.md#6-loading-at-runtime).
The `oracle` binary dispatches independently through
`oracle::cli`. The line compositor returns with D17's window; see the
[post-M0 window work](https://github.com/JimLundin/sm-decomp/issues/495) for presentation.

The table lists workspace packages only. A clean crate may also take the registry crates of
`tools/cleanroom/allowed_deps.txt` (MODEL §1 decision 12), and an engine or verification crate
inherits the same exact version from the root `[workspace.dependencies]` where its types cross the bridge: `game` and `verify` depend
on `enum-map` because the progress model's tables are `EnumMap`s.

`data`, `game` and `app` are the engine. Every new crate takes the workspace lint
set in the root `Cargo.toml` (PRINCIPLES K5, K7, K8); `game` also denies float arithmetic.

`deny.toml` sets dependency restrictions. `cargo deny check bans` enforces them so `data`, `game`
and `app` cannot reach `import`. The source rules of
[§4.2](../docs/architecture/ARCHITECTURE.md#42-dependency-rules-checked-in-ci) are the workspace
lints (no `cfg(verify)`, `#![feature]` or `allow`) and `crate-rules` (no probe or
observer in the engine, no SNES address literal in `game` or `app`, no `expect` in
the engine, no routine-label names, and `Colour` declared only by `render` and game's
video state). The Rust runner's lint unit runs the lints, and the `crate-rules` suite
the crate rules.

The Rust runner's duplication unit uses jscpd to flag new Rust clones against
origin/main. The following suites also read what a change adds since that base.
[`copies BASE`](../tools/src/sm_tools/ci/core/copies.py) refuses a block of lines added to
`game`'s non-test code that `verify` or `import` holds.
[`literals BASE`](../tools/src/sm_tools/ci/core/literals.py) refuses a numeric literal added
to `game`'s production code unless [its ledger](../tools/ledgers/literals.toml) lists it.
The ledger only shrinks. Production behaviour comes from a clean round through the observer.
[`game-boundary BASE`](../tools/src/sm_tools/ci/core/game_boundary.py) refuses a module
added to `game` outside its platform (the content loader, the loop runner, the encoders and the
outputs) and a decision added to a module outside it, against
[its ledger](../tools/ledgers/game_boundary.toml), which only shrinks. Both run from `tools/`
(`uv run --locked --project tools game-boundary origin/main`), and `--write` rewrites the ledger.
[`design BASE`](../tools/src/sm_tools/ci/core/design.py) holds three measures of the engine's
shape to [its ledger](../tools/ledgers/design.toml), which only shrinks
([MODEL §1 decision 45](../docs/architecture/MODEL.md#1-the-goal-and-what-is-exact)): the
wrapping arithmetic and sign casts in each clean model, the fields and variants of the frame
owner's `State`, `Content`, `Outputs` and `Fault`, and the modules under `scenes`, game's
`production` and `verify`'s `replay`. It runs the same way, and `--write` rewrites the ledger.
[`mechanisms BASE`](../tools/src/sm_tools/ci/core/mechanisms.py) holds
[the shared-mechanism list](../docs/cleanroom/MECHANISMS.md), which every implementer
reads, to the modules of `types`, `render`, `actors` and `collision`; its domain modules only
shrink.

Cargo checks registry downloads against the checksums in `Cargo.lock`.
[`deny.toml`](../deny.toml) lists the versions permitted to run a build script; a workspace
crate's build.rs is not among them, so the `deny` suite refuses it.
