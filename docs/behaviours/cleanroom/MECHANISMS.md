# The mechanisms the models share

The models of this engine share a few mechanisms: one shape each, that every domain fills with
its own rows. What a frame shows, in game terms, is in `crates/clean/render`; a room's actors
and their turns are in the area crate `actors`, and who touches whom in `collision`; the rest is
in `crates/clean/types`. A screen's fade is rows of the screen's light, a colour cycle is rows
of the colour effects, and a frame's draws go through the sprite budget. This list names each
one, what it holds and how a spec states its rows. Implementers read it in their confined
workspace. The `mechanisms` suite checks it against the modules of `types`, `render`, `actors`
and `collision`.

## Building with a mechanism

1. **The spec states rows of a mechanism.** Name it on the header's `Mechanisms:` line.
   Separate catalogue names with commas, as in `Mechanisms: render::light, render::palette`.
   For long lists, break after a comma and indent the next line by two spaces.
   The entry gives the rows, such as a fade's pace and its levels. Your model passes those rows
   to the mechanism and keeps only what the mechanism doesn't hold. For a spec with no shared
   mechanism rows, write `Mechanisms: none`. The check reads the headers of added and modified
   specs.
2. **Your model needs a shape that a mechanism below has.** A level that a fade steps, a count
   that restarts at a pace, colours stepped through timed samples, an ordered list of draws: use
   the mechanism. Where it can't say what the spec needs, use it as far as it goes, and name the
   missing part in your report under Shape, with the spec entry that needs it.
3. **Two models need one shape that no mechanism holds.** Write it once, as a new module of
   `types` named by what it holds, and name it in your report. The root lists it here when your
   work is imported, and the next domain builds with it.

A domain's own State belongs in its own crate. The domain modules at the end of this list hold
one domain's State or content that another domain reads today; they shrink as their domains move
them home, and none is added.

## Checked ranges

`Bounded<Storage, MIN, MAX>` gives a quantity an inclusive range. A value can be made only
when the minimum is at most the maximum and both endpoints fit the storage. Its checked
constructor accepts only values in that range, and its getter returns the stored number.
Named constants follow the same bounds. `COUNT` gives the inclusive range size, or zero
when the range has no values. `byte_index` and `word_index` widen the two unsigned storage
widths to `usize` for constant expressions.
A checked step down returns one less within the range
and no value at the minimum, and a checked step up one more and no value at the maximum. Each quantity keeps its own type and its own rules for what
happens there.

Adding two words in a range from zero through `MAX` gives a value in that range
and a carry. The carry is set when the sum exceeds `MAX`. In that case the value
counts from zero again after `MAX`. For a full word, 65,535 plus one gives zero
and sets the carry. [A shared random draw](../game/shared-random.md#advancerandom)
uses the carry from its first sum in its final addition.

For a saved quantity, the canonical codec writes its scalar as one byte or a little-endian
word. Loading checks the same bounds as construction. Positive word counts use
`NonZeroU16`, which lets `Option` use zero for absence in memory.

| Quantity | Unit and inclusive range | Storage | Rule |
| --- | --- | --- | --- |
| `program::Frames` | frames, 1 to 65,535 | positive word | [TheScriptsRun][program] |
| `program::Times` | repetitions, 1 to 65,535 | positive word | [TheScriptsRun][program] |
| `light::Level` | brightness level, 0 to 15 | byte | [LightFades][light] |
| `light::Levels` | levels per step, 1 to 15 | byte | [The fade table][fade-table] |
| `light::FadeCount` | frames, 0 to 32,768 | word | [LightFades][light] |
| `plane::PlaneZoom` | zoom in 256ths, 0 to 32,767 | word | [PlaneZoomStaysInRange][plane-zoom] |
| `options::BlockSize` | pixels per side minus 1, 0 to 15 | byte | [Dissolve][dissolve] |
The original room-mark ranges are import constraints. Live door cells name a room-local
placement, and live terrain cells supply resolved geometry. See
[DoorCells][door-cells] and [SlopeCells][slope-cells].

`light::Levels` is a checked fade row input. The saved light has a `Level` and the saved fade
count has a `FadeCount`. The `BlackCountsDown` row still leaves 255 when it reads a count of 0.

### Declaring a checked quantity

`bounded_quantity!` declares a newtype with checked `new`, `get` and numeric conversions.
The type after `as` is the storage form's number type. Each bound is one token, such as a
literal, a constant name or a braced expression. The declaring crate uses serde, and the
newtype saves and loads as the checked number. The `Storage` trait is sealed to the three
forms above.

A value moves into a wider range of the same storage with `widened`, which needs no check:
the build refuses a range that does not hold the narrower one.

Use `bounded_end_steps!` when the quantity stops at each end. Declare the two endpoint
constants first, then the step up and the step down. A quantity with another rule at either
end defines its own steps using the underlying range.

```rust
use types::{bounded_end_steps, bounded_quantity};

bounded_quantity! {
    pub struct Level(Bounded<u8, 0, 15>) as u8;
}

bounded_end_steps! {
    impl Level {
        pub const BLACK = LOWEST;
        pub const FULL = HIGHEST;
        pub fn brighter = ONE_ABOVE;
        pub fn darker = ONE_BELOW;
    }
}
```

[program]: ../world/world-blocks.md#thescriptsrun
[light]: ../screens/screen-light.md#lightfades
[fade-table]: ../screens/screen-light.md#the-fade-table
[dissolve]: ../screens/screens-options.md#dissolve
[plane-zoom]: ../game/plane.md#planezoomstaysinrange
[door-cells]: ../world/world-blocks.md#doorcells
[slope-cells]: ../world/world-blocks.md#slopecells

## Shared mechanisms

| Mechanism | What it holds | How a spec states its rows | Specs that use it |
| --- | --- | --- | --- |
| `types::bounded` | a number within a fixed inclusive range | the units, bounds and rule at a limit, as in [checked ranges](#checked-ranges) | world-blocks, screen-light, screens-arrival, screens-options, boss-ceres-ridley, samus-health, audio-music-request, shared-random |
| `render::light` | the screen's light, blank or lit at a level from 0 to 15, a fade's count, and one rule that fades the light by a row | a fade row: which way, how many levels a step, its pace and count convention, how it ends | screens-boot, screens-timeline, screen-light, screens-title, screens-file-select, screens-options, screens-arrival, screens-flight, world-landing-load, screens-intro, screens-explosion, screens-zebes, screens-blackout |
| `render::cinematic` | `CinematicView`, the visible layers of a cinematic picture | mosaic page, ship and sprites, or sprites only | screens-departure, screens-zebes |
| `render::colour_effects` | timed colour samples for a palette position or a band within an owner’s set, and the places that hold running effects | the destination, sample colours, clock, hold and ending | boss-ceres-ridley, screens-departure, screens-explosion, screens-flight, screens-zebes, world-palette-effects |
| `render::palette` (root) | `Colour`, a colour; `Palette`, the screen's colours; `RowColours`, one set's colours; `ColourOwner`, what a set of colours belongs to (`Tiles`, `Beam`, `Suit`, `Flashing`, `Common`, or `Actor(ActorOwner)`, an owner the content names for a species' colours or a family's own, numbered from 0 and independent of the set it takes); `SpriteSet`, one of the eight sets the sprites on the screen share, 0 to 7; `OwnerSets`, the content's set for each owner, the room's tiles taking the background's eight; `TileSet`, one of the eight sets of the room's tiles, 0 to 7, and an `Actor` owner taking a `TileSet` instead of a `SpriteSet`, its colours the set's colours 1 to 15; laying colours by owner over the sets `OwnerSets` gives it, never past them, and reading back the colours an owner's sets show. Two rules: owners sharing a set show the colours laid last; and, the seen colours: a sprite set's first colour is never seen (a sprite shows nothing where its colour is its set's first), so an owner's colours are the colours its set shows, and `render` lays them where they show, the caller naming no place in the set | the colours as values; a load lays each owner's colours by owner; a change of colour is a colour effect; a spec names colours by owner, the colours its set shows, and cites both rules | boss-ceres-ridley, interface-hud, samus-appearance, screens-arrival, screens-blackout, screens-departure, screens-flight, screens-intro, world-doors, world-haze, world-landing-load, world-palette-effects, world-room-loader |
| `render::piece` | a sprite piece's offset from its picture's origin: a column from -256 to 255 and a signed row | the offsets of a picture's pieces, as values | screens-explosion, screens-flight |
| `render::plane` | a turning plane pose and its transform | an angle, checked zoom and signed `Pair<Fixed>` scroll give a matrix and whole-pixel scroll | plane, screens-zebes, screens-flight, screens-explosion |
| `render::level_lines` | room lines entering view, their placement in the front picture, and the shaft's prepared back scroll | a line gives its axis, first room block and edge distance, grouped by service view. Picture inputs give the destination form, passage offer and back preparation | world-level-exposure, world-background-picture |
| `types::contact_box_offsets` | signed left, top, right and bottom offsets in a figure, with ordered bounds and point boxes allowed | which boxes belong to a figure, their order and the reactions they trigger | sprite-draw-list, boss-ceres-ridley |
| `types::keyed` | an immutable table with one row per supplied key and no repeats | name the key and value for each row, with any required keys checked at admission | tilesets |
| `types::motion` | the completed movement, including placement, travel relative to facing and ascent | Movement reports the turn. Camera reads it when following Samus | samus-movement, world-camera |
| `types::room_cell` | the room's cell: its kind, its mark and its look, as the room gives them | what a kind or a mark does, as each domain's own rule | world-blocks, world-room-loader |
| `render::budget` | the draws a frame hands the sprite budget, in the order the frame makes them, the slots used so far, and where each piece lands in the frame's sprite table | the draws a domain makes each frame, in its order | boss-ceres-ridley, sprite-budget, interface-hud, samus-appearance, screens-explosion, screens-flight |
| `render::sprite` | figures with ordered pieces and optional contact boxes, per-request outcomes, ordered writes and the resulting visible slots through `render::budget` | each frame’s layers and each request’s figure, place, rank, colours, art base, clipping, window and placing | sprite-draw-list, screens-explosion, screens-flight, screens-discovery, interface-hud, samus-appearance, boss-ceres-ridley |
| `types::program` | a list of steps and a cursor that walks it: shows with their holds, go-tos, counted repeats, signals and spawns, and each family's own steps, which its owner answers | a script: its steps in order, each show's hold, where a go-to or a repeat leads, what a signal or a family step hands its owner | enemy-interactions, samus-appearance, world-blocks, screens-boot, screens-timeline, screens-discovery, screens-explosion, screens-flashback, screens-flight, screens-intro, boss-ceres-ridley, world-palette-effects (world-room-loader no longer: its load is no script since decision 44) |
| `actors::slots` | stable occupied slots, ordered arrivals and turns, and population replacement | a family gives capacity and orders, and supplies the state and arrivals from each turn as rows of [actor slots](../enemy/actor-slots.md) | enemy-interactions |
| `types::quake` | a quake's kind and length: its size, reach and direction, and how many frames it shakes | a quake request: its size, reach, direction and length | boss-ceres-ridley, world-quake |
| `types::play_time` (root) | `PlayTime`: hours, minutes, seconds and frames of play | when the clock runs | play-time, save-files |
| `types::suit` | the suit selected by the items Samus has switched on | which suits are equipped and which takes precedence | samus-equipment, samus-movement, samus-appearance, world-room-loader |
| `types::whole_energy` (root) | `WholeEnergy`: whole units of her energy, a hit's worth, a capacity | an amount of energy | interface-hud, samus-appearance, samus-health, screens-departure |
| `types::supplies` | stock counts and capacities, ammunition keys, reserve mode, and selectable items | which supplies a player holds and what each action does with them | interface-hud, save-files, samus-appearance, samus-intro-entry, screens-blackout, world-intro-rooms |
| `types::button` (root) | the pad's buttons, each a set of one, joined by their bits | the buttons an action reads | interface-hud, samus-movement, screens-file-select, screens-intro, screens-options, screens-title |
| `types::shape_fault` | `ShapeError`, why a grid cell or a contact box is refused: outside the grid, or edges out of order | the cell's column and row, and the box's edges, as values | world-blocks, sprite-draw-list, boss-ceres-ridley |
| `render::rejected` | `RenderContentError`, why sprite content is refused: a piece off the plane, a figure too large, a span out of order, a layer named twice, or a palette of the wrong length | the offsets, figures, spans, frame order and colours, as values | sprite-draw-list, screens-explosion, screens-flight |

The crate root holds the shapes below as well. They have no module of their own, so the check
doesn't read them, but a model builds with them in the same way.

| Shape | What it holds |
| --- | --- |
| `Fixed`, `Px`, `Pair` | a position or a speed in pixels and subpixels, and a pair of them |
| `GridCell`, `Span`, `Touch`, the `World` trait | moving against the room's grid one axis at a time, and what she meets there |
| `ControllerButton`, `Buttons` | the pad as named buttons, and a set of them |
| `Hit`, `PushFrames` | a hit she takes, and the frames it pushes her |
| `Picture`, `Flip`, `Look` | a piece of art, its flip, and the art and colours that make a look |
| `fixed_length!` | a list of one fixed length, saved as a list, that starts zeroed |
| `Set`, `set_of`, `Members`, `by_member` | a set of an enum's members, and a table keyed by an enum built from rows that each name their member |

`by_member` takes exactly one row for each enum member. Give the rows in any order, with the
member named in each row, so reordering the enum preserves the lookup.

### Program rows and their owner

A `program::Family` supplies the serializable row types. Its `Owner` converts show holds to
frames and carries out family steps. The owner saves the `Cursor`. Each call to `run` returns
the next cursor if the program continues and an ordered list of events whose payloads borrow
from the program. The shared execution rules are in [TheScriptsRun][program].

[Screen timelines](../screens/screens-timeline.md) give the scene owner's rows for fades,
holds, waits, music requests, phases and hand-on.

Scenes, Actors and palette effects use `types::program::clip::Clip<T>` for fixed holds.
Each `Show` names a picture or a run of colours and its hold in `program::Frames`.
Each starts at `clip::START` and uses `clip::run`. Actors and palette effects validate
the saved cursor of a checked sequence of shows with `clip::can_admit`. When playback ends,
`scenes::clip::advanced` keeps the last picture, Actors retires the effect and palette
effects free the place. A palette look replacement keeps the destination and show width.

[Samus’s appearance](../samus/samus-appearance.md#appearanceprogram) uses `AppearanceProgram`.
Player supplies the figure’s shown frames, stride marks, pace and control choices.
`ClipProgress` saves the selected position and exact time left in one checked cursor.
A [look](../samus/samus-appearance.md#appearancecliplook) replaces a mounted picture and
its tile material together. A carried position can still display art on a control.

A family identifies the part of `Family::Shows` that a look pack may replace. A pack keeps the
program steps, holds and signals.
In `tilemap::block_program`, a replacement names an existing show, line and cell. It
changes that cell's look. Qualify `program::Family` and `program::Event` at use sites to distinguish them
from `tilemap::Family` and `types::Event`. Use `Family::Hold` for the show's hold type
and `Flow::Hold` for the owner's answer.


## Mechanism specs

A mechanism spec states one mechanism that several domains are cases of, before their own specs
state their rows of it (MODEL §1 decision 43). It belongs to an area crate, not to `types` or
`render`'s shared modules, and a sender's spec names it on a `Mechanism spec:` line of its header.
Its round builds the module named here and moves one domain or more onto it; the rest move in their
own rounds or repair lanes.

| Mechanism spec | Module | What it holds | How a spec states its rows | State and specs that use it |
| --- | --- | --- | --- | --- |
| [screen timelines](../screens/screens-timeline.md) | `scenes::timeline` | screen progression on a carried program position, including fades, holds, waits, ordered music offers, phases and scene exit | the screen gives its ordered rows, eligible opportunities and each row's continuation | screens-boot, screens-title |
| [sound effect offers](../audio/audio-sender.md) | `sound::sender`, `sound::effect_bank` | `EffectOffer`, the cue and occasion. The bank holds the queue and allowance. Sound admits each offer in order and carries waiting cues, requests and progress. | [each sender](../audio/audio-sender.md#the-senders-rows) names when it offers which cue and on what occasion | audio-transport, samus-movement, samus-appearance, samus-health, samus-passage-spin, interface-hud, boss-ceres-ridley, screens-discovery-sound |
| [the music request](../audio/audio-music-request.md) | `sound::music_request` | `MusicRequest`, a change of music and its delay; the requests waiting and the countdown of the oldest; `MusicReply`, whether one waits and the set and track now current; the effects' hold after a change | a sender's row: on which pass it asks, its changes and delays in order, and whether it waits on the reply ([the senders' rows](../audio/audio-music-request.md#the-senders-rows)) | screens-title, screens-intro, screens-flight, screens-explosion, screens-blackout, boss-ceres-ridley |
| [sprite-draw-list](../game/sprite-draw-list.md) | `render::sprite` | figures with ordered pieces and optional contact boxes, per-request outcomes, ordered writes and the resulting visible slots through `render::budget` | each frame’s layers and each request’s figure, place, rank, colours, art base, clipping, window and placing | sprite-draw-list, screens-explosion, screens-flight, screens-discovery, interface-hud, samus-appearance, boss-ceres-ridley |
| [the room loader](../world/world-room-loader.md) | `rooms` | a room load: its kind, its destination and version, and which of its parts are ready, a passage's on the passage's calls and a start's in one turn | a domain's row: which call or start makes its part ready; an entrance's rule or a version's setup | world-doors, world-shaft-entry, world-intro-rooms, world-landing-load, boss-ceres-ridley |
| [actor slots](../enemy/actor-slots.md) | `actors::slots` | stable occupied slots, ordered placement and turn passes, and replacement at room load | a family row gives capacity, placement and turn order and supplies occupant arrivals and turn results | enemy-interactions, boss-ceres-ridley |

## Area crate modules

These modules of `actors` and `collision` are a family's or a domain's own, not a shared
mechanism, so a spec's `Mechanisms:` line doesn't name them. Each family owns its behaviour.
The population owns placement and turn order.

| Module | What it holds | Its specs |
| --- | --- | --- |
| `actors::bosses::ridley` | Ridley's movement, fight, getaway, the baby he carries and their pictures | boss-ceres-ridley |
| `actors::door` | sliding doors, the shaft door and the getaway walls | boss-ceres-ridley |
| `actors::vent` | steam, mounted vents and contact with a puff | boss-ceres-ridley |
| `actors::shaft` | actor drawing visits, the overlay, rotation, platform, lights and the return shaft's picture order | boss-ceres-ridley, enemy-interactions |
| `actors::warning` | the escape announcement, its picture and countdown request | boss-ceres-ridley |
| `actors::passage_fade` | passage brightness as seen by the warning and lights | boss-ceres-ridley |
| `actors::clock` | frame counts, shake and participation shared by the shaft, Ridley and Discovery | enemy-interactions |
| `actors::colour` | colour runs for an owner, carried with family placement and Ridley draws | world-room-loader, boss-ceres-ridley |
| `actors::effect` | the shaft's stationary burst row of actor slots, with clip and lifetime rules | enemy-interactions |
| `actors::population` | ordered entries, admission and the single placement reply, room replacement, and turn order across the station and supplementary rosters | world-room-loader, boss-ceres-ridley, actor-shutter |
| `actors::shutter` | the constructed Shutter family’s placement, blocking and opening turn | actor-shutter |
| `actors::refusal` | `ActorContentError` reports why a family refuses content such as a door's show or program, Ridley's pictures, the tail's mark, the remaining turns or the warning's English text or subtitle | boss-ceres-ridley |
| `collision::overlap` | the contact rules for full and wrapped radius sums and for four placed edges | contact, boss-ceres-ridley, samus-movement |

## Domain modules

These hold one domain's State or content in `types` because another area crate reads it. Where one
repeats a mechanism, the last column names it; the next round of that domain builds with the
mechanism and removes the copy.

| Module | Its domain | Read by | Repeats |
| --- | --- | --- | --- |
| `types::ceres_shaft` | boss-ceres-ridley: `ShaftView`, the shaft's turned view | world-shaft-entry, the engine | |
| `types::file_select` | screens-file-select: `Slot` and the load step | save-files | |
| `types::item_controls` | samus-intro-turns: item control decisions and outcomes | interface-hud, samus-appearance | |
| `types::options` | screens-options: the settings, their language and how a file begins | boss-ceres-ridley, save-files, samus-intro-entry, scene flow | |
| `types::save_files` | save-files: control bindings and a map's explored cells | samus-intro-entry, screens-blackout | |
| `types::weapons` | weapons-projectiles | samus-intro-turns | |
