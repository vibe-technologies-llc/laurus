---
paths:
  - "crates/laurus-physics/src/cloth.rs"
  - "crates/laurus-physics/src/cloth/**"
  - "crates/laurus-physics/tests/strings.rs"
  - "crates/laurus-runtime/src/cables.rs"
  - "crates/laurus-runtime/src/cables/**"
  - "crates/laurus-runtime/tests/cables.rs"
  - "crates/laurus-editor/src/curves.rs"
  - "scenes/cables.toml"
  - "scenes/cables/**"
---

# Ropes and cables

One part, `cable`: a rope, a cable or a wire that hangs by its length and is drawn as a round. `laurus-physics` holds how one
hangs (`Catenary`) and how one is solved (`Hung::strung`), and `crates/laurus-runtime/src/cables/` what it goes between, when it is
worked out and how it is drawn.

## What it goes between

- **Beside a `rope` joint it is drawn from that joint to what hangs from it**, one to each body, as long as the joint says. The joint
  stays the physics of the bodies and the cable never pulls on either, so there is one length and the two cannot disagree about it. Once the
  joint `is_broken` it hangs loose from where it was tied
  (`a_cable_beside_a_rope_goes_to_what_hangs_from_it_and_hangs_loose_once_it_has_broken`).
- **Otherwise it goes from its own place, or through the `point`s right below it by `rank`, and `to` the entity it says**
  (`a_cable_goes_through_its_points_in_their_order_and_on_to_what_it_says`). `length` is of the whole, shared by how far apart the
  points are; none said is a fiftieth more than the way, so it stretches with ends that part. With one end alone it hangs down
  from it, and one that says a `to` that is not there is not drawn
  (`a_cable_that_goes_to_what_is_not_there_is_not_drawn_and_one_that_goes_nowhere_hangs_down`).
- **One too short for its ends is straight between them** and as long as they are apart.
- Its ends are entities, so they may go with anything that moves.
- **In a flat scene it lies in the plane**, drawn at the depth of its own place
  (`a_rope_of_a_flat_scene_stays_in_its_plane_and_lies_over_what_is_there`). Seen from above nothing falls: it lies bowed to one side of its
  ends and as it is left (`a_rope_of_a_scene_seen_from_above_lies_as_it_is_left`).

## One that only hangs

What a cable is unless it `meets_solids`, for power lines and washing lines.

- **It is a catenary by its length** (`it_sags_as_the_arithmetic_of_a_chain_has_it`), worked out once and again only as an end moves. No
  step, nothing saved, nothing told: every machine works out the same.
- **The wind leans it whole about the line between its ends** (`leans`), by how hard the air presses against what it weighs. The wind is the
  scene's under four long waves (`SQUALLS`) that travel with how far it has blown, each followed only as far as a pendulum of its sag would
  follow it, so a long line sways slowly and never trembles. That is a turn of what is already bent and nothing is bent again, and one
  whose turn would not show (`PIXELS_IT_LEANS_UNSEEN`) is left as it is. In a flat scene it is bent anew in the plane instead.
- **It takes the whole wind**: it asks for no shelter, leans at once with a `wind` that is written over, goes through what is solid,
  and no wind turns one whose ends stand above one another.

## One that is solved

With `meets_solids`, by the solver of cloth (`cloth.md`) and at its rules of steps and frames, rest and eyes: noted by the step
(`cables_feel_a_step`), taken up in the frame (`cables_hang`), the same to the bit at 30, 60 and 144 frames a second
(`ropes_hang_to_the_bit_alike_at_every_frame_rate`), at rest for the cost of a comparison, and beyond
`METRES_ONE_IS_SEEN_TO_MOVE_FROM` or behind every eye carried stiffly by its ends
(`a_rope_no_eye_is_near_waits_and_is_carried_along_with_what_holds_it`).

- **It is a `Weave` with strands and no triangles** (`Weave::strand`), a corner every `METRES_BETWEEN_ITS_CORNERS` between `FEWEST_STRANDS` and `MOST_STRANDS`.
- **Its threads are pulled all at once** (`pulled_all_at_once`), one line of equations solved outright. Thread by thread, as a cloth is,
  a rope of many corners stretched and sagged too far. So it hangs within 3 % of the sag of a catenary
  (`a_rope_let_hang_sags_as_far_as_a_catenary_of_its_length`), keeps its length within 2 % however an end is swung
  (`a_rope_keeps_its_length_however_its_end_is_swung`), and at rest within 1 %.
- **Taut it is straight**: one with less than `SLACK_THAT_IS_PULLED_OUT` to spare and nothing against it is pulled as by a load
  (`metres_as_it_is_pulled`), for what it holds is the joint's and the rope alone would ripple by its own weight. It twangs for a quarter of
  a second as it comes taut and then strays by millimetres (`a_rope_is_as_long_as_its_joint_and_straight_where_that_is_taut`).
- **Between two steps each corner is carried by both ends, by its share of the way** (`goes_with`). Carried by the nearer end, as a cloth's
  corner is by its pin, a rope that swung had a kink in its middle
  (`a_taut_rope_is_as_straight_between_two_steps_as_upon_them`).
- **It lies over solids and ground** by its corners, and by its strands between them where a solid is convex
  (`a_rope_lies_over_an_edge_and_on_the_ground_and_rests`, `a_ball_thrown_at_a_rope_between_its_points_pushes_it_and_never_goes_through`). It is never
  the body and pushes nothing.
- **It is laid clear of what it would begin within** (`is_laid_clear_of`) and draped before it is shown to move: one held by both ends falls
  from above what stands between them (`a_rope_hung_through_a_wall_lies_over_it`), one held by one is laid along what it meets, to its own X
  where that is level. **It is laid so again when something that stands still turns solid within it**, as a model does that is brought in after
  the first step (`is_run_through_by_what_came`, `a_rope_is_laid_anew_over_a_crate_that_turns_solid_after_it_fell`).
- **What holds it does not stop it**: solids of the bodies and walkers it is tied to are passed over, or it would be pushed out of its own ends.
- It feels the gusts a flag does, strand by strand, and the share of them `Sheltered` lets by (`physics.md`, *Shelter from the wind*,
  `the_wind_takes_a_rope_and_leaves_one_it_does_not_reach`).
- **A save keeps how it hangs** (`SlungAs`, the `cables` of a save), and one from before hangs it anew
  (`a_rope_comes_back_from_a_save_as_it_hung`, `a_rope_saved_before_ropes_were_kept_hangs_anew`). Over the network nothing is told of it:
  each machine hangs its own from the ends it is told.

**What it does not do.** A thin bar within a `mesh`, and terrain, are met by corners alone, which stand 15 cm apart and farther along
one longer than fourteen metres. It goes through its own coils, through other cables and through cloths. The joint knows nothing of what
its rope lies over, so a body on a rope over a beam hangs as if the beam were not there. At most `MOST_SPANS_WORKED_OUT` of one cable are solved and
the rest hang, which is said.

## Drawing

- **A straight round is laid once and bent by its rings** (`Round`, `Rings`), each ring a joint, the way a cloth goes: bent on the
  GPU, traced, shadowed and its motion told by the corner, with no shader of its own
  (`a_rope_throws_its_shadow_where_it_hangs_under_either_lighting`). The round has no length: one mesh serves every cable of like rings, sides,
  material and count of pictures, so a hundred lines are one mesh.
- The frames along it turn as little as they can from ring to ring (`rings_go_along_and_never_twist`), so a twist seen on it is its picture's. A picture is
  `covers` long and a whole number of them goes round.
- One longer than `LONGEST_PIECE` is drawn in pieces, for a lamp and a ray find small boxes sooner.
- **Under half a pixel it is drawn half a pixel wide** (`PIXELS_IT_IS_DRAWN_WIDE_AT_LEAST`), for something thinner is missed by whole pixels and
  comes out as dots that crawl as one walks. Of 0.25, 0.5, 0.75 and 1 pixel tried on wires down to a thirty-second of one,
  a half is the least that left no gap under either lighting (`a_wire_thinner_than_a_pixel_is_a_line_with_no_gaps_under_either_lighting`),
  and it makes a far wire darker than it is, by as much as it is widened. So it narrows again below a sixteenth of a pixel and is gone at a sixty-fourth.
  The width is the nearest eye's, its shadow and its mirror image being of the same round, and it is bent again only once it is off by a twentieth.
- **In an editor's still, and in a capture that has not played, one that is solved hangs as a catenary**, through whatever stands there, for nothing
  has stepped it. `capture --after` plays first. Nothing of any moves while nothing plays (`nothing_of_a_cable_moves_while_nothing_plays`,
  `no_air_goes_by_while_nothing_plays`).

## In the editor

The add menu lays *Rope or cable* with two points, and its line and points are drawn and dragged as those of any curve (`along.md`, *In the editor*), sagging as it
hangs (`way_of`). The line follows the ends of a cable `to` an entity and of a rope, whose handles are those entities' own.

## What it costs

In release on a Ryzen 7 7700 and an RX 9070 XT at 1920x1080, played in a wind of 7 m/s, the median of four rounds that took turns while others
worked on the machine, in milliseconds more than the same scene without them:

| | a hundred lines of 41 m that only hang | ten ropes of 6 m, solved, over crates |
|---|---|---|
| a step | nothing | 0.08 |
| solving, over all threads (`solve cables`) | nothing | 0.27 |
| followed for drawing, a frame (`follow the cables`) | 0.23 | 0.10 |
| bent on the device (`bent`) | nothing | 0.18 |
| the device, traced | 0.3 | 0.14 |
| the device, rasterized | lost in the noise | about 0.15 |
| advancing the world in all, traced | 0.25 | 0.33 |

So ten that are solved cost what a hundred and more that hang do, and one at rest or left alone nearly nothing.

`scenes/cables.toml` is the sample: power lines over a hill, a tyre and a barrel on `rope`s, a slack line and a rope thrown over a crate. Its hemp is
made by a program, nobody's.
