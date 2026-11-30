# The mechanisms the models share

The models of this engine share a few mechanisms: one shape each, in `crates/clean/types`, that
every domain fills with its own rows. A screen's fade is rows of the screen's light, a colour
cycle is rows of the colour effects, and a frame's draws go through the sprite budget. This list
names each one, what it holds and how a spec states its rows. Every implementer's export carries
it, and `cargo checks mechanisms` holds it to the modules of `types`.

## Building with a mechanism

1. **The spec states rows of a mechanism.** Name it on the header's `Mechanisms:` line.
   Separate catalogue names with commas, as in `Mechanisms: types::brightness, types::palette`.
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
Named constants follow the same bounds. A checked step down returns one less within the range
and no value at the minimum. Each quantity keeps its own type and its own rules for what
happens there.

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
count has a `FadeCount`. The `CountLeftAtBlack` row still leaves 255 when it reads a count of 0.

### Declaring a checked quantity

`bounded_quantity!` declares a newtype with checked `new`, `get` and numeric conversions.
The type after `as` is the storage form's number type. Each bound is one token, such as a
literal, a constant name or a braced expression. The declaring crate uses serde, and the
newtype saves and loads as the checked number. The `Storage` trait is sealed to the three
forms above.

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

[program]: ../behaviours/world-blocks.md#thescriptsrun
[light]: ../behaviours/screen-light.md#lightfades
[fade-table]: ../behaviours/screen-light.md#the-fade-table
[dissolve]: ../behaviours/screens-options.md#dissolve
[plane-zoom]: ../behaviours/plane.md#planezoomstaysinrange
[door-cells]: ../behaviours/world-blocks.md#doorcells
[slope-cells]: ../behaviours/world-blocks.md#slopecells

## Shared mechanisms

| Mechanism | What it holds | How a spec states its rows | Specs that use it |
| --- | --- | --- | --- |
| `types::bounded` | a number within a fixed inclusive range | the units, bounds and rule at a limit, as in [checked ranges](#checked-ranges) | world-blocks, screen-light, screens-arrival, screens-options, boss-ceres-ridley, samus-health |
| `types::block_program` | block reaction programs and their pattern lines | a block reaction, its first wait, each line's writes and look slots | world-blocks |
| `types::brightness` | the screen's light: its level, 0 to 15, and whether the screen is blanked | a fade: the level it starts from, the level it ends at, its pace | screens-arrival, screens-flight, world-landing-load |
| `types::light` | the screen's light, blank or lit at a level from 0 to 15, a fade's count, and one rule that fades the light by a row | a fade row: which way, how many levels a step, its pace and count convention, how it ends | screens-boot, screen-light, screens-title, screens-file-select, screens-options |
| `types::colour_effects` | runs of colours stepped through timed samples, and the places that hold the running ones | a colour effect: its colours, each sample's hold, what happens at its end | screens-departure, screens-explosion, screens-zebes, world-palette-effects |
| `types::palette` (root) | `Colour`, `Palette`, `RowColours`: a colour, a palette of colours, a row of a palette | the colours as values; a change of colour is a colour effect | boss-ceres-ridley, interface-hud, samus-appearance, screens-arrival, screens-blackout, screens-departure, screens-flight, screens-intro, world-doors, world-haze, world-landing-load, world-palette-effects |
| `types::plane` | a turning plane pose and its transform | an angle, checked zoom and signed `Pair<Fixed>` scroll give a matrix and whole-pixel scroll | plane, screens-zebes, screens-flight, screens-explosion |
| `types::room_cell` | the room's cell: its kind, its mark and its look, as the room gives them | what a kind or a mark does, as each domain's own rule | world-blocks |
| `types::sprite_budget` | the draws a frame hands the sprite budget, in the order the frame makes them, and the slots used so far | the draws a domain makes each frame, in its order | boss-ceres-ridley, game-sprite-budget, interface-hud, samus-appearance, screens-explosion, screens-flight |
| `types::program` | a list of steps and a cursor that walks it: shows with their holds, go-tos, counted repeats, signals and spawns, and each family's own steps, which its owner answers | a script: its steps in order, each show's hold, where a go-to or a repeat leads, what a signal or a family step hands its owner | world-blocks |
| `types::quake` | a room's quake: its phase, length, size, reach and direction, and the requests that start and stop one | a quake request: its size, reach, direction and length | boss-ceres-ridley, world-quake |
| `types::random` (root) | `RandomNumber`, `RandomSequence`: the current random number and the sequence that draws the next | the draws a domain takes in a frame | game-random |
| `types::play_time` (root) | `PlayTime`: hours, minutes, seconds and frames of play | when the clock runs | game-time, save-files |
| `types::whole_energy` (root) | `WholeEnergy`: whole units of her energy, a hit's worth, a capacity | an amount of energy | samus-appearance, samus-health, screens-departure |
| `types::supplies` | stock counts and capacities, ammunition and tank keys, reserve mode, and selectable items | which supplies a player holds and what each action does with them | save-files, samus-appearance, samus-intro-entry, screens-blackout, world-intro-rooms |
| `types::button` (root) | the pad's buttons, each a set of one, joined by their bits | the buttons an action reads | samus-movement, screens-file-select, screens-intro, screens-options, screens-title |

The crate root holds the shapes below as well. They have no module of their own, so the check
doesn't read them, but a model builds with them in the same way.

| Shape | What it holds |
| --- | --- |
| `Fixed`, `Px`, `Pair` | a position or a speed in pixels and subpixels, and a pair of them |
| `GridCell`, `Span`, `Touch`, the `World` trait | moving against the room's grid one axis at a time, and what she meets there |
| `Pose` and its parts | what Samus is doing: her body, action, aim, legs and facing |
| `ControllerButton`, `Buttons` | the pad as named buttons, and a set of them |
| `FrameEnd` | the frames of work that finished since the last frame end, with the buttons pressed as each began |
| `GameFrames` | the game clock's wrapping count of finished frames |
| `SoundRequest`, `SoundIdentity`, `QueueAllowance` | a sound a frame asks for, and how many the queue takes |
| `Hit`, `PushFrames` | a hit she takes, and the frames it pushes her |
| `Picture`, `Flip`, `Look` | a piece of art, its flip, and the art and colours that make a look |
| `Set`, `set_of`, `Members`, `by_member` | a set of an enum's members, and a table keyed by an enum built from rows that each name their member |

`by_member` takes exactly one row for each enum member. Give the rows in any order, with the
member named in each row, so reordering the enum preserves the lookup.

### Program rows and their owner

A `program::Family` supplies the serializable row types. Its `Owner` converts show holds to
frames and carries out family steps. The owner saves the `Cursor`. Each call to `run` returns
the next cursor if the program continues and an ordered list of events whose payloads borrow
from the program. The shared execution rules are in [TheScriptsRun][program].

A family identifies the part of `Family::Shows` that [a look pack may replace][packs].
In `block_program`, a replacement names an existing show, line and cell. It changes that
cell's look. Qualify `program::Family` and `program::Event` at use sites to distinguish them
from the types of the same name at the crate root. Use `Family::Hold` for the show's hold type
and `Flow::Hold` for the owner's answer.

[packs]: ../architecture/engine.md#3-looks-and-sounds-load-at-runtime

## Domain modules

These hold one domain's State or content in `types` because another domain reads it. Where one
repeats a mechanism, the last column names it; the next round of that domain builds with the
mechanism and removes the copy.

| Module | Its domain | Read by | Repeats |
| --- | --- | --- | --- |
| `types::arrival` | screens-arrival | the engine | its fade's count repeats the flight's and the intro's |
| `types::audio` | audio-transport | the engine | |
| `types::ceres_blackout` | screens-blackout | screens-departure | its light repeats `types::brightness` |
| `types::ceres_fight` | boss-ceres-ridley | the engine | |
| `types::ceres_getaway` | boss-ceres-ridley | the engine | |
| `types::ceres_progress` | boss-ceres-ridley | run-progress, the engine | |
| `types::ceres_shaft` | boss-ceres-ridley | world-shaft-entry, the engine | |
| `types::ceres_warning` | boss-ceres-ridley | the engine | |
| `types::discovery` | screens-discovery | the engine | |
| `types::explosion` | screens-explosion | the engine | its light and fade wait repeat `types::brightness` |
| `types::file_select` | screens-file-select | save-files, screens-options | its fade wait repeats the light's pace |
| `types::flight` | screens-flight | the engine | its fade's count repeats the arrival's |
| `types::intro` | screens-intro | the engine | its light and fade's count repeat `types::brightness` |
| `types::intro_entry` | samus-intro-entry | the engine | |
| `types::intro_rooms` | world-intro-rooms | the engine | |
| `types::item_controls` | samus-intro-turns | the engine | |
| `types::landing_load` | world-landing-load | screens-blackout hands on `Destination` | |
| `types::options` | screens-options | boss-ceres-ridley, save-files, screens-blackout | |
| `types::passage_fade` | world-doors | boss-ceres-ridley | |
| `types::pitch` | audio-transport | none yet | |
| `types::playback` | screens-playback | samus-intro-turns | |
| `types::save_files` | save-files | samus-intro-entry, world-intro-rooms | |
| `types::shaft_entry` | world-shaft-entry | the engine | |
| `types::title` (root) | screens-title | screens-file-select | its dim delay repeats the light's pace |
| `types::weapons` | weapons-projectiles | samus-intro-turns | |
| `types::zebes` | screens-zebes | screens-blackout and screens-departure use `SubtitleChoice`; data supplies the scene content | |
