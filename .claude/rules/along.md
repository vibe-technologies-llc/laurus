---
paths:
  - "crates/laurus-core/src/rail.rs"
  - "crates/laurus-asset/src/along.rs"
  - "crates/laurus-asset/src/along/**"
  - "crates/laurus-physics/src/thickets.rs"
  - "crates/laurus-physics/src/sorting.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "crates/laurus-scene/src/shapes.rs"
  - "crates/laurus-runtime/src/along.rs"
  - "crates/laurus-runtime/src/along/**"
  - "crates/laurus-runtime/tests/along.rs"
  - "crates/laurus-editor/src/curves.rs"
  - "crates/laurus-editor/src/curves/**"
  - "crates/laurus-editor/src/panels/dollies.rs"
  - "scenes/along.toml"
---

# What is laid along a curve

Fences, walls, pipes, rows of lamps: `point`s right below an entity and on it `row` (models stood), `profile` (a
cross-section drawn out) or `moulding` (a model joined end to end and bent), or several, sharing only the curve.

- The curve is `Rail` (`cutscenes.md`), points by `rank`; `Stretch` is one piece, since a whole sampled curve loses where points
  are. Worked in the entity's frame in doubles, so moving it remakes nothing.
- A point's `roll` leans what is there, easing to the next.
- **A file is never trusted**: coincident points are one, non-finite or past 10 000 km dropped, one alone lays nothing,
  `MOST_POINTS` read, `MOST_IN_A_ROW` stand (farther apart, and said).

## The frame

- A `Track` is stations with direction, up and right. **It turns as little as it can and comes back upright little by little**,
  so loops do not twist and a point's roll stays local. Near vertical it goes on as it was.
- `upright` keeps plumb and shears by the slope, for walls. A closed curve ends in its first frame.
- **Nothing folds inside a tight bend**: what would pass the bend's room (`Bend`) is drawn in, the room changing by at most half
  a metre a metre, or neighbours fold anyway.

## Drawn out

- Outlines are written as a `shape`'s `points`, `;` between separate ones; none is a round; `MOST_CORNERS_OF_A_PROFILE`. Winding
  is free. Corners sharper than 40 degrees are edges.
- Parts of 8 to 32 m with border-keeping hierarchies (`in_hierarchies_that_keep_their_borders`) on one shared lattice, so no
  cracks.
- A picture is `covers` long at mid-face, a whole number per run of at least eight stretches (**per run, so a moved point touches
  only neighbours**), upright and never mirrored.
- **A part is named by what made it** (`Library::part_along`, `DRAWN_AS`, `MODELS_COOKED_AS`), cooked once; a moved point remakes
  the two stretches each side; material is lent.
- **`Draws` is all the bringing asks of a shape**: its parts by name and a strip each. Blocks (`rooms.md`) come the same way.

## Joined and bent

- A `moulding`'s model is taken as it stands (`Stock`): the nodes of its file in rest, joined by material, turned by whole
  quarter turns. Skins, morphs, motion and lamps of the file are not carried, and that is said once.
- Its length is its box's, or `long` where it is modelled to overlap. **A run takes a whole number of lengths, stretched evenly**,
  so a moved point touches only its neighbours.
- Triangles are cut at the planes of the stations, each edge in one order, so both sides of a cut agree to the bit. A vertex goes
  by the two stations of its frame, normals by cofactors. Lengths meet where the next one's coordinate begins, so joints are exact.
- Parts hold at most `LONGEST_PART` metres and `MOST_TRIANGLES_OF_A_MOULDED_PART`, a curve `MOST_TRIANGLES_MOULDED`; what
  passes is not laid and is said. A heavier model is refused (`Unmoulded`). Copies are not placed many times: each part is a mesh.
- A part's name holds the digest of the loaded geometry, not the file's name, so a packed game finds what was cooked. **What it
  wears is lent by the base model** (`Lent::its_own`), so textures are held once.
- `first` and `last` stand unbent at the ends of an open curve, as a row's.

## Cooked ahead

`cooked_ahead` and an export cook the parts of profiles, mouldings and blocks from the written scene (`LaidAcross`), by the
functions playing uses, so the names agree. **What is `grounded` is left to the playing machine** and counted: its shape needs the
ground as loaded. A packed game reads a part from its shipped library before the person's.

## Stood in a row

- Model width lies along the curve (`turned` otherwise). Spacing is fitted per run, at least four; `at_points` makes each stretch
  a run.
- **Chance is from `number`, stretch and index**, so a far new point turns no others.

## On the ground

- `grounded` takes the highest terrain or `static` solid up to 2 m above, so it never climbs a roof it passes under. **Other rows
  and profiles are no ground**, or crossing ones climb for ever.
- Laid again as ground changes (`LiesOn`), checked four times a second; ground is `Groundwork` (`physics.md`).

## In the world

- `Along` cooks and casts on one thread, nearest first, and plans in the frame or, what is long, on another that needs no
  shared hands, so neither holds up the other. **Letting go waits for both threads**, or one is still in the driver at exit;
  a panic of either is raised again in the frame.
- **What is long is planned off the frame** (`is_long`, by the steps its points, metres and models take, against
  `MOST_STEPS_PLANNED_IN_A_FRAME`), by the same `planned`, so names agree. What is short, and the first plan of anything,
  is planned in the frame. Many close points are long too: a point costs as much as some 250 m.
  - Until a plan comes the old one is shown and solid, and nothing is cooked or cast for it (`is_calm`). One `Wish` waits at
    most (`Behind`), the newest; a plan older than the wish is still laid, so what is dragged follows, and the wish is sent next.
  - What comes for an entity gone, for one planned in the frame since or gone back to what is shown is let go of, by its number.
  - What is `grounded` goes too, over a copy of the lands and still solids around it (`GroundSetAside`), taken as it is sent and
    sorted on the thread: planning it costs four times as much as what floats, copying next to nothing. Moved whole, it lies
    by its old ground for a frame or two.
  - **Nothing without a live picture waits on a thread's speed**: `follow_until_all_is_here` lays all that is wished before it
    goes on, `follow_with_no_picture` plans in the step that asks.
- Only over half a pixel is there (`PIXELS_WORTH_DRAWING`).
- While changing, at most `DRAFTED_AT_ONCE` parts are drafted unhierarchied; cooked after `CALM_AFTER_A_CHANGE`.
- **Solid by a `solid` on the same entity** (a shown `model` is solid by that instead). A row is a `Thicket` (`physics.md`), each
  by its hull or mesh; a profile or a moulding a `LaidForm` per part, any shape but hull being mesh. **A hull fills a bend**, so turning walls
  want `mesh`.
- Walkers are stopped by it and find the gaps; a gap is two entities. Nothing is told or saved: all work it out from the points.

## In the editor

Drawn and dragged as dolly points (`Dollies`, `Stage::led_by`), as rivers and roads are; `lays_a_curve`, and *Another point of
the curve* (`goes_on_after`).

## What it costs

A kilometre is about 50 ms to make. Dragging one of 65 points of a 10 km profile costs a frame 0.16 ms beside its drafts, where
planning it there took 2.8 ms at the least; `grounded`, over hills and 500 stones, 0.42 ms for 11.4 ms (a `quick` build,
`what_a_frame_costs_while_a_point_of_ten_kilometres_is_dragged`). Drafting the changed parts near the eye is still the frame's.
Unchanged, `Along::follow` is 0.1 to 0.3 ms.

A kilometre of a model of 120 triangles, 2 m long, is 50 parts and 112 000 triangles: about 1.3 ms to plan, 45 ms to cut and
bend, and 1.2 s on one thread to cook with its hierarchies, which cooking ahead takes off the first play.

## What is not laid

What hangs by its length is a `cable` (`ropes.md`). A moulding follows no cable's hang, has no corners modelled apart and
chooses no models by chance.
