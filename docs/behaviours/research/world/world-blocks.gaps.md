# World blocks integration gaps

The model is specified one frame at a time. Production runs the model's room start and her
motion's questions; the rows below are the inputs it lacks or stands in for.

| Model input | Engine owner or missing prerequisite |
| --- | --- |
| Another part's placement that no part takes | A room whose placements include an item's, or one no clean model runs, is typed Unsupported in the caller (`LoadFault::UnplacedPart`) until W3 and the other parts write their own cells as the room starts. It decides nothing a player sees. |
| `PlainAir` | No cached room holds one (the harness cases), so no observation tells it from `Air`. The spec's rule, air to her, rests on the original's tables alone. |
| What she meets outside the room | Above and below the room, and past its cells, the original reads earlier memory (`PastTheEdges`). No production producer supplies it: a question the model answers as outside is typed Unsupported once her movement step returns (`MotionRefusal::Outside`). |
| An item's cell | A `TouchBlock` marked `Other` that is an item's has no producer until W3 ([domain plan](../../../architecture/domains.toml), W3). Her touch of it is typed Unsupported, as every touch of an answered cell is (below). A room that places an item is refused already (above). The replay case movement/W15 meets the Morph Ball's item cell at cut 817 and holds there as a boundary: W3's. W15 was the only indexed case of her wall jump (samus-movement); its wall test and reached cells at 817 are uncompared until W3 gives the item cell a producer. |
| Her touches of answered cells | What a bomb block or a touch block answers her touch (`AnswersToSamusMotion`) is the blocks' step's, and no request sender hands it her touches (#1023): a touch of one is typed Unsupported once her movement step returns (`MissingTouchAnswer`). |
| Motion for live block replies | The selected scroll continuation admits ordinary run momentum. Its player scope excludes enabled Speed Booster and Screw Attack, a carried full boost or Screw Attack figure, and active shinespark. A held player adds no movement. Standalone block vectors supply a set of motion modes for the frame. Live speed and bomb block replies need the stage and pose at each query, including looks after the clip advances and queries after a boost loss. A turn can gain and lose full boost between its start and end. The ordinary player model has no shinespark pose or stored charge. The live exchange remains outside the scroll continuation. |
| The spans her motion asks about | samus-movement asks about one cell at a time, so the caller hands in each question as a span of one cell. Spans past the room's left and top edges reach production once samus-movement asks about spans (#1062). |
| The room's reactions in its content | The room's content holds no breakable-block reaction programs. The scoped scroll step reads the room's installed scroll placements. The wider gameplay reactions still need a live request sender and their authored programs (#1023). |
| The places at a room's start | RoomStart clears the preceding places and installs this room's placements. General played seeds do not decode native pending places. A constructed scroll continuation must carry its places in the production checkpoint. |
| The screens before the first room | [RoomStart](../../world/world-blocks.md#roomstart) fills unused preset screens with Closed when no room preceded the start. A scoped room seed supplies its own screen history. The checkpoint carries later edits. [Observation and controls](world-room-loader.decode.md#screen-history-and-the-camera) |

## Content and comparison limits

- **Collision cells below the intro rooms' populated rows.** The original keeps earlier
  memory there. Typed intro collision ends at the populated rows. The movie keeps Samus and
  her shots inside them. Only a platform with the complete earlier memory can supply the backed
  grid. See
  [the intro's playable rooms](world-intro-rooms.decode.md).
- **A scroll cell with no scroll reaction.** The blocks contract requires a matching scroll
  placement in valid room content; the original can search forever without one. The clean
  model does not reproduce that hang or report the missing placement as an error. Required
  room-content validation and integrated handling of that invalid room remain unproved.
- **A stand-in chain that loops.** Level import rejects extension cycles.
  Scroll room admission refuses a cycle in installed or restored geometry before any
  movement query. The original can follow such a chain forever. Validation of cycles
  introduced by a running block reaction still needs the integrated Blocks-to-Movement path.
- **More than one scroll placement at a cell.** A native touch of a duplicated nonzero cell
  selects one installed placement. The generic Blocks model can mark both pending. The
  selected scroll continuation refuses this state on install and restore. It accepts
  repeated reservations for a single pending placement.
- **A pending scroll without its reserved place.** The selected scroll continuation refuses
  an installed or restored state with too few reserved places to cover its pending scrolls.
  It also refuses a reservation when no scroll is pending. These checks apply
  to a held player with no new requests. The generic Blocks step assumes that
  its pending scrolls follow the reservation rule in
  [ScrollCells](../../world/world-blocks.md#scrollcells).
- **Reacting cells whose tables end before their mark.** The content importer accepts only
  its defined reaction tables and named tolerated entries. The original can read the next
  table or code bytes as a reaction. See the
  [blocks decode notes](world-blocks.decode.md).
- **Reactions the original would misread.** Imported shows must last 1 to 32,767 frames,
  and a bomb block's broken list must start with its sound. The original gives a zero show
  a wrapped wait and can interpret a large wait or the skipped bytes as instructions.
- **Patterns past the room's edge.** The blocks contract requires patterns to stay inside
  the admitted room. The original's linear addressing can wrap them into another row or
  write beyond the room. Room-loading support for arbitrary custom patterns is unavailable.
- **A stand-in whose target is on row 256 or later.** The original follows the target as a
  room cell. The current movement re-asks through a geometric span whose first row wraps at
  256. The selected scroll continuation gives typed Unsupported for such a target in an
  installed or restored room. Its admitted stand-ins and direct counted spans still work,
  including the direct span whose count reaches room row 279. Movement-only replay
  retains its existing projection. The live follow-up that preserves the addressed row
  remains outside this scope.
- **An inside sample outside the original's coordinate range.** The original's inside-cell
  lookup yields no addressed room cell when either coordinate falls outside 0 through
  4,095 px. Any subsequent read outside the room depends on other memory.
  The selected scroll continuation returns typed Unsupported for such a point before
  applying any scroll change, even if movement would count to an inside cell or follow a
  stand-in. It admits the original's in-range right-edge alias. Movement-only replay
  retains its existing projection, and the selected scope leaves general handling of
  skipped inside samples to a later movement and block exchange.
- **A span that steps past the level's last word.** The blocks contract counts each next
  cell of a span down a column from the one before, mod 32,768. The original adds the room's
  width twice to a byte offset, the second add taking the first's carry, so a step whose first
  add passes FFFFh reads a word that straddles two cells. Only a span that starts far above or
  left of a wide room can reach it.
- **A door block whose place is past its room's door list.** The room answers her motion solid
  for a door without an admitted destination. It does not follow whatever
  pointer the original reads after the list.
- **The grapple on a bomb, super missile or power bomb block.** The clean blocks contract
  treats the grapple by its declared kind. The original can reuse the last projectile's
  weapon value and start one of these reactions. That stale-value behaviour is not modeled.
