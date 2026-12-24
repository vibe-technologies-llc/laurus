---
paths:
  - "crates/laurus-physics/**"
  - "crates/laurus-runtime/src/person.rs"
  - "crates/laurus-runtime/src/behind.rs"
  - "crates/laurus-runtime/src/behind/**"
  - "crates/laurus-runtime/src/heading.rs"
  - "crates/laurus-runtime/src/heading/**"
  - "crates/laurus-runtime/src/game.rs"
  - "crates/laurus-runtime/src/driving.rs"
  - "crates/laurus-runtime/src/driving/**"
  - "crates/laurus-runtime/src/ragdolls.rs"
  - "crates/laurus-runtime/src/ragdolls/**"
  - "crates/laurus-runtime/src/shelter.rs"
  - "crates/laurus-runtime/src/shelter/**"
  - "crates/laurus-runtime/src/blown.rs"
  - "crates/laurus-runtime/src/blown/**"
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
  own `model`, or of the `tilemap` or the flat `shape` beside it (*In a flat scene*). With `lets_through` it stops nothing and only tells who is in it.
- **A solid without a body stands still** and is moved by moving its place.
- **`body` makes it move**: `loose`, by what pushes it, or `led`, by the game, shoving what it
  meets. **Solids below a body are one with it**, found by the nearest ancestor with one
  (`solids_below_a_body_are_one_with_it`).
- **A loose body is never a `mesh`**: a surface has no inside to be heavy or to be pushed out of.
  It is warned about and given no shape; a hull is what is meant.
- **`kilograms` wins over `density`**, spread over the solids by their volume.
- **`sounds_like` is what a solid is to sound** (`Sounds`): stone unless said, or wood, glass, cloth, metal, earth or
  water, each with what it absorbs and what it lets through in three bands. It is packed into the collider beside the
  entity, so `Hearing` answers it without the world, the first thing met or each thing crossed once, up
  to as many as it is asked for (`a_ray_of_sound_crosses_each_thing_once_and_says_what_it_is_made_of`).
- **What has no solid can still stop a sound** (`Barriers`): a `Barrier` is the triangles of a model kept for sound alone,
  shared by all that wear it and kept beside the forms (`Forms::barrier_of`), and a tree over where each stands is
  mended as few move and built anew as many do (`many_models_moved_at_once_are_met_as_few_are`). Each triangle says what it sounds like
  (`Traced`), and what a joint moves is a `Leaf` apart, which `Barriers::hangs` puts where the joint is
  (`a_leaf_is_met_where_its_joint_has_it_and_at_rest_where_no_joint_says`); an entity is one in the tree with its leaves around it. Nothing touches it, and no
  body, walk or ray of a script asks it. `Hearing` is given it as `Drawn`, with who is left out, or is `by_the_solids` alone
  (`sound.md`).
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
- **`ground_under` is what feet ask** (`motion.md`): straight down, past the walker something hangs from and all below
  it, past other walkers, and by that walker's own layers. What it begins inside of, or is too steep, is no ground.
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
  sixtieth is smooth on any display. Physics gives it to every body. What a script sets down more than
  two metres away is shown there at once and not on the way
  (`who_is_set_down_elsewhere_is_shown_there_and_not_on_the_way`).
- **A body taken away lets go of its shapes by a hook**, not by a list of what was removed, since
  that list is cleared each frame and not every frame has a step.

- **A place follows its body and never its speed.** Rapier brings what is sunk out of what it fell into with no speed at all: a ball, met at one point,
  is told to go at exactly nothing while it is lifted out by centimetres. So the pose a place was last told from is kept (`lay` of an `Embodied`), and a place is left as it is
  only where the body has neither speed nor another pose. Told by speed alone, a ball that fell far was shown and saved up to centimetres deep in a floor its body had long left, in 3D as in a flat
  scene. All that falls comes to rest within a tenth of a millimetre of the ground, from half a metre as from forty, and is given back less than a twentieth of the speed of its fall
  (`what_falls_into_the_ground_comes_out_of_it_before_it_sleeps_and_is_not_thrown_up`).
- **A body that hangs from another is placed after it**, and as long as that one may have moved, since its
  place is told from there (`bodies_that_hang_from_bodies_are_placed_from_where_those_are_now`).

## What is told without a step

A world that stands still, as one being edited does, has no bodies in it, and what is solid there and what its joints
allow is read from the parts alone.

- **`bulk_of` is the shape an entity is to the touch and `joint_of` what its joint allows and whom it holds**
  (`bulk.rs`, `allowed.rs`), each worked out by what a step uses: `Made` says what a solid is made of, `Held` which two
  a joint holds, `Meeting` where they stand, and each joint's own `limits` what it is stopped at. So a shape or a limit is
  resolved once, and what is drawn is what is felt
  (`a_ray_meets_each_shape_where_what_is_told_of_it_says_it_ends`, `a_door_is_stopped_where_the_ends_of_its_arc_are_told`).
- **`treads_of` is where each wheel of a car would touch** (`treads.rs`): the cylinder a step casts, cast against the
  shapes the solids beside the car would be, built from their parts since there are no colliders, past the car's own, what
  lets through and what the car's `layer` passes. What is strewn is not met
  (`a_wheel_touches_solid_ground_within_its_travel_and_hangs_past_it`).
- **`Groundwork` is what a foot stands on** (`groundwork.rs`): every solid as its parts have it, sorted by where it is, so a
  ray meets what is near it alone. `groundwork_is_laid` keeps it, only while a scene has a `foot`, water or something laid on the ground
  (`along.md`, for which it is kept while played too), and builds again just
  the solids that were moved, changed, brought in or taken out. Which of them are ground is asked as a game asks it, and a
  flat scene has none (`ground_is_met_as_the_parts_have_it_and_follows_what_is_moved_taken_out_or_let_through`).
- **`Hanging` is how both climb**: the world itself or a system's `Whereabouts`, so what a system finds above and below an
  entity is what is found with the whole world at hand.
- **What a joint allows is told in the joint's own axes**, the bearings of a hinge as turns about its down, or into the picture in a flat scene, and
  `Turning::arm_at` is where the middle of what it holds then is.
- **A hull is told by its edges**, up to `MOST_EDGES_TOLD_OF_A_HULL`; what has more, a mesh and a terrain by the box around it.
  What waits for its form, is strewn or is a loose mesh has no shape to tell.

## Heavy on light

- **While anything loose bears another more than forty times as heavy, all that is awake is solved harder** (`holds_what_is_heavy_on_what_is_light`, `bearing.rs`): 24 turns of the solver a step for 4, and
  contacts that spring 120 times a second. A contact is a spring as stiff as the lighter of its two is heavy, so under what weighs a hundred times as much a chip was pressed 17 to 20 centimetres into it and into the ground, was squeezed out,
  thrown up and landed under it again, for good, or went through the ground. A light thing is now sunk into by a few centimetres where it is jammed and by less than under something only heavy where it lies free
  (`what_is_light_is_sunk_into_less_by_what_is_far_heavier_than_by_what_is_only_heavy`).
- **It must be pressed by it, by five times its own weight**, so a pebble that leans on a boulder or is pushed along the ground by a car asks for nothing. It is told from the contacts of the step before, so it is the same at every
  frame rate, and is over in the step after the last of them.
- **It is the whole step that is solved harder and not those two alone.** Rapier has one stiffness for all contacts, and turns given only to who bears and who is borne let heaps sleep and left the light as deep in the heavy.
  Stiffer still throws things up in a plane, and fewer turns cannot follow springs as stiff. It costs what the turns cost, and in a heap of both next to nothing, for what is not crushed touches less (*What it costs* in `breaking.md`).

## Joints

`hinge`, `rail`, `socket`, `weld`, `rope` and `spring` (`joints.rs`) are parts of an entity that stands where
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
- **The axis is the joint's own up**, but for a hinge in a flat scene. A hinge turns as a bearing does, and its limits and a rail's are said of
  where the thing held stands from the joint by its own `place`, so a door placed open is open, and one that is
  loaded half open knows how far it may still go
  (`a_hinge_made_while_the_door_stands_open_knows_how_far_it_may_still_go`). Nothing is remembered from how
  it was first made.
- **A hinge and a rail have a motor**: the speed they seek and the most they push with; with a `strength` and
  no speed it is a brake.
- **A hinge closes by itself if it `rests_at` some bearing** (`closers.rs`): drawn there with the `pull` it has a quarter turn
  away, and less the nearer it is, and `slowed` by a share of what it takes not to swing past. At 1, unsaid, a door just shuts; below,
  it swings through and comes to rest, as a saloon's does; above, it creeps; at 0 it swings on and on. The share is the same for a
  light door and a heavy one (`a_closer_slows_a_light_door_and_a_heavy_one_by_the_same_share`), since the damping is worked
  out from what the leaf weighs about its hinge, again each step, as a hull may come late. What it hangs from is taken to stand
  still, so between two loose bodies it swings less than said.
- **The motor has the last word**: while a hinge has any `strength` its closer does nothing, so a brake holds a door open and a
  script shuts it by taking the strength away (`a_motor_has_the_last_word_over_a_closer_while_it_has_any_strength`).
  Limits outdo both, and a rest past one presses the door against its stop. It is drawn the shorter way round, even
  into a limit, so a rest stands no more than half a turn from either.
- **What has a closer or is driven sleeps only once it truly stands still** (`resting.rs`): what rapier calls still by itself is
  anything slower than a tenth of a metre a second, so a door stopped several degrees ajar or a motor half a second after it began.
  `sleeps_below` lowers that for both bodies and never raises it, since two joints may want it of one body; `lets_go_of` gives it back.
- **A motor counts as still at a twentieth of the speed it seeks**, or sooner where that is fast (`motors.rs`), so an hour hand goes on
  (`a_slow_hinge_goes_on_for_a_minute_and_sleeps_at_its_limit`, `a_slow_rail_goes_on_for_a_minute_and_sleeps_at_its_limit`).
  At its limit, or against what it cannot push, it sleeps and is woken as anything is. A brake is left to sleep as any body does, so
  parked doors cost nothing (`a_brake_sleeps_and_a_motor_that_becomes_one_does_too`).
- **A motor gives way to a load before it is at its strength**, which it reaches only 0.02 of a metre or a radian a second away from the speed it
  seeks: a lift as strong as twenty-five times its weight rises 0.8 mm/s slower than said, so a very slow one needs strength to spare.
- **A socket `leans` so far from the joint's own up and `twists` so far about it**, either way, each a free choice. Both are said
  of the held thing's own up by its `place`, as a hinge's limits are. The lean is a true cone, rapier's limit of two coupled
  axes; its limits axis by axis are none. The cone's least is below nought, or what hangs dead straight is
  locked one way (`within_its_limits_a_socket_swings_as_one_without_them`).
- **A limit is met once it is passed**, by what is turned through in a quarter of a step: a degree at five radians a
  second, two in a chain of loose limbs. Upside down there is no telling a twist from a lean, so what `twists` so far and may
  fall all the way over is given a `leans` too.
- **A joint that nothing hangs from has no such place**: what it says of angles is from how it stood as it was made.
- **A rope and a spring go from the joint to the middle of what hangs from them**, and the two still meet each
  other; what the other joints hold does not touch what it is held to. A `cable` beside a rope draws it, and changes nothing of
  what it holds (`ropes.md`).
- **`breaks_over` is in newtons**, of the pull along and not of the twist. One that breaks says `is_broken` in
  its own part, so it is saved, and a script mends it by taking that back; the joint, what is above it and what
  hangs from it are told `broke`.

## In a flat scene

A scene with `[flat]` (`2d.md`) is felt in one plane, the picture, so nobody making one thinks of depth. `Physics` holds
that `Plane` (`plane.rs`) while the scene is flat and nothing where it is not: a 3D scene goes through none of it.

- **Everything solid is felt at one depth, whatever its place's Z**, which stays what it is for drawing: which stands before
  which. Two crates metres apart in depth meet, and a sprite brought forward to be drawn before a wall is still stopped by it
  (`things_at_other_depths_of_a_flat_scene_still_meet`). To keep two apart is what layers are for. What a place says of depth and
  of tilt is never written: a step adds to a place only what the body went across, up and round within the picture
  (`Plane::place_after`, `a_body_in_a_flat_scene_never_leaves_its_plane_under_any_push`).
- **Loose bodies turn about the way through the picture alone, and their depth is held by the step, not locked.** Their turns about X and Y are
  locked (`Plane::holds`), and what a game sets of those or of their going along Z is dropped. Rapier 0.36 solves the rubbing at a contact along
  two ways at once, across the picture and through it, by one 2×2 system: with Z locked that system has no inverse, it answers naught for
  both, and a crate shoved at 1 m/s slides for ever. So Z stays free in the solver and `Physics::goes_a_step`, which the world and what is
  *driven again* both step by, puts back after each step whatever went through the picture, be it a limb at its own depth
  (`a_crate_shoved_over_tiles_seen_from_the_side_comes_to_rest_as_far_on_as_it_rubs`,
  `a_figure_flung_along_in_a_flat_scene_comes_to_rest_with_each_limb_as_deep_as_it_was`).
- **What faces out of the picture pushes within it** (`faces_within_the_plane`): the way a contact faces is laid into the picture before it is
  solved, and one that faces the viewer stops nothing. A model's hull whose sides lean would else push things through the picture and be
  pushed back, which holds up less than it should and never sleeps
  (`a_model_whose_faces_lean_out_of_the_picture_bears_and_stops_as_if_they_did_not`). Less than 1e-12 m or m/s a step is left be, since a body
  put back is a body moved and wakes all it touches. So a stack sleeps
  (`a_stack_in_a_plane_stands_and_sleeps_and_what_lies_on_a_crate_goes_with_it`): 400 things at rest cost 0.06 ms a step, and 0.8 ms when shoved
  about in heaps, against 0.5 in 3D (`what_hundreds_of_things_cost_at_rest_and_shoved_about`).
- **Things slide, roll, tow and stop as they do in 3D**, to within 3%
  (`what_is_shoved_rolled_or_leant_on_in_a_plane_goes_as_far_as_it_does_where_there_is_depth`,
  `what_is_welded_and_what_is_tied_in_a_plane_slides_to_rest_as_it_does_where_there_is_depth`,
  `a_slope_in_a_plane_holds_what_rubs_enough_and_lets_the_rest_slide`), so `drag` is for air and never for a floor. A walker pushes with no more than its
  soles hold, eight tenths of its weight: what is to be shoved about by hand is made light or smooth, as the crates of
  `scenes/yard.toml` are.
- **A box is as deep as its longest side** while it is felt, or a thin one pressed into another would find its nearest way out
  through the depth, where it may not go, and sink. It weighs and floats by the depth it is written with: the share of it that is
  its own is packed into the collider (`thinned_to`, `volume_of`,
  `a_thing_as_thin_as_paper_stands_and_weighs_as_it_is_written`).
- **What is turned out of the picture is felt as it is seen** (`TurnedOut`, `Fitted::seen`): a `pitch` or a `bearing` gives a solid the silhouette it is drawn
  with, whichever its shape (`a_shape_turned_out_of_the_picture_is_felt_by_its_silhouette`,
  `a_model_turned_out_of_the_picture_is_felt_by_its_silhouette`,
  `a_flat_shape_turned_out_of_the_picture_is_felt_as_narrow_as_it_is_seen`). So the `solid.size` of one seen from its end is its true size, and one
  that said the size as seen instead is felt as wide as it is deep. A ball stays one, a capsule is a shorter one, a cylinder seen from its end is a ball, whose one
  point of contact is exact where rapier's on the rim of a cylinder wanders and sets a barrel rolling by itself, and seen from its side it is itself. The rest is the outline of its
  corners, drawn out as deep as it is long, a box where that is a rectangle. What is turned within the picture alone goes through none of it.
- **It weighs, floats and turns as what it is** (`thinned_to`, `Balance`): the share of the outline that is its own is packed into it as a thin box's is, and how hard it is to turn
  is told from its true shape, since a cube seen from a corner fills a hexagon that would be two thirds harder to turn
  (`a_box_seen_from_another_side_goes_floats_and_weighs_as_one_written_as_it_is_seen`,
  `what_is_seen_aslant_turns_as_easily_as_what_it_is_and_not_as_its_silhouette_would`).
- **A hollow `mesh` is turned and not outlined**, for the outline of a room is a block nobody can be in: each piece of a model that fills less than
  nine tenths of its hull is felt where the plane cuts it (`a_hollow_model_turned_out_of_the_picture_still_holds_what_is_thrown_in_it`). A `tilemap` seen from behind is
  mirrored as it is drawn (`tiles_seen_from_behind_are_felt_where_they_are_seen`), and one turned part of the way is felt as if it faced the viewer: a map is ground to be
  walked along, and one leaning into the picture is a fault of the scene.
- **It follows what turns it while played**, be that a script, a lane, a body it is under or what is led
  (`what_is_turned_while_it_is_played_is_felt_anew_and_as_it_was_once_turned_back`): the solids of what the game turned otherwise are made anew, and physics itself never turns
  anything out of the picture, so what only tumbles is made once. A thing spun like a coin is made anew every step, for as long as it spins. Fluids, what `lets_through`,
  platforms and the hulls of vehicles and boats are outlined as any solid is. A walker's own capsule stands upright whatever its place says, and the limbs of a figure lie
  where its bones do.
- **What balances on something round is turned by where it is met as the step ends** (`takes_what_balances_where_it_is_met`). Over the four turns of a step rapier keeps the arms a contact had as
  the step began, so what rocks is righted by where it was and gains up to 2 % of its energy a step: a plank on a barrel swung ever wider. Once a step is done,
  what pressed at a ball or at the end of a capsule is taken at the arm it has there now, and the difference is the twist each side is given. That takes a little out of rocking and nothing out of rolling, whose arm does not
  change, so a barrel goes as far as in 3D (`a_plank_nudged_on_something_round_that_stands_rocks_less_and_less_and_rests_on_it`,
  `a_plank_on_a_loose_barrel_comes_to_rest_on_it_or_beside_it`). It is all worked out from the contacts of that step, so nothing of it is kept in a save. How hard a body is to
  turn is asked about the axis through the picture (`as_hard_to_turn_in_the_picture`), since the principal axes of one made of several solids come in any order. In 3D rapier is left
  as it is. Mended in rapier itself it would be the arms worked out anew at each turn of the solver from where the two shapes are then, as it does for how deep they are.
- **Contacts spring twice as fast as in 3D** (`contacts_felt_in`, `TIMES_A_SECOND_A_CONTACT_IN_A_PLANE_SPRINGS`), 60 times a second, which is a quarter of the turns the solver takes and as stiff as those can follow. A contact in
  rapier is a spring as stiff as the lighter of the two is heavy, so what is light is sunk into by as many times a fixed depth as what it bears is heavier than it is: 0.3 mm at the 30 rapier has, and a quarter
  of that here (`what_is_light_is_sunk_into_by_what_lies_on_it_a_quarter_as_far_in_a_plane`). A chip under a wall lay 11 mm deep in it, which is seen from the side, where nothing hides it. In 3D it is left as rapier has it, as
  vehicles and boats are tuned to that, but where the light bear what is far heavier (*Heavy on light*).
- **Nothing is turned out of the plane by its own spin** (`Plane::holds`). Rapier turns what spins as a top does, and where a piece is harder to turn about one way across the picture than about the other,
  a last bit of rounding grew to a full turn out of it within seconds, though both those turns are locked: a place is told without it, so the piece was drawn upright and felt lying down. In a plane there is nothing for a top
  to do, so that is left out (`what_spins_long_in_a_plane_never_turns_out_of_it`).
- **A piece of what broke is solid as its silhouette**, drawn out in the same way, since a thing in a flat scene is cut from front to back (*In a flat scene* in
  `breaking.md`).
- **Tiles are solid by one outline.** A `solid` of shape `mesh` beside a `tilemap` is every tile in it as its `feels` says (*How tiles
  feel* in `2d.md`), and what is felt is the edge of all that is filled, slopes with it, as straight sides from corner to corner,
  drawn out in depth. A box a tile, or a row
  of boxes, has a seam at every joint, and a box sliding over one catches on the corner it is a hair below; an outline has none
  inside it (`a_box_and_a_ball_slide_over_a_row_of_solid_tiles_without_catching_on_a_seam`,
  `a_walker_crosses_a_row_of_solid_tiles_without_a_snag_at_any_speed`). Tiles that are only to be seen go in a tilemap of their own
  without a `solid`.
- **The outline is kept in blocks of 64 tiles a side, and a tile painted makes anew only the blocks it touches** (`Tiled`, `Paving`), a
  collider a block for the ground and one a platform. **A straight run is never cut at a border**: it belongs to the block it begins in and reaches as far as it
  goes, over as many blocks as that is (`Runs`). Cut there, however well the halves were joined, a box at 45 m/s fell metres behind and a
  barrel stopped dead, since what goes fast is swept against each triangle by itself. Where runs of two blocks meet at a corner, each block holds a millimetre of the other's
  (`GoesOn`), so the edge there leans as it would in one mesh and lets nothing catch
  (`a_map_made_by_blocks_has_the_sides_and_platforms_of_one_made_whole_and_leans_as_it_does`,
  `what_slides_over_a_border_of_level_ground_goes_as_it_does_where_there_is_none`).
  Runs are found by their corners and by the blocks they pass, so what a tile cuts or joins is found without a look at the rest, and a map painted is, side for side, the
  one made afresh (`a_map_painted_again_and_again_is_made_of_what_one_made_afresh_is`): a save loaded or one who joins feels the same ground.
- **What a tile painted touches is woken, and the rest never knows** (`Sorting::painted`): what rested on a side that is gone falls, what lay asleep across a side that
  comes is woken and pressed out (`what_stands_on_tiles_taken_away_falls_and_what_lies_where_tiles_come_is_woken`), and a crate two tiles away lies still
  (`a_crate_at_rest_stays_while_tiles_beside_and_far_below_it_are_painted_every_step`). A map of 4096 a side is made in 0.1 s where one mesh of it took 0.5, and painting one tile of it adds 0.2 ms to a step, 0.15 at 256 a side
  (`what_it_costs_to_paint_a_tile_of_a_solid_map_every_step`): with blocks of 32 it was twice that, in the four times as many colliders. A map that changes size, metres, feels, its `solid` or what bears it, or of which more
  than an eighth is painted at once, is made whole anew.
- **A map in many colliders is one thing to whoever asks**: `Touches` tells it met once and left once, whatever blocks and platforms are gone over or
  made anew meanwhile (`TilesTouched`, `a_map_is_told_as_one_thing_met_once_however_many_blocks_are_crossed_or_painted`), and a sound goes through its ground as one wall
  (`a_sound_goes_through_the_ground_of_a_map_once_whatever_blocks_and_caves_it_goes_over`).
- **What lets through, or is a fluid, is made of boxes and wedges instead** (`Bulk`), since an outline has no inside to be in, block by block as ground is,
  so painting it makes anew only the blocks painted in, or all where more than an eighth is painted at once. **It stays one thing**: met once and left once
  (`a_pool_and_a_map_that_lets_through_are_each_met_once_and_left_once_however_they_are_painted`), and a fluid of tiles is one water whatever its blocks
  (`Pool`, *Fluids*), lifting and holding back as one box of its shape would
  (`what_floats_over_the_borders_of_a_pool_of_tiles_goes_as_in_one_box_of_water_however_it_leans`,
  `a_swimmer_crosses_a_pool_of_tiles_on_its_top_as_one_box_of_water`). A tile painted in every step adds 0.1 ms to one at 256 a side and 0.2 at 4096, where
  the whole pool is one water; one of 4096 with sixteen thousand holes in it adds half a millisecond (`what_it_costs_to_paint_a_tile_of_a_pool_every_step`, ignored).
- **A platform bears from above and lets through from below.** It is a `solid` that `is_a_platform`, or a tile that feels like one. The
  walk is what decides for a walker (`Around::treads`): a top counts only if the feet were above it when the step began, its own rise
  taken off, or if it is what is stood on, and nothing else of a platform is met at all, so a leap through one goes as it would with
  nothing there (`a_leap_through_a_platform_never_snags_on_its_edge_whichever_way_it_goes`). One is dropped through by a leap asked
  for on it with a wish down or crouched (`is_asked_to_drop`), until the feet are out of every platform, so those one over another are
  dropped through one at a time. For what is loose the contact is taken out as it is solved (`KeptApart`): a platform bears what comes
  onto it from above, sunk no deeper than one step of its fall, and lets by what is met deeper or from the side. Rapier's own helper
  for this turns a pair away for good at the first touch from the side, which every crate sliding onto a platform begins with
  (`a_crate_slides_from_ground_onto_platforms_over_slopes_and_back_without_catching`). Seen from above a platform is as whole as
  anything.
- **A wall of tiles that ends at a platform begins a fiftieth of a tile below it** (`TILES_A_WALL_BEGINS_BELOW_A_PLATFORM`), or a crate resting on the
  platform a hair deep would meet the wall's corner.
- **A flat `shape` is solid by its own outline** as a `mesh`, and a loose one as a `hull`, as models are
  (`a_flat_shape_is_solid_as_it_is_drawn`).
- **A hinge turns within the picture**, clockwise as `roll` does, whatever the joint's own up, and its limits and its rest are said so
  (`a_hinge_in_a_flat_scene_swings_within_it_whatever_way_its_up_is`). A rail slides along the joint's up as ever.
- **A walker walks along X alone.** What faces out of the picture is felt by the way it faces within it, or not at all, so no
  slope of a model's hull leads anyone off sideways. Leaps, ledges, vaults, kicks from a wall, ladders and water go as they do in 3D.
- **A walker who `lets_by` meets no other walker and none meets them**, from the side alone (`others_met_by`): it is how one stands back for another where there
  is no way round (*In a flat scene* in `navigation.md`). It is a flag of the `walker`, so a save has it and who joined over the network walks by them at once
  (`who_joined_walks_by_one_the_host_has_let_them_by_in_a_plane_without_a_halt`).
- **A ladder in a flat scene is climbed in front of**: a `solid` that `is_climbed` and `lets_through`, or a tile that feels like a
  ladder. In the plane one cannot walk into its face, so a wish up takes hold of what is behind the feet and up to half a body over
  them (`Fronts`), and a wish down of what goes on below them. On it one goes up and down at the pace of any ladder and steps off
  sideways once the wish is more across than up. Its top is a platform to stand on and climb down from; ladders one over another are
  one; platforms it passes stop no climber. A leap lets go of it upward, or falls with a wish down. The hold is kept in a save as `in-front`
  (`a_ladder_is_climbed_in_front_of_up_to_its_top_stood_on_there_and_come_down`).
- **What is asked is asked within the plane**: `ray`, `sweep`, `within` and `would_meet` drop the depth of what they are given and
  tell a place at the depth they were asked from (`what_is_asked_of_a_flat_scene_is_asked_within_its_plane`).
- **With `falls = false` the picture is the ground, seen from above.** Nothing falls. A walker is a disc as wide as it is, about its
  place and not above it, goes any way in the picture with no leaps and no steps, and slides along what it meets
  (`a_plane_seen_from_above_lets_nothing_fall_and_walks_up_and_down_as_across`). What is loose lies on it: its solids' friction
  brings it to rest as weight on a floor would, by its body's `gravity`, so naught is adrift (`Plane::grips`,
  `what_is_shoved_over_a_plane_seen_from_above_slides_to_rest`).
- **A person's keys go across and up the picture** (`a_person_walks_where_asked`), and the pointer turns no eyes: up is climbing and
  swimming from the side, where it takes nothing from going across, and walking from above.
- **A vehicle or a boat is made as it is seen** (`Craft`): from the side it heads along its own +X and its wheels stand below it, from
  above it heads up the picture, along its own +Y, and a `bearing` of 180° mirrors it with all it carries
  (`a_car_seen_from_the_side_stands_on_its_springs_and_drives_the_way_it_is_made_or_mirrored`). Everything the two are worked out by (*Vehicles*,
  *Boats*) is what they are in 3D, reckoned in the craft's own turning, so a wheel, a screw, a rudder and a seat are the same parts. One turned
  90° into the picture is not taken: it would head out of it, where nothing goes.
- **From the side what steers drives**: there is nothing to steer into, so the wish to a side is a throttle that way
  (`within_the_picture`), whichever way the craft faces, and the throttle goes on along its own heading
  (`steering_right_drives_a_car_seen_from_the_side_to_the_right_whichever_way_it_faces`).
- **From above the ground is behind the picture.** Each wheel bears its share of the weight with no spring to give, and slips, steers and
  brakes by it; the wheels are its grip on the ground and `Plane::grips` leaves it alone
  (`a_car_seen_from_above_turns_the_way_it_is_steered_and_stays_when_it_has_stopped`). A fluid is under all that lies in it, so a hull in one
  floats, drags and drifts and is not gripped, and one off it is aground
  (`a_boat_seen_from_above_answers_its_rudder_and_drifts_where_it_floats_and_not_ashore`).
- **A wheel is borne by a platform it is over and passes one it would only brush** (`is_over`): what tells is the platform's top against the
  lowest of the tyre, what the tyre gives and one step of the fall
  (`a_car_drives_under_a_platform_it_would_only_brush_and_is_borne_by_one_it_falls_onto`).
- **Only what turns about the way through the picture is shown turning** (`turned_as_seen`): a wheel from the side rolls, one from above
  is steered, and neither is turned edge on. Who sits in a seat has their feet where it is, since they are seen, and no view goes
  behind them (`a_person_drives_the_way_the_key_points_in_a_plane_with_the_wheels_turning_in_the_picture`).
- **Who joined over the network drives in a plane as they do in 3D**: at once, and driven again held to it (*Driven again*).

## Fluids

- **A `fluid` fills the shape of the `solid` beside it**, which then stops nothing, and is water or wind by its
  `density` and `speed`, the way it faces. What is in it is lifted by what it pushes aside and held back
  by how fast it goes through, at eight points of each shape, so it tips and rights itself
  (`what_is_lighter_than_water_floats_as_deep_as_it_is_heavy_and_what_is_heavier_sinks`).
- **A `river` is a fluid with no solid** (`Rivers`): where it stands and which way it runs come from its course, and other water yields to it or it to
  that (`water.md`, *Rivers*).
- **A `basin` is one as well** (`Flow::in_a_room`), as high as the water in it stands, whose streams push what is in their way (`water.md`, *Rooms that hold an amount*).
- **It holds back alike whichever way a thing goes**, by one face told from its volume. Only the hull of a `boat` is held
  by its own ways (`Keel`, *Boats*).
- **Its surface is the top of its shape**, level whichever way the shape leans. What rests in it sleeps as
  anything does, until the fluid itself is changed or taken away
  (`what_floated_asleep_falls_once_its_water_is_taken_away_or_grows_shallower_at_once`). One whose shape changes under what floats in it wakes that and takes it along
  (`what_floats_goes_down_with_water_that_grows_shallower_a_little_each_step`).
- **A fluid moved by its place alone wakes what feels it otherwise and nothing else** (`Poured`): where each stood in the last step is kept, and for one that stands elsewhere now
  whatever sleeps where it was or is gets worked out by both. What it newly reaches, leaves or lifts is woken
  (`a_sheet_raised_by_its_place_alone_lifts_what_slept_dry_and_lets_go_of_it_once_it_sinks_again`,
  `a_sheet_taken_aside_lets_go_of_what_it_leaves_and_lifts_what_it_comes_to_alone`), be it moved itself or what bears it
  (`a_sheet_borne_by_what_is_moved_lifts_what_slept_dry`), and a pool of tiles as well (`a_pool_of_tiles_raised_by_its_place_alone_lifts_what_slept_dry`). A stone deep under a tide sleeps on
  (`water_that_rises_over_what_it_covers_already_wakes_what_floats_in_it_and_no_stone_under_it`), and so does all in a sheet that goes along with the eye every step
  (`a_sheet_moved_every_step_leaves_asleep_what_it_neither_reaches_nor_leaves`). Water at rest costs a look at where it stands, 0.06 ms a step
  for a hundred sheets (`what_waters_cost_with_what_lies_and_floats_in_them_at_rest`). A level that creeps keeps awake what floats on it, since that goes with it.
- **In a pool of tiles the surface is the top of the water one is in**: of the tiles filled without a gap over the place in its column (`Columns`), so a
  pool with steps stands as high in each part as that part is filled
  (`a_raft_floats_at_the_top_of_a_pool_with_steps_and_in_its_lower_part_at_the_top_of_that`). In one that leans it is the highest corner of all that is
  as high in the map beside it. What is in it is found by where the pool reaches and not by the pairs rapier keeps, which a block made
  anew has none of until the next step, so nothing drops a step of its lift as the pool is painted
  (`what_floats_is_not_told_of_a_pool_painted_elsewhere_every_step`). What lies asleep in a column whose water changed is woken
  (`a_raft_asleep_is_woken_by_the_water_taken_from_under_it_and_by_none_farther_off`), and a pool painted is the one made afresh, to the bit
  (`a_pool_painted_until_it_is_another_floats_things_as_one_made_as_that`).
- **Under a `water` that a wind lifts, its surface is that of the waves that are drawn** (`Seas`, `Swells`, `water.md`):
  each of the eight points is under the wave over it, is pushed square to that wave's face and is carried round as the
  water under a wave goes, less with depth. So what is light lies on the waves and leans as they do
  (`a_light_board_lies_on_the_waves_and_leans_as_they_do`), a long hull bridges the short ones, and who swims goes up and
  down with them. What stands in a crest over the top of the shape is looked for apart, since nothing touches the shape
  there. Within `WAVES_FELT_BENEATH` times the highest wave nothing sleeps; in a calm all does.
- **Near a shore those waves are the surf** (`Shores`, `water.md`), worked out from what stands still in the water, so
  what floats is lifted by the breakers that are seen.
- **What a passing thing stirs is not felt**: rings lie about the eye of who sees them (`water.md`), and a host, a tape
  and who joined have different eyes or none, so a body they pushed would lie elsewhere for each.
- **A `walker` feels it by the same arithmetic** (`Steeped`), of its own `kilograms`, its `density` and the face it
  turns to the flow: its whole front upright, its width alone swimming. What that does to it is in *Swimming and wind*.

## Solid models

A terrain that is solid as its `mesh` is a heightfield of all its heights (`Form::ground`, `terrain.md`),
made again once the strokes that shape it are over. The form is that of its file, shared by all who name it, until a
road crosses the terrain, another lies beside it or it has holes: then it is felt by a `LaidForm` of its own, of the ground as it is
drawn. **The cells a hole touches are taken out of the heightfield** and what is left of them is a mesh beside it, both in one form (`Gaps`,
`Form::ground_left_by`), so a ray, a wheel, a thrown thing and a walker go through one hole with one rim
(`crates/laurus-physics/tests/gaps.rs`). A model gets a `Form` only when an entity is solid as its hull or mesh, and entities of one file
share it. **One whose form is not here yet waits**: it is built when it comes, and a loose body it
is part of stays where it was put until then
(`a_loose_thing_waits_where_it_was_put_until_its_model_is_here`). A mesh is shared by its placings too, apart only where
they stretch it differently. **Corners closer than two centimetres are felt as one**
(`detail_too_small_to_feel_is_left_out_and_the_rest_stays_where_it_was`), less on small things:
half of a dense model's triangles go, and what is left stays where it was. **What light passes
through is not solid**: leaves and curtains are walked through. Intel's Sponza takes 80 ms and
Bistro 120 ms.

**A hull is held up by every corner of the side it lies on** (`WholeFacets`, `facets.rs`). Parry 0.31 finds well which way two shapes are parted, but of a side of a hull it looks at the first four corners alone
(`local_support_feature` of `ConvexPolyhedron`), so a column of eight sides stood on half its foot and fell over
(`a_column_of_eight_sides_is_held_up_all_around_and_not_by_four_corners_of_one_half`). `Physics` hands rapier a dispatcher of its own, which asks parry first and, only where one of two sides that face each other
has more than four corners, lays the whole of one over the whole of the other and takes the corners of what they share as the contact. It keeps parry's deepest point if that is not among them, and
what each contact pressed with goes on to the one that takes its place. Sides of three and four corners are left as parry has them: boxes, triangles and all that is felt in a
plane. Upstream it would be mended by taking all the corners there, or the four that span the most, and then this goes.

**An entity with a `LaidForm` and neither a model nor a terrain is solid by that form**, whatever `shape` its `solid` names, and by nothing while it is
not there yet (`what_is_laid_on_an_entity_is_its_shape_whatever_shape_its_solid_names`). What is drawn out along a curve is felt so (`along.md`).

## What is strewn

A `strewn` part with a `solid` beside it makes each plant solid, its size that of the plant as its model is and grown with
it (`thickets.rs`, `plants.md`).

- **Only what is near a `walker` or a loose body is there**, in cells of `METRES_OF_A_CELL` over the terrain, made in the step
  something comes near and let go `STEPS_KEPT_WHILE_NOTHING_IS_NEAR` after. A million trees cost what stands around who
  is among them (`a_trunk_stops_who_walks_and_is_there_only_while_someone_is_near_it`).
- **A ray, a sweep and `within` ask the sowing itself** (`thickets/asked.rs`), so a shot, a look of a mind and what a script
  asks meet a trunk whether anything moves near it or not, and all three say the same as where it stands
  (`a_ray_a_sweep_and_a_look_around_meet_a_trunk_with_nothing_near_as_they_do_with_someone_by_it`). What grows is worked out a stretch
  of the line at a time, from its near end, inside the box around the terrain, and no further than the first that
  is met: some five microseconds for eight metres of a wood, so a shot of a hundred metres is well under a tenth of
  a millisecond and one that skims a kilometre of it about one. What goes straight through the world (`room_toward`, what is heard) meets
  what stands alone.
- **What stands in a row along a curve is a `Thicket` too** (`along.md`), of several models, each solid by its own, and stands with its own entity
  (`each_of_a_row_is_solid_by_its_own_model_where_the_row_itself_stands`).
- **What grows is asked through `Grows`**, which knows nothing of terrains; the runtime answers from the sowing that is
  drawn, so nothing is stored or sent. All of them are the one entity, which is what is met and touched.
- Such an entity is no solid of its own: `bodies_take_their_places` passes it by.

## What stands still

`still.rs` answers what the navigation lays its mesh from, and reads the physics without changing it:
`Physics::still_between` gives every solid in a box that has no body or a fixed one, is no sensor and meets
the layers asked, as a `Stood` that holds its shape and works out its triangles when asked (`Stood::felt`), so a thread may do it; they are marked `Felt::is_filled`
where there is an inside and `Felt::is_climbed` where it is a ladder. In a plane that falls, a ladder that lets bodies
through is given too and marked `Felt::is_in_front`, since what climbs there stands before it, and a platform is marked
`Felt::is_a_platform` for it is passed from below. What is strewn is given apart, as `Grove`s of
`Physics::groves_between` that work out their trunks when asked for them (`Grove::felt`), on another thread and with nobody near, by the same sowing as is met
(`trunks_are_felt_by_what_asks_where_they_stand_with_nobody_near_and_told_of_as_they_change`). `Physics::still_as_it_was`
signs the same set by handle, pose and shape, and what is strewn by the number it was given when it last changed, so what changed there is seen without the triangles
(`what_stands_still_is_felt_whole_and_what_moves_is_not`, `navigation.md`).

A world that is yet to step (`Physics::has_placed_nothing`) is asked through `Physics::of_what_stands_still_in`, a `Physics` beside its own
with every solid in it that is on no body and no walker (`unmoved.rs`). Running `bodies_take_their_places` ahead of the first step is no way
to ask: it makes the bodies, and whoever tidied up after it took how they move with it, so they never moved again (`plants.md`).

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
- **Who presses against what leans feels for the ground beside it** (`landed_beside_what_leans`). A crate pushed downhill, or tipped a hair
  by the push, faces up a little, and a foot coming down along it would take that side for a slope too steep to stand on, lose its hold
  on the ground and push no more. So it stands off each side it leans on, by no more than its way down there asks and never further than
  it came at it in that step, and stands if there is ground to be found. A slope too steep stays one: only the ground at its foot holds
  (`a_crate_that_leans_is_pushed_a_long_way_on_the_level_and_downhill`,
  `who_presses_into_the_corner_of_two_leaning_walls_stands_in_it`, `a_slope_too_steep_is_climbed_at_no_speed_and_from_no_side`).
- **An edge holds if the ground just past it does**, felt for by a ray, so a stair is not taken
  for the steep side of its own corner.
- **What it stands on carries it**, if that is led.
- In the air it keeps its way, slides along what it meets and lands on what is not too steep.
- **It never backs out of a surface along its own way further than it came in that step** (`slid`), and is put back at its
  centimetre along the surface's facing, as far as there is room behind (`nudged`). Backing freely pushed it into
  what stood behind it wherever two solids meet (`nothing_is_ever_entered_however_fast_and_whatever_is_asked`).
- **A piece of what broke shoves it, and nothing else loose does** (`pieces_lean_on_walkers`). A walker is led, so to a body it weighs without end and is moved by none. What the contacts of the
  pieces gave in the step is turned into speed by the walker's `kilograms` and the piece's together, so it never goes faster than what struck it came
  (`a_heavy_piece_shoves_the_walker_it_strikes_and_never_faster_than_it_came`). Soles hold against it up to `HOLD_OF_A_SOLE` of the weight, which keeps crumbs from moving anybody
  (`a_crumb_moves_nobody_off_their_feet`) and lets a slab that topples push them out of its way
  (`a_piece_that_topples_onto_a_walker_pushes_it_out_of_its_way`). Who holds a ladder or an edge is not moved. A crate is left out, as one shoved ahead would shove back
  (`a_loose_crate_that_is_no_piece_shoves_no_walker`). The piece is given nothing back: it met the walker as a wall.
- **What it does is one of eight** (`Doing`): on foot, in the air, climbing, swimming, and what is told under *Nimble
  moves*: sliding, vaulting, hanging and running on a wall. Scripts ask by `doing`. Crouched is said apart, by
  `is_low`, since one is on foot or in the air the while.
- **All of it is steered by the one wish** (`Walking::wanted`), whose height counts in water and on a ladder alone, and
  by `leaps`, so who is led by a script does all a person does. Who leads says how fast; nothing is slowed for them
  but by water and wind.
- **One who is `WalkedApart` is passed over by the step** and walked by `walks_alone` as often as whoever asks for it has
  steps to take, or by nobody: so the network walks one by the steps of who plays them, and again from where a host
  had them (`net.md`, *What one plays moves at once*).
- **A save keeps how each goes** (`Midstride`, `walking` beside `moving`): what it does, its pace, the wish it is led by and what it
  holds, so one a script set walking once walks on, a leap lands where it would have
  (`who_is_saved_in_a_leap_flies_on_and_lands_where_they_would_have`) and who hangs from an edge or stands on a ladder comes back
  holding it (`a_game_saved_on_a_ladder_comes_back_holding_it_and_climbs_on`). Which solid is held is not written: the hold is resumed
  without one (`Walking::resumed`) and felt for in the first step, as in every other. A vault or a run along a wall comes back
  in the air at the speed it had. A save without it comes back with everyone standing where they are
  (`a_save_from_before_a_walkers_pace_was_kept_comes_back_with_them_standing`).

### Crouching

- **`crouches` is asked, `is_low` is how it is.** Asked no more, it rises in the first step there is room for its whole
  `height` (`a_low_passage_is_gone_through_crouched_and_not_stood_up_in`). Both are fields of `walker`, so a
  scene can begin with someone crouched, a script sets it, and a save made under a table comes back there low
  (`what_is_written_under_a_low_ceiling_begins_there_low_and_rises_where_there_is_room`).
- **Feet stay where they are and the collider is the same one, of another shape**, so what it stands in hears nothing.
- **Low, it goes along an edge and not over it** (`on_foot_and_kept_from_edges`): where a step would end on nothing it
  tries ever more sideways. A crack narrower than itself and stairs are no edge.

### Nimble moves

Fields of `walker`, each 0 or neutral unless a scene says so, so who names none walks as ever
(`who_is_given_none_of_these_moves_makes_none`). `nimble.rs` holds their state, `ledges.rs` feels for tops.

- **All of it is state in `Walking` and arithmetic on `Around`**, so a step taken again from a copy ends in the same
  place (`a_step_taken_again_from_what_was_kept_ends_in_the_same_place`). `Around` is gathered further only by what the
  moves asked for can reach (`furthest_felt`).
- **`gravity` is how many times as strongly they fall**, for leaps that are quick; a leap is as high as it is told all the same.
- **`gathers` is how quickly pace is come to and lost** on foot, in seconds to most of the way: 0.08 is a player's, felt as at
  once, and 0.2 is what the legs of a figure seen can follow (`motion.md`, *Matched to what a body does*)
  (`how_long_they_take_to_gather_pace_and_to_lose_it_is_theirs_to_say`).
- **`keeps` is momentum**: speed beyond the wish falls away over that many seconds instead of at once, along the wish.
  With it, how fast one goes on foot is how far one went, so a wall ends a run and nothing flickers before it.
- **A leap is not lost**: `leaps_late` after an edge or a wall ran out it is still made, `leaps_early` before landing it
  waits. One leap has one push; who leapt has no late one. Who has late leaps and runs off an edge leaves the ground
  as they pass it instead of rolling down its round (`is_run_off`), so a late leap starts at the edge's height; stairs
  down are still followed, and so is a slope one can walk that begins right past the crest (`is_walkable_just_past`), or every hill
  would throw who runs over it (`a_walker_runs_over_a_hundred_seams_and_over_hills_without_leaving_the_ground_or_slowing`).
- **Crouching at a run slides** (`slides`) at crouched height, steered little, gathering down slopes, until it is slow, or
  the crouch is let go and there is room above. A slide goes over edges, where creeping keeps from them.
- **What is no higher than `vaults` is gone over without a leap**, begun just far enough before it that the feet are over its
  top on reaching it, at the speed run, low while over it. Only what has room above for a crouched body, a top to be
  stood on, and is not loose. A top just past `step` is vaulted too, so set both.
- **Leaping at an edge up to `reaches` above the feet takes hold of it** (`Held::ALedge`): into it pulls up and over,
  sideways goes along it and around its corners, no wish hangs still, a crouch lets go and a leap goes off behind.
- **`runs_on_walls` is how long a wall leapt beside is run along**, its weight growing back meanwhile
  (`weight_on_a_wall`). It takes a leap, speed along the wall and a wish not away from it; one wall is not taken twice
  before the ground or another. A wish partly into the wall still runs at full pace, the leap's rise is eased down and a
  fall caught over some steps, never cut (`rises_along_the_wall`). Its face is felt a little ahead (`wall_ahead`), so the
  corners it begins and ends at turn nobody.
- **`kicks_off` is how fast a leap goes away from a wall**, run along or merely touched; never twice off one that faces the
  same way, so one wall is not climbed and two that face are.
- **One move goes into the next at the speed it had**: only a leap, a kick and something in the way change it at once
  (`walls_vaulted_one_after_another_never_slow_who_vaults_them`, `taking_to_a_wall_and_leaving_it_is_no_jolt`). What is
  met behind where a cast starts counts only if it is still closed on, or an edge just passed would hold them.
- **`is_thrown` gives them a speed from outside**, forgetting every hold.

### Ladders

- **A `solid` is climbed if it says `is_climbed`.** It is a thing of the touch, as `friction` is, and so a word on the
  solid and no part of its own: any shape has it, a prefab or a trunk that is strewn too, and the walk reads it off the
  collider it met without asking the world. Give a ladder a box, not its rungs; what `lets_through` is climbed in a
  flat scene alone, in front of it.
- **It is taken hold of by walking, falling or swimming into it**, and, walking off an edge, where one hangs right
  under: one turns and is on it. The wish into it or up climbs at `SHARE_OF_A_PACE_CLIMBED`, the wish away goes
  down, sideways does nothing, no wish hangs there.
- **It is felt for anew each step with the lower half of the body**, so one that leans is followed, up to a few degrees
  over the climber, and one ends where legs find no more of it. At the top the round of the feet rolls over the
  edge until that can be stood on, so nothing jumps (`no_step_of_a_climb_is_a_jump`).
- **Whatever body it is on takes the climber along**, led or loose, turning too.
- **A leap lets go**, and it is not taken hold of again before one stands, swims or wishes away from it (`let_go_of`),
  or the key still held would undo it.

### Swimming and wind

- **It swims once what it pushes aside weighs as much as it does**, until half of that is out of the water or it touches
  ground that nearly bears it. So `density` against the fluid's says who floats and how deep: 850 in water
  leaves the eyes above, and what is heavier than the fluid walks on its bottom. In shallower water it walks, slowed.
- **Swimming, it seeks its wish relative to the water**, up and down too, so a stream takes it along. Under, with a wish, it
  keeps its depth; with none it is lifted. At the surface a wish up does nothing, which with the effort of holding
  still is why nothing bobs (`who_rests_in_water_floats_with_the_eyes_above_it_and_keeps_still`).
- **An edge up to its `step` and `HIGHER_THAN_A_STEP` above the water is climbed out at**, as a ladder is, while the wish
  goes into it. Nothing loose is.
- **A wind is the same push.** Soles hold against it up to `HOLD_OF_A_SOLE` of the weight while one stands still; who
  walks is slowed or hurried, and who is in the air goes with it
  (`a_wind_moves_who_jumps_further_than_who_stands`).
- **None of it costs where there is none**: a fluid tells the walkers that are in it, and the rest is found among what
  the step met anyway.

## On foot

A `person` is a `walker` someone can be, with a `view` somewhere below for eyes. `Seat` watches the
eyes and the context `on-foot` is entered; `F` goes from flying to the first person there is, set
down where one flew, and back. One that `is_played` is sat in as the scene begins, where the scene
stands them. Only the eyes turn, at once and not between steps, or looking around
would lag by one.

- **`C`, `ControlLeft` or the pad's east button crouches** while held, or from one press to the next with `crouch_stays`, whichever the
  person chose in the settings having the last word (`CrouchStays`), at
  `creep` of the pace. In water the same key dives and the one that leaps rises, and forward goes where one looks.
- **The eyes go down and up smoothly, by the frame**, in their own place, so what hangs from them comes along. How far down
  they are is `lowered`, a field of `person`, so a save knows what to give back.

### Through the eyes

- **`carried` on the `view` below a walker moves it as a body moves** (`carried.rs`): it rolls away from a wall run along
  (`rolls`), dips on landing by how hard it was (`dips`), goes with each step (`bobs`) and widens with speed beyond the
  person's pace (`widens`). As with `trails` only what is drawn moves (`Bearing::stands_for`); across the ground it is
  exact, but for the sway of a step.
- **How far off it stands is worked out by the step and shown between two** (`a_view_is_borne`, `a_view_is_carried`), so it is
  the same at any number of frames a second. Which way one looks, and so which way a roll goes, is the frame's own
  (`looking_is_never_a_frame_late`).
- **Up and down it hangs on springs that take up what the feet do at once**: a stair, the start of a vault, a grab, a
  crouch. A slope's own speed is handed from the lag to the spring where one leaves the ground, so neither end of a
  chute is felt. A leap is not softened, or it would feel late.
- **It goes under what is low and never through it** (`head_kept_under`): what is over the head is felt where one will be
  soon, so it ducks before a beam, and what is over it now has the last word
  (`eyes_go_under_what_is_low_and_never_through_it`).
- **Each step taken is told to the walker** as `step`, on foot and along a wall, in time with the bob, so a script makes it heard.
- **A person has all of it but the springs turned down or off** by `View movement` on the Accessibility page (`ViewMoves`,
  `VIEW_MOVES`), kept in `preferences.toml`, and off altogether by `Less motion` there (`CALM`).

### When it is jolted

A script jolts the view (`jolt`, `script.md`): a blow, a shot, something heavy that falls near. `Jolts` (`jolts.rs`) holds what
is felt, and nothing of it is saved.

- **Only the picture moves.** `as_it_is_shaken` turns and shifts the view just before it is drawn, laid out on and
  clicked through; the `view` of the scene stands still, and with it what is aimed at, the ears, the walk, the regions and the
  cut to another eye (`what_is_aimed_at_from_a_jolted_view_stays_where_it_was`). What is drawn over the screen does not
  shake, a label over the world goes with what it names. The upscalers and the histories are handed the shaken view like any
  other that moves. Mirrors and maps on panels are steady.
- **It is worked out from its age**: sways of two frequencies no whole times of each other on every axis, eased in over
  0.03 s so nothing leaps, gone by 0.3 s for the lightest and 0.9 s for the hardest. The age is the world's time (`Tide`), the
  step's own where a step jolts, so it is the same at any frame rate and played again
  (`a_jolt_shakes_the_view_the_same_at_every_frame_rate_and_dies_away`), and slows, stops and pauses with the world.
- **Several add up to the hardest there is and no further**: at 1 the view turns by 2.4 degrees up and down, 1.8 sideways and
  2.8 over, and shifts 5 cm either way (`several_jolts_add_up_and_never_past_the_most`). A flat view is shifted within its plane by a
  share of its height and never turned.
- **How far off is told each frame from where the view stands**, so everyone in a session feels one by where they are.
- **One the host's scripts make is felt by who joined**, by what they are told of it (*Jolts* in `net.md`).
- **`View movement` and `Less motion` are heard by it as by the rest** (`a_person_who_asked_for_less_motion_sees_no_jolt`).

### Seen from behind

- **`trails` on the `view` below a walker draws it back** (`behind/afoot.rs`): where the eyes are placed is what is looked
  at, their bearing and pitch the look, and only what is drawn moves (`Trailing::stands_for`), so walking, aiming and a
  save know nothing of it. In a seat it does nothing, there `seat.behind` is asked (*Vehicles*).
- **Room is felt by a ball of `clear`, from within the body out**: from its middle to the eyes, aside, then back
  (`Physics::room_past`), passing walkers and what is loose. The view is never further than that in any frame, so nothing
  solid is ever between it and the figure and it stands in none.
- **It is drawn in before it has to be**: ways beside the look and from where the walker will be soon are felt too, stood
  up again where one is low, each allowed a little more the further off it is, and it eases to the nearest of them in
  `SECONDS_TO_DRAW_IN`, back out over `draws_back`. So a door gone through does not cut it in at a stroke
  (`a_view_is_drawn_in_before_what_would_come_between_and_not_at_a_stroke`). How fast it draws in gathers
  (`SPEED_GATHERED_DRAWING_IN`), so an edge grazed for a frame is no twitch.
- **It leans away from what is close beside** (`ROOM_WANTED_BESIDE`), so along a wall a small turn of the look does not cut
  it in (`a_view_leans_away_from_a_wall_beside_who_carries_it_and_back`).
- **Only its height lags** (`rides`), by the exact answer for what moved evenly within a frame, never by more than
  `MOST_LAG`; across the ground it is exact. So stairs do not shake it and frames of any length end alike.
- **`heads` turns what is below a walker the way that one goes**, into the wall it hangs from: put it between the walker,
  which never turns, and the figure's model, turned half around since models face the other way.
  On a sprite of a flat scene it mirrors instead (*Sprites* in `2d.md`).

## Vehicles

A `vehicle` is a loose `body` that rolls on the `wheel`s below it (`vehicles.rs`), driven by `vehicles_drive` in
`Fixed::Collide` before the bodies move. **The model is our own and not rapier's ray-cast vehicle controller**: that one
pushes each wheel by a friction impulse clipped to a share of its load, so there is no slip, no curve a tyre peaks and
falls along, no wheel that spins or locks, and nothing to give understeer, a slide past grip or a braking distance that
follows the grip; it also gives impulses before the step, which rapier's substeps turn into a creep on a slope. Here
each wheel is felt, slips and pushes by a curve, and what it pushes is handed to rapier as a force for the step.

```toml
[entities.car]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = { torque = 300.0 }

[entities.front-left]
parent = "car"
place.at = [-0.8, -0.25, -1.3]
model.file = "models/tyre.glb"
wheel = { steers = true, drives = true }

[entities.seat]
parent = "car"
place.at = [-0.4, 0.5, 0.3]
seat = {}
```

- **A car faces its `-Z`, a wheel turns about its `X` and springs along its `Y`.** A wheel's place is its hub with the
  spring let all the way out; it is found among what is below the car up to the next body, by no id, so a car works in a
  prefab (`scenes/car.toml`). Its look may be the wheel itself or what hangs from it.
- **A wheel feels the ground by a cylinder cast down its `travel`**, its `radius` and `width`, past the car's own body. How
  far it went in is the spring's load, `stiffness` by it and `damping` by how fast that changes, never pulling. Where the
  cast met is moved to the middle of the tyre's width, or a flat tyre on flat ground rocks from one edge to the other
  and a parked car sways for ever. `anti_roll` loads the wheel of an axle that is in further and lightens its pair.
- **A tyre pushes by one curve of its slip** (`tyres.rs`), `sin(C atan(B s))`, peaking at a slip of a tenth along and an angle
  of 0.14 sideways, both made one slip so the two share one circle of grip, and falling past the peak to
  `sliding_share` of it. Its grip is `grip` times its load, a little less for each newton over its share of the car's
  weight. **What hardly moves holds at its peak**: the fall past it grows from nothing at standstill to whole at
  `METRES_A_SECOND_A_TYRE_SLIDES_FROM`, so a car stands on a slope and does not shudder as it stops.
- **Each wheel is solved implicitly against the car it pushes**: the spin and the push along at once, with the brake's
  torque as a friction that locks the wheel when it can, then the push sideways, each found by leaning on the last two
  guesses and by a halving every few of them, so the step ends where the curve says in some ten guesses. The wheels are gone over `SOLVED_OVER` times, there and back, the car's motion after each
  push seen by the next; the drag, the springs and the fall of the step are in it first.
- **The engine is a torque curve** peaking at `peak_at`, cut at `redline`, through the `gears` (ratios with commas
  between, what is no ratio passed over), `reverse` and `final_drive`, split evenly over the wheels that `drives`. A
  standing car slips its clutch up to half its peak; let off, the engine brakes. `holds_grip` keeps a driven wheel to
  `SHARE_OF_ITS_GRIP_A_WHEEL_IS_DRIVEN_TO` of its grip, so a launch does not spin a wheel away and yaw the car.
- **An automatic box shifts by the road and not by the wheels** (`an_automatic_box_shifts_up_near_the_redline_and_down_again_when_slow`):
  a spinning wheel would shift it up and back. Unless it `shifts_by_hand`, a throttle below nought brakes a car going
  ahead and backs one that stands (`throttle_back_brakes_a_car_going_ahead_and_backs_one_that_stands`).
- **`Driving` is what is asked and how it goes**: `throttle`, `steer`, `brake`, `handbrake`, and the `gear`, `rpm`, `speed`
  and wheels `touching` it answers. `Rolling` is each wheel's spin, how far it turned and is in, its steer and its slip.
  Both are made by the first step that drives it. A car that sleeps and is asked nothing stays asleep.
- **Physics has the last word on the car and the wheels' places stay what was written.** `wheels_turn`, in the frame
  after everything stands, shows each wheel in, steered and turned by its `Rolling` between the last two steps, in
  its `Standing` alone and that of what hangs from it, so a step reads the hub where it was put
  (`a_wheel_is_shown_turned_steered_and_sunk_while_its_hub_stays_where_it_was_put`).
- **What the tests hold it to**: the ride height its springs foretell, a slope held by the handbrake, the top speed its
  power and drag allow through every gear, the braking distance of its sliding grip, a turn that widens with speed,
  a step and a terrain driven over (`crates/laurus-physics/tests/vehicles.rs`), and a tape that ends alike at thirty and
  at a hundred and forty-four frames a second
  (`a_car_driven_from_a_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second`).

### Seats

What is said of a car here holds for a boat too, since a seat drives the nearest `vehicle` or `boat` above it.

- **A `seat` is where the eyes of who sits in it are**; one sits by being a child of it, so the camera follows the car
  for nothing. The sample car's cabin is a roof on pillars over a low wall, open where windows would be, so who sits in it
  sees out every way (`who_sits_in_the_sample_car_sees_out_of_it_every_way`). A `walker` in a seat is none: its body is taken out of the world, it stops wishing, and it stands where
  it sat until it gets out (`walkers_walk`).
- **`E` or the pad's west button gets in** the nearest free seat within `METRES_A_SEAT_IS_REACHED_FROM` of the eyes, and
  out again to the seat's `out`, a place from it where the feet go, beside the car under what the car is under; the car
  is left with its handbrake on and a boat with its engine running down (`sits_down`, `stands_up`, run by `people_get_in_and_out` at the start of a step).
- **In a seat that `drives`, the context `at-the-wheel` is entered** in place of `on-foot`: `W`, `S`, the arrows or the
  triggers are the throttle, `A`, `D` or the left stick the steer, `Space` or south the handbrake, `R` and `F` or the
  shoulders shift by hand, and the pointer and the right stick still look around. `the_driver_drives` sets `Driving`
  from it each step, and a slide past grip rumbles the pad of who drives.
- **`V` or the right stick pressed in goes between the eyes and a view behind** (`behind.rs` of `laurus-runtime`,
  `view-behind` in the same context, so it is bound like any other). The choice is `ViewsBehind`, a resource kept through
  getting out, getting in again and a save opened in the same play. It is the view and not an entity: `watched` gives it in
  place of the eyes', so the picture, the ears and the interface follow, and the eyes' `field` and exposure stay.
- **The view is worked out each frame from where the car is shown**, between steps, after `wheels_turn`. It keeps level
  whatever the car leans, turns and rises after the car a moment late, by the exact answer for a target that moved evenly
  over the frame, so it trails alike at any frame rate
  (`the_view_stays_behind_a_car_through_turns_alike_at_thirty_and_at_a_hundred_and_forty_four_frames`). The seat says how
  far off it stands, `behind`, and how high it looks, `above`; `behind` of 0 has none. The bearing and pitch of the eyes,
  which the pointer and the right stick turn as ever, swing it about the car, held so it never looks from below the road
  (`looking_around_turns_the_view_behind_about_the_car_and_never_past_how_high_it_goes`).
- **It never goes through what stands**: a small ball is cast up from the car and back from there (`Physics::room_toward`),
  past everything loose, the car with it, and past what only lets through. It draws in at once and back out slowly
  (`a_view_behind_a_car_backed_against_a_wall_stays_on_this_side_of_it`).
- **A save keeps each car's gear, rpm, what it was asked and how far it had steered** (`driving` beside `moving`); a wheel's
  spin starts again. One without `steered` is read as steered straight
  (`a_save_from_before_a_rudder_was_kept_comes_back_with_it_straight`).

`scenes/drive.toml` is the sample: two cars of `scenes/car.toml` on a floor with a ramp, one to get into and one a script
drives round (`the_sample_scene_stands_its_cars_on_their_wheels_and_drives_one_round_and_one_away`).

## Boats

A `boat` is a loose `body` that a `fluid` holds up, pushed by the `screw`s below it and turned by its `rudder`s
(`boats.rs`), run by `boats_sail` in `Fixed::Collide` after the fluids have pushed:

```toml
[entities.boat]
solid.size = [1.8, 0.8, 4.8]
body.kilograms = 1500.0
boat = { rpm = 2400.0 }

[entities.screw]
parent = "boat"
place.at = [0.0, -0.45, 2.0]
screw = { across = 0.3, advances = 0.3 }

[entities.rudder]
parent = "boat"
place.at = [0.0, -0.45, 2.5]
rudder = { wide = 0.4, high = 0.5 }
```

- **A screw and a rudder are parts of their own, placed as a `wheel` is**, and not fields of the boat: where each stands is
  what decides what it does, so two screws are two entities, and an outboard is a screw that `steers`, turned whole.
  What drives them all, the `rpm`, and how far they turn, `steers`, are the boat's, as one engine and one wheel are.
- **Nothing floats a boat but the fluid.** It lies as deep as it is heavy, by the shape of its solids, and there is no
  sea level but the top of the `fluid`. A body that is a `vehicle` as well is a car and no boat
  (`a_body_that_is_a_vehicle_as_well_is_no_boat`).
- **The hull goes ahead easily and sideways hardly** (`Keel`, in `fluids.rs`): what the fluid holds back is split into the
  hull's own ways, `drags_ahead` and `drags_aside` times what a blunt thing of its size feels. Up and down it is as
  blunt as anything but for `HELD_BY_THE_WAVES_IT_MAKES`, a hold on slow heaving alone, or it would bob for a minute.
  Since the push sideways grows by the speed ahead too, it is what a keel's lift is, and carries a boat round a turn.
- **A screw pushes by `PUSH_OF_A_SCREW` × density × `across`³ × turns × (turns × `advances` − how fast the water passes)**,
  the straight line real screws follow. So the thrust falls to nothing as the water passes as fast as the screw
  `advances`, and the top speed is where what is left is even with the drag; nothing is clamped. It pushes the hull where
  it stands, along its own `-Z`, by the share of it that is under the surface, and out of the water not at all.
- **A `rudder` pushes square to itself by the water that flows past it**, up to an angle where it stalls and holds less
  than half as well (`holds`, `blade.rs`). A boat that drifts answers and one that rests does not
  (`a_rudder_turns_a_boat_that_drifts_and_not_one_that_rests`).
- **The wash of a screw is water too** (`wash.rs`): as much faster than what the screw meets as its thrust asks, as wide as
  the screw, away from where it pushes. The part of a rudder in it feels it, the rest does not, and all of it together
  pushes no harder than turning that much water does (`a_rudder_takes_no_more_of_a_wash_than_there_is_of_it`). Without
  that bound a rudder hard over outdoes the screw that washes it and the boat spins where it lies.
- **What steers turns so that the bow goes where it is steered**, one ahead of the middle the other way from one astern.
  Backing, the wash goes ahead and misses the rudder, so a boat is slow to answer until it has way on, as one is.
- **A turn is as wide as the rudder asks and hardly by the speed**: the push of the rudder and what the keel holds both grow
  by its square (`a_boat_turns_the_way_it_is_steered_wider_with_less_rudder_and_much_alike_at_any_speed`).
- **`Driving` is a boat's too**, so a seat, a script and a save know one thing: `gear` is 1 ahead, -1 back and 0 with the
  screws still, `rpm` comes up over `revs_in`, `touching` counts the screws under water. There is nothing to brake with,
  so `brake` and `handbrake` do nothing. `Rolling` is how far each screw and rudder is turned, which `wheels_turn` shows.
- **A boat at rest sleeps, and one in a stream does not** (`carries`): it is taken along too slowly for rapier to call it
  moving at first.
- **What the tests hold it to** (`crates/laurus-physics/tests/boats.rs`): its draught by its weight, the thrust of a boat
  held still, the top speed by thrust against drag, a circle foretold by keel and rudder
  (`a_boat_steered_a_little_goes_round_the_circle_its_keel_and_its_rudder_foretell`), a hull that rights itself, and a
  tape that ends alike at thirty and at a hundred and forty-four frames a second
  (`a_boat_driven_from_a_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second`).

`scenes/basin.toml` is the sample: two boats of `scenes/boat.toml` in a basin, one at the quay to get into and one that the
script of `scenes/drive.toml` drives round
(`the_sample_basin_floats_its_boats_level_and_one_is_driven_round_and_one_away`).

### Driven again, and seeming to drive

What the network asks of a vehicle is in `underway.rs`, over the same wheels, screws and hulls as every step.

- **`drives_again` drives a vehicle and what it tows over steps they have already taken** (`Again`), each from where another
  says it was (`Underway`: its place, how it moves, its `Driving` and each wheel's spin and spring) by what was asked of it
  since (`Hands`). `tied_to` finds what joints tie to it, and those joints are made between the copies as they are in the world;
  one to something that is not driven again holds to where that stands
  (`a_car_driven_again_takes_its_trailer_with_it_and_both_end_where_the_world_had_them`). It is done
  aside, in a small world of rapier's that holds copies of what stands within its reach and of the loose bodies named
  beside it, and nothing of the world itself is moved. It ends where the world had it to a few millimetres.
- **In a flat scene it is driven again in that plane** (`of_the_same_kind`): the copies are held to it by the same step (`Physics::goes_a_step`), a step adds to a place only what
  `Plane::place_after` lets it, and seen from above what lies on it is gripped but for what floats. It ends within 2 cm of where the world had it over a
  hill of tiles and a platform (`a_car_driven_again_in_a_plane_ends_where_the_world_had_it_over_hills_and_platforms`), a crate it shoves with it
  (`a_car_seen_from_above_shoves_a_crate_again_that_lies_on_the_ground_as_it_did`), and a boat from the side and from above
  (`a_boat_sailed_again_in_a_plane_ends_where_the_world_had_it_from_the_side_and_from_above`).
- **It costs by what is near and not by the world**: 24 steps, a way there and back of 300 ms, take 1.1 to 1.3 ms beside a
  yard of 3600 posts, all but a tenth of it the wheels
  (`driving_again_costs_by_what_is_near_and_not_by_the_world`). A trailer of two wheels adds a quarter: 1.8 ms against 1.45
  on a machine at other work (`what_driving_again_costs_with_a_trailer_and_without`).
- **`goes_on_as` sets a vehicle on as an `Underway` says**, wheels and gears with it, and `all_go_on_as` several tied together,
  their bodies at once: a trailer whose place behind the car is unchanged would else be left where it stood
  (`a_car_and_its_trailer_set_elsewhere_go_on_together_from_there`).
- **`seems_driven` shows one that is led as if it were driven**: its wheels roll as far as it goes, stand on the ground by
  their springs, steer and are locked by the handbrake, and its screws and rudders turn, from where it was a frame ago and
  what its driver is told to do. It pushes nothing.
- **`bodies_about` finds what may be shoved**: the bodies near some others or in their way over the next 0.15 s.
- **A walker who is walked apart has their body where they stand**, and none while they sit
  (`walks_alone`; `walks_over_again` walks a step a second time and shoves nothing by it).

## Ragdolls

A figure with a `ragdoll` is handed to the physics as bodies joined at its bones when it is struck or falls, and taken
back into its motion when it rises (`ragdolls.rs` of `laurus-runtime`, `limbs.rs` of `laurus-physics`):

```toml
[entities.guard]
walker = {}
model.file = "models/figure.glb"
motion.clip = "stand"
ragdoll = { rises_after = 1.5, rises_with = "get-up" }

[entities.guard-head]
parent = "guard"
bone = { joint = "head", width = 0.22 }
```

- **The physics knows no rig.** `Limbs` is a list of `Limb`s, each a capsule from its joint along `reaches`, its
  `kilograms`, the `Bends` it allows about its `axis` and where it rests on the one above, and `Laid` is how each lies
  and moves; the runtime makes it from the rig and reads it back. `limbs_hold` makes the bodies, their solids and their
  joints and lands each `Blow` on the limb nearest, and `limbs_follow` reads them after the bodies move.
- **A ragdoll is made from the rig, with words only where the defaults are wrong** (`planned`, `plan.rs`). Every joint
  whose bone reaches `SHARE_OF_THE_HEIGHT_A_LIMB_IS_AT_LEAST` of the figure's height is a limb, along to the child it
  goes on to; a root with a single child moves the figure and is none, and so are fingers, toes and a short head. A
  `bone` below the figure names a joint and says what it `bends` by (`socket`, `hinge`, or `stiff` to have no limb of
  it), its `length`, its `width`, how far it `leans` and `twists`, and a hinge's `least` and `most`.
- **What a `swing` moves is no limb**, and the limb it hangs from is as long as if it were not there, unless a `bone` names it (`motion.md`,
  *What swings after*).
- **The joint's name says its kind**: forearms and shins are hinges, one bending forward and the other back, thighs,
  arms, collars, hands, feet and the neck are sockets of their own reach, and the rest is the trunk. Weight is shared
  as a person's is, a tenth to each thigh and half to the trunk spread along its length, and no limb weighs less than a
  third of one it is joined to (`LIGHTEST_AS_A_SHARE_OF_WHAT_IT_IS_JOINED_TO`): rapier's joints give way between very
  unlike masses.
- **A limit is held after the step as well** (`kept_together`). Rapier's limit acts only once passed and pushes a twist
  about the upper limb's axis, so a hard blow or a fall onto a light hip carries a limb far past. One more than
  `RADIANS_A_LIMB_MAY_GO_PAST_A_LIMIT` past is put back to it, what hangs below it with it, and loses the spin that took
  it there. `MORE_SOLVED_OVER` adds solver iterations to a figure.
- **The limbs of one figure pass through each other** (`KeptApart`, by the entity each solid's user data names), and
  meet everything else as the walker's layer says.
- **`pressed_by` says what presses on a thing and the energy what pressed lost by it**, which `struck` asks for a figure and `jolted` for
  what breaks (`breaking.md`).
- **It goes limp when `is_limp` is set**: by `go_limp` or `strike`, when what is loose hits its walker or its solids
  with `struck_over` newton-seconds in a step (`struck`), or when its walker falls faster than `falls_at`
  (`figures_go_limp`, between a step's own systems and `Fixed::Collide`).
- **Without a pop**: the limbs start from the pose of the last frame shown and the speeds between the last two
  (`Glimpses`), and the pose is written back through the motion each frame, between the last two steps, so the
  renderer and the skins see nothing new.
- **The walker is out of the world while it lies** (`Limp`, as a seat takes it), and carried with the hips: to the
  ground under them each step (`limp_figures_lie_and_rise`), so the eyes, a save and what is near go with the body.
- **It rises when `is_limp` is cleared**: by `rise`, by the leap of who is played once the limbs lie still
  (`who_is_played_rises`, `a_person_rises`), or by itself after lying still `rises_after` seconds. The walker stands where the hips lie,
  turned the way the body faced, its eyes turned back so the view does not swing, and the motion takes it back from how
  it lay over `rises_over` (`motion.md`), playing `rises_with` over everything where the rig has that clip.
- **A save keeps how each limb lay and moved** (`limp` beside `moving`, `Lain`), so a figure saved falling comes back
  falling from there; a save without it starts the fall again from how the figure stood. How long it has lain still
  (`still_for`) stands beside the limbs, so it rises when it would have
  (`a_figure_saved_as_it_lies_rises_when_it_would_have`); an older save has the limbs alone, as a bare list, and the
  figure begins to lie anew. A rise half done is kept by what its posture is midway through (`motion.md`).
- **One that lies still may twitch and still lies**: once it counts as still, a limb may go
  `TIMES_AS_FAST_A_LIMB_TWITCHES_AND_STILL_LIES` as fast before the count begins anew. Contacts made again after a load
  let a forearm turn a moment, which began the whole wait again.
- **The scene's `wind` pushes limbs** (`wind_blows_on_limbs`, `is_blown_about`): each as air holds back a cylinder that
  slips through it, by the face it turns to the wind, and never past the air's own speed. With no wind nothing is added,
  so a calm fall is as it was. A sleeping limb is left asleep until the wind has turned by
  `METRES_A_SECOND_A_WIND_TURNS_BY_TO_WAKE_A_LIMB` since it was last woken. A breeze lets a figure lie and a storm of 45
  metres a second blows it along
  (`a_storm_blows_a_limp_figure_along_alike_at_every_frame_rate_and_a_breeze_lets_it_lie`). It is as much of the wind as
  comes past what stands upwind (*Shelter from the wind*), so a storm leaves one be behind a wall
  (`a_storm_leaves_a_limp_figure_be_behind_a_wall_and_in_a_house_until_its_door_is_open`).
- **A `fluid` lifts and carries limbs as it does any body**, with nothing said of figures
  (`a_figure_limp_in_water_floats_to_its_top_and_drifts_with_it`).
- **What the tests hold it to**: a struck figure within its limits all the way down and lying still on the ground
  (`crates/laurus-physics/tests/limbs.rs`, `a_figure_struck_goes_limp_and_its_bones_stay_within_their_limits`,
  `a_figure_struck_lands_and_comes_to_rest_on_the_ground`), standing where it lay
  (`a_figure_rises_and_ends_standing_where_it_lay`), no pop (`going_limp_keeps_the_pose_of_the_frame_before`), a save
  (`a_game_saved_while_a_figure_falls_comes_back_falling_from_where_it_was`) and a tape that ends alike at thirty and
  at a hundred and forty-four frames a second
  (`a_figure_struck_from_a_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second`).

`scenes/ragdoll.toml` is the sample: a figure a script strikes down a second in, and every eight seconds after or on
`F`, which gets up once it has lain still a second and a half
(`the_sample_scene_strikes_its_figure_down_and_it_rises_where_it_lay`).

## What the wind blows

A sign swings, a door is thrown against its stop and an empty barrel rolls away in the scene's `wind`, once its `body` says how much of it
it catches: `blown`, 1 for a blunt thing of its size and more for what is spread as a sail (`winds_push`).

- **It is asked for, on hinges and ropes too.** A body that is blown is looked at every step and kept awake by a wind that moves it, and a
  scene made before must play as it did, so nothing is taken for granted from what a thing hangs by
  (`a_body_that_does_not_say_it_is_blown_goes_as_it_would_were_there_no_wind`).
- **It is the wind there is**: the gusts a flag is blown by (`Gusts`), told apart at eight points of each solid, so a gust turns a
  board as it passes, and the share of it that what stands upwind lets by (*Shelter from the wind*).
- **Each solid is pushed by the faces it turns to the wind**, half the air's weight times its speed squared by the square metres of its box
  that it fills, against how each of those points goes itself (`Faces`). So a board across the wind catches much and one along it little
  (`a_board_catches_more_of_the_wind_across_it_than_along_it`), and a sign swings to where it hangs along it. The push is taken as the air
  slowing down against the thing, so what weighs next to nothing goes with the wind and never past it
  (`however_light_a_thing_is_it_never_goes_faster_than_the_gusts_that_carry_it`).
- **What the wind cannot move sleeps.** A body that lies still is pushed by nobody until what the wind would do to it has changed by
  `SHARE_OF_ITS_WEIGHT_THAT_WAKES_IT` since it lay down, so a stone sleeps through every gust and wakes for a storm
  (`what_the_wind_cannot_move_sleeps_through_its_gusts_and_wakes_as_a_storm_rises`).
- **In a flat scene it blows within the picture**: seen from the side, along it as the wind's bearing goes east or west; seen from above, over
  it as over a map, north up the picture (`Physics::laid_down`,
  `seen_from_above_the_wind_blows_over_the_plane_by_its_bearing_and_a_wall_shelters`).
- **It is done by the step** (`wind_blows_on_bodies`, then `winds_push` after what fluids push), so it goes alike to the bit at every frame
  rate (`what_the_wind_blows_goes_alike_to_the_bit_at_every_frame_rate`). A save keeps how far the wind has blown (`has_blown`), since a wind
  that changed on the way is in other gusts than one that always blew
  (`a_save_made_after_the_wind_changed_goes_on_in_the_gusts_it_was_made_in`); one from before is taken to have always blown as it does. Who
  joined is told where the host has it as of any body
  (`who_joined_sees_what_the_wind_blows_go_as_it_goes_where_it_is_hosted`).
- **A `fluid` that is a wind still pushes everything in it**, asked or not: whoever laid it meant that place.
- **It costs** 0.06 ms a step for a hundred bodies rolling along and 0.65 for a thousand, beside the 0.9 and 4.6 they take to roll; asleep
  0.01 and 0.1; and 0.013 and 0.06 more to ask what shelters them (`what_a_field_of_blown_bodies_costs_a_step`, ignored, in release on a
  Ryzen 7 7700 beside other work). Where nothing is blown, 0.002.

`scenes/gale.toml` is its sample: a sign on its arm, a door that wants to shut, a barrel in the open and one behind a wall.

## Shelter from the wind

A scene's `wind` is one for the whole world. How much of it reaches a cloth, a cable that is solved, a limp figure or a body that is `blown` is a share worked out from what stands
upwind of its middle (`Physics::upwind_of`, `Upwind`), once for the whole of it.

- **Seven rays look against the wind** (`LOOKS_UPWIND`): level, 8 and 20 degrees to either side, and 15 and 35 degrees up, each a
  seventh of the wind. What one meets takes all of its part up to `METRES_A_SHELTER_TAKES_ALL_THE_WIND_WITHIN` and ever less out to
  `METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR` (`a_wall_takes_the_wind_behind_it_and_the_less_the_further_off_it_stands`). A ray that comes
  down on what faces up, as ground does, met no shelter, so a field that rises keeps the wind off nobody.
- **What shelters is a solid, a `model` drawn without one, and what is strewn where it is dense and high.** What `lets_through`, a
  `fluid` and what is narrower than `NARROWEST_THAT_SHELTERS` in all but one way do not: a pole, a post, a person. A filled shape the
  place itself lies within is passed over (`a_wall_the_place_lies_within_is_no_shelter_to_it`). Where nothing upwind shelters the
  share is one to the bit, so a flag on an open field flies as if nothing were asked
  (`a_wind_reaches_whole_where_nothing_that_shelters_stands_upwind`).
- **A model with no solid is met by its triangles**, the `Barrier` a sound is stopped by, by the same seven rays (`Unsolid::drawn`),
  and shelters as a solid of its shape does (`a_model_without_a_solid_shelters_as_a_solid_where_it_stands_does`). One with a solid is
  told by the solid, and a cloth and what goes about with a body are passed over as sounds pass them (`is_passed_by`). What is cut out by its
  picture, as leaves are, keeps no wind off. `Walls` follows where models stand **as the step has them** and not as the frame draws
  them, so the answer is the same at every frame rate
  (`a_flag_behind_a_model_with_no_solid_hangs_down_until_it_is_drawn_away_alike_at_every_frame_rate`); what a clip swings within a model
  is therefore taken as it rests, so only a door that is an entity or has a solid lets the wind in as it opens.
  A model not brought in yet shelters nothing, as a solid whose form is not here does not.
- **What is strewn takes a share and is met by no ray of its own** (`Windbreak`): each look adds up how much of what it passes is
  filled by the plants it goes through at their height, as wide as they are of a strip upwind (`Screens`), and lets through what is
  left as a fog would. So a wood or a hedge keeps most of the wind off and a tree here and there hardly any
  (`a_wood_and_a_hedge_keep_the_wind_off_and_a_meadow_or_a_tree_here_and_there_do_not`). A kind that grows no higher than
  `LOWEST_THAT_SHELTERS` is dropped before anything is looked at, so a meadow costs nothing. The strip is as narrow as holds about
  `ABOUT_AS_MANY_LOOKED_AT` plants, however dense they are. How big a plant is comes from its model as it is brought in (`Stature`).
- **In a flat scene only solids shelter**: a picture has no depth to stand upwind by. Seen from above, the wind is laid into the picture as
  what blows is (*What the wind blows*), and nothing met there is ground.
- **A body is no shelter to itself** (`Unsolid::itself`): nor is what else is borne by it.
- **It is asked again only once what it hangs on has changed** (`Upwind::as_it_was`): the place, the way the wind goes, or what stands
  upwind and how (`what_stands_upwind_is_as_it_was_until_it_the_wind_or_the_place_moves`).
- **A step asks of `MOST_ASKED_IN_A_STEP` things at most**, so it looks along 112 rays however many there are; with more, each has its turn
  by the step's number and the order of their ids (`many_are_asked_about_in_turn_and_never_more_than_so_many_in_a_step`).
- **The share is eased** step by step, from none of the wind to all of it over `SECONDS_TO_COME_INTO_THE_WIND`; only the first answer is
  taken at once. It is `Sheltered` beside the thing and in the save's `sheltered`, by id, so one saved midway goes on from there
  (`a_flag_saved_as_the_wind_comes_to_it_goes_on_from_there_once_loaded`); a save without it asks anew.
- **It is asked in `Fixed::Answer`** (`shelter_is_looked_for`), once physics has found what was placed and before cloths note their
  step. A limb feels no wind until its share is known, a step after it falls limp. A scene without a wind keeps no `Sheltered` and asks
  nothing.
- **A `fluid` that is a wind blows as it always did**: whoever laid it said where it goes.
- **It costs a hundred flags 0.02 ms a step** where nothing changed and 0.05 with sixteen asked by rays beside a hundred walls, solid or only drawn; beside
  a hundred hedges 0.05 and 0.07, for what grows is sorted out by where it stands each step. That is on a Ryzen 7 7700 beside other work, of the 5 ms
  or more the flags themselves take (`what_a_field_of_flags_costs_a_step`, ignored).
