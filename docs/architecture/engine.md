# The engine's shared mechanisms

The engine grows by adding rows to shared mechanisms. A new screen, boss, weapon or sound is rows
of the mechanisms below, read by code that already exists. This document names each mechanism:
what it holds, where it lives, what it replaces, and the issue that builds it. It sits under
[ARCHITECTURE](ARCHITECTURE.md) and follows [MODEL §5](MODEL.md#5-how-the-work-is-planned):
work is planned by mechanism.

Jim approved these designs on 2026-11-30, within the runtime pack rule of
[§3](#3-looks-and-sounds-load-at-runtime). Their proposals are the design reviews under the
[#1170](https://github.com/JimLundin/sm-decomp/issues/1170) umbrella. A mechanism marked
**planned** is approved and not on `main` yet; its issue builds it. Paths marked (planned) don't
exist yet. The mechanisms on `main` are [MECHANISMS](../cleanroom/MECHANISMS.md), which every
implementer's export carries; the round that lands a planned one adds its row there, and its
entry here becomes landed.

## 1. How a spec and a change use this list

- **A spec states its shape as rows.** A spec whose quantities or schedules have a shape in the
  last column of [§2](#2-the-mechanisms) states them as rows of that mechanism
  and names the entry. Before the mechanism lands, the spec names the entry and its issue, and
  the round that builds it takes the rows.
- **The spec gate checks it.** The adversary reads this list in the spec gate's design fit
  ([adversary step 6](../../.agents/skills/adversary/SKILL.md#gate-a-spec)). A spec that brings
  its own version of a listed shape uses the shared mechanism or cites an approved design issue,
  and otherwise gets DESIGN DECISION.
- **A new shape comes through a design issue.** A shape that no entry covers, and that a second
  domain needs, gets a design issue with its proposal, under the umbrella of the
  [whole-engine design review](../cleanroom/PROCESS.md#whole-engine-design-review). Jim approves
  the proposal, and its entry is added here as planned in the same change.
- **The landing measures it.** The clone check refuses a block the engine holds in more places
  than `main` does. When the engine grows, the land tool asks for the feature or the readability
  gain those lines buy ([PROCESS](../cleanroom/PROCESS.md#a-round), step 11).

## 2. The mechanisms

| Mechanism | What it holds | Lives in | Issue | Status | A spec has it when it has |
| --- | --- | --- | --- | --- | --- |
| Instruction lists, `Program<F>` | the steps an actor or scene runs: show, hold, repeat, signal, spawn, end | `types::program` | #1178, #1179, #1180, #1155 | landed | a script, animation track, frame list, typing effect or scripted reaction it steps itself |
| The screen's light, `render::light` | the screen's level, blank or lit, and the fade rows that change it | `render::light` | #1181 | landed | a fade counter, a level or brightness type, or a fade-in or fade-out stage |
| Sprite pieces and the draw list, `render::sprite` | pieces, figures and their boxes, each request's clip, the frame's order of layers and the counted draw | `render::sprite` | #1161, #1176, #1440 | planned; spec [sprite-draw-list](../behaviours/sprite-draw-list.md) | its own sprite piece, offset, clip test, draw order or sprite count |
| The cut and what follows it, `types::cut` | a cut, what comes after it, and the count of finished frames | `types::cut` | #1161 | planned | a "frame finished" flag or a finished-frame counter |
| A wait in frames, `types::wait` | when a countdown runs out, using a checked range for its count | `types::wait` | #1161, #1216 | planned | a countdown with the same expiry rule |
| Checked ranges, `Bounded<Storage, MIN, MAX>` | the checked number behind a domain quantity | `types::bounded` | #1216 | landed | a scalar with its own range check |
| The HUD's inputs, `types::hud` | what the HUD reads each frame: energy, reserve, ammunition, status | `types::hud` | #1161 | planned | a copy of the HUD's inputs |
| Actor slots, `Slots<P>` | the slot store of one actor family and its spawn and despawn rule | `actors` | #1177 | planned | a slot store, pool or spawn list |
| The actor turn, `ActorTurn` | one actor's turn and its result: touches, shakes, sounds | `actors` | #1177 | planned | a turn method, result struct or fold per actor kind |
| Phase tables, `types::phase` | a chain of phase rows: what each plays and when it exits | `types::phase` | #1175 | planned | a stage or phase enum with its own stepper, or a count per phase |
| Sound cues, `CueKey` and the cue bank | a cue's key, and its group, protection and clip as a bank row | `types::cue`, `sound::audio` | #1173 | planned | a sound enum, channel or queue number, or a per-sound allowance |
| The music request, `MusicRequest` | a change of music and its delay, the requests waiting, and the reply `MusicReply`; spec [audio-music-request](../behaviours/audio-music-request.md) | `sound` | #1438 | planned | its own music request, delay or "track waits" reply |
| Her supplies, `Supplies` | energy capacity, the reserve and each ammunition's count and capacity | `types::supplies` | #1138 | landed | a copy of her energy, a count and capacity pair, or an ammunition or selection enum |
| Sets of her poses, `PoseSet` | a set of poses, matched on each of a pose's parts | `types` | #1174 | planned | a pose matcher or a table of pose classes |
| Her dress, `Dress`, and the medium, `Felt` | her suit and spin from her items, and the medium as her suit feels it | `types::dress`, `types::medium` | #1172 | planned | its own suit or spin from items, or a liquid table |
| The plane's transform, `render::plane` | the rotated and zoomed plane's pose and its transform | `render::plane` | #1182 | landed | a rotate-and-zoom matrix, a sine table or a plane pose type |
| Collision boxes and overlap rules, `collision` | boxes, edges and the three overlap rules; `Hitbox` stays in `types` | `collision` | #1176 | planned | its own hitbox, contact box table or overlap test |
| The weapon table, `WeaponRow` | each beam, missile and bomb as a row with its motion | `types::weapons` | #1171 | planned | a fire, flight or burst function per weapon, or a match on the weapon's kind |
| The behaviour catalogue, read from the spec | the behaviour entries, read from the spec by one test per crate | `vector_file::spec` | #1183 | landed | a catalogue struct of its own |
| The State codec, `canonical` | every State's bytes, through serde | `canonical` | #1192 | landed | a codec, shape pin or field diff of its own |
| The world state, `World` | every domain's State in one struct, admitted with a selection of systems | `game::world` | #1193, #1194, #1195 | planned | a State per scope, or one domain's State held again in each scene |
| Imported content, `Content` | the imported rows, one shape per kind: colour, cell, registry | `data::assets` | #1197 to #1203 | planned | its own colour, tilemap cell, registry or content set |

### Instruction lists: `Program<F>` (#1178)

- **Lives in** `types::program`, `crates/clean/types/src/program.rs`. A family's rows go
  in its domain's own crate.
- **Holds** a list of `Step<F>` (show, go to, repeat, signal, spawn, a family step, end), the
  `Cursor` that walks it, and `run`, which steps one frame.
- **Replaces** 16 interpreters written by hand. Nine are actor lists: the blocks' reactions, the
  shaft door, the palette effects, the enemy effects, and Ridley's doors, roar and take-off, baby,
  vent and pad. Seven are scene scripts: the intro, the flight label, the vortex, the discovery,
  the explosion's bursts, the flashback's animation and the warning's typing. About -760 lines.
- **Rounds after it:** the screens' scripts as rows (#1179), each screen's stage machine as a
  timeline (#1180) and the enemies and room actors as one table (#1155).

### The screen's light: `render::light` (#1181)

- **Lives in** `crates/clean/render/src/light.rs`.
- **Holds** `ScreenLight`, the screen's level, blank or lit; `FadeRow`, one fade's pace and end;
  and `fade`, which steps the light by a row. The observer's `ScreenFades` entry in
  `docs/behaviours/screen-light.md` states the rule, and each screen's spec cites its
  rows.
- **Replaces** ten fade copies (boot, title, file select, options, arrival, intro, flight, Zebes,
  explosion, blackout), six light types, six level types and seven fade counters, with the
  old `types` brightness module (now deleted) and the light half of `power_on.rs`. About -950 lines.

### Sprite pieces, the cut, a bounded wait and the HUD's inputs: four modules (#1161)

- **Lives in** `render::sprite`, beside the sprite budget and `render::piece`'s offset, and three
  modules of `types`: `cut`, `wait` and `hud`, added by one round.
- **`render::sprite`** holds the draw list that
  [sprite-draw-list](../behaviours/sprite-draw-list.md) states (#1440): `SpritePiece`,
  `SpriteFigure`, the request `SpriteDrawRequest` with its clip `SpriteClip`, the frame's order
  `SpriteFrameOrder` and the counted frame `SpriteFrame`. #1176 adds a figure's boxes and figures
  of parts. It replaces the flight's, the explosion's and Ridley's piece types, appearance's
  `BodyObject`, the HUD's `FigurePieces`, each domain's own draw order and game's `SpriteDraw`.
- **`types::cut`** holds `Cut<P>`, `NextCut` and `FinishedFrames`, in place of six copies of the
  finished cut and four finished-frame counters.
- **`types::wait`** holds the countdown rule for waits that run out at their minimum. Its count
  uses the [shared range check](#checked-ranges-1216). Samus's protection uses the same range
  check and keeps its own rules for granting and spending frames.
- **`types::hud`** holds what the HUD reads each frame, built on `Supplies`, in place of game's
  three mirrors and four rebuilds of it.
- About -1,300 lines in all.

### Checked ranges (#1216)

`types::bounded::Bounded<Storage, MIN, MAX>` checks an inclusive range with a constant
constructor and getter. A range must be ordered and fit its storage. Named constants and
decoding use the same bounds. Domain types keep their units, operations and existing byte,
word or positive-word storage. The shared checked predecessor returns no value at the
minimum. Each domain decides what happens at its limit.

The first use covers program hold frames and repeat counts, Ridley's door wait, brightness
levels, levels per fade step, the fade count, the options dissolve block size and Samus's
protection frames. It takes the range check from the wait design in #1161. The other #1161
modules and the title fade have separate rounds.
The [room asset design](assets.md#31-the-world-rooms-versions-levels-doors-af1)
keeps its door and shape keys as words. The original's door and slope marks supply seven-bit
and five-bit keys when imported. A live door cell holds a room-local `DoorPlace`. A live
slope cell holds its resolved `TerrainGeometry` and its flag. Checkpoints keep the live cells.

### Actor slots and the actor turn: `Slots<P>` and `ActorTurn` (#1177)

- **Lives in** the area crate `actors` (crates/clean/actors, #1441), beside the families that
  use it. Each family is a module of `actors`, such as the station's in `actors::ceres`, so a
  room's mixed population is one plain-data store in one slot order.
- **Holds** `Slots<P>`, one family's store with its `Pool` rule for taking and freeing a slot,
  and `ActorTurn<A>`, one actor's turn with what it touched, shook and sounded, which
  `take_turns` folds over the family.
- **Replaces** Ridley's actor list with its five result structs and folds, game's slot and clock
  code for the station, and four more slot stores: the blocks' places, the effect slots, the
  colour effects' places and the missile exhaust. About -530 lines.
- **Open:** whether a new actor takes the lowest free slot or goes after the last one. The
  observer settles it in docs/behaviours/actor-slots.md (planned) before the first Zebes enemy
  round.

### Phase tables: `types::phase` (#1175)

- **Lives in** crates/clean/types/src/phase.rs (planned), beside `types::program`. A boss's rows
  are constants in its own crate.
- **Holds** a `Chain` of `Row<C>`: what each phase plays and its `Exit` (after a count, when a
  condition holds, when its program or motion ends, or at a hand-over to concrete physics).
- **Replaces** Ridley's phase stepper and its count types (`RemainingTurns`, `ReadyWait`,
  `RoarWait`), `GetawayState`, `WarningPhase` and `ShaftOverlayPhase`. It adds about 110 lines on
  Ceres alone and pays back through #1180's 16 stage enums and the Zebes bosses.

### Sound cues: `CueKey` and the cue bank (#1173)

- **Lives in** crates/clean/types/src/cue.rs (planned) for `CueKey`, `Offer` and the registry
  of cue names, and `sound::audio` for the bank's `CueRow`: a cue's group, protection and clip.
- **Holds** one key per cue and one bank row per key. A producer offers a cue with its allowance;
  a cue the bank lacks joins no queue.
- **Replaces** `CueId`, `CueAllowance`, `QueueAllowance`, the root's `SoundIdentity`,
  `SoundLibrary` and `SoundRequest`, eleven producers' sound types and game's cue picking. About
  -160 lines.

### Her supplies: `Supplies` (#1138)

- **Lives in** `crates/clean/types/src/supplies.rs`.
- **Holds** `Supplies`: her energy capacity, the `Reserve` and a `Stock` (count and capacity)
  for each `Ammo`. `player::health` owns her current energy, and the run owns `Supplies`.
- **Replaces** the 3 to 5 holders of each of energy, capacity, reserve and ammunition, six energy
  shapes, three ammunition key enums, four selection types and three reserve modes. About -250
  lines.

### Sets of her poses: `PoseSet` (#1174)

- **Lives in** `player::pose`, beside `Pose`, in `crates/clean/player/src/pose.rs`.
- **Holds** a set of poses as a `Part<T>` per part of a pose: any, one of, or any but.
- **Replaces** movement's pose classes, appearance's starting-clip matchers and
  `StandingLook::from_pose`. About -50 lines.

### Her dress and the medium: `Dress` and `Felt` (#1172)

- **Lives in** crates/clean/types/src/dress.rs (planned) and
  crates/clean/types/src/medium.rs (planned). The observer's entries `HerDress` and
  `FeltMedium` go in docs/behaviours/samus-dress.md (planned).
- **Holds** `Dress::of`, her suit and spin from her items, and `Felt::of`, the medium as her suit
  feels it: air, or a liquid felt bare or shielded.
- **Replaces** four suit types and five places that work out the suit, the spin kind written four
  times, data's `Dress` and `SpinSprite`, and appearance's `Liquid`. About -114 lines now; the
  medium adds about 55 with the first liquids round.

### The plane's transform: `render::plane` (#1182)

- **Lives in** `crates/clean/render/src/plane.rs`. The observer's `PlaneTransforms`
  entry goes in `docs/behaviours/plane.md`.
- **Holds** `PlanePose` (angle and zoom) and `transform`, which gives the plane's matrix.
- **Replaces** flight's and Zebes' copies of the rule, game's conversion for the explosion, and
  three pose types. About -190 lines.

### Collision boxes and overlap rules: `collision` (#1176)

- **Lives in** the area crate `collision` (crates/clean/collision, #1441), which depends on
  `types` only and keeps no State. `Hitbox` stays in `types`, because `types::World` names it
  for the solid actors movement reads. Contact with the room's cells stays on `types::World` and
  `tilemap`; `collision` covers body against body.
- **Holds** `Edges`, `FigureBox` and the three overlap rules: radii that overlap, radii that
  overlap across the wrap, and edges that touch; the gate that says who can be touched; the
  first overlapping shot; and one hit on her per frame. The turn loop in `actors` calls them for
  each actor in turn order. The entries are in [contact](../behaviours/contact.md).
- **Replaces** `collision`'s `Centre`, `Radii` and `ContactBox`, the tail's `within`,
  `reach.rs` and `BOX_RADIUS`, and with #1161's figures, Ridley's art types. About -260 lines.

### The weapon table: `WeaponRow` (#1171)

- **Lives in** `crates/clean/types/src/weapons.rs` for the rows, and
  `crates/clean/projectiles/src/domain.rs` for the content the model reads.
- **Holds** a `WeaponRow` per beam, missile and bomb, with its `Motion`. A new weapon on an
  existing motion is one row.
- **Replaces** separate firing, flight, collision and trail code for beams and missiles, the
  matches on the shot's kind at 9 sites, the two content conversions and `MissileSupply`. About
  -310 lines.

### The behaviour catalogue, read from the spec (#1183)

- **Lives in** `crates/vector_file/src/spec.rs`, which the binary doesn't link, with `Kind`,
  `Switch` and `Checked`. Each clean crate's tests/spec.rs checks every entry as its spec says.
- **Holds** nothing in the engine: the spec's `### Id` entries are the catalogue.
- **Replaced** 37 `Behaviour` catalogues, with 518 rows, and seven spec parsers, when #1183
  landed. A spec's entries are the catalogue; no crate keeps a copy.

### The State codec: `canonical` (#1192)

- **Lives in** `crates/canonical/src/lib.rs`, cut down to `to_bytes`, `from_bytes` and
  `DecodeError` over serde.
- **Holds** the one encoding of every State, for saves, the content cache and packs.
- **Replaces** the `Canonical` derive, its trait and `Schema`, `Model<P>`, shape tracing, the
  field diff and game's 37 shape pins. About -1,900 lines.

The codec relies on the type's serde field order. A checkpoint is the encoded State. Integers
have fixed widths and use little-endian byte order. Booleans and `Option` use one-byte tags
with values 0 and 1. An enum has a one-byte tag in declaration order followed by its fields.
Sequences and maps start with a `u32` count. Structs, tuples and arrays write fields without a
count, and `Box` writes its contents directly.

`to_bytes` returns empty bytes if Serde refuses the value or skips a field. `from_bytes`
rejects that result for types that require bytes. It consumes exactly one value and rejects
trailing bytes, an incomplete value, an unknown tag or boolean byte, and a type's own refusal.

### The world state: `World` (#1193)

- **Lives in** `crates/game/src/world.rs` (planned).
- **Holds** every domain's State as one optional field each, the game's mode, and the selection
  of systems a case admits.
- **Replaces** `Scope`, `ProductionSeed`, `AdvanceInput`, `ProductionOutputs`, `OwnedState`,
  `entries.rs` and the scope wrappers. About -1,030 lines.
- **Rounds after it:** the game's mode and its hand-ons as a clean model (#1194), in a clean
  crate not yet named, and each domain held once across scenes (#1195).

### Imported content: `Content` (#1197 to #1203)

- **Lives in** `data::assets`: the shared shapes in `data::assets::art`, one `Registry<K>` in
  `data::assets::registry`, and one `Content` with a field per kind.
- **Holds** the imported rows the engine reads, each kind in one shape.
- **Replaces** the decoders inside `data` (#1197, #1198), the second importer of her rows (#1199),
  content assembled more than once (#1200), three colours, five tilemap cell decoders and several
  registry shapes (#1201), and `import`'s readers and frame-list walkers (#1202, #1203).

## 3. Looks and sounds load at runtime

Jim, 2026-11-30: sprites and music load at runtime, and a player may change them in game. That
is [D15](ARCHITECTURE.md#3-decisions-at-a-glance)'s packs as a product feature. Every mechanism
above keeps these rules:

1. **Looks and sounds are content rows.** The app reads them at runtime, from the content cache
   and any pack. Code holds none of them as constants.
2. **Stable names outside.** A pack names cues, music, figures and art by their registry names.
   The dense keys, such as `CueKey`, exist only inside a running game.
3. **A look pack swaps only what shows and what is heard.**
   - A figure's boxes are gameplay, keyed to the figure in the game's content. A pack may
     replace the pieces and keeps the boxes (#1176).
   - A pack may replace a program's `Shows` payloads and keeps its steps, holds, signals and
     family steps (#1178).
   - A pack may replace a weapon's art and keeps its row values (#1171).
   - A sprite's look `L` and its piece geometry are pack content (#1161).
4. **One startup path.** A separate importer writes the content cache, and is its authority. The
   app reads the cache and the packs through one loader, with the one codec that saves use
   (#1192), as [assets §6](assets.md#6-loading-at-runtime) says.
5. **Pack choice is a setting.** It is not part of `World` or of the save. A switch of packs
   happens at a safe point between frames.
6. **The in-game options for packs come later.** Each design above allows them; no round builds
   them yet.
