# Crates

The rebuild's crates, as planned in
[ARCHITECTURE §4](../docs/architecture/ARCHITECTURE.md#4-packages-and-ownership) (D1).

| Crate | Owns | Workspace dependencies |
| --- | --- | --- |
| `data` | Imported records, IDs and platform types. | `audio_transport`, `canonical`, `samus_appearance`, `screens_explosion`, `screens_flight`, `screens_intro`, `types`, `world_blocks`, `world_intro_rooms` |
| `game` | production admission, complete owned clean State, concrete selected recipes and their adapters. No pixels, samples, files, devices or addresses. | `audio_transport`, `boss_ceres_ridley`, `canonical`, `data`, `enemy_interactions`, `game_mode`, `shared_random`, `game_sprite_budget`, `game_time`, `interface_hud`, `run_progress`, `samus_appearance`, `samus_health`, `samus_intro_entry`, `samus_intro_turns`, `samus_movement`, `save_files`, `screens_arrival`, `screens_blackout`, `scenes`, `screens_departure`, `screens_discovery`, `screens_explosion`, `screens_file_select`, `screens_flashback`, `screens_flight`, `screens_intro`, `screens_options`, `screens_playback`, `screens_title`, `screens_zebes`, `types`, `weapons_projectiles`, `world_blocks`, `world_camera`, `world_doors`, `world_intro_rooms`, `world_landing_load`, `effects`, `world_shaft_entry` |
| `app` | `super-metroid` currently returns `UnsupportedPowerOn`. Application admission and effect delivery are the target. | `data`, `game` |
| `import` | the importers ([assets.md §5](../docs/architecture/assets.md#5-the-importers)): the only code that knows the ROM's layout of the content it writes, into `data`'s formats, and the content cache, which it writes with the shared codec ([assets.md §6](../docs/architecture/assets.md#6-loading-at-runtime)). `game` never reaches it. | `canonical`, `data`, `samus_appearance`, `screens_intro`, `types`, `world_blocks` |
| `oracle` | the lsnes adapter, seeds, the record cache writer and the cache checker. It re-exports `oracle_record` as `oracle::record`. | `data`, `oracle_record` |
| `oracle_record` | `FrameRecord` and the types in it, the lsnes raw record decoder, the wait sites, the pad file reader, the record cache reader, the oracle lock's reader and the movies' room-seed tables, with no emulator, so `verify` reads records without `oracle`. | none |
| `verify` | Independent record and input admission, observation projections and the indexed production replay runner, its baseline and the `replay` command. It imports ROM content and uses the shared codec and model types to compare State. | `audio_transport`, `boss_ceres_ridley`, `canonical`, `data`, `enemy_interactions`, `game`, `game_time`, `import`, `interface_hud`, `oracle_record`, `run_progress`, `samus_appearance`, `samus_health`, `samus_intro_turns`, `samus_movement`, `save_files`, `screens_arrival`, `screens_blackout`, `scenes`, `screens_departure`, `screens_discovery`, `screens_explosion`, `screens_file_select`, `screens_flashback`, `screens_flight`, `screens_intro`, `screens_options`, `screens_playback`, `screens_title`, `screens_zebes`, `shared_random`, `types`, `weapons_projectiles`, `world_blocks`, `world_camera`, `world_doors`, `world_intro_rooms`, `effects`, `world_shaft_entry` |
| `tools` | Project reports, clean-room tools and repository checks. | `verify` |
| `canonical` | the one binary codec of every State and `data` type, over serde: `to_bytes`, `from_bytes` and `DecodeError` (MODEL §1 decision 29). Its own crate so `data` uses it without depending on `game`. | none |
| `vector_file` | a clean model's vector file, which its vector test reads when it runs: the file `SM_VECTOR_FILE` names, or else `scenarios/vectors/<domain>.toml` (MODEL §4), and `vector_file::spec`, the one reader of a behaviour spec's entries, which each clean model's tests/spec.rs holds to the names its vectors cite (MODEL §3). Only the clean models' tests depend on it. | none |
| `types` | the clean room's shared domain types (`crates/clean/types`, MODEL §5): `P.S` quantities, poses, cells, the `World` trait. No address or original name. | none |
| `samus_movement` | Samus moving through the world (`crates/clean/samus_movement`), built from its spec in the clean room. | `types`, `vector_file` |
| `world_blocks` | the blocks that break and come back, and the scroll cells (`crates/clean/world_blocks`): the places reactions run in, their scripts, the starts by family and the room's stand-ins, built from its spec in the clean room. | `types`, `vector_file` |
| `world_camera` | the camera following Samus (`crates/clean/world_camera`), built from its spec in the clean room. | `types`, `vector_file` |
| `interface_hud` | the HUD (`crates/clean/interface_hud`): the status bar, the selected item and the mini-map, built from its spec in the clean room. | `types`, `vector_file` |
| `run_progress` | what the game remembers of a run (`crates/clean/run_progress`): the reports that change it, the questions it answers and the room states it picks, built from its spec in the clean room. | `types`, `vector_file` |
| `samus_appearance` | her animation's timing (`crates/clean/samus_appearance`), part 1 of how Samus looks: the clip's steps, the pose's start, her moves' writes and the run's boost stages, built from its spec in the clean room. | `types`, `vector_file` |
| `weapons_projectiles` | the uncharged power beam (`crates/clean/weapons_projectiles`): firing, inherited motion, contact, lifetime and picture intents, built from its spec in the clean room. | `types`, `vector_file` |
| `enemy_interactions` | ordinary power-shot contact with single-box Ceres doors (`crates/clean/enemy_interactions`): stateless eligibility, overlap and stable shot consumption, built from its spec in the clean room. | `vector_file` |
| `boss_ceres_ridley` | Ceres door behaviour (`crates/clean/boss_ceres_ridley`). | `types`, `vector_file` |
| `world_doors` | Admitted door travel (`crates/clean/world_doors`). | `types`, `vector_file` |
| `audio_transport` | admitted request delivery, resident music/effect progress and timed physical reply publications (`crates/clean/audio_transport`), built from its spec in the clean room. | `types`, `vector_file` |
| `game_mode` | The next scene selected by the current scene's handover report. | `types`, `vector_file` |
| `game_time` | elapsed play time and advancement at qualified gameplay opportunities. | `types`, `vector_file` |
| `samus_health` | current energy, periodic loss and low-energy warning requests. | `types`, `vector_file` |
| `effects` | the room and scene effects (`crates/clean/effects`), three domains as modules: `quake`, room quake duration and phase, quiet-room advancement and displacement (world-quake); `haze`, Ceres backdrop haze fade, intensity and band intents (world-haze), which no crate depends on yet; `palette`, the colour effects: starting and stopping effects, each finished frame's samples, an effect's end or start over, and which write shows (world-palette-effects). Each is built from its spec in the clean room. | `types`, `vector_file` |
| `shared_random` | the carried random sequence and the value returned by each completed draw. | `types`, `vector_file` |
| `game_sprite_budget` | the frame's sprite table (`crates/clean/game_sprite_budget`): where each piece a frame draws goes, the wrap, the cap, the lone sprite past the end and the slots that show nothing, built from its spec in the clean room. | `types`, `vector_file` |
| `world_landing_load` | the Landing Site load after the flight to Zebes (`crates/clean/world_landing_load`): Crateria's selection, the blank view, the landed view's settings and prepared maps, and the HUD and sprite uploads up to `Ready`, built from its spec in the clean room. | `types`, `vector_file` |
| `scenes` | the front-end menus and the cut-scenes (`crates/clean/scenes`), one domain as a module: `boot`, the console's power-on: the logo brightening, held and dimming, the sound driver's load and the settle until the title (screens-boot). Each is built from its spec in the clean room. | `types`, `vector_file` |
| `screens_arrival` | her arrival at Ceres as a new game begins: the dark wait, the arrival and the fade in up to play. | `types`, `vector_file` |
| `screens_title` | the title (`crates/clean/screens_title`): the load, the skipped opening, the title screen fading in, counting down and left for file select, built from its spec in the clean room. | `types`, `vector_file` |
| `screens_file_select` | file select (`crates/clean/screens_file_select`): the load, the menu fading in, the cursor, a file chosen and its helmet turning, and the fade to the options menu, built from its spec in the clean room. | `types`, `vector_file` |
| `screens_options` | the options menu (`crates/clean/screens_options`): the load, the cursor, the language, the special settings and their dissolves, and start game's hand-offs, built from its spec in the clean room. | `types`, `vector_file` |
| `screens_playback` | The recorded pad and control handoffs for the intro's battle and discovery (`crates/clean/screens_playback`). | `types`, `vector_file` |
| `samus_intro_entry` | Samus's creation for the played intro scenes and the application of the intro's equipment loan and return. | `types`, `vector_file` |
| `samus_intro_turns` | Samus's pose history and visible actions during and after recorded control in the intro fight. | `types`, `vector_file` |
| `save_files` | Cartridge checks, the three save files and last selection, and the timed saves at Ceres arrival and escape. | `types`, `vector_file` |
| `screens_blackout` | The Ceres escape elevator's wait, fade to black and handoff after saving. | `types`, `vector_file` |
| `screens_departure` | State and scheduling for the station explosion and flight to Zebes, including their random draws and the run context passed to the Landing Site load. | `types`, `vector_file` |
| `screens_discovery` | The egg and baby in the played discovery scene, including the hatch, their movement and sounds, sprite order and the cue for page three. | `types`, `vector_file` |
| `screens_explosion` | The Ceres station explosion scene, from the opening wait through the final blank and handoff to flight. | `types`, `vector_file` |
| `screens_flashback` | Encounter state, Mother Brain, missiles, rings and bursts in the intro's Zebes fight, and the cue for page two. | `types`, `vector_file` |
| `screens_flight` | The gunship's flight to Ceres, including its views, sprites, flash and the station caption. | `types`, `vector_file` |
| `screens_intro` | The opening and six pages of intro text, with the dissolves, cues for the played scenes and the handoff to the flight to Ceres. | `types`, `vector_file` |
| `screens_zebes` | The flight to Zebes, from the station explosion's last cut to the request to load the Landing Site. | `types`, `vector_file` |
| `world_intro_rooms` | The collision grids and Samus's placement for the intro's fight and discovery rooms. | `types`, `vector_file` |
| `world_shaft_entry` | The passage, collision cells and first view when Samus enters the Ceres escape shaft, and the view when she leaves. | `types`, `vector_file` |

The clean crates are the folders of `crates/clean/`, one level deep, each a workspace member
(`crates/clean/*`). A model's package is its domain's name with dashes as underscores, and the
name starts with the domain's area (`docs/architecture/domains.toml`): samus, weapons, world,
enemy, boss, interface, run, screens or audio. A crate that holds several models as modules
(`effects`, `scenes`) takes its own name and is named by the `crate` of each model's `[[model]]` entry there, and each of those domains keeps its
own spec, its own vector file and its own test targets, `tests/<domain>_spec.rs` and
`tests/<domain>_vectors.rs` with the domain's dashes as underscores. The shared types are `types`.

The dependency column lists direct workspace dependencies, including optional, build and test
dependencies. `cargo checks crate-rules` compares the table with Cargo metadata. A separate
importer will prepare the [startup cache](../docs/architecture/assets.md#6-loading-at-runtime).
The `tools` binary requires `engine-cli`, which enables `verify` and `oracle` among workspace
packages. The `oracle` binary dispatches independently through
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
lints (no `cfg(verify)`, `#![feature]` or `allow`) and `cargo checks crate-rules` (no probe or
observer in the engine, no SNES address literal in `game` or `app`, no `expect` in
the engine, and no routine-label names). The Rust runner's lint unit runs the lints, and the
`crate-rules` suite the crate rules.

The Rust runner's duplication unit uses jscpd to flag new Rust clones against
origin/main. The following suites also read what a change adds since that base.
[`cargo checks copies BASE`](tools/src/bin/checks/copies.rs) refuses a block of lines added to
`game`'s non-test code that `verify` or `import` holds.
[`cargo checks literals BASE`](tools/src/bin/checks/literals.rs) refuses a numeric literal added
to `game`'s production code unless [its baseline](tools/src/bin/checks/literals.toml) lists it.
The baseline only shrinks. Production behaviour comes from a clean round through the observer.
[`cargo checks game-boundary BASE`](tools/src/bin/checks/game_boundary.rs) refuses a module
added to `game` outside its platform (the content loader, the loop runner, the encoders and the
outputs) and a decision added to a module outside it, against
[its baseline](tools/src/bin/checks/game_boundary.toml), which only shrinks.
[`cargo checks mechanisms BASE`](tools/src/bin/checks/mechanisms.rs) holds
[the shared-mechanism list](../docs/cleanroom/MECHANISMS.md), which every implementer's export
carries, to the modules of `types`; its domain modules only shrink.

Cargo checks registry downloads against the checksums in `Cargo.lock`.
[`deny.toml`](../deny.toml) lists the versions permitted to run a build script; a workspace
crate's build.rs is not among them, so the `deny` suite refuses it.
Clean-room exports take their locked sources along for offline builds.
