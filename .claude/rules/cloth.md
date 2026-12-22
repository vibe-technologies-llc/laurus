---
paths:
  - "crates/laurus-physics/src/cloth.rs"
  - "crates/laurus-physics/src/cloth/**"
  - "crates/laurus-physics/tests/cloths.rs"
  - "crates/laurus-runtime/src/cloths.rs"
  - "crates/laurus-runtime/src/cloths/**"
  - "crates/laurus-runtime/src/models/woven.rs"
  - "crates/laurus-runtime/tests/cloths.rs"
  - "crates/laurus-asset/src/plain/sewn.rs"
  - "scenes/cloths.toml"
  - "scenes/cape.toml"
---

# Cloth

`laurus-physics` holds the cloth itself (`Weave`, `Hung`), blind to figures and frames; `laurus-runtime` says what holds it,
what is near it and when it goes on (`cloths.rs`), and draws it.

## The parts

- **`cloth` beside a `model` makes the whole model one cloth**: how much a square metre `weighs`, how `stiff` it folds, how hard the
  air's `drag` is, how `thick` it is kept from what it lies on, its `friction` and the layers it `passes`. Corners of the model that
  stand in one place are one corner of the cloth, so a seam in its picture is none in it. One that is posed by joints, or of more
  than `MOST_CORNERS_OF_A_CLOTH`, is told and hangs stiffly.
- **`pin` below a cloth holds the corners within a box**, said in the cloth's own model as that was made. They stand where the pin's
  entity stands, so moving one draws a curtain and taking one away lets the cloth fall from where it was
  (`a_flag_whose_pin_is_let_go_falls_from_where_it_flew`); or they go with a `joint` of the nearest figure above, from how they lie
  to it at rest. A cape is made to fit its figure at rest and hangs from it as its child.
- There are no verbs of its own: a script moves pins, takes them away and writes `cloth` and `wind` like any part. A cloth never
  pushes back and no hook tells of it, since nothing of the game may depend on what is done otherwise at another frame rate.

## The solver

- **Extended position-based dynamics of our own**, eight turns to a fixed step (`TURNS_A_STEP`) in singles about an origin that comes
  along, so it is alike far from the middle of the world. Rapier's soft bodies are passed over: a cape must follow poses that are
  known only in the frame, feel the wind by the triangle and cost by the corner.
- **Threads** along the triangles' edges hardly give, from what is held outward and back again, which halves how far they stretch;
  the other way across each pair of triangles gives a little and folds by `stiff`. **A tether** to the nearest corner that is held, as
  long as the threads between them, keeps a long cloth from stretching where the threads alone would need many more turns.
- **The wind is felt by each triangle** against how it goes itself, solved so that no wind and no weight of cloth can make it gain
  more than the air has. Faster air than `FASTEST_AIR_FELT` pulls no harder. Gusts (`Gusts`) run through the scene's `wind` with how far it has
  blown. A `drag` of 0 shelters a cloth from it.
- A thread is stretched by a tenth at most in a wind of 12 metres a second and by four tenths in a hurricane, and what a cloth holds
  never passes what the air could give it (`a_flag_in_any_wind_keeps_its_size_and_never_gathers_more_than_the_wind_gives`); in still
  air it only loses (`a_cloth_that_hangs_in_still_air_loses_what_it_had_and_rests`), and shaken, thrown kilometres or stepped unevenly
  no corner is lost (`no_corner_is_lost_however_the_holder_is_shaken_and_however_long_a_step_is`).
- **Limbs are capsules that are asked as they go** (`Capsule`), those of a ragdoll (`limbs_of`), so `bone` parts fit them too. Solids are
  a copy of what physics has near it at the step (`Physics::nearby`, `Nearby`), each corner kept from the nearest place on them; its own
  figure, and all that hangs from who carries it, is left out for the limbs. Thin things are met by corners alone, so what is
  narrower than the threads are apart can poke through.
- **A cloth does not meet itself.** It folds through itself where it is thrown together.
- **It rests** once it has been slow for `STEPS_STILL_BEFORE_IT_RESTS` with no air, holder, limb or solid near it changed, and then costs a comparison.

## Steps and frames

- A fixed step notes where the holders, the figure and what is near truly stand and how it blows (`cloths_feel_a_step`), and the frame
  takes the steps up to what it shows (`cloths_hang`), once figures are posed: their joints are taken between the last frame's pose and this one's.
  A flag is so the same to the bit at every frame rate (`a_flag_flies_the_way_the_wind_blows_the_same_at_every_frame_rate`); a cape is the
  same on a tape and within a hand's breadth at another rate (`a_cape_hangs_alike_at_every_frame_rate`).
- **What is shown is between the last two steps, carried by where its holders are shown now**, and is pushed out of the limbs once
  more, so a pin never slides and a running figure's cape is no deeper than two centimetres in it
  (`a_cape_follows_who_runs_and_never_passes_through_them`).
- **A new one is draped** for `STEPS_IT_IS_DRAPED_FOR` steps with its holders still before it is first shown to move. One without a pin is not.
- **One farther than `METRES_ONE_IS_SEEN_TO_MOVE_FROM`, or well behind the eyes, is left alone**: it is carried stiffly by what holds
  it and takes up from there. That is asked of every eye that is open, and one it is near enough to has it go on
  (`a_cloth_no_eye_is_near_waits_and_is_carried_along_with_what_holds_it`).
- **A save keeps how each hangs** (`Lies`, in `cloths` of the save). Over the network nothing is told of it: each machine hangs its own
  from the places and poses it is told.
- An editor's still scene shows it as its model was made, a chosen pin as the box it holds within (`bulk_of`), and offers it the joints of
  the figure over the cloth.

## Drawing

- **A cloth is a mesh whose every corner is a joint of its own** (`woven`), so it goes the way a posed figure goes: bent on the GPU, its
  structure refitted, its motion told by the corner and its shadows the same under either lighting, with no shader of its own
  (`a_flag_throws_the_shadow_of_how_it_flies_under_either_lighting`). It has no hierarchy of clusters, as nothing bent has.
- `Guise` says whether a file is drawn whole or woven. It is part of a `Shade`, so one file can be both in one scene.

## What it costs

A step costs 0.8 to 1 microsecond a corner on one thread of a Ryzen 7 7700 measured beside other work, limbs near it a tenth more, and several cloths go on
at once on several threads: a flag of 651 corners 0.6 ms a step. Three of them cost the GPU 0.07 ms a frame to bend and refit.

`laurus plain flag <file.glb>` and `laurus plain cape <file.glb>` make the two of `scenes/cloths.toml` and `scenes/cape.toml`; the cape fits `Plain::Figure`.
