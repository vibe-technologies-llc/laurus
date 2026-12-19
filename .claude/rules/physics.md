---
paths:
  - "crates/laurus-physics/**"
  - "crates/laurus-runtime/src/person.rs"
  - "crates/laurus-runtime/src/game.rs"
  - "scenes/**"
---

# Physics

`laurus-physics` is the bodies, the solid shapes and the walk of a person, over **rapier**, which is
pure Rust and named in no signature of the crate: a game sees parts, `Moving`, `Touches` and
what `Physics` is asked. `Game` runs its systems in `Fixed::Collide`, after a step's own systems and
before `Answer`.

## The parts

- **`solid` is what a thing is made of to the touch**: a `box`, `ball`, `capsule` or `cylinder` of
  `size` (how far it goes across each axis, never half of it), or the `hull` or the `mesh` of its
  own `model`. With `lets_through` it stops nothing and only tells who is in it.
- **A solid without a body stands still** and is moved by moving its place.
- **`body` makes it move**: `loose`, by what pushes it, or `led`, by the game, shoving what it
  meets. **Solids below a body are one with it**, found by the nearest ancestor with one
  (`solids_below_a_body_are_one_with_it`).
- **A loose body is never a `mesh`**: a surface has no inside to be heavy or to be pushed out of.
  It is warned about and given no shape; a hull is what is meant.
- **`kilograms` wins over `density`**, spread over the solids by their volume.
- **`walker` stands upright on its feet**, where its place is, and is no `solid` of its own.

## Layers

`solid` and `walker` have a `layer`, the name it is on, and `passes`, the layers it goes through, both free
words with commas between. **Two meet unless either passes the other**
(`two_meet_unless_either_passes_the_other`), so it is said once, on the side that is the exception, and what
names nothing meets everything. Contacts, the walk, fluids and what `lets_through` all heed it. Rapier
tells 32 apart, so 31 can be named (`Layers`); one more is warned about and is as if it were not named.

## What can be asked

- **`ray`, `sweep` (a ball so far `across`) and `within` (all in reach of a point, nearest first)** look past
  what `Past` names: one entity and some layers. A script's are past itself, and take the layers as one more
  thing said.
- **`would_meet` sweeps an entity's own solids**, all of its body's, against what those meet by their own
  layers, and leaves out what it only rests on or slides along
  (`what_rests_on_the_ground_meets_the_wall_ahead_and_not_the_ground`).
- What `lets_through` is never met by any. **Before the first step nothing is solid yet** and all of them find
  nothing.

## The world in doubles

The crate is `rapier3d-f64`. A world is as large as its places are, which are doubles; in singles a
crate ten kilometres out already shakes
(`what_falls_far_from_the_middle_of_the_world_falls_as_it_does_there`), and the answer to that,
moving the origin, is one more thing every system would have to know.

## Place and body

- **Physics has the last word on a loose body, the game on everything else.** `Embodied` remembers
  the place last written; one that differs was put there by the game, and the body goes to it and
  on from there. `Moving` works the same way for how fast it goes.
- **What moves by steps stands between the last two** (`Between`, `scene.md`), so a step of a
  sixtieth is smooth on any display. Physics gives it to every body.
- **A body taken away lets go of its shapes by a hook**, not by a list of what was removed, since
  that list is cleared each frame and not every frame has a step.

- **A body that hangs from another is placed after it**, and as long as that one may have moved, since its
  place is told from there (`bodies_that_hang_from_bodies_are_placed_from_where_those_are_now`).

## Joints

`hinge`, `slider`, `socket`, `weld`, `rope` and `spring` (`joints.rs`) are parts of an entity that stands where
the joint is:

```toml
[entities.hinge]
place.at = [4.0, 1.0, 0.0]
hinge = { least = 0.0, most = 100.0 }

[entities.door]
parent = "hinge"
place.at = [0.5, 0.0, 0.0]
solid.size = [1.0, 2.0, 0.1]
body = {}
```

- **What hangs from a joint is held to the body above it**, or to the world where there is none, and a joint
  that nothing hangs from holds the body above it to the world, which is how a bridge has two ends. No id is
  named, so a joint works inside a prefab and is dragged with what it holds.
- **The axis is the joint's own up.** A hinge turns as a bearing does, and its limits and a slider's are said of
  where the thing held stands from the joint by its own `place`, so a door placed open is open, and one that is
  loaded half open knows how far it may still go
  (`a_hinge_made_while_the_door_stands_open_knows_how_far_it_may_still_go`). Nothing is remembered from how
  it was first made.
- **A hinge and a slider have a motor**: the speed they seek and the most they push with; with a `strength` and
  no speed it is a brake.
- **A rope and a spring go from the joint to the middle of what hangs from them**, and the two still meet each
  other; what the other joints hold does not touch what it is held to.
- **`breaks_over` is in newtons**, of the pull along and not of the twist. One that breaks says `is_broken` in
  its own part, so it is saved, and a script mends it by taking that back; the joint, what is above it and what
  hangs from it are told `broke`.

## Fluids

- **A `fluid` fills the shape of the `solid` beside it**, which then stops nothing, and is water or wind by its
  `density` and `speed`, the way it faces. What is in it is lifted by what it pushes aside and held back
  by how fast it goes through, at eight points of each shape, so it tips and rights itself
  (`what_is_lighter_than_water_floats_as_deep_as_it_is_heavy_and_what_is_heavier_sinks`).
- **Its surface is the top of its shape**, level whichever way the shape leans. What rests in it sleeps as
  anything does, until the fluid itself is changed. A `walker` does not feel it.

## Solid models

A terrain that is solid as its `mesh` is a heightfield of all its heights (`Form::ground`, `terrain.md`). A model gets a `Form` only when an entity is solid as its hull or mesh, and entities of one file
share it. **One whose form is not here yet waits**: it is built when it comes, and a loose body it
is part of stays where it was put until then
(`a_loose_thing_waits_where_it_was_put_until_its_model_is_here`). A mesh is shared by its placings too, apart only where
they stretch it differently. **Corners closer than two centimetres are felt as one**
(`detail_too_small_to_feel_is_left_out_and_the_rest_stays_where_it_was`), less on small things:
half of a dense model's triangles go, and what is left stays where it was. **What light passes
through is not solid**: leaves and curtains are walked through. Intel's Sponza takes 80 ms and
Bistro 120 ms.

## What is strewn

A `strewn` part with a `solid` beside it makes each plant solid, its size that of the plant as its model is and grown with
it (`thickets.rs`, `plants.md`).

- **Only what is near a `walker` or a loose body is there**, in cells of `METRES_OF_A_CELL` over the terrain, made in the step
  something comes near and let go `STEPS_KEPT_WHILE_NOTHING_IS_NEAR` after. A million trees cost what stands around who
  is among them (`a_trunk_stops_who_walks_and_is_there_only_while_someone_is_near_it`).
- **So a ray, a sweep and `within` meet a trunk only where something moves near it**; a shot across a wood passes
  through (`docs/FEATURES.md`).
- **What grows is asked through `Grows`**, which knows nothing of terrains; the runtime answers from the sowing that is
  drawn, so nothing is stored or sent. All of them are the one entity, which is what is met and touched.
- Such an entity is no solid of its own: `bodies_take_their_places` passes it by.

## The walk

`walking.rs` and `around.rs` are our own, over rapier's broad phase only. Rapier's controller was
tried: on flat ground it loses whole steps to rounding, on slopes and stairs it creeps, and in
front of dense ornament it took up to 47 ms a step, where this takes six at the worst place of the
three halls and a tenth of one as a rule.

- **`Around` gathers the triangles near one step of the walk once**, boxes, hulls and cylinders
  as theirs, balls and capsules as points and lines with a round, and everything after is arithmetic
  on that list. A cast is Newton's method on a distance that is convex along a line, so it never
  steps past what it would meet.
- **Each kind of shape is gathered by a case of its own**, and one without is walked through in silence, as
  terrains were until `a_walker_stands_on_a_terrain_and_follows_its_hills`.
- **It keeps a centimetre from everything** and measures from a little behind where it is, so
  touching is never a case of its own.
- **On foot it tries the ground first and steps up only when stopped**: up by `step`, along, and
  down again, kept only if that went further and ended on something that holds. Nothing loose is
  stepped on; it is shoved, no harder than soles hold.
- **An edge holds if the ground just past it does**, felt for by a ray, so a stair is not taken
  for the steep side of its own corner.
- **What it stands on carries it**, if that is led.
- In the air it keeps its way, slides along what it meets and lands on what is not too steep.

## On foot

A `person` is a `walker` someone can be, with a `view` somewhere below for eyes. `Seat` watches the
eyes and the context `on-foot` is entered; `F` goes from flying to the first person there is, set
down where one flew, and back. One that `is_played` is sat in as the scene begins, where the scene
stands them. Only the eyes turn, at once and not between steps, or looking around
would lag by one.
