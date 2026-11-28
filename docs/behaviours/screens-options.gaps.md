# The options menu: open gaps

What [the spec](screens-options.md) leaves to other domains or to records not yet taken, found at
the round gate of #1020 (2026-11-28). Each names the rows, the frames and the quantity; the decode
notes keep the addresses. The integrator adds the gaps wiring finds; the observer answers them
in the spec, or in the spec of the domain a gap belongs to.

### G1. Game maps how the chosen file begins

The menu reads how the chosen file begins from save memory's owner, its `StartRoute` report
([save-files](save-files.md)). Until save-files' integration (#1020) wires `StartRoute` in, game
holds a stand-in: `LiveAnswers::file` in `crates/game/src/production/played/front_end/cartridge.rs`
maps the save's destination onto `FileBegins` (the intro to `Intro`, the flight from Zebes to
`Escape`, the arrival at Ceres to `CeresArrival`, any other to no start). That integration
deletes the mapping and owns the change. Until then `InPlay` never comes from save memory: a
file saved in normal play has no start, and the run refuses it as `FileUnstarted`.

### G2. What the one movie can't check

The only indexed path through the menu is the played run `any-power-on`, cuts 465 to 567, which
starts a new file. A new file's settings are all off, the same as the default settings, so no
indexed case begins the menu from a file whose settings differ from a new file's. A planted
fault that begins the menu with the default settings holds every cut of the run, so the
settings' wiring at the begin rests on game's code alone.

The movie chooses with A and begins the intro. Start, the escape route and the Ceres-arrival
route are checked only by the vectors and the unit tests.
