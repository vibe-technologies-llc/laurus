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

Fences, walls, kerbs, pipes and rows of lamps: a few `point`s right below an entity, and one or both of two parts on it.

- **`row` stands models along the curve, `profile` draws a cross-section out along it.** They are two parts since they share
  the curve and nothing else, and both may be on one entity: the posts and the rails of one fence go through the same points.
- **The curve is the one everything else goes along** (`Rail`, `cutscenes.md`), through the same `point`s by `rank`. `Stretch` is
  one piece of it between two points, which is what is taken apart here, since a curve sampled as a whole says nothing of
  where its points are. It is worked out in the frame of the entity and in doubles, so one that is moved, turned or a region
  away is made once.
- **A `point`'s own `roll` leans what is laid there**, to its right as an entity's does, and eases to the next
  (`a_point_that_is_rolled_leans_what_is_drawn_to_its_right`).
- **What a file says of it is never trusted**: points at one place are one, one that is not a number or past ten thousand kilometres is left
  out, one alone lays nothing, `MOST_POINTS` are read, and at most `MOST_IN_A_ROW` stand in a row, which then stand farther apart and it is said
  (`whatever_a_curve_is_through_what_is_drawn_along_it_is_sound`, `whatever_a_file_says_is_laid_ends_in_something_sound`,
  `a_million_of_a_row_are_no_more_than_may_stand_and_every_one_is_sound`).

## The frame

- **A `Track` is the curve as stations**, one every five degrees it turns or so many metres, each with where it leads, what is up and what
  is to its right.
- **It turns as little as it can from one station to the next** and is brought back upright at each point little by little, so nothing
  twists over a loop, and what climbs and turns a corner is level across
  (`a_frame_does_not_twist_over_a_loop`, `what_climbs_and_turns_a_corner_stays_level_across_wherever_it_is_not_steep`).
  Bringing it back at every point is also what keeps a point's say to what is beside it. Where a curve goes nearly straight up nothing says
  what is upright, and it goes on as it was.
- **`upright` keeps plumb instead**, for walls: the outline stands as it is written and is only sheared by the slope.
- **One that closes ends in the very frame it began in** (`a_curve_that_closes_comes_back_to_the_very_frame_it_left_by`).
- **Nothing folds over inside a bend tighter than it is wide.** Each station has the room its bend leaves (`Bend`) and what would
  reach past it is drawn in. The room narrows and widens along the curve by half a metre a metre and no faster, since two
  stations beside one another with very different room folded all the same
  (`nothing_folds_over_where_a_bend_is_tighter_than_what_goes_round_it_is_wide`).

## Drawn out

- **An outline is written as a `shape`'s `points` are**, to the right and up, a semicolon between two that lie side by side; none
  written is a round. At most `MOST_CORNERS_OF_A_PROFILE`. Which way round it is written makes no difference, and one that crosses itself is drawn as
  it says.
- **Corners sharper than forty degrees are edges** and the rest is smooth, so a round is round and a kerb is not.
- **It is made in parts of 8 to 32 metres**, each with a hierarchy of its own that never touches its borders
  (`in_hierarchies_that_keep_their_borders`), and every corner lies on one lattice shared by all of them. So two parts meet to the bit however coarsely
  either is drawn (`parts_meet_with_no_crack_and_leave_nothing_open_but_the_ends`,
  `a_part_keeps_where_it_meets_the_next_however_coarse_it_is_drawn`).
- **A picture is as large as `covers` says**, measured along the middle of each face, so outside of a bend it is drawn wider and inside
  narrower by as much as the bend does. A whole number of them is fitted to each run of stretches, which must be at least eight: they are off by a sixteenth
  at most, and the last run of an open curve is exact
  (`a_picture_is_as_large_at_every_bend_as_the_bend_leaves_it_and_no_run_is_off_by_much`). Fitting run by run
  and not over the whole is what makes a moved point a matter of its neighbours. A picture stands upright and is never mirrored on either side of a wall
  (`a_picture_stands_upright_and_reads_the_same_way_on_both_sides_of_a_wall`).
- **A part is named by what made it and nothing else**: its stations, its outline and where its pictures begin, around its own middle.
  It is cooked once, kept with the models in the library (`Library::part_along`) under that name with `DRAWN_AS` and
  `MODELS_COOKED_AS` in it, and read ever after
  (`a_part_is_made_once_and_read_ever_after`). A point that is moved makes the parts of the two stretches either side of it again
  (`moving_one_point_makes_only_the_parts_beside_it_again`). It wears its material as something lent, so another material makes nothing again.
- **An export makes them on the machine it is played on**, in the person's library, as `cook` cooks what files name and these are named by none.

## Stood in a row

- **A model's width lies along the curve**, its left end toward the first point; `turned` is for one made otherwise. One that is not
  `upright` leans with the curve, or with the ground when it is `grounded` (`a_row_that_leans_stands_on_the_slope_and_one_that_is_upright_plumb`).
- **The spacing is made a little more or less so a whole number fits**, run by run as the pictures are, with at least four to a run. With
  `at_points` every stretch is a run and something stands at each point (`every_point_is_stood_at_when_it_is_asked`). Neither `first`,
  `last` nor `at_points` said is the model itself.
- **Chance is worked out from `number`, the stretch and which it is in it**, so a point added far away turns none of the others.

## On the ground

- **`grounded` lays it on the highest of the terrains and of what is `static` and solid** no more than two metres above the
  curve or the terrain there, or anywhere below, so it does not climb onto a roof it goes under. What is drawn out asks once a metre, at `aside` from the curve;
  what stands in a row asks where each stands.
  Other rows and profiles are no ground, or two that cross would climb one another for ever.
- **It is laid again as that changes** (`LiesOn`): another ground made of a terrain, as it is while one is sculpted, or
  a solid that came, went or moved within reach
  (`what_is_laid_lies_on_the_ground_and_on_what_stands_there_and_goes_with_it`). It is looked at four times a second and not each frame.
- **What is asked is `Groundwork`** (`physics.md`), which a scene keeps while anything in it is `grounded`, played or not.

## In the world

- **`Along` holds what is laid**, one in a `Stage`, and does nothing for a scene with neither part.
  What is planned is planned in the frame; what is cooked and cast is worked out on one thread, the nearest first.
  Who lets go of it all waits for that thread (`nothing_is_still_brought_once_what_is_laid_is_let_go_of`), or it would still be in the driver as the program ends.
- **Only what is larger than half a pixel is there** (`PIXELS_WORTH_DRAWING`), parts and chunks of thirty-two of a row
  alike. The renderer is told of ordinary placings and knows of no curve.
- **While it changes, what changed is drafted**: at most `DRAFTED_AT_ONCE` parts without a hierarchy, in the frame, the rest as they were. Once nothing has
  changed for `CALM_AFTER_A_CHANGE` they are cooked and take the drafts' place
  (`a_point_moved_while_a_scene_is_edited_is_followed_at_once_and_seen`).
- **It is solid by a `solid` on the same entity.** A row is a `Thicket` as plants are (`physics.md`), so only what is near someone
  is there, each solid by its own model's hull or mesh. A profile is a `LaidForm`, a shape a part. Any other `shape` than
  a hull is its mesh, since the size of a box says nothing here. **A hull is of each part**, so along a bend it fills the bend: a wall that turns wants `mesh`.
  An entity that shows a `model` too is solid by that one.
- **Walkers are stopped by it and find the gaps** (`a_walker_is_stopped_by_what_is_laid_along_a_curve_and_finds_the_gap_in_it`): a gap is two
  entities, for nothing cuts one out.
- **Neither part is told or saved by any means of its own.** Everyone works the same out of the points, to the bit.

## In the editor

- **The curve of what is chosen is drawn and its points are dragged** as a dolly's are (`Dollies`, `Stage::led_by`), and so
  are a river's and a road's. The add menu lays a row or an outline with two points (`lays_a_curve`), and while a curve
  or a point of one is chosen it has *Another point of the curve*, halfway to the next or on from the last (`goes_on_after`).

## What it costs

Release, on the development machine at 1920×1080, ten kilometres of either through 250 points over a terrain:

| | wall, 498 parts | fence of rails and 4500 posts |
|---|---|---|
| planned, on the frame, whenever a point or the ground changes | 9 to 12 ms | 11 to 15 ms |
| parts made and cooked the first time | 0.5 s | 0.16 s, those near enough to be seen |
| read again from the library | 0.4 s | not measured apart |
| form cast | 10 ms | 9 ms |
| `Along::follow` with nothing changed | 0.2 to 0.3 ms | 0.1 to 0.2 ms |
| the frame against the same without it, 5.8 ms | +0.4 to 0.7 ms | +0.7 ms |

So a kilometre is about a millisecond to plan and 50 ms to make. One point moved makes 12 of the 498 parts again. **Planning is not cut into pieces**:
dragging a point of something ten kilometres long costs its ten milliseconds each frame, which one of a kilometre does not show.

## A cable that hangs

Not built. It is the same drawing: a list of points of its own, worked out from how long it is and what it weighs, handed to `Track::through`
in place of the entity's, and `DrawnAlong` for the rest. What sways each frame wants those points again each frame and so a mesh
that is bent (`cloth.md`) and not one that is cooked. **Nor is a model joined end to end and bent**: it would be a
part made of the model's triangles, cut where stations are and carried by the same stations, and nothing of the frame, the parts, the
library or the ground would be otherwise.
