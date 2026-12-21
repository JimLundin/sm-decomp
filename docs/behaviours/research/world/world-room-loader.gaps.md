# The room loader's gaps

Companion to [the room loader](../../world/world-room-loader.md). Each row is a rule the spec could
not
establish from the records held, and what would settle it. The spec's Open questions list them.

| Gap | What the spec says | What settles it |
| --- | --- | --- |
| A start's version read by its entrance | `RoomLoadChoosesVersion` asks run-progress as entered by the start's doorway, or its start place's (RL-start-entered-by, RL-start-place). No recorded start loads a room whose versions read the entrance, so the two agree on every record. Owner: this spec. | A start into a room with an entrance condition, or the original's start path read for which entrance the version choice sees. |
| The contents' finer order | Settled: no order inside a load is the spec's beyond §6 (the placements before the setup, the colours' layering, the population's order). The player sees the contents only whole, at the fade in. Owner: this spec. | A family or owner that reads what an earlier part of the contents left (a mounted vent reading the view), which would make that order a rule of §6. |
| The start's brightening | Not this round: `StartLoad` states no rule for how the screen comes up after a start, and no vector checks it. The original brings it up as the passage's brightening does. | The arrival rows (`any-ceres-arrival`, `any-zebes-arrival`): the colours at each frame after the start, against world-doors' `Fading` at `d` = 12. |
| The start places | Content names the Ceres elevator shaft and the Landing Site. The station includes its doorway, Samus at (128, 72) and the view at (0, 0). | The Landing Site still stops at room entry and player placement. A named destination alone cannot prove that transition. |
| The room's music | `RoomLoadAsksMusic` names the version's set and track, and the passage asks for them (world-doors' `Arriving`, `Landing`; RL-music-named, RL-music-silence, RL-music-none). The content holds none yet, so every version names neither and the passage asks for nothing. A start's music is not stated: the original's start loads the set within its turn and queues the track with her start. Owners: the importer (each version's set and track, a `$80` track as silence) and world-landing-load (a start's music). | The importer's music columns; the start's music on the arrival records (`any-ceres-arrival`, `any-zebes-arrival`). |
| The room's effects | The haze, the quakes and the liquids start with the room. No effects type receives a room's effects, and game starts them itself; the haze's colour once Ridley is beaten is the haze's. Owners: world-haze, world-quake. | A receiving type in `effects`, added by the round that moves the effects' start. |
| A start running its entrance's rule | The importer includes the station doorway. The common loader runs its shaft entry rule for the named start and for a passage. | Independent proof of the complete split between the shaft view and HUD is still open. See [Arrival](../screens/screens-arrival.gaps.md#the-picture-at-the-shaft). |
| A start's suit row | `StartLoad`'s script lays her suit's row after the actors, as a passage does. The start's own listing in the original names no suit colours step; game lays them. | The arrival rows' colours after the start's fade in. |
| Elevators and the door into another area | Later rows of `Passage`. | R1's later pieces. |
| The time a load takes | The platform's progress reports and the passage's turns are borrowed timing. | T1. |
| When a mounted vent may be placed | The family places a `ShaftLeft` or `ShaftRight` vent mounted; outside the escape, or with no overlay in the population, it is boss-ceres-ridley's `Unsupported` (`PopulationUnsupported`). The family reads no view. That the view is turned is a content fact (§ The content, Mounted vents): the only version with mounted vents is the shaft's escape version, entered only by the one doorway into the shaft room, which runs the shaft's entry rule. The importer checks the room's entrances. The placement refusal remains with the actor. | A row placing a mounted vent anywhere but the escape shaft. |
| The belongings' clearings | The loader cues `LetGo` for her shots, the enemy projectiles, the colour effects and the animated tiles; each is its owner's own clearing. No owner's spec states its clearing on a room load, and the animated tiles have no spec. Owners: weapons-projectiles, the C1 collision and actor specs (#1441) for the enemy projectiles, world-palette-effects, and the animated tiles' later spec. | Each owner's rule for its clearing, with a vector. |
| The refusals | Each refusal is constructed; content from the importer meets none of them on the records held. Where several fail, the first in the Boundary's order is given (RL-refuse-start-other-room; RL-refuse-camera, whose room the blocks' screens refuse too). The owners' refusals (`CameraRoom`, `ScreensNotHeld`, `PlacementOutside`, `SlopeNotPlaced`, `DoorCellRefused`, `ExitToUnknownDoorway`) are each owner's own result, carried; `SlopeNotPlaced`'s outside arm needs `tilemap`'s placing of packed slopes to refuse a slope outside the cells, which it passes over now. `FamilyUnsupported` holds the load at `PlaceActors` for ever: the content that meets it cannot load. `UnknownVersion` has no vector: only a load restored against other content can meet it. Owner: this spec. | None needed: they guard content, not behaviour. |
| A save's own start | `Elsewhere` is `UnsupportedStart`: the content maps no save's start place yet. Owner: the save-file and import side. | The importer's start places for the load stations, and save-files' mapping of a save to one. |
| Her place at a start | The player receives the named start's position and facing. The camera receives the view and remembered position. | The station checks the position and pad at the transition to play. Other starts need their own arrival observations. |
| The shaft's packed slopes | The loader lays the room's packed slopes for the shaft's turning; the type is `tilemap::PackedSlopes`, and world-shaft-entry does not state it. Owner: world-shaft-entry. | That spec's row for the slopes it reads. |
| The door cap behind her | The loader gives an event naming the doorway she came in by; what the cap is and where it goes is not stated. Owner: world-blocks (W2). | World-blocks' cap rows. |
| The HUD's room on a passage (Open question 11), for the integrator's CI replay | `RoomLoadMapsRoom` changes the HUD's room on the passage load's cut, under the dark screen, as the original's room loading writes the HUD's room fields there; game changes it when the doors hand back to play. The mini-map reads it only in play, so the screen cannot tell; the HUD's state can. **Unconfirmed**: no record or ROM data is installed where the spec was written. Owner: this spec. | A passage row of world-doors' cases: the HUD's four room fields (map X, map Y, width and height in blocks) at the build turn's cut and at each later cut to the first of play. The reading holds when they hold the new room's values from the build turn's cut on. |
| The boss room's actors at frames 183 and 184 (Open question 12), for the integrator's CI replay | The original's placing is part-way at frame 183 and whole at 184, inside the passage's contents work, where nothing shows. The spec places the population whole on the passage's one call; the harness compares it from the end of the original's contents work on (decode notes' harness note; the room loader's gap notes on the passage). **Unconfirmed**: that 184 is that end on this record; no record read. Owners: this spec and boss-ceres-ridley. | `chain-any-0005-E06B` frames 183 and 184: the door function and slot 0's and slot 1's fields there, read for whether `$E4A9`'s work has ended by 184, where boss-ceres-ridley's S-arrive-ridley reads the list whole. |
| The run's station stage (Open question 13) | Game supplies `actors::population::roster::StationProgress` from the carried stage and defeated bosses before placement (§4). The loader keeps no copy. `actors` reads no `session` type. `session::progress::Progress` holds Ridley beaten (its defeated bosses) but no stage, so the engine carries the stage beside it, as it carries a frame's turns' results. Owners: boss-ceres-ridley and P1. | The run's record of the station's stage, where P1 places it. |
| Screen history at the camera (Open question 14) | Camera reads the live screen kinds after the block turn. A smaller preset retains the unused kinds for later rooms. The receiver checks camera geometry and grid extent on entry and restore. Constructed contacts test the front of the prepared drawing batch and its reservation rules. A native scroll contact and the picture shown after the scroll still need independent observations. | [Screen history continuations](../../../../scenarios/vectors/world-room-loader.toml) and [production scroll tests](../../../../crates/game/src/production/played/tests/scroll.rs) check a changed or held view, the next room and a restored turn. |
| The colours by what they belong to (Open question 15) | The loader hands the room's colours by owner (the room's tiles, her beam, her suit, the flashing and common sprites, each species, each family's own), and `render` lays them into the palette rows. `render::palette`'s types are rows only, and `actors::ColourRun` names a sprite row and a first colour. Owner: `render`, with #1450's palette item. | `render`'s input that takes colours by owner, added before the round's model lays them. |
| The draws between a passage's load and its actors' placing | `RoomLoadPlacesActors` projects from the carried load word through the admitted openings before placement. The Ceres crossings take three of those draws, including the opening of the work that reaches `Population`. A reseed or a draw by the room's setup, objects or another consumer during this interval would invalidate the prepared seed (Open question 16). Owner: the frame's order. | A passage with an intervening draw needs an observed per-cut draw order through placement. A future authored reseed needs a rule and vector for the prepared population's resulting seed. |
| A population that draws across multiple cuts | The loader prepares the population at `Building`. The passage spends the whole pending draw count on the first `Population` opportunity, even when the cut is interrupted. Each observed Ceres population with draws spends them all on that cut. If another original population spends some draws on an earlier cut, its earlier random word can differ from the model's carried word. The physical ordering of partial placement and draw timing belongs to the frame timing model. | An original passage whose family draws span more than one cut, with the shared sequence at each cut and any consumer between those cuts. |

## Room background publication

Ordinary camera movement and continuous door slides queue BG1 block lines from the loaded
level and tileset. Horizontal door slides re-anchor the incoming view to the carried
background scroll and publish the first column. Vertical first-slide redraws, room fills,
and PLM tile writes still need production owners. A line reading beyond the loaded level
or tile table leaves the physical page carried. Scoped room seeds leave earlier graphics
unadmitted unless the witness supplies them explicitly.

## Room loading: the tile fetch's upload

At the passage's tile fetch, game uploads the destination version's whole tileset to VRAM from
word 0, whatever its length. The original always uploads a fixed 0x2800 words to VRAM 0. It
also uploads words 0x2800..3FFF and the standard BG3 tiles only when the destination room's CRE
bitset has bit 1 or 2 set. So game writes the tail of a sheet longer than 0x2800 words in a
room whose bitset asks for none, and it leaves out the CRE half and the BG3 tiles for a room
whose bitset asks for them. For a sheet shorter than 0x2800 words, the original fills the
rest from stale work RAM, and game leaves those VRAM words as they were. In the rooms replayed
today, no compared cut shows any of these differences. Room loading's rule tables (#1023) own
the rule.

## Colours a room's enemies set as they are placed

A room's loading puts the Ceres doors' colour set for the station's stage into the doors' row
for every version that loads the Ceres door. The engine places no enemies yet, so this holds
for every Ceres door alike. Before Ridley's getaway, the door in Ridley's room puts the calm
set in the row its species loads to instead. No other species' placement changes a colour.

## A passage's room whole on one frame

The engine makes a passage's next room whole on one frame: the frame of work before the view sets
off, when the passage asks for it (world-doors' `Building`, world-room-loader's `PassageLoad`,
decision 44). The original builds it over three frames of work under the dark screen: the room,
its cells and screens on that frame; the tileset and its tile colours on the first frame of the
slide's work, as she is placed; then the contents, whose work runs over several lag frames of the
slide, where the actors neither act nor show. The player sees the room only on the slide's dark
colours and at the fade in. The video encoder (E2) uploads the tileset on the load's frame, two
frames of work before the original's, and publishes the escape shaft overlay's art there too
(`chain-any-0010-DF8D` hall/169, where the original publishes it at hall/222). The uploads are
uncompared, and no played run or witness differs with the tileset uploaded on either frame. The
encoder also draws the front layer in the mode the screen shows: the old room's until the slide's
first frame of work, so the slide into the shaft draws its columns tiled.
From the build frame's cut until the end of the original's contents work (the record's door
function `$E36E` run, through `$E4A9`'s work), the replay leaves uncompared:
- the colours the screen heads for: the room's tile colours until the tiles' frame of work has
  run, and the sprite colours (the species', the families', her suit's, the flashing, common
  and beam sets) until the contents work has laid them;
- the colours the screen shows for her beam's set, until the contents work has laid them;
- the HUD's map, its window and whether it is off: a boss's room turns it off on the build
  frame, where the original's contents work turns it off when it meets the boss;
- the old room's actors, part-way cleared or not yet, and the next room's population, part-way
  placed or not yet begun (`chain-any-0011-DF45` 222 to 225; `chain-any-0005-E06B` 183, where
  Ridley is listed and his door is not yet);
- until the contents work reaches the room's setup: the placements, the setup's cells, the
  old room's belongings let go but her shots, and the view the entrance's rule or the version's
  setup leaves: the mode request, the affine view, the matrix, the pivot, the rotation seed and
  the split. On `chain-any-0011-DF45` 222 they are done and compared; on `chain-any-0001-DF45`
  (world-shaft-entry's `rS1`) the exit setup's view lands at 325, so 296 to 324 leave it out;
- until the contents work has done them, after the setup: the station's stage the placing sets,
  her shots in flight cleared and the door cap closing behind her. The shared random number
  follows the separate draw timing in the rows above;
- the tileset's and tile patches' uploads, which the platform times (T1, E2).

The cases this touches are every replay that crosses a passage: the played runs
`chain-any-0001` to `chain-any-0011`, world-doors' passage rows, world-shaft-entry's
`rS1` and `rS2`, and the indexed cases seeded inside the contents work (audio-sender/shaft-bursts,
enemy-interactions/shaft-actor-picture). A case seeded inside that work takes the loader's one
turn whole on the observed State, so the State it carries from the seed holds the whole room.
boss-ceres-ridley §22 states the leaving and the placing whole as well.

## Sprite colours: each set's first colour

A sprite shows nothing where its colour is its set's first, so the first colour of each sprite
colour set is never shown. The original lays some owners' colours from the set's first colour
(his room's, in Ridley's room) and others from the second (the Ceres doors'), and the engine
lays each owner's colours without that distinction (world-room-loader's `RoomLoadColours`,
boss-ceres-ridley's `PopulationColours`). The replay leaves each sprite set's first colour
uncompared: the sprite target and screen colours exclude it, as do the arrival's colour memory and
the blackout's in a played run, which carries the colours laid since the arrival
(world-room-loader's decode notes, harness note).

## Content and comparison limits

- **Malformed populations.** Import reports an unknown species, door kind or vent direction
  in entry order. It checks for duplicate Ridley entries after decoding the population.
  The former separate lists inspected doors, Ridley, vents and other species in that order.
  Only the diagnostic for a population with several faults can differ. The loader keeps the
  same refusal order for an imported version.

- **Tile numbers past the tile tables.** `data::assets::tilesets::Tilesets::block` returns no
  block outside the imported tables; it does not reproduce reads of neighbouring RAM.
