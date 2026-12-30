# Selected room continuation

[Example vectors](../../../scenarios/vectors/selected-room-continuation.toml)

## Header

Area crate: `play`.

Mechanisms: none

Flow supplies the selected room opportunity. Population, player, late reach,
doors, Sound and passage load retain their existing rules. The
consuming receivers read the types below. Game holds the display sinks,
content-dependent presentation checks, and candidate installation. Play reads the
movement outcome from `player::PlayerReport`. It supplies the
`types::InsideTouch` and `types::ReachedTouch` receipts to [world-blocks](../world/world-blocks.md)
as `tilemap::Frame` requests, with `tilemap::Run` from the room schedule.
`camera::Frame` receives the installed `camera::Room` and the live kinds from
that room's `tilemap::Screens` after the block turn.

This scroll continuation admits ordinary rooms whose block work consists of scroll
contacts and scroll changes. The block owner admits this scope from the installed
or restored room's cells, content and block state. Static terrain and admitted
stand-ins retain their movement answers. The room schedule supplies the opportunity,
including `Runs` on an ordinary admitted Ceres cut. The invented continuations supply that
opportunity directly. Their block frames read the previous camera view as in
[world-blocks §7](../world/world-blocks.md#7-order-that-matters). These rooms have no other
request senders, other-part transfers or draws. Ordinary running, including the extra
speed from holding run, is admitted under
[samus-movement's Dashing](../samus/samus-movement.md#dashing).
This continuation reads equipment, boost stage and figure at the start of an
admitted player turn to bound the scroll visit. Admitted block contacts carry an
empty set of [`tilemap::Motion`](../world/world-blocks.md#13-what-it-reads-inputs).
Speed and bomb blocks still use their own rules for the motion at a live touch.
General reacting blocks and their live motion replies, additional senders and block
drawing or sound outputs remain typed Unsupported where required by the admitted scope.

| Quantity | Unit and domain type | Read by |
| --- | --- | --- |
| player's opportunity | the admitted or held player turn from [room player admission](room-player-admission.md). The current `player::PlayerReport` holds its optional `player::movement::Outcome` | `OrdinaryRoomContinuation`, camera subject and block requests |
| starting equipment and player | `player::equipment::Equipment` and the carried appearance and figure in `player::State` | `OrdinaryRoomContinuation` admission |
| inside and reached receipts | ordered `types::InsideTouch` and `types::ReachedTouch` lists from that outcome with room cells and points or ways | `tilemap::Frame`, in [world-blocks' order](../world/world-blocks.md#7-order-that-matters) |
| inside sample's starting point | the geometric `types::GridCell` under [TouchedCells](../samus/samus-movement.md#touchedcells), before the room counts the cell or follows a stand-in | `OrdinaryRoomContinuation` admission |
| block opportunity | one `tilemap::Run` per admitted room cut | `tilemap::State` |
| room blocks | one carried `tilemap::State` with `tilemap::Screens` and `tilemap::Places`. See [world-blocks](../world/world-blocks.md) for the pending `tilemap::Touched` and its reservation | current and next block cut, checkpoint, camera, preset room start |
| view | `camera::Camera` including corner and remembered centre, in pixels and fractions | camera follow, body and door adapters, checkpoint |

### OrdinaryRoomContinuation

- kind: mechanic
- summary: the room reads one ordinary player's early and completed samples before late reactions.
- switch: none
- After `play::RunningCut`, apply the ordinary pad once to the
  `player::movement::Samus` candidate. An admitted player's completed
  `camera::Samus` remains the camera subject. A held player supplies
  the post-pad subject [R-camera, C-ordinary].
- The room calls for a player turn and the player starts with Speed Booster or
  Screw Attack switched on, the full boost stage, a Screw Attack figure, or an active shinespark →
  typed
  Unsupported before the scroll or camera visit. Use
  [the player's equipment](../samus/samus-equipment.md)
  as switched on when the turn begins. Active shinespark is outside the ordinary
  player owner's admitted poses [C-scroll-player-scope].
- An installed or restored stand-in follows a target on room row 256 or higher,
  including a target that is itself a stand-in, or its chain revisits a cell
  → typed Unsupported in scroll room admission before using its geometry
  for the selected turn
  [C-scroll-stand-in-scope]. Count each target under
  [StandIns](../world/world-blocks.md#standins). A direct span can still reach the same
  rows under [PastTheEdges](../world/world-blocks.md#pasttheedges)
  [C-scroll-touch-across-wrap].
- The installed or restored room has more than one scroll placement at a
  room cell, or has more pending scrolls than places reserved until the run
  → typed Unsupported in scroll room admission, including when the player
  is held. A reserved place with no pending scroll is also outside this scope.
  Repeated touches of one placement may hold several places until
  the next run under [ScrollCells](../world/world-blocks.md#scrollcells)
  [C-scroll-place-scope].
- An admitted movement's original inside point falls outside 0 through 4,095 px
  on either axis → typed Unsupported before looking up that point or visiting
  scroll or camera, even if its movement-only question would itself refuse.
  The point's geometric row and column must each be 0 through 255.
  Check them before any stand-in or room counting. Inside points in that
  range can still count past the room's right edge. Travel and look spans use
  their own [PastTheEdges](../world/world-blocks.md#pasttheedges) counting, as before
  [C-scroll-inside-scope, C-scroll-centre-across-edge, C-scroll-touch-across-wrap].
- The room admits the player → pass the admitted movement outcome's ordered
  [TouchedCells](../samus/samus-movement.md#touchedcells) to the blocks. Each request
  keeps its point or way and uses the room cell that answered the movement
  span, including a cell reached through an admitted stand-in or the counting rule
  above. The movement-only contact projection keeps its geometric coordinates.
  The block owner reads
  these requests under [ScrollCells](../world/world-blocks.md#scrollcells)
  [C-scroll-contact-runs, C-scroll-contact-held, C-scroll-contact-centre,
  C-scroll-contact-top, C-scroll-centre-across-edge, C-scroll-touch-across-wrap].
- The room holds the player → withhold new movement receipts and motion.
  The held player's equipment, boost and figure do not require a movement
  admission. The blocks still take their given `tilemap::Run` opportunity.
  A paused run can keep pending
  requests over a held cut. After restoring such a cut, a run can apply its
  pending changes while the player remains held [C-scroll-contact-held, C-scroll-player-scope].
- An ordinary room turn reaches its camera sample → the blocks take their
  opportunity before the camera in
  [world-blocks' order](../world/world-blocks.md#7-order-that-matters).
  Camera follows once with those resulting kinds, using the admitted or held
  subject described above [C-ordinary, C-scroll-contact-runs, C-scroll-contact-held,
  C-scroll-contact-centre, C-scroll-contact-top, C-scroll-centre-across-edge,
  C-scroll-touch-across-wrap].
- An ordinary turn follows a carried preset installation → the camera reads the
  kinds the room installed under [RoomStart](../world/world-blocks.md#roomstart), with any
  changes from the current block turn [C-scroll-contact-runs, C-scroll-contact-held].
- The candidate carries its earlier `player::PlayerReport` and current
  `player::movement::Samus`. The body adapter reads that report with the
  completed `camera::Camera`. The HUD adapter reads early
  `types::Position`, post-pad `player::pose::Pose` and accepted
  `types::WholeEnergy` from the candidate. Carry `hud::HudState` and
  `hud::FrameOutputs` forward [R-map, C-ordinary].
- The sampled candidate continues through flight and late reach. The
  reach adapter uses `play::late_room_reach` and applies its receipt
  through the existing appearance owner. Capture the draw offset before
  quake advances. The door adapter reads the current movement and
  palette from the candidate and projects a `rooms::doors::PassageTimer`
  from the carried HUD state. It receives the completed camera.
  Carry `rooms::doors::Exports` alongside the earlier body and HUD
  samples [R-reach, C-ordinary].
- Flow withholds the room turn → leave the player's receipts, blocks and camera
  unvisited under [SceneWithoutPlay](room-player-admission.md#scenewithoutplay).
- A semantic visit refuses → return that refusal before the following visit. The
  selected production turn keeps its existing candidate transaction, so a refused
  candidate's block state is discarded [C-block-refusal, C-refusal, C-late-refusal].
- checked: oracle (R-camera, R-map, R-reach);
  constructed (C-ordinary, C-block-refusal, C-refusal, C-late-refusal,
  C-scroll-contact-runs, C-scroll-contact-held, C-scroll-contact-centre,
  C-scroll-contact-top, C-scroll-centre-across-edge, C-scroll-touch-across-wrap,
  C-scroll-player-scope, C-scroll-stand-in-scope, C-scroll-inside-scope, C-scroll-place-scope).

Game confirms room content before the running cut and prepares its
figure before passing the candidate to Play's sampling turn. Game stages
the clock between the sampling and reaction turns. After Play returns
the completed door export, Game retains picture staging and passes the
current actor cue and door report to the existing Play sound entry.

### PassageRoomContinuation

- kind: mechanic
- summary: the passage samples one accepted door export for the player and HUD.
- switch: none
- The existing `play::PassageCut` carries population and
  `rooms::doors::Exports`. Its exported position feeds the
  `player::State` used by jump history and then pad. The HUD's
  `hud::PassageInputs` and the player's pad admission read the same
  `rooms::doors::Report`. Play places the arriving player at the
  exported position. Game then writes jump history, runs the pad
  through Play's pad admission entry and supplies the HUD inputs for
  the same area. The shaft picture later reads the resulting figure
  [C-passage].
- checked: constructed (C-passage).

Game retains the passage clock and shaft picture boundaries and passes
the visited actor cue and current report to the existing Play sound
entry. Game installs pad, movement and jump history after Sound, then
applies the view, and then supplies the admitted request to the existing
Play load handoff. A refusal at any such boundary ends the current
work. The installed player, passage view and load completion preserve
their existing ownership.

The semantic turns carry typed candidates across these Game boundaries.
Their receiver contract has no drawing-enable flag or physical staging
callbacks. The integration must preserve the current ordering of the
fallible Game boundaries without exposing them as scheduling rules.
