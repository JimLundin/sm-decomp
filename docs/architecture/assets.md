# Assets: our own formats, imported from the ROM

MODEL §1 decision 4: every content type the engine and the runtime load gets a format of our
own that names things by what they are, and an importer at the edge reads the ROM's layout once
and writes it. Decision 6: the formats look like what a developer of a 2D pixel-art game
expects: tile sheets, palettes, sprite sheets with animation clips, tile maps with object layers
(Tiled's shape), timelines, a sound bank. The assets come from the player's ROM and are never
committed.

Samus's sheet and clips (§4) are in this format today, the blocks' reactions
([world-blocks.md §2](../behaviours/world-blocks.md)) are imported into the blocks model's own
records, the rooms the engine loads come through the world's first records (§3.1), and their
tilesets through the first tileset records (§3.2).
The ROM readers and decoders live in `import`. Some imported records still carry the
original's layout, including block words, PLM populations and Samus's pose tables. Other
content comes from the oracle seed where a scene or room has no importer yet. AF0-AF5 and A3
([domains.md §3](domains.md#3-the-domains), the platform table) bring each family into this
format ahead of the domain that consumes it.

## 1. Principles every format keeps

1. **Named by what it is.** No ROM address, bank, pointer, table index or opcode in a record.
   Identity is a typed id we own (`RoomId`, `DoorId`, `ItemId`, `SpeciesId`, `SoundId`, ...),
   held in a committed registry that the importer assigns at the edge; the registry maps the
   original's places to our ids and holds no ROM bytes, as the pose map does. sm-json-data's
   names and ids (through sm-json-data-rs) are labels attached to our ids, for reading and for
   D26's strats, never the key, so an upstream rename changes only the label table. Inside the
   engine ids are dense (D15). The durable format targets a content fingerprint. The current
   production checkpoint retains the admitted content in memory and checks equality on restore.
2. **One shape per kind of thing** (§2). A new content type reuses a shape before it defines one.
3. **Lossless against what is observed.** Each format has one encoder in `game::exact` to the
   bytes the original puts in VRAM, CGRAM, OAM, WRAM or SRAM. The importer checks
   `encode(import(rom))` against the ROM's bytes for every record it writes and refuses the ROM
   if any differ (decision 15: the importer checks the content's shape); CI runs the check on the
   ci-data ROM. Only what is observed must round-trip: the compressed stream a level came from is
   never observed, so compression is knowledge of the edge alone. Sound is the exception (§3.7):
   it is compared on its timing, the game's sound requests and the sequencer's events, never on
   the original driver's bytes or the audio out.
4. **Quirks are named fields, not hidden layout.** Where the original reads past a record (a
   block past the level, a tile past the tile table, the level's tail in work RAM), the importer
   bakes what the original would read into a named field of the record, and LEGACY lists it. An
   edited record carries those fields with the defaults its own encoder produces.
5. **Program, not code.** Where the original runs a routine named by a pointer (room setup, room
   code, door code, an enemy's AI, a PLM's setup), the format holds an enum variant named by
   behaviour (`RoomRule::ShaftModeSwitch`, `SpeciesKind::CeresDoor`). Every vanilla pointer is
   known, so a pointer the importer doesn't know refuses the ROM; a tolerated invalid value is an
   `Unknown(..)` variant with a LEGACY line (AGENTS.md).
6. **Adjusting content is editing a record**: a room's cells, a sound's notes, a palette's
   colours. Rules and parameters stay in the model and the profile; the boundary is
   [world-blocks.md §2](../behaviours/world-blocks.md)'s: what a script shows, for how long and
   with which sound is content; what starts it and how its steps run are rules.
7. **Hardware formats stay in `exact`.** 4bpp planar tiles, BGR555 words, the OAM layout and the
   tilemap word are hardware encodings: a tile holds indexed pixels, and the planar bytes are
   `exact`'s encoding of them. A record holds a hardware payload only where that is the honest,
   lossless representation. A sample is plain PCM: the importer decodes the ROM's compressed
   samples once, a decode that loses nothing, so no SNES sound format reaches the content.

## 2. The shared shapes (AF0)

| Shape | Holds | A 2D developer recognises | Used by |
| --- | --- | --- | --- |
| `TileSheet`, `Tile`, `TileRef` | 8x8 indexed pixels at a depth of 2, 4 or 8 bits | an indexed PNG cut into 8x8 tiles; an Aseprite tileset | BG graphics, the HUD, pause and font, sprite tiles, Mode 7 characters |
| `Colour`, `Palette`, `PaletteSet` | a BGR555 colour; 16 (or 4) colours; named rows | a .gpl palette | tilesets, Samus's suits, species, the HUD, scenes |
| `Cell`, `Spritemap` | a tile ref, palette row, priority and flips; a list of placed sprites | a tile in a layer; a piece of an atlas frame | everything drawn |
| `SpriteSheet`, `PoseArt`, `Frame` | §4's sheet and its picture records | an Aseprite sheet with tags | Samus. Species, projectiles, sprite objects and cinematic objects have their own picture records. |
| `Figure` | a frame of pieces, each a spritemap at an offset with its hitboxes | an Aseprite frame with slices | extended spritemaps (bosses, multipart enemies) |
| `Grid<T>`, `TileLayer` | a width by height grid, row-major | a Tiled tile layer | levels, collision, backgrounds, the map, scene layers |
| `ObjectLayer<O>` | placed objects: a position and a typed `O` | a Tiled object layer | doors, PLMs, enemies, FX regions, scene objects |
| `Program<F>` (A1) | ARCHITECTURE D13's steps, named by behaviour (show, wait, move, play a sound, spawn, loop, call, end), with family steps per `F` | an animation timeline; a tracker's event list | PLM scripts, enemy lists, projectiles, palette FX, animated tiles, HDMA objects, scenes |
| `LineTable` | per-scanline values: runs of lines and a value | a raster effect table | HDMA objects, Mode 7 per-line matrices, the message box's scroll |
| `SoundBank` | samples, instruments, sequences (§3.7) | a tracker module | music and sound effects |
| `Registry<K>` | our typed ids for one content type, with their labels | asset names in an editor | every keyed record |

`ContentSet` is the whole: every record set, its fingerprint (the digest of its bytes in the
`canonical` codec) and overlays by stable key (D15's packs). A record set's fingerprint is
`data::assets::fingerprint::ContentFingerprint`, which digests the bytes alone. The picture
shapes and the tileset records derive serde's traits today; a record set joins `ContentSet` as
its format gains them.

## 3. The formats

### 3.1 The world: rooms, versions, levels, doors (AF1)

A room is a tile map with tile layers and object layers; its versions (the original's states)
are variants of it that share what they share.

A placed door has a footprint in room cells. Each cell in the footprint refers to the same
door. The door names its exit, which can lead to an arrival in another room. The placement
owns the side the door faces when a rule needs it. The arrival owns the direction of travel
during the transition. Sealing a cell removes door contact at that cell. The other active cells
still select the same exit.

Terrain collision owns slope geometry. A floor or ceiling supplies its depth at each column
and its walk factor. Room loading resolves whether a placed surface is a floor or ceiling and
reverses the column order for a horizontal flip. A stepped block supplies its solid quarters,
mirrored to match its placement. Movement reads the resolved geometry.

The vanilla importer decodes the original door and shape marks, including their flags and
flips. Authored rooms can use a 129th exit and a 33rd shape. Preserve the original game's
observable behavior, including SRAM behavior, and preserve current-build checkpoint
continuation for replay. Earlier project room-cell encodings and checkpoints from earlier
builds have no compatibility requirement.

| Record | Holds |
| --- | --- |
| `World` | the rooms by `RoomId`, the doorways, the topology (D15: leaving through a door is arriving at its partner) |
| `Room` | its id, `MapPlace { area, x, y }`, its size in screens, its scrollers, its versions: conditions in order, then the default |
| `Version` | its condition (progress's own `Condition`), and its level, tileset, music, effects, enemy layer, enemy graphics, object layer, layer 2 motion, scroll map, background, room rule and setup |
| `Level` | the front `TileLayer<BlockCell>`, the back (a layer or a background), and the collision `TileLayer<Collision>` |
| `BlockCell`, `Collision` | a block look and its flips; a block kind with its typed argument, door cells naming a `DoorId` |
| `LevelQuirks` | the bytes past the level the original's lookups reach, named |
| `ScrollMap` | a `Grid<ScrollArea>` per screen, plus the run past the room's screens the original keeps |
| Placed door | its footprint in the source room, its facing side where used, and the exit the footprint selects |
| `Doorway` | its id, destination room and side, arrival (cell, screen, direction of travel, distance, cap), kind (door, elevator, ...), area change and door rule |
| `RoomEffects` | per entrance: liquid, weather, layer blending, palette effects and tile animations to run |
| `Background` | a `TileLayer<Cell>` over the tileset's sheet, with its setup steps |
| object and enemy layers | placed reactions, items, door caps, scroll cells, stations; placed species with their init, and the kill quota |

Of these, `data::assets::world` holds today what the engine reads of a room: `World`, with its
rooms and the `Doorway`s their doors lead through (each names the room it leads into), and
`Room` with its place, size, scrollers and doors, and its versions with the tileset, layer 2
(`Back`), PLMs, enemy graphics, level (the front layer's blocks), scroll areas and setup
(`RoomSetup`) of each; each doorway also names the rule its door runs (`DoorRule`). Ids come from registries: rooms from `world::rooms` (slice 0's room,
Ceres's six and the rooms their doors lead to), doorways from `world::doorways` (every doorway
those rooms' doors lead through), tilesets from `data::assets::tilesets` (those their versions
draw from); `import::world` maps the original's room headers, door headers and tileset indices
to them and builds the records with `import::room`'s decoders. Its doors, conditions and scroll
changes hold no ROM address: a door names its `DoorwayId`, a version's condition is the world's
own `Condition` in progress's terms (a doorway by its `DoorwayId`), and a PLM population names
its scroll change lists by their place in it. The importer refuses a room, doorway, tileset or
boss bit no id stands for, a room setup or door code no `RoomSetup` or `DoorRule` stands for,
a version whose level holds another number of blocks than its room's screens
(`WorldError::LevelSize`), and a version with fewer scroll areas than its room has screens
(`WorldError::ScrollSize`). The engine loads `import::world::LOADED`, slice 0's room and
Ceres's six: their PLMs, doors, levels and scroll areas come from the records; the played run
reads the seed room's level from work RAM and builds each room she enters from the records. The
verifier reads a version's tileset and layer 2 from the records too, and asks the importer
alone where the original keeps a version's state header and scroll change lists, which the
work RAM names by place. The world's `Condition` and progress's stay two types: progress is a
clean-room model whose crate depends only on `types`, so one type would live in `types`, a
change for progress's own round; `game::production::room_loading` maps every variant meanwhile.
Each doorway holds its arrival direction, the view's screen coordinates and an optional speed in
pixels and subpixels per frame. An authored arrival can also supply a fixed-point spawn position.
The passage applies it once at the first placement cut. A negative speed in the source means the
passage supplies its own; zero is an explicit speed. The arrival's view stays screen-aligned;
the passage owns any adjustment for the way she leaves. The importer reads these fields once,
and its checks reconstruct their observed values for every loaded doorway.
Still to come: a doorway's cap, area change and partner; a PLM no model runs keeps its ID and room
argument (`PlmKind::Unmodelled`). The room's State names its tileset by `TilesetId`; the
verifier's decoder takes it from the version's record, as the work RAM keeps no copy of it.

Collision is a second tile layer, not a tile property: in Super Metroid a cell's kind is the
cell's own, not its picture's. Room loading (R2) writes `Level` back into the original's work RAM
image, which encodes to the block words and BTS losslessly.

### 3.2 Tilesets and palettes (AF2)

| Record | Holds |
| --- | --- |
| `Tileset` | its id, a 4bpp `TileSheet`, its block looks (each four `Cell`s), its `PaletteSet`, whether it uses the shared elements |
| `SharedElements` | the common room elements' sheet and block looks, which fill the first blocks of every tileset that uses them |
| `TileQuirks` | the cells a lookup past the table reads |
| `PaletteEffect`, `TileAnimation` | `Program`s (A1) that set colours or show tiles, wait and loop |
| `SamusPalettes` | her palettes by suit, and colour sequences (visor, charge, screw attack, glow, hurt, shinespark) as holds of palettes |

A block look is a 2x2 metatile, as Tiled builds 16x16 tiles of 8x8.

`data::assets::tilesets` holds today the registered tilesets (those the loaded rooms' versions
draw with) as `Tileset` records: a 4bpp `TileSheet`, the block looks, the `PaletteSet` and
whether it uses the shared elements, beside `SharedElements` with the shared block looks; the
shapes are `data::assets::art`'s (`TileSheet`, `Tile`, `Colour`, `Palette`, `PaletteSet`,
`Cell`, `BlockLook`). `import::tileset` builds them, decompressing the tables at the edge, and
says whether a tileset uses the shared elements from where the world's rooms draw with it (the
original loads them outside Ceres). The engine draws the level's blocks from the records'
looks; `game::exact::art` encodes looks, sheets and palettes back to the tile table's words,
VRAM's planar tiles and colour RAM's words, and the verifier checks every record against the
bytes it was imported from. `data::assets::samus::palettes` holds her suits' palettes and
her shots' palette for each combination of the four beams that colour them, which
`import::samus::palettes` builds. Still to come: the shared elements' sheet, `TileQuirks`,
the palette effects and tile animations, her colour sequences, the round trip of her
palettes, and the uploads themselves, which the oracle's seed holds until room loading (R2)
makes them.

`PaletteSet` keeps rows in import order and retains each imported word's unused high bit for
exact CGRAM writes and the existing canonical encoding. Gameplay reads the checked BGR555
colour. `game::exact::art::cell_word` encodes an imported background `Cell` back to
its physical tilemap word.

### 3.3 Programs (A1)

A program set is `Registry<ProgramId>` to `Program<F>`, with steps named by behaviour
(domains.md §5 risk 4); the step vocabulary is the format, and the adversary checks it once per
family. The importer maps each opcode to a step, and a pointer argument to a typed target
(`Spawn(ProjectileId)`, `Sound(SoundId)`, `Goto(Label)`).

### 3.4 Enemies, projectiles and sprite objects (AF3)

| Record | Holds |
| --- | --- |
| `Species` | its id, `SpeciesKind` (the AI its model runs, D14), health, damage, hitbox, layer, sheet, palette, programs, vulnerability per weapon, drop weights, sounds, parts, boss |
| `EnemyGraphicsSet` | the species a room loads, in order, each with its palette row |
| `ProjectileKind` | its id, sheet, program, hitbox, damage and properties |
| `SamusProjectiles` | a `SpriteSheet<Shot>` keyed by weapon and direction, with trails |
| `EffectSprites` | explosions, smoke, splash and dust as clips |

A species is an Aseprite file (sheet, tags, slices for hitboxes) with its numbers beside it.
Figures keep the piece order the OAM stream sees.

`data::assets::actors` holds today each registered species' palette, the common sprites' and
the flashing enemies' palettes and the Ceres doors' two colour sets, with the species registry.
A version's `enemies` is its `EnemyGraphicsSet`: the species it loads, in order, each with its
sprite palette row. `import::actors` builds both and refuses a species no id stands for or a
row past the eight. Their round trip is still to come.

For Ceres Ridley, `Actors::ceres_tail_worth` holds the damage from a tail hit, 15 energy in
vanilla. The importer reads this separately from his species' contact damage.

`data::assets::projectile` holds the uncharged power beam's content. `PowerBeam` owns the
shared `samus::SpriteSheet` shape, a complete typed heading map of flight clips, a common
finite impact clip, nonnegative damage and a pool of trail appearances. Vertical headings
preserve facing. A projectile `Frame` holds a checked 16-bit duration, a `SpriteId`, unsigned
pixel radii and a `TrailAppearanceId`; its clip ends with `Remove` or `RepeatFrom` an existing
`samus::FrameNumber`. The projectile frame and ending differ from Samus's animation: they
have collision radii and trail origins, and never run animation control words.

`import::projectile` builds these records and each named pose's `Muzzle`: its aim descriptor
(`Aimed`, `Forbidden` or `PreviousAim`), unsigned vertical lift, and complete stationary and
moving heading maps of signed offsets. Muzzles reuse `samus::map`'s pose keys; dress variants
must agree before they share a descriptor. Selecting a descriptor, resolving its previous
aim or pending aim, and choosing its moving offsets belong to the weapons model. Flight
trail selectors become owned left/right origin offsets relative to the shot centre. Impact
pictures have an inactive trail appearance because their animation never emits a flying trail.
The importer keeps the original clip and picture places beside the records for verification
only, and checks content references, clip endings and pose coverage. The format covers this
starting weapon's pictures and origins; other weapons and trail effect animations are separate
content families.

### 3.5 HUD, maps, text and pause screens (AF4a, AF4b)

| Record | Holds |
| --- | --- |
| `HudArt` | a 2bpp sheet, palettes, the pictures (digits, item icons, the bar's frame) by name |
| `AreaMap` | the area's map cells (64 by 32), the cells a station reveals, the pictures past the last column; its sheet and palettes |
| `Font`, `Message`, `Borders` | glyphs for characters and button letters; a message's id, border size and rows of text with `Button(Action)` places; the borders by size |
| `PauseScreens` | the map and equipment screens as tile layers, with object layers for the cursor's places and item slots |

A message holds text, not tilemap words; `exact::tilemap` writes the words.

### 3.6 Scenes: title, intro, file select, cinematics (AF5)

| Record | Holds |
| --- | --- |
| `Scene` | its id (title, intro, file select, the flights, the explosion, ending, credits, game over, ...), tile layers, an optional Mode 7 plane, sheets, palettes, cinematic objects, its script as a `Program`, line tables |
| `TextPage` | the intro's and the credits' lines, where they sit, the typing pace and its sound |
| `Mode7Plane` | an 8bpp sheet of 256 tiles, a 128 by 128 map, a palette |
| `DemoInput` | a recorded pad, runs of buttons and frames, by scene and slot |
| `MenuLayout` | file select's and options' places, cursor routes and number pictures |

Mode 7's VRAM interleave is `exact`'s encoding, not the format's. HDMA tables are `LineTable`s
owned by the room effects, the scenes and the message box.

### 3.7 Sound (A3)

No code of the game plays sound (MODEL §1 decision 23). The sequencer is a clean-room domain
(U2): observers spec from the oracle's port logs and sound chip which sound and which note start
and stop when, and its model plays these records. A modern mixer in `runtime` (E6) turns its
events into audio. Nintendo's sound driver is never run, emulated, ported or shipped, not even as
an opaque blob, and the sound chip is not emulated.

| Record | Holds |
| --- | --- |
| `Sample` | its id, its PCM frames (16-bit, mono), where it loops from |
| `Instrument` | its sample, its envelope (attack, decay, sustain and release, or a gain curve), its tuning |
| `Sequence` | a song's tracks of typed events: notes (pitch, length, gate, velocity), rests, ties, instrument, volume, pan, tempo, transpose, vibrato, echo, loops, phrase calls |
| `SongSet` | the songs an area or scene loads together, with their instruments and samples |
| `SoundEffect` | its id in its library (1, 2 or 3), a one- or two-voice sequence, its priority |

The importer decodes each sample to PCM as the sound chip decodes it; where a loop's decode
depends on the samples before it, the record holds the loop as the chip repeats it. There is no
encoder back to the ROM's sample codec or the driver's upload blocks, and no image of the driver:
the engine makes none of the original's upload writes
([LEGACY](../LEGACY.md#the-engine-planned-differences-from-the-original)). Sound is compared on
its timing: the game's sound requests and the replies it reads through the ports, and the
sequencer's events per Tick. The audio out is not compared (LEGACY), so the mixer's
interpolation, envelopes, echo and output rate may be modern.

### 3.8 Saves

The SRAM file is not ROM content and has no importer. P2's model writes a `SaveFile` (progress,
inventory, map, the station, the play time); `exact::sram` encodes it to the original's three
slots, their checksums and complements, and our versioned `PlayerSave` (ARCHITECTURE §9)
holds the same record in our own file.

## 4. Samus's sheet and clips

The Samus importer writes the ordinary body pictures, the locked standing pictures and the tile
strips they use. It also reads the appearance model's clips and running paces.

**The sheet** (`SpriteSheet`) holds every piece once:

| Record | Holds |
| --- | --- |
| `SpriteId` → `Spritemap` | a sprite list: each sprite's offset, size, tile, palette, priority and flips |
| `TilesId` → `TileUpload` | the graphics a frame uploads for one half, its two parts' bytes |

| Record | Holds |
| --- | --- |
| `PoseArt` | the pose key, its dress variant (`Worn`), and its pictures by animation frame |
| `Frame` | the top and bottom sprite lists, the chest sprite flag, the origin's Y offset, and the tile uploads |
| `BodyFrame` | the model's projected body picture and the tile IDs sent to the NMI |

`SamusAssets` also holds the chest sprite for the first suit's facing-the-screen pose. Ordinary
tile publication resolves its `TilesId` in the sheet. The upload's DMA source is kept beside
the sheet so the NMI leaves the same channel registers. Locked standing pictures name their
own imported strips through the descriptors carried in the pending NMI batch.

`unkeyed` holds the frames of the poses outside her domain (shinespark, grapple, knockback,
drained, the elevator's: every pose of the original's with a definition and a delay list that
the map doesn't name), as `Unkeyed { id, frames }`. It is the one record that names the
original's pose id, so that the engine draws every pose from this format; an entry leaves it
for a clip when its domain gives the pose a key.

**The key** is the pose as the player sees it (`docs/behaviours/samus-movement.md` §2):

| Record | Holds |
| --- | --- |
| `Pose` | body, action (with the turn's kind and what a landing touched down from), facing, aim, gun, legs |
| `Dress` | what the sprite shows that the pose doesn't decide: how her spin is drawn (`SpinSprite`), her suit facing the screen (`Suit`) |
| `Worn` | which dress a clip is the variant for: any, one spin sprite, or one suit |

The key is the clean room's `types::Pose`, which carries every part §2 lists;
`data::assets::samus::key` re-exports it beside the dress, so `data` depends on `types`
(`deny.toml`, checked by `cargo deny check bans`).

`SamusAssets::clip(key, dress)` finds a pose's clip. A pose that has no sprites of its own is
shown by its nearest (the air turns' one sprite for down-forward and down is the down one,
the crouched turn's is the down-forward one, spec §2 "Aim in a turn"); the lookup applies
that rule, so the format holds each clip once.

The palette a sprite draws with is its entries' palette field; which colours that palette
holds (the suit's palette, the visor's cycle) is AF2's `SamusPalettes`.

The importer reads one picture row at each cartridge frame offset and selects the row for
each compact model step. The appearance importer keeps the same mapping for verification.
The clip defines the holds and control flow, and the movement owner selects the next pose.

The arm cannon, the charge flare and the speed echoes drawn with her are not in the format yet.

## 5. The importers

The `import` crate reads the ROM and writes the records `data` defines. It owns `rom`,
`compression`, `address_map` and the ROM decoders. `tools` and `verify` depend on
`import`. The app will read the cache described in §6. The dependency check in `deny.toml`
keeps the importer outside the engine crates. Verification uses the public readers for room,
area map, spritemap and pose data to admit content or project recorded references.

Some existing records still carry platform details. `data::blocks` keeps the cell mark and
table-bound rules used when the engine places a block. `data::dma::Graphics`
resolves byte ranges for legacy VRAM uploads that name banks.

| Importer | Reads | Knowledge that never leaves `import` |
| --- | --- | --- |
| `world` (AF1) | room headers, states and conditions, level data, door lists and headers, scroll tables, FX lists, PLM and enemy populations, library backgrounds | the header and state layouts, condition codes, the compression format, the room, setup and door code pointers mapped to `RoomRule`, `RoomSetup` and `DoorRule` |
| `tileset` (AF2) | the tileset table, tile tables, BG and CRE graphics, palettes, palette FX and animated tile lists | the tileset pointers, the CRE's placement, the planar layout, palette compression, the FX opcodes |
| `program` (A1) | every instruction list a family runs | opcode tables, argument layouts, the pointer-to-label map (verification only) |
| `actors` (AF3) | species headers, extended spritemaps, hitboxes, vulnerability and drop tables, graphics sets, enemy projectiles, Samus's projectile and sprite object tables | the species header, AI pointers mapped to `SpeciesKind`, the spritemap format, the graphics set layout |
| `screens` (AF4a, AF4b) | HUD tiles and pictures, area maps and station bitmaps, messages and the font, pause tilemaps | the tilemap word, the map's page layout, the message layout |
| `scenes` (AF5) | title, intro, cinematic, credits and menu data, Mode 7 data, demo input | the cinematic object header, the intro text format, the demo input format, the Mode 7 interleave |
| `sound` (A3) | samples, the sample directory, instruments, sequences, the sound effect tables, out of the sound banks | the sample codec, the upload block format, the sound chip's addresses, the sequence command bytes |
| `samus` | Samus's pose tables | below |

Each importer decodes the ROM's layout, writes the format, re-encodes it to the observed bytes
and compares (§1 point 3, sound excepted), and checks the relations between fields (decision
15). It writes the address map beside the content, for verification only (K1). Its tests run on
hand-made images and, in CI, on the ci-data ROM. Its registries are committed: an id and the
original's place it stands for hold no ROM bytes.

`import::samus::rom_tables` reads Samus's pose tables. `import::samus` uses the
decoded tables to build the sheet and clips.

| Format | From |
| --- | --- |
| the key and dress variant of each clip | the pose map (the 168 ids the domain reaches, decode notes "The pose map"), held once in `data::assets::samus::map`; nothing in the ROM names a pose by its parts |
| frames, holds and the clip's end | the pose's animation delay list, one frame per byte the animation reaches; the end from the instruction that ends the list |
| top and bottom sprites | the top and bottom half spritemap tables, first index by pose plus the frame |
| whether the bottom half is drawn | the bottom-half rule of draw Samus, by movement type, pose and frame, baked per frame |
| the origin's Y offset | the pose definition's Y offset, or the landing and transition offset tables, by the spritemap position rule, baked per frame |
| uploads | the animation definitions and tile definitions, with the bytes from the graphics banks |
| `chest` | the facing-forward drawing routine's immediate sprite, held here |
| `running` | the running delay list |

The pose map is a registry (§1 point 1), so it is `data`'s, `data::assets::samus::map`: the
engine's bridges ask it two questions while the engine still keeps a pose id (`key_of`,
`id_of`), the key of an id and the id that shows a key in a dress, and `game` may not ask
`import`.

Tile upload IDs keep the original tile-definition order. The DMA source sidecar follows that
same order so the exact encoder can reproduce the channel's source state. Imported standing
art maps each held DMA descriptor to its compact strip bytes. The clip step and the cartridge
frame use distinct indices.

## 6. Loading at runtime

A separate importer reads the player's ROM and writes the content cache; that import is the
authority (Jim, 2026-11-30). The importer accepts every required `Content` record before a
production recipe is chosen. A refusal names the required record. Verification references
live apart from production records.

The app uses one loader for the cache and packs (D15), with
the one codec that saves use ([engine §3](engine.md#3-looks-and-sounds-load-at-runtime)). The
cache sits in the user's cache directory, keyed by the ROM's SHA-256, the format's schema hash and
the importer's revision: a change to one of the three makes the importer write it again, and the
content fingerprint checks it. The cache holds only the vanilla import; packs apply after it
loads. It is never committed, and the CI check that refuses ROM bytes covers it.

Loading time (T1) stays exact for vanilla content without the compressed layout leaving the
edge: the importer gives each record a named load cost from the original's streams, and an
edited record's cost comes from T1's fitted rule over its size.
