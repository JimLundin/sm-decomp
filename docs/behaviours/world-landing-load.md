# Receiving the Landing Site load

Mechanisms: render::light, render::palette

Room loader: [the room loader](world-room-loader.md)'s `StartLoad` row: this load is a start's
preface.

Vectors: [world-landing-load.toml](../../scenarios/vectors/world-landing-load.toml).

## Header

**Scope.** The start of the load that follows the [flight to Zebes](screens-zebes.md): from the
pending Landing Site destination to a cut inside the upload of the common sprite graphics, and
on to the point where the load is ready for its tilemaps. The model decides when the load
begins, which area, entrance and explored map it selects, what the view shows meanwhile, the
display settings and the two maps it prepares for the landed view, and which upload comes
next, from which content to which destination, and when the load is ready.

**Reads.** The scheduler (T1) supplies the pending destination, the finished-frame count, the
shared random sequence and each work opening. The platform reports each upload's progress as
bytes accepted and the upload drained. Health and the flight supply the carried energy, the
blank view and the cleared affine plane. The owner of explored maps supplies each area's
explored cells and map availability. Content supplies the HUD graphics, the common sprite
graphics, the three fill tiles and the readable length of the sprite graphics source.

**Leaves to others.** The platform carries out each upload byte by byte, and a cut can fall
inside one; game's encoder owns the byte order and what is pending at a cut. The platform's
gameplay layout owns where the graphics pages and tilemaps sit in video memory and their
dimensions. Room contents, the palette for play, Samus's placement in the new room, the
tilemap uploads and the visible landing are later work. The current room and her placement go
on describing Ceres until that work places her.

**Boundary.** The prefix ends before the sprite graphics source runs out of readable content
(a length that content supplies). Progress past it is `Unsupported`, unless the progress is also
past the upload's length: LoadProgresses refuses that first.

**Old code replaced.** The loader's first work interval in `game`'s played landing site.

### Carried quantities

World-landing-load owns `LandingLoadState`. Blackout and the loader use the same
`Destination` handoff.

The model's memory is the load phase, the selection, the prepared maps and the upload in
progress. A caller can set each to any value this table allows and read it back, so the engine
can save and restore it.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| load destination | `LandingSite` or another destination | LoadSelectsCrateria |
| load phase | `Pending`, `Sprites` (the sprite graphics upload in progress) or `Ready` | LoadSelectsCrateria, LoadProgresses |
| selected area and entrance | identities: `Crateria`, its Landing Site entrance | later room load, map display, output |
| explored cells and map availability | set of map cells; available or not | map display, output |
| upload in progress | content identity, named destination, length in bytes, bytes accepted | LoadProgresses, output |
| uploads finished | content identities, in order | LoadProgresses, output |
| first and second prepared map cells | the first 1,024 cells of each: tile (content identity), colour row 0 to 7, priority `Front` or `Behind`, unflipped | later work (the first map: the tilemap upload), output |
| display settings, live and waiting for the next publication | blank, brightness 0 to 15, mode, BG3 priority, tile size, object sizes in px, primary and secondary layers, windows, colour blending, interlace, mosaic block size 0 to 15 and its layers | output |
| live colour backdrop and queued colour writes | 5-bit red, green and blue; the queued writes as requested | output |

## Entries

### LoadSelectsCrateria
- kind: Mechanic
- summary: The blank flight hands over to Crateria's Landing Site once a work opening comes.
- switch: Fixed
- the Landing Site load is pending and a work opening comes → the load begins, once. Draw once
  from the shared random sequence. Select Crateria and its Landing Site entrance, and make the
  active map Crateria's stored explored cells and map availability [L-open, L-map, L-recorded].
- the load has begun → the finished-frame count, energy, current room, camera and Samus's
  position and the cleared affine plane stay as the flight left them [L-open, L-no-finish,
  L-recorded].
- no work opening comes → nothing is selected and no random number is taken [L-no-work].
- the pending destination is not the Landing Site → this load does nothing; that destination's
  own load takes it. The opening is not this load's receipt, so it is not refused
  [L-other-target].
- a further work opening while the load is in progress → it draws nothing and repeats
  nothing; the receipt is refused [L-reopen].
- checked: oracle (L-open, L-map, L-no-finish, L-no-work, L-other-target, L-reopen, L-recorded)

### LoadingStaysBlank
- kind: Mechanic
- summary: The view stays black while the load runs, showing the flight's last publication.
- switch: Fixed
- the load has begun → the view stays blank at brightness 0. The last publication stays in
  force: the load requests none [L-display, L-no-finish].
- no work opening comes → the flight's display settings and publication are untouched [L-held].
- the load has begun → the live colour backdrop is black (0, 0, 0). Colour writes already
  requested for the next publication still apply then [L-colour, L-display].
- the load has begun → every object and the palette are kept. No sprites are waiting for the
  next publication [L-display, L-no-work].
- checked: oracle (L-display, L-no-finish, L-held, L-colour, L-no-work)

### LandedViewPrepared
- kind: Mechanic
- summary: The landed view's display settings and its two prepared maps are made ready.
- switch: Fixed
- the load has begun → the live settings and those waiting for the next publication both become
  the landed view's: blank at brightness 0, mode 1 with BG3 in front, small background tiles,
  objects 8×8 and 16×16 px, BG1, BG2, BG3 and objects on the primary image, nothing on the
  secondary image, no windows, no colour blending, no mosaic, noninterlaced [L-display,
  L-no-finish, L-recorded].
- the load has begun → the first prepared map: its first 127 cells hold the top band tile in
  colour row 3, in front; the next 896 cells hold the first blank tile in colour row 0, behind.
  The second prepared map: its first 1,023 cells hold the second blank tile in colour row 0,
  behind. Every prepared cell is unflipped. Each map's 1,024th cell keeps what it held. Which
  layers show the maps, and their later cells, are later work's [L-layers, L-recorded].
- no work opening comes → both maps keep every cell [L-layers-wait].
- checked: oracle (L-display, L-no-finish, L-layers, L-layers-wait, L-recorded)

### LoadProgresses
- kind: Mechanic
- summary: The HUD graphics load in full, then the common sprite graphics, which a cut can split.
- switch: Fixed
- the load begins → the HUD graphics upload to the HUD page in full and drain, then the common
  sprite graphics begin uploading to the sprite page. The phase is `Sprites` [L-open,
  L-recorded].
- the platform reports bytes accepted, no more than the upload's length → the upload's accepted
  count rises by them and the phase stays `Sprites`, also when every byte is accepted but the
  upload has not drained [L-no-finish, L-full-undrained, L-within-source].
- the platform reports the sprite upload drained after its last byte → it joins the finished
  uploads and the phase is `Ready`. The tilemaps upload only after `Ready`, in later work
  [L-drain].
- the load is saved and restored mid-upload → the selection, maps, settings and the upload's
  progress carry over, and the upload goes on from where it stood [L-resume].
- a receipt out of phase: a drain before the last byte, progress before the load begins, or
  progress beyond the upload's length, whether or not it is also past the readable source → the
  receipt is refused and nothing changes [L-early-drain, L-before-open, L-past-length,
  L-length-and-source].
- the load is `Ready` → a work opening, progress or a drain is refused and nothing changes
  [L-ready-open, L-ready-progress, L-ready-drain].
- progress within the upload's length but past the readable sprite graphics source →
  `Unsupported` (Header, Boundary) [L-past-source].
- checked: oracle (L-open, L-no-finish, L-full-undrained, L-within-source, L-drain, L-resume,
  L-early-drain, L-before-open, L-past-length, L-length-and-source, L-ready-open,
  L-ready-progress, L-ready-drain, L-past-source, L-recorded)

## Order that matters

At any cut where the sprite graphics have accepted a byte, the selection, the display settings,
the prepared maps and the whole HUD graphics upload have already happened [L-no-finish,
L-recorded]. No tilemap has uploaded before the phase is `Ready` [L-drain].

## Source references

- [src/content.rs](../../crates/clean/rooms/src/landing_load/content.rs)
  - `LoadProgresses` (`LandingContent::readable_sprites`)
- [src/load.rs](../../crates/clean/rooms/src/landing_load/load.rs)
  - `LandedViewPrepared` (`fill`, `open`)
  - `LoadProgresses` (module, `Unsupported`, `accept`, `destination`, `drain`, `open`)
  - `LoadSelectsCrateria` (`Opening::Began`, `Opening::OtherLoad`, `open`)
  - `LoadingStaysBlank` (`Opening::Began`, `open`)
- [src/rules.rs](../../crates/clean/rooms/src/landing_load/rules.rs)
  - `LandedViewPrepared` (`FIRST_BLANK`, `LANDED_MODE`, `LANDED_OBJECTS`, `Rules::first_map`,
    `Rules::landed_view`, `Rules::second_map`, `SECOND_BLANK`, `TOP_BAND`)
  - `LoadSelectsCrateria` (`Rules::arrival`)
  - `LoadingStaysBlank` (`Rules::backdrop`)
