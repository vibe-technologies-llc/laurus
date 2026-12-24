---
paths:
  - "crates/laurus-physics/src/cloth.rs"
  - "crates/laurus-physics/src/cloth/**"
  - "crates/laurus-physics/tests/cloths.rs"
  - "crates/laurus-physics/tests/loose_pieces.rs"
  - "crates/laurus-runtime/src/cloths.rs"
  - "crates/laurus-runtime/src/cloths/**"
  - "crates/laurus-runtime/src/models/woven.rs"
  - "crates/laurus-runtime/tests/cloths.rs"
  - "crates/laurus-asset/src/plain/sewn.rs"
  - "scenes/cloths.toml"
  - "scenes/cape.toml"
  - "scenes/fabrics.toml"
---

# Cloth

`laurus-physics` holds the cloth itself (`Weave`, `Hung`), blind to figures and frames; `laurus-runtime` says what holds it,
what is near it and when it goes on (`cloths.rs`), and draws it. The same solver hangs a rope, as strands and no triangles; what is
otherwise for one is in `ropes.md`.

## The parts

- **`cloth` beside a `model` makes the whole model one cloth**: how much a square metre `weighs`, how `stiff` it folds, how hard the
  air's `drag` is, how `thick` it is kept from what it lies on, its `friction` and the layers it `passes`. Corners of the model that
  stand in one place are one corner of the cloth, so a seam in its picture is none in it. One that is posed by joints, or of more
  than `MOST_CORNERS_OF_A_CLOTH`, is told and hangs stiffly.
- **`pin` below a cloth holds the corners within a box**, said in the cloth's own model as that was made. They stand where the pin's
  entity stands, so moving one draws a curtain and taking one away lets the cloth fall from where it was
  (`a_flag_whose_pin_is_let_go_falls_from_where_it_flew`); or they go with a `joint` of the nearest figure above, from how they lie
  to it at rest. A cape is made to fit its figure at rest and hangs from it as its child.
- **What a cloth is made of is its material's to say** (`materials.md`): a sheen, how much light it lets through, how rough it is. The
  part says only how it hangs, so velvet and linen may hang alike. `scenes/fabrics.toml` hangs five of them, and
  `velvet_in_a_low_sun_is_brighter_than_the_same_without_its_sheen_under_either_lighting` holds a cloth to it, traced and by raster.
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
  blown. A `drag` of 0 keeps it off a cloth altogether, and **what stands upwind takes its share** (`Sheltered`, `physics.md`, *Shelter
  from the wind*): a flag behind a wall hangs down, and one in a house flies while its door is open
  (`a_flag_behind_a_wall_hangs_down_alike_at_every_frame_rate_and_one_in_the_open_flies`,
  `a_flag_in_a_house_is_blown_only_while_its_door_is_open_and_alike_at_every_frame_rate`).
- A thread is stretched by a tenth at most in a wind of 12 metres a second and by four tenths in a hurricane, and what a cloth holds
  never passes what the air could give it (`a_flag_in_any_wind_keeps_its_size_and_never_gathers_more_than_the_wind_gives`); in still
  air it only loses (`a_cloth_that_hangs_in_still_air_loses_what_it_had_and_rests`), and shaken, thrown kilometres or stepped unevenly
  no corner is lost (`no_corner_is_lost_however_the_holder_is_shaken_and_however_long_a_step_is`).
- **Limbs are capsules that are asked as they go** (`Capsule`), those of a ragdoll (`limbs_of`), so `bone` parts fit them too. Solids are
  a copy of what physics has near it at the step (`Physics::nearby`, `Nearby`), each corner kept from the nearest place on them; its own
  figure, and all that hangs from who carries it, is left out for the limbs.
- **A solid that goes more than half its own thickness in a step is met along its way** (`sweeps_up`, `swept_across`), or it would be found past the cloth, which would be pushed out behind it: each corner
  is followed as the solid saw it go by, itself moving too, and lies on the side it was met from
  (`a_piece_pushes_the_cloth_it_flies_into_ahead_of_it_however_thin_and_fast_it_is`). Its spin is left out. Anything slower is met as it stands, to the bit.
- **A solid thinner than the threads are apart is met by whole triangles as well** (`thin_solids`): the nearest place between the two, found once a step, is
  kept out by the triangle's three corners by their shares, so a rail holds a cloth up between its corners
  (`a_rail_thinner_than_the_threads_are_apart_holds_a_cloth_up_between_its_corners`). It is known by its shape, so only one that bulges
  everywhere counts: a thin bar within a `mesh` is met by corners alone, and limbs always are.
- **A cloth meets itself where it says so** (`meets_itself`), corner against triangle, both ways and by weight. The sides are those they stood on when the
  step began, so what is tangled stays so and gets no worse, and layers found too near part slowly rather than burst apart. Neighbours that
  lie as far apart as they do at rest are passed over (`SHARE_OF_ITS_REST_AT_WHICH_IT_IS_FOLDED`), or an unfolded cloth would check itself against itself everywhere.
  Thread against thread is not looked for, so an edge can still slip through an edge: a sheet dropped in a heap keeps a twentieth of the crossings it has without
  (`a_cloth_that_falls_in_a_heap_goes_through_itself_only_where_it_does_not_meet_itself`).
- **Cloths meet one another where one says so** (`meets_cloths`), and only those that say so give way. The ones near each other are solved together, turn by turn
  (`go_on_together`). Meeting the other as it lay a step ago was tried and shook them for a quarter of a minute.
- **It rests** once it has been slow for `STEPS_STILL_BEFORE_IT_RESTS` with no air, holder, limb or solid near it changed, and then costs a comparison. A corner that only
  flutters in place between two contacts, within `METRES_ONE_AT_REST_FLUTTERS`, counts as slow. Cloths solved together rest together
  (`a_cloth_laid_on_another_lies_over_it_and_both_rest`).

## Steps and frames

- A fixed step notes where the holders, the figure and what is near truly stand and how it blows (`cloths_feel_a_step`), and the frame
  takes the steps up to what it shows (`cloths_hang`), once figures are posed: their joints are taken between the last frame's pose and this one's.
  All cloths take a step before any takes the next, for those that meet.
  A flag is so the same to the bit at every frame rate (`a_flag_flies_the_way_the_wind_blows_the_same_at_every_frame_rate`), and so are cloths that meet
  (`a_sheet_thrown_on_another_lies_over_it_the_same_at_every_frame_rate`); a cape is the
  same on a tape and within a hand's breadth at another rate (`a_cape_hangs_alike_at_every_frame_rate`).
- **What is shown is between the last two steps, carried by where its holders are shown now**, and is pushed out of the limbs once
  more, so a pin never slides and a running figure's cape is no deeper than two centimetres in it
  (`a_cape_follows_who_runs_and_never_passes_through_them`).
- **A new one is draped** for `STEPS_IT_IS_DRAPED_FOR` steps with its holders still before it is first shown to move. One without a pin is not.
  Where no air reaches it, it is draped in a breath of some (`BREATH_OF_AIR_IT_IS_DRAPED_IN`): with nothing to fold it, a flag made
  perfectly flat stood out from its pole as a board (`a_flag_hung_where_no_wind_blows_hangs_down_and_does_not_stand_out_as_a_board`).
- **The place its shelter is asked at hangs on steps alone**, for how it hangs and how its figure is posed are known only in the frame:
  the middle of how far it could reach from its pins, their joints as at rest. One without a pin is asked about where it lay
  `STEPS_ALL_THAT_HANGS_HAS_TAKEN_BY_NOW` steps ago, which the slowest frame has worked out by then
  (`a_sheet_nothing_holds_is_sheltered_where_it_drifts_to_alike_at_every_frame_rate`).
- **One farther than `METRES_ONE_IS_SEEN_TO_MOVE_FROM`, or well behind the eyes, is left alone**: it is carried stiffly by what holds
  it and takes up from there. That is asked of every eye that is open, and one it is near enough to has it go on
  (`a_cloth_no_eye_is_near_waits_and_is_carried_along_with_what_holds_it`).
- **A save keeps how each hangs** (`Lies`, in `cloths` of the save) and how much of the wind reached it. Over the network nothing is told of it: each machine hangs its own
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
at once on several threads: a flag of 651 corners 0.6 ms a step. `meets_itself` costs as much again and a half, 0.7 to 0.9 ms a step for the cape and the same for the three flags of the sample on
threads of their own, which is why it is off unless asked for; `meets_cloths` costs nothing that can be measured until cloths are near each other, and those that are share one thread. What thin solids add
is lost in the noise (`what_the_cloths_of_the_samples_cost_a_step`). Three of them cost the GPU 0.07 ms a frame to bend and refit.

`laurus plain flag <file.glb>` and `laurus plain cape <file.glb>` make the two of `scenes/cloths.toml` and `scenes/cape.toml`; the cape fits `Plain::Figure`.
