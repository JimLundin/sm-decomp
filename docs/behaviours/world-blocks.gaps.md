# World blocks integration gaps

The model is specified one frame at a time. Production runs the model's room start and her
motion's questions; the rows below are the inputs it lacks or stands in for.

| Model input | Engine owner or missing prerequisite |
| --- | --- |
| Another part's placement that no part takes | A room whose placements include an item's, or one no clean model runs, is typed Unsupported in the caller (`LoadFault::UnplacedPart`) until W3 and the other parts write their own cells as the room starts. It decides nothing a player sees. |
| `PlainAir` | No cached room holds one (the harness cases), so no observation tells it from `Air`. The spec's rule, air to her, rests on the original's tables alone. |
| What she meets outside the room | Above and below the room, and past its cells, the original reads earlier memory (`PastTheEdges`). No production producer supplies it: a question the model answers as outside is typed Unsupported once her movement step returns (`MotionRefusal::Outside`). |
| An item's cell | A `TouchBlock` marked `Other` that is an item's has no producer until W3 ([domain plan](../architecture/domains.toml), W3). Her touch of it is typed Unsupported, as every touch of an answered cell is (below). A room that places an item is refused already (above). The replay case movement/W15 meets the Morph Ball's item cell at cut 817 and holds there as a boundary: W3's. W15 was the only indexed case of her wall jump (samus-movement); its wall test and reached cells at 817 are uncompared until W3 gives the item cell a producer. |
| Her touches of answered cells | What a bomb block or a touch block answers her touch (`AnswersToHerMotion`) is the blocks' step's, and no request sender hands it her touches (#1023): a touch of one is typed Unsupported once her movement step returns (`MissingTouchAnswer`). |
| The spans her motion asks about | samus-movement asks about one cell at a time, so the caller hands in each question as a span of one cell. Spans past the room's left and top edges reach production once samus-movement asks about spans (#1062). |
| The room's reactions in its content | The importer's reactions show a pattern as cells, not the spec's lines (§2), so the room's content holds none until the importer gives lines. Nothing in play steps the blocks (#1023), so no reaction is read. |
| The places at a room's start | Play builds a room's places free: clearing them as a room loads is R2's. Nothing in play steps the blocks (#1023). A played seed's places aren't decoded from the record. |
| The screens before the first room | A preset room's screens past its own keep what memory held. Before the new game's first room no production owner holds them, so the played runs read them from the record at the start's seed, their producer and timing unproved. |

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
- **A stand-in chain that loops.** Level import and bounded movement reject extension cycles.
  The original can follow such a chain forever. This covers imported or independently
  admitted movement geometry; validation of cycles introduced by a running block reaction
  still needs the integrated Blocks-to-Movement path.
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
