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
`Physics::ray`. `Game` runs its three systems in `Fixed::Collide`, after a step's own systems and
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

## Solid models

A model gets a `Form` only when an entity is solid as its hull or mesh, and entities of one file
share it. **One whose form is not here yet waits**: it is built when it comes, and a loose body it
is part of stays where it was put until then
(`a_loose_thing_waits_where_it_was_put_until_its_model_is_here`). A mesh is shared by its placings too, apart only where
they stretch it differently. **Corners closer than two centimetres are felt as one**
(`detail_too_small_to_feel_is_left_out_and_the_rest_stays_where_it_was`), less on small things:
half of a dense model's triangles go, and what is left stays where it was. **What light passes
through is not solid**: leaves and curtains are walked through. Intel's Sponza takes 80 ms and
Bistro 120 ms.

## The walk

`walking.rs` and `around.rs` are our own, over rapier's broad phase only. Rapier's controller was
tried: on flat ground it loses whole steps to rounding, on slopes and stairs it creeps, and in
front of dense ornament it took up to 47 ms a step, where this takes six at the worst place of the
three halls and a tenth of one as a rule.

- **`Around` gathers the triangles near one step of the walk once**, boxes, hulls and cylinders
  as theirs, balls and capsules as points and lines with a round, and everything after is arithmetic
  on that list. A cast is Newton's method on a distance that is convex along a line, so it never
  steps past what it would meet.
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
