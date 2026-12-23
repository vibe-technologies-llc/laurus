---
paths:
  - "crates/laurus-asset/src/terrain/sown.rs"
  - "crates/laurus-asset/src/terrain/sounded.rs"
  - "crates/laurus-asset/src/sparser.rs"
  - "crates/laurus-asset/src/plain/grown.rs"
  - "crates/laurus-render/src/crowd.rs"
  - "crates/laurus-render/tests/crowds.rs"
  - "crates/laurus-render/src/trodden.rs"
  - "crates/laurus-render/shaders/strewn.slang"
  - "crates/laurus-runtime/src/strewn.rs"
  - "crates/laurus-runtime/src/strewn/**"
  - "crates/laurus-runtime/tests/strewn.rs"
  - "crates/laurus-physics/src/thickets.rs"
  - "crates/laurus-physics/src/thickets/**"
  - "crates/laurus-physics/src/trodden.rs"
  - "crates/laurus-scene/src/parts.rs"
---

# What is strewn over a terrain or in a box

- **A `strewn` part hangs from a terrain as `ground` does**: one model, how many of it `a_square_metre`, from its
  `smallest` to its `largest` size, how far it `leans` with the slope, `sinks` into it and `sways` in the wind, and the
  `gathers` metres of the patches it grows in. Where it grows is said as for a cover, by the same `Covering`. Grass,
  trees and stones are the same part; several kinds are several entities, each with its `number`.
- **`wind` is of the whole scene**: a bearing it blows toward and metres a second. What has blown is added up a frame at a
  time, so a script that changes it never makes the gusts jump, and it stands still with the game's clock. It raises
  the waves and carries the clouds too (`water.md`, `render.md`).

## Sowing

- **Nothing about where a plant stands is stored.** `Ground::grown_in` grows a patch from its number and the
  `Sowing` alone, the same each time (`a_patch_grows_the_same_again_and_within_its_bounds`), so a terrain of any size
  costs what is near the eye.
- **Patches are a quadtree by how far a plant is seen**: a patch of a level is twice as wide as one below it and holds the
  plants that are still there twice as far away, so each distance needs about as many patches and as many
  plants as any other (`as_much_grows_as_was_sown_and_a_quarter_of_it_is_seen_twice_as_far`). The uppermost covers the
  ground and is always held.
- **`Strewing` grows patches on a thread**, `SOWN_AT_ONCE` of them, the widest first, and lets one go once nothing has
  needed it for `KEPT_WHILE_UNSEEN`. Where the ground is shaped or a mask painted, only the patches over it grow again
  (`Ground::grows_in`), each shown as it was until it has, the kinds of plant in turn
  (`what_is_strewn_grows_elsewhere_as_the_ground_under_it_is_shaped`). A part that changed, or a terrain made anew, is sown beside what stands, which stays
  until the new one is whole. A capture waits for all of it.

- **Nothing grows where a road runs** (`Road::keeps_off`, `terrain.md`), and what grows beside it is what grew there before.
  Nor over a hole, where no height is told (`nothing_grows_over_a_hole_and_as_much_as_ever_beside_it`); a blade rooted at its rim may lean over it.

## In a box

- **A `strewn` with a `size` grows in the box about its entity**, on the topmost of what is solid and stands still there: on a
  roof, a wall, a rug or the floor of a room, over any terrain and without one. Down is the box's own, so one that is turned over
  sows a wall. What is under a ceiling is sown by a box that ends below it.
- **What is solid is sounded into a ground nobody sees** (`Ground::sounded`): heights at most `MOST_ACROSS` samples across, and
  which of them bear. Nothing grows where a sample has nothing under it, inside of something solid or beside a drop
  (`what_is_sown_in_a_box_stands_on_what_is_solid_in_it_and_nowhere_else`). From there on it is a terrain's sowing: patches, detail, wind, the trunks
  that are felt.
- **It is sounded again as what stands still there changes** (`Boxes`), told by `Physics::solids_as_they_were`, looked at every `LOOKED_OVER_EVERY`
  frames and worked out on a thread
  (`what_is_strewn_in_a_box_stands_on_what_is_solid_there_and_again_as_that_changes`). What moves bears nothing. In the editor, where no step is taken, the
  solids are placed for it as they are for the ways shown there (`what_stands_still_is_placed`), and every body is left as it was found
  (`a_world_that_stands_still_is_placed_and_every_body_in_it_left_as_it_was_found`).
- **A world that is played is never placed for it.** Until its first step its `Physics` has nothing in it, and the first picture of a game begun or
  loaded shows what is sown all the same: what stands still is put into a `Physics` of its own that is let go of again
  (`Physics::of_what_stands_still_in`, well under a millisecond in `scenes/lands.toml`). The game's own, its bodies and what a script gave
  them as it began are not touched
  (`whoever_moves_in_a_scene_whose_plants_are_sown_in_a_box_goes_as_in_one_without_to_the_bit`). Ground that is sounded again and comes out the
  same (`Ground::is_sounded_as`) stays the one there was, so nothing is sown anew after the first step
  (`what_is_sown_over_is_the_same_to_the_bit_in_a_game_just_loaded_a_step_later_and_in_a_world_that_stands_still`).

## Detail

- **All of it is there while it is `PIXELS_HIGH_WHEN_THINNED` high or more**, and thins beyond; a mesh is worn while it has
  `TRIANGLES_A_SQUARE_PIXEL` of what it covers. Both are in pixels, so a narrow field or a large picture asks for
  more by itself. **Each eye has both for its own pixels**: patches are grown near any of them, and `Strewing::stood_into` stands the
  same patches once an eye, so a small picture in a corner thins as it would alone and takes nothing from the large one
  (`what_is_strewn_is_there_for_each_eye_as_it_is_for_that_one_alone`).
- **A chain of `Mesh::lighter` is made as the model is brought in**, not cooked: a second or less for a tree of 180
  thousand triangles. It must reach very few triangles: what a far forest costs is its coarsest mesh times its trees,
  and a chain that stopped at ten thousand cost six milliseconds where one that goes on costs one.
- **What thick growth costs is rays, not triangles**: at 1920×1080 on the development machine a meadow under trees takes
  about 28 ms a frame traced whole, 19 of them rays, and a wooded valley from above 16 ms. In the meadow of `scenes/lands.toml`
  `bounced` and `lit` take 13.8 ms with its grass and 4.7 without, for a tenth more rays: it is what a ray passes through on its way,
  mostly within the nearest 40 m (what grows beyond costs 0.6 ms).
- **The same blades cost less in fewer, thicker tufts**: twice the blades in a tuft and half as many tufts are 15 % off that
  frame, four times and a quarter 25 %. That is for whoever makes the plant to choose, since it stands in clumps then, which the
  eye sees; the engine joins none by itself.
- **What does not help a ray**: turning tufts by quarters so that the box about each is no larger than the tuft (2 %), and blades of
  fewer and longer triangles (nothing, or dearer: a long triangle aslant has a large box). Taking coarser meshes sooner is 5 to 8 % off,
  and what grows far off is seen to be made of blots.
- **Leaves and blades let light through** (`render.md`): `Plant` writes the share into its materials, for grass and broad
  leaves nearly as much as they throw back and for needles little of it. Without it a meadow seen against the sun was
  black. It costs about a millisecond of the meadow's.

## Underfoot

- **What `yields` lies down under who treads on it and stands again** `SECONDS_UNTIL_IT_STANDS_AGAIN` after they left.
  `growth_is_trodden` keeps a trail of marks behind every walker and loose body, a mark each `METRES_BETWEEN_MARKS`, with
  the second it was left at, and forgets those that stand again (`Trodden`); with nothing that yields it keeps none.
- **Nothing is counted down a frame at a time**: how far a blade has risen is worked out from the clock and the second it was left,
  so it is the same at any number of frames
  (`grass_that_was_trodden_stands_again_after_the_same_time_at_any_number_of_frames_a_second`).
- **The shader bends them** (`lyingAt`), where it stands them, so the eye, every ray and every map see the same: each patch is told
  the stretches of trails that reach it, no more than `MOST_OVER_A_CROWD`, and a tuft leans by the nearest, more the nearer it is, aside at the
  trail's edge and along it in its middle. It passes over from standing to lying with distance, so nothing jumps as someone comes. What passes
  above their tips leaves them. The model is leaned whole, a tuft at a time, so the smaller the tuft the
  finer the trail.
- What a trail costs is what is near it: with one walker nothing that can be measured.

## Solid ones

- **A `solid` beside the `strewn` says what of a plant stops people**: a `cylinder` for a trunk, whose middle is the foot of
  the plant, so half of its height is under the ground; a `hull` for a stone. Grass has none. A `mesh` is copied for each
  plant, so it is for what has few triangles.
- **It is felt where it is drawn**: `Ground::grown_between` asks the same chances as `Ground::grown_in`, of the few numbers
  that can land there, and `Grown::turned` turns it as the shader does. Every pixel of a patch of stones is held to a ray
  (`stones_strewn_about_are_felt_as_they_are_seen_near_who_walks_and_far_from_anyone`). What thins with distance is
  still felt, and what the wind bows is felt upright. Walkers sent somewhere go round it (`navigation.md`).
