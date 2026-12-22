---
paths:
  - "crates/laurus-asset/src/terrain/sown.rs"
  - "crates/laurus-asset/src/sparser.rs"
  - "crates/laurus-asset/src/plain/grown.rs"
  - "crates/laurus-render/src/crowd.rs"
  - "crates/laurus-render/tests/crowds.rs"
  - "crates/laurus-render/shaders/strewn.slang"
  - "crates/laurus-runtime/src/strewn.rs"
  - "crates/laurus-runtime/src/strewn/**"
  - "crates/laurus-runtime/tests/strewn.rs"
  - "crates/laurus-physics/src/thickets.rs"
  - "crates/laurus-scene/src/parts.rs"
---

# What is strewn over a terrain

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
  about 28 ms a frame traced whole, 19 of them rays, and a wooded valley from above 16 ms, whatever the meshes' detail. It is the
  boxes a ray passes through that count.
- **Leaves and blades let light through** (`render.md`): `Plant` writes the share into its materials, for grass and broad
  leaves nearly as much as they throw back and for needles little of it. Without it a meadow seen against the sun was
  black. It costs about a millisecond of the meadow's.

## Solid ones

- **A `solid` beside the `strewn` says what of a plant stops people**: a `cylinder` for a trunk, whose middle is the foot of
  the plant, so half of its height is under the ground; a `hull` for a stone. Grass has none. A `mesh` is copied for each
  plant, so it is for what has few triangles.
- **It is felt where it is drawn**: `Ground::grown_between` asks the same chances as `Ground::grown_in`, of the few numbers
  that can land there, and `Grown::turned` turns it as the shader does. Every pixel of a patch of stones is held to a ray
  (`stones_strewn_about_are_felt_as_they_are_seen_near_who_walks_and_far_from_anyone`). What thins with distance is
  still felt, and what the wind bows is felt upright. Walkers sent somewhere go round it (`navigation.md`).
