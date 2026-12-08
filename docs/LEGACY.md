# Legacy register

This register names current differences from the original and proof limits. Add or remove a
difference in the same change as the implementation. Replay case limits name narrower witness
claims; removed gameplay's former claims are in the
[replay transition](../scenarios/replay/transition.toml).

## Audio transport production inputs

Production audio owns the complete transport State and plays one frame at a time. Each frame's
queue offers and its audio cadence (effect turns around the sender service, and music turns) are
borrowed: in the native cases the offers are the cues the CPU newly presents and the cadence is
the capture's port order. This proves the transport's frame-level replies, request lines and
song, not CPU request generation, the CPU's frame timing, the audio clock or waveform synthesis.
An effect turn under way at a cut is completed in the next frame, so the replies it had already
published at that cut are not reproduced there. Required whole-engine producers remain
unsupported. See [audio-transport gaps](behaviours/audio-transport.gaps.md).

The played Ceres shaft produces its burst's CPU sound offers and carries the Ambient
sender through delivery and release. The room supplies sound permission. The
service opportunity and the reply it reads come from the replay platform inputs.
The shaft's resident SPC state, producer replies and effect playback are unproved.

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

## Comparison representation limits

Pending aim represented as `Option<FiringDirection>` preserves presence and direction but not
the original writers' high publication marker. Equality of that raw source word is unclaimed.
Physical audio reply aliases are comparison/import representations, not transport behaviour.
The five PPU fields lsnes does not expose remain unobserved as listed below. Scope-specific
excluded fields and consumers are explicit in each indexed case.

## The engine: original overflows it doesn't reproduce yet

The engine has no RAM image from which to invent out-of-range data. Selected production
content must either support the actual read or reject it explicitly. Quiet ordinary power
geometry answers actual Air, Solid and checked Floor/Surface slope queries; reaching reactive terrain or an unsupported
span fails the candidate advance. Appearance's five-sounds-waiting timer lookup lies outside its
specified domain, and retained scroll memory requires independently admitted complete content.
See [appearance gaps](behaviours/samus-appearance.gaps.md),
[camera gaps](behaviours/world-camera.gaps.md) and
[weapons gaps](behaviours/weapons-projectiles.gaps.md).

The following limits belong to retained clean models or content readers:

- **Energy and reserve capacity bounds.** Both saturate at the whole-energy limit of 32767.
  The original adds to 16-bit capacity words. Normal game pickups fit in the typed domain.
  See [Tanks](behaviours/run-progress.md#tanks).
- **Scroll areas past the room's table.** The camera reads the supplied run of screens below
  the room, then treats absent screens as closed. The original can read neighbouring RAM
  beyond that run. Admission must supply any retained scroll memory needed by a case;
  missing room-loading history is not simulated.
- **Collision cells below the intro rooms' populated rows.** The original keeps earlier
  memory there. Typed intro collision ends at the populated rows. The movie keeps Samus and
  her shots inside them. Only a platform with the complete earlier memory can supply the backed
  grid. See
  [the intro's playable rooms](behaviours/world-intro-rooms.decode.md).
- **Samus spritemaps with a zero pointer or past the table.**
  `data::pose::spritemap` returns no map for these pointers. The original reads a pointer or
  count from neighbouring data or work RAM. No reachable vanilla animation selects one.
- **Tile numbers past the tile tables.** `data::assets::tilesets::Tilesets::block` returns no
  block outside the imported tables; it does not reproduce reads of neighbouring RAM.
- **Samus's animation timing spec's defined domain.** Five waiting sounds at boost start,
  a clip end without its required pose handover, and an `again` or `branch` target or a rest
  successor that is not a shown step are outside the clean animation contract. The original may continue
  through neighbouring bytes. The five-sound case can occur in vanilla; see
  [the animation input domain](behaviours/samus-appearance.md#15-the-inputs-domain).
- **Samus's motion in the demos.** The clean movement end-of-animation handover follows its
  play contract. The original demo handler can hand over regardless of a jump on the last
  frame. Demo integration and movement outside the model's poses remain unsupported.
- **The HUD spec's defined domain.** A missile count past 999, or a super missile or power
  bomb count past 99, shows its last digits; the original reads past its digit table there and
  shows other pictures. An unselected one-shot item is not representable.
  Outside-map cells follow the stated blank, uncharted and unexplored rule, except the named
  `LastColumnsShift` beyond pictures. Exploring an outside-map cell changes nothing.
  The original can read adjoining bitmap or map data there. See
  [the HUD input domain](behaviours/interface-hud.md#15-the-inputs-domain).
  The model also applies a map turn-on before a boss blanks the map; the original's result
  follows actor order when both happen together. No vanilla room holds both actors.
- **A scroll cell with no scroll reaction.** The blocks contract requires a matching scroll
  placement in valid room content; the original can search forever without one. The clean
  model does not reproduce that hang or report the missing placement as an error. Required
  room-content validation and integrated handling of that invalid room remain unproved.
- **A stand-in chain that loops.** Level import and bounded movement reject extension cycles.
  The original can follow such a chain forever. This covers imported or independently
  admitted movement geometry; validation of cycles introduced by a running block reaction
  still needs the integrated Blocks-to-Movement path.
- **Reacting cells whose tables end before their mark.** The content importer accepts only
  its defined reaction tables and named tolerated entries. The original can read the next
  table or code bytes as a reaction. See the
  [blocks decode notes](behaviours/world-blocks.decode.md).
- **Reactions the original would misread.** Imported shows must last 1 to 32,767 frames,
  and a bomb block's broken list must start with its sound. The original gives a zero show
  a wrapped wait and can interpret a large wait or the skipped bytes as instructions.
- **Patterns past the room's edge.** The blocks contract requires patterns to stay inside
  the admitted room. The original's linear addressing can wrap them into another row or
  write beyond the room. Room-loading support for arbitrary custom patterns is unavailable.
- **A span that steps past the level's last word.** The blocks contract counts each next
  cell of a span down a column from the one before, mod 32,768. The original adds the room's
  width twice to a byte offset, the second add taking the first's carry, so a step whose first
  add passes FFFFh reads a word that straddles two cells. Only a span that starts far above or
  left of a wide room can reach it.
- **A door block whose place is past its room's door list.** The room answers her motion solid
  for a door without an admitted destination. It does not follow whatever
  pointer the original reads after the list.
- **A picture that starts on a full sprite table.** When a wrapping picture's first piece lands
  past the table's end (`PastTheEndLandsBeyond`) with its X ninth bit or size bit set, the
  original's writer reads its high-table index from past its bit tables and writes elsewhere in
  memory. The encoder refuses that draw whole, as `Unencodable::StrayWrite`, a typed
  Unsupported. With both bits clear the piece lands in the size settings as the original's does.
  A draw past the table's reach (`PastTheReachRefused`, where the original writes over the
  table's own count) and a producer's leftover X write once the table is full are refused the
  same way. No cached row fills the table before such a draw. See the
  [sprite budget's gaps](behaviours/sprite-budget.gaps.md).
- **The grapple on a bomb, super missile or power bomb block.** The clean blocks contract
  treats the grapple by its declared kind. The original can reuse the last projectile's
  weapon value and start one of these reactions. That stale-value behaviour is not modeled.

## Samus's aim after an isolated down press in a fall

On `samus-ceres-push`, the polling cut at 904 newly presses Down. The following game
frame ends in the downward-aimed falling pose at 905, which polls the release.
With Down released, the original keeps that pose at 906. The movement chart chooses
forward aim on the frame with no button held. The alternate played route first differs
at 906 in `movement.pose`. Its second tail hit is compared from a separate observed
origin at cut 926.

## The engine: memory a model keeps that the engine can't hold yet

Production holds the selected clean State itself. Some clean States lack complete serialization; their live entry remains usable while save or
restore reports unavailable codec support. No partial observed-field checkpoint is a complete
continuation claim.

## The engine: Drawing after a decrease in Health

In the scoped Ceres tail, Drawing commits its energy history from each frame's Health, but no
producer compares that history with the frame's energy for the hurt flash. The flash state,
its readers and the visible flash stay outside the production scope.

## The engine: checked ordinary power beam

The selected weapons/contact recipe holds full clean shot, trail and spacing State, advances
the existing clean weapons owner and applies ordered current Ceres-door contact opportunities.
Its quiet geometry capability is intentionally bounded. Borrowed control, aim, camera and actor
opportunities limit the proof. Required terrain reactions, general actor policy, passage,
sound delivery or downstream drawing remain unsupported or explicitly excluded. Indexed witnesses state the actual compared outputs.

## The engine: slots it carries but doesn't run

Production holds no enemy or PLM slots. Independently admitted solid geometry is
a scoped input, not proof of AI, population changes or lifecycle. Required missing owners fail
explicitly rather than carrying raw words forward as simulated behaviour.

## The engine: colours a room's enemies set as they are placed

A room's loading puts the Ceres doors' colour set for the station's stage into the doors' row
for every version that loads the Ceres door. The engine places no enemies yet, so this holds
for every Ceres door alike. Before Ridley's getaway, the door in Ridley's room puts the calm
set in the row its species loads to instead. No other species' placement changes a colour.

## Ceres escape boundaries

Game still holds and advances the escape shaft's rotation sample, direction and hold. The
boss-ceres-ridley seed supplies the centre sample and initial direction and hold. Game also
selects whether the Ceres room setup places haze and whether it starts red after Ridley's defeat.
The rotation state and haze selection still need model owners.

The escape shaft publishes the overlay, stationary effects and mounted vents
through the room's sprite buffer. The indexed shaft picture compares their
selected OAM spans with the live timer and Samus. From the return hall seed,
whole OAM at shaft cut 239 differs in 191 bytes in each buffer, first at
the X byte of slot 64. Physical mode changes during scanout
and the haze fade have their own owners.

## Ceres blackout and departure

Game asks a copy of the blackout scene for its room pass before drawing the countdown. The
scene uses the countdown sprites on the same cut that requests their drawing. Game then checks
that the scene asks for the same pass with those sprites present. Game assigns the ordinary
pass to the player. The locked HUD reads its stock, room name and explored cells as the last
ordinary frame left them. The carried blackout witness compares the timer's sprite looks.
It excludes their positions and the rest of OAM.

The departure setup marks all colour effect slots free before the station begins. No producer
runs before that setup cut, and the witness stops before the station could read those slots.

## Samus's turns in the intro rooms

Game fetches the current pose's body before the intro-turns model decides whether to sample it.
A locked turn can therefore refuse missing body content even when it would skip the sample.
The discovery's release cut skips her turn in game. The intro-turns spec runs that turn under
recorded control because it begins in Watch.

Game runs her turn, health tick and shots while the fight is visible. It supplies the fight
model with flipped frame parity and writes the ring hit's protection and push. The intro room
carries item selection. When interface-hud gives no answer, a turn that runs item controls
keeps the selection and passes an eligible answer to appearance.

## Ceres arrival: the new game's HUD mode

Game selects small tiles and puts the HUD above the room at new-game setup. The display mode
still needs a model owner.

## Ceres Ridley: hits from Samus's shots

Game supplies zero hits to Ridley's fight while Samus's shots lack a producer for that contact.
The ridley/alternate-hover-hit case reaches the hover that reads this value. The body slot
witness omits cuts 675 and 867, where the original draws the hurt half of his flash.

## Ceres station: her body in the getaway

From Ridley's getaway on (`chain-any-0006-E0B5` from cut 1158), game draws no ordinary body in
Ridley's room: the scene gives her body a drawing only while the station is calm and Ridley is
present. The original goes on drawing her: from cut 1159 it rewrites her art origin (`$0B04`,
`$0B06`) on 390 cuts of the row, cuts 1263-1264 among them, where her flyby shove moves it from
30 to 29. Samus-appearance draws whatever drawing has her body (§16, §17). Which drawings have it
is the scene's picture order, so the body goes back when Ridley's picture order (#1008) gives her
body a drawing in the getaway. No played comparison covers the body's slots there, so the
replay doesn't see the difference.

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
- until the contents work has done them, after the setup: the shared random number after the
  families' draws, the station's stage the placing sets, her shots in flight cleared and the
  door cap closing behind her;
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

## Ceres Ridley: his body's carry reads nine bits

The original's writer adds each body piece's whole stored x word, size flag included, to the
part's x, and a carry out lowers the piece a line. boss-ceres-ridley's `BodyParts` reads the
word's nine offset bits only, and game passes those. So a large piece of a part left of the
screen's edge is not lowered a line when its offset is less than the part's distance from the
edge. Each of his left looks has 15 to 17 large pieces of 25 to 29. No recorded cut puts his
body there: in `chain-any-0005-E06B` his body's screen x is 186 to 298, and in
`chain-any-0006-E0B5` it is from −310 to −230 on every cut it is below 64, where every part is
left out. It goes when the spec and model read the whole word, queued for the next round.

## Weapons: the exhaust at a creation and a room/elevator reset

The original's creation of Samus and its room/elevator reset both leave the missile exhaust as
it is, so a puff still alive then goes on aging and drawing. weapons-projectiles clears it at
both: `NewlyCreated` makes her with no puff in any of the 18 positions, and the reset leaves none
(Memory a caller holds). The likely case is the reset: a missile fired into a door leaves its
puffs alive across the passage. The original creates her as the intro begins, as an attract demo
loads, as the new game begins in Ceres, as the Landing Site load begins, and at every other start
already on Zebes (a save load, continue after game over); a puff alive when the scene before one
ends (a death before continue, one demo before the next) would show the difference there. No
record checks a puff across any of them: the three recorded creations have none
(W-created-intro, W-created-ceres, W-created-landing), and no vector puts one across a
reset. See the [decode notes](behaviours/weapons-projectiles.decode.md#a-newly-created-samus).

## The engine: planned differences from the original

The engine executes no game code, including the uploaded sound driver. Driver upload bytes are
uncompared; their observable timing/replies require modeled producers. Audio waveform synthesis and its runtime backend
are unimplemented and have no exactness claim. See
[ARCHITECTURE](architecture/ARCHITECTURE.md#116-what-isnt-compared-by-name).

## Tolerated values kept as named variants

Imported content can retain named unknown variants where the original tolerates them.
`data::room::Door::HeaderInRam(u16)` retains a source pointer but world import rejects it;
`data::pose::PoseFacing::Unknown(u8)` preserves an unused pose's facing byte;
`data::level::ScrollArea::Unknown(u8)` preserves an unknown scroll byte. These representations
alone establish no successful production capability. Selected admission validates actual
content requirements.

## The oracle

- **`LEGACY(seed-ppu)`** in `oracle_record::lsnes::read`: 531 of the relock bundle's 541 seed
  records lack the optional PPU tier. Reading one starts the committed PPU and DMA registers
  at their defaults, even where the native state retains other values. A first NMI overwrites
  most registers; retained Mode 7 matrix and DMA values can differ from frame 0 in a free run.
  The `any-boundary:3` seed carries its captured PPU tier. The remaining records need the
  same [seed recapture check](ORACLE.md#seed-records-with-the-ppu-registers-relock-9), preserving
  their original record prefixes and native states. Every PPU field covered by the contract
  stays compared.
- **lsnes's cut at line 241** without a previewed pad: an NMI whose writes pass that line shows a step
  later (`Cut::NmiStillRunning`). The format-2 lock is recorded from frame pads with preview, so it has
  no such cut ([ORACLE, MEASUREMENTS (i)](ORACLE.md#appendix-a-measurements-measurements)).
- **The five `ppu` fields lsnes doesn't expose** (`nmitimen`, `htime`, `vtime`, `hdmaen`, `memsel`) are
  not compared (ORACLE Q4).
- **A one-frame lag shift after an APU upload** between lsnes and another emulator or a console is an
  oracle difference, not engine behaviour; the lag pattern is pinned to lsnes ([ORACLE appendix B](ORACLE.md#appendix-b-emulator-accuracy-accuracy)).
