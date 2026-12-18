# Shutter fixture

This constructed fixture exercises the population boundary. A room opts in through
a modeled entry in its ordered population. Existing rooms contain no Shutter.
Unmodeled entries retain their existing admission behavior. The fixture does
not use actor program rows.

## Header

Owner: `actors`. Placement extends `actors::ActorFamily` and uses
`actors::PopulationEntry`. The clean turn uses the existing population
opportunity, `types::Hitbox`, and a deferred sound request through the
shared sound channel. Only the contents of the family roster determine
whether the Shutter participates. Play and game select no Shutter-specific
branch.

### ShutterPlacement

An admitted Shutter starts closed at the entry's position and contributes
one blocking box with a radius of eight pixels on both axes. It uses the
population's order and admission capacity. It replaces any previous room's
Shutter state when the new population is installed. Placement makes no
sound and consumes no random number.

### ShutterOpens

On its first admitted ordinary before-player opportunity, a closed Shutter
supplies its entry blocking box for that opportunity and proposes open
state and one deferred click. The player sees the blocking geometry that
was present at the start of their turn. A held opportunity keeps the
Shutter and makes no request. An open Shutter has no blocking geometry
or click. The saved state distinguishes open from closed.

### ShutterRollback

Shutter changes and the click belong to the population candidate. If the
selected frame refuses, restore or retry starts with the old Shutter and
no committed click. A successful retry commits the opening and queues one
click. A restored successful checkpoint permits passage through the same
box and does not queue a second click.
