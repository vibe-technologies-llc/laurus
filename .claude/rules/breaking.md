---
paths:
  - "crates/laurus-asset/src/breaking.rs"
  - "crates/laurus-asset/src/breaking/**"
  - "crates/laurus-asset/src/plain/raised.rs"
  - "crates/laurus-asset/src/texture/unfolded.rs"
  - "crates/laurus-asset/tests/breaking.rs"
  - "crates/laurus-core/src/through.rs"
  - "crates/laurus-physics/src/breaking.rs"
  - "crates/laurus-physics/src/rolling.rs"
  - "crates/laurus-physics/tests/breaking.rs"
  - "crates/laurus-runtime/src/breaking.rs"
  - "crates/laurus-runtime/src/breaking/**"
  - "crates/laurus-runtime/src/models/broken.rs"
  - "crates/laurus-runtime/src/net/tests/breaking.rs"
  - "crates/laurus-runtime/src/shapes.rs"
  - "crates/laurus-runtime/src/sprites.rs"
  - "crates/laurus-runtime/tests/breaking.rs"
  - "crates/laurus-runtime/tests/cards.rs"
  - "scenes/breaking.toml"
  - "scenes/scripts/breaks.rhai"
  - "scenes/smash.toml"
  - "scenes/scripts/smash.rhai"
---

# Things that break

A model is cut into pieces ahead, by the cook, and only taken apart while playing. `laurus-asset` cuts, `laurus-physics` holds
the parts and says how hard a thing was hit, `laurus-runtime` decides what comes loose and how it is thrown. A flat `shape` and a `sprite` are cut
too, by the same cells (*Flat shapes and sprites*), and from there on all is one: the blow, the pieces, their save and their going.

## Cutting

- **`chipped` cuts a closed model into Voronoi cells** (`Cutting`: how many, 2 to `MOST_CHIPS`, and a `seed`), by clipping its triangles
  and a cap at each plane between two cells. The caps are found by winding, so a hollow thing stays hollow, parts that overlap are one
  solid, and an open sheet beside closed parts is cut but closed by nothing. The same numbers give the same pieces to the
  bit (`the_same_cutting_gives_the_same_pieces_and_another_seed_others`), and together they fill what the whole did
  (`a_wall_is_cut_into_closed_pieces_that_fill_what_it_was`).
- **What cannot be cut is said, not mended** (`Uncut`): a posed model, one with no closed part, one of nothing or kilometres
  across. It is told once, is drawn as it was and never breaks (`a_model_that_cannot_be_cut_never_breaks`).
- **A piece is a `Chip`** of a model: its middle, its reach, how large it is, its placings and which others it touches over how large a face.
  Its meshes stand about its own middle and have hierarchies of clusters as any mesh has, so pieces are drawn cluster by cluster
  (`render.md`). The faces it broke along wear one material of their own, the last, coloured by the part's `inside`; where light goes
  through the model it is that glass.
- **`Library::chips_of` keeps the pieces on the shelf of models**, named by the packed model, wearing the variant it breaks in, and the cutting. `laurus cook` cuts what the scenes of a
  project break and an export carries the pieces (`what_breaks_is_cut_ahead_and_its_pieces_are_carried_in_an_export`). A `breaks` only a script gives,
  or one of a model within a pack that was made without it, is cut as its model comes in, on the thread that loads it. While a cut is not here a blow waits
  for it (`what_was_struck_before_its_pieces_were_cut_breaks_once_they_are`).
- **A cell of a hollow thing may hold parts that do not touch**; they are one piece and fall as one. Where a cap meets a face finer than the
  grid corners are packed in, a crack of about a step of it can be seen from very near.

## Drawing and touching

- **The whole and its pieces are one held model** (`beside_its_chips`, `Guise::Broken`): they share textures and come in together, so breaking
  brings nothing in and uploads nothing. A `shard` wears the placings of its number (`chip_of_each_placing`).
- **Each piece is solid as its own hull** (`keep_chips`, `of_a_shard`), whatever the shape the whole was given. The hull of a hollow corner
  fills its hollow.

## Breaking

- **`breaks` says how it breaks**: `struck_over` newton-seconds, into how many `pieces`, how far around a blow they come loose (`reaches`), how high
  above its foot they hold to where they stand (`holds_below`) and after how long they go (`goes_after`). It sits beside a `solid` and a `model`, a flat
  `shape` or a `sprite`; of several on one entity the first in that order is what breaks, and the others go with it
  (`a_shape_beside_a_model_breaks_with_the_model_and_not_after_it`).
- **A blow is what a contact brings beyond the step before** (`jolted`), so what only rests on a thing never breaks it
  (`what_only_rests_on_a_thing_does_not_strike_it`), or what `strike` says. What falls feels the ground as a blow of its own. The
  hardest in a step is the one that counts.
- **What comes loose is what the blow reaches, further the harder it is, and all that is then held by nothing**: pieces that touch, back to
  one that holds below, still stand (`comes_loose`). What is a loose body breaks apart wholly.
- **The whole stays as an entity**, marked `is_broken`, without its model, solid and body; its pieces are its children, each a `shard`.
  One that stands has a solid and no body, so a broken wall costs what walls cost; one that came loose is a body like any other. What
  hung from the whole hangs from the piece nearest (`what_hung_from_a_wall_hangs_from_the_piece_it_was_at`), and what stood on it falls
  (`what_stood_on_what_breaks_falls_with_it`). A standing piece struck again loosens more.
- **Pieces carry on as the whole went, and share the blow by nearness** (`thrown`), never with more energy than the whole had and
  what struck it lost, less what breaking took (`kept_within`, `SHARE_OF_ENERGY_BREAKING_LEAVES`;
  `what_was_dropped_breaks_and_its_pieces_never_have_more_energy_than_the_fall_gave`). A script's blow and a led body have no such bound but the fastest a piece may be thrown.
- **Pieces of a loose thing weigh together what it weighed** (`weighs`), by what it says in `kilograms` or by its solid, and share that by how
  much each fills. A hollow model whose solid is a full box weighs more whole than its pieces' volumes say, and shared out by those a blow would
  throw them faster than the thing went (`pieces_of_a_loose_hollow_thing_weigh_together_what_it_weighed_and_go_no_faster_than_it_fell`). What
  stood still weighed nothing, so its pieces weigh by the `density` of its solid.
- **What strikes goes through** (`goes_through`): the contact was solved as against something whole, so what struck it is given back, in the same
  step, all but what the breaking took: `struck_over` newton-seconds to make it give way, then what brings the pieces near the blow
  (`kilograms_near`) and the striker to one speed. What only just breaks a thing is stopped by it and does not bounce. Whoever struck is told by `strikers_of`: loose
  bodies alone, for a led one goes where it is led. A striker never leaves faster than it came, nor it and the pieces together with more energy than
  it brought (`what_breaks_a_wall_goes_on_through_it_with_what_breaking_left_it`).
- **Pieces of what was struck through slip past one another for `SECONDS_PIECES_SLIP_PAST_ONE_ANOTHER`** (`slips_until`, `KeptApart`), those that stand
  with them: cut to fit, they would wedge in the hole and stop what goes through it. **A piece never strikes the rest of what it came from**, as
  wedged pieces press many times harder than anything struck, and one hole would go on to be the whole wall.
- **A solid that is gone is gone in the same step** (`lets_go_of_solids`, before the bodies move), or the whole would stand among its pieces for one step more and
  stop them all.
- **Pieces go**: `goes_after` seconds after they came loose they shrink away, and no more than `MOST_LOOSE_PIECES` lie loose in the world, the first to
  come loose going first (`no_more_pieces_lie_loose_than_may_and_the_first_to_come_loose_go_first`). What still stands stays.
- **What breaks in one step is spread over several**: no more than `MOST_PIECES_BROKEN_IN_A_STEP` pieces a step, counted by the pieces of a thing that
  still hold together, whether they come loose or not, and never by the clock, so a slow machine and a tape break the same things in the same steps
  (`walls_struck_together_break_a_few_a_step_and_the_same_at_every_frame_rate`). One thing breaks however many it is of. The first struck is the first to
  break, and among those struck in one step the ones something waits to go through, then by id. The rest are `AboutToBreak`: solid and whole until their
  turn, their blow kept where it fell on them. One not cut yet waits the same way, and after `STEPS_A_STRIKER_IS_WAITED_FOR` its
  strikers are forgotten, for they have gone elsewhere.
- **`broke` is told** to the thing and all above it (`told(what, with_it)`), each time pieces come loose.
- **All of it is done by the fixed step on its own clock** (`things_break`, `pieces_go`), so it lies the same to the bit at every frame
  rate and on a tape (`what_breaks_lies_the_same_to_the_bit_at_every_frame_rate`). A save keeps the pieces as the entities they are
  (`what_broke_comes_back_from_a_save_in_the_same_pieces_and_goes_on_from_there`), and what is struck and has not broken yet in its section
  `about_to_break` (`walls_waiting_for_their_turn_to_break_break_after_a_save_as_they_would_have`).
- **Over the network the host breaks things and tells the pieces** as it tells any entity, by ids made from the whole's
  (`name_of_a_piece`); who joined breaks nothing by itself and cuts the same pieces from its own files
  (`a_wall_struck_on_the_host_breaks_for_who_joined_into_the_pieces_the_host_has`). One whose whole has no id, as what a script makes, is
  seen by the host alone.

## In a flat scene

A scene with `[flat]` is felt in one plane (`physics.md`, *In a flat scene*), where two pieces that lie one behind the other would be felt in the
same place and press each other apart. So nothing there is cut in depth. A 3D scene goes through none of what follows.

- **What breaks is cut from front to back.** `Through` is the way through the picture in the model's own axes (`Plane::looks_through`), and with one a
  `Cutting` lays its sites across it, so every cell is a prism along it and the pieces fill the picture side by side as they fill the model in 3D
  (`what_is_looked_through_is_cut_from_front_to_back_with_no_piece_before_another`,
  `no_piece_of_what_breaks_in_a_plane_begins_within_another_however_it_is_turned`). Pieces that each kept a depth of their own were weighed and passed over: they
  would fall through one another, and a heap of them is no heap.
- **The way is a matter of how the whole is turned out of the picture, never of how it turns within it**, so one cut serves it however it tumbles. It is
  held in steps of a 1024th and one way with its opposite, so a hair of rounding asks for no other cut
  (`a_whole_is_looked_through_as_it_is_turned_and_in_a_flat_scene_alone`). A `LookedThrough` beside each whole says it to whoever brings models in, and is looked at
  again only where its `Standing` changed (`wholes_are_looked_through`); what breaks asks for it afresh. A script that turns a whole out of the picture has it cut anew, and a blow waits for that as for any cut.
- **It is a part of the name a cut is kept by only where there is one**, so what was cut for 3D is found as before. The cook reads it off the scene as written, with the
  prefabs a flat scene calls for laid out (`looked_through_as_written`,
  `what_breaks_in_a_flat_scene_is_cut_ahead_as_it_is_seen_there_though_a_prefab_holds_it`).
- **A `shard` says which way it was cut** (`through`), so a save, a tape and who joined find the same piece
  (`what_broke_in_a_plane_comes_back_from_a_save_midway_in_the_same_pieces`,
  `a_wall_of_a_flat_scene_breaks_for_who_joined_into_the_pieces_the_host_has`). One without it is a piece of what was cut in depth, as saves from before have it
  (`a_piece_kept_before_a_way_through_was_is_one_of_those_cut_in_depth`).
- **A piece is solid as it is seen** (`Form::as_seen_through`): its silhouette, drawn out as deep as it is long, as boxes are, with the share of that it truly
  fills packed into it, so it weighs and floats by its own volume. Its sides are laid along the way through to the last bit (`Plane::leaning_out_of_it`): a hair of a lean is a
  body put back every step, and a heap that never sleeps
  (`a_piece_cut_through_the_picture_stands_in_it_and_weighs_what_it_is_however_it_was_turned`).
- **A blow reaches the pieces it is seen at.** It and the pieces are taken at one depth, the whole's, and what of it goes into the picture is dropped
  (`a_blow_told_at_another_depth_reaches_the_pieces_it_is_seen_at`). A piece is drawn at the depth it had in the whole and stays there.
- **Seen from above there is no foot to hold by**: with `holds_below` above nothing, only what the blow reaches comes loose and the rest stays where it is
  (`seen_from_above_pieces_slide_to_rest_and_what_no_blow_reached_stays`).
- **They come to rest as in 3D**, within a millimetre of one another as they part and 6 mm as they lie, and no step gives them more speed than
  gravity does but for half a hundredth of the fall, which is what pressing them apart after the crash may give
  (`what_is_dropped_in_a_plane_falls_to_pieces_that_lie_still_on_the_floor_and_beside_one_another`), and the same to the bit at every frame rate
  (`what_breaks_in_a_plane_lies_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`).
- **A piece is slow to roll** (`holds_back_rolling_pieces`): where one presses on anything, the turning of the two against each other is held back by what
  presses them together at an arm of 4 mm (`METRES_A_ROLLING_PIECE_IS_HELD_BACK_BY`), as ragged edges that crush are. A piece that lies on a ball touches it at one place and
  rocks there, and rapier gives such rocking 2 % more energy a step than it takes: over the four turns of a step a contact keeps the arms it had as the step began. So one
  nudged swung ever wider instead of coming to rest, and kept the heap around it awake for as long as it lay there
  (`a_piece_nudged_on_a_ball_rests_there_where_anything_else_swings_ever_wider`). Of 49 ways of numbering the same entities all rest within 230 steps, where two took over
  1200 (`a_heap_about_a_ball_comes_to_rest_however_its_things_are_numbered`). Only pieces are held back, so a barrel rolls in a plane as far as it does in 3D.
- **Something solid is felt as if it were not turned out of the picture while it is whole**, as anything in a plane is, and its pieces are felt as they are seen. So a crate
  with a `pitch` may break into pieces that begin some way in the floor and are pressed out of it, which gave them a fiftieth of the fall at the worst, and the `solid` of a wall seen from its end is given the size it has
  as seen.

`scenes/smash.toml` is its sample: `breaking.toml` seen from the side, a crate dropped and a wall struck a second in, with a box on it, and a flat disc
and the sprite of a wheel dropped beside them. `G` throws more.

## Flat shapes and sprites

- **What is flat is cut as a slab** (`Cutout`): its corners and triangles drawn out along Z into a closed solid (`Solid::drawn_out`) and cut by the cells
  a model is cut by, with the sites laid across Z whether the scene is flat or not, for a card has nothing behind its face to be cut apart in depth. What comes of it is a `FlatChip`: the part
  of the picture it shows, its area, and how long its borders with the others are (`a_flat_outline_is_cut_into_pieces_that_fill_it_and_do_not_lie_over_one_another`,
  `a_shape_of_every_form_is_cut_into_pieces_as_large_together_as_it_is`). `as_deep_as` makes a `Chip` of it by the depth of the `solid`, the last of its
  `size`, so one cut serves every depth and all that asks for chips asks for these.
- **A picture is outlined by what is opaque in it.** It is sampled 192 times along its longer side at the alpha it is drawn by (`Cover`,
  `CUT_BELOW`). Seen all over it is a rectangle; else it is cut as the coarse squares that hold anything seen, eight samples a side, and drawn as
  them, for the picture itself trims what is drawn to the texel. A contour traced along the texels was weighed and passed over: a ragged edge has thousands
  of corners, and every one would be cut, drawn and solid for nothing anybody sees.
- **The pieces of a picture weigh, touch and are solid by the samples and not by the squares**: sites are laid only where something is seen, an area is
  what is seen of it (`pieces_of_a_picture_are_as_large_as_what_is_seen_of_it`), and two pieces with nothing seen between them do not hold each
  other up (`pieces_with_nothing_seen_between_them_do_not_touch`). A piece is solid from sample to sample, so half a sample less than it is drawn, and never over
  its neighbour. Parts of a picture that do not touch may be one piece, as in a hollow model.
- **A sprite is cut at the size it is drawn**, so its pieces are as wide as they are high however it is stretched, and every frame of a sheet is cut: it
  breaks in the frame it shows, and its pieces keep that one.
- **A shape is cut where it is asked for and a sprite on the thread that brings its picture** (`FlatCuttings`). A shape needs no file: it is cut as it is brought in to be
  drawn, or by the blow where nothing draws it; a sprite's blow waits for its cut as a model's does, and its pieces for theirs after a load
  (`a_sprite_struck_before_its_picture_is_here_breaks_once_it_is_and_its_pieces_wait_for_theirs`). A scene that opens to be played waits for the
  pictures of what breaks in it (`follow_until_what_breaks_is_cut`), so nothing in a tape or a capture hangs on how fast they came. Nothing of it is kept on the
  shelf or carried in an export: the picture is, and the same numbers cut it the same.
- **What cannot be cut never breaks**, and is told once: corners that make no shape, a picture with nothing opaque in it
  (`what_is_flat_and_cannot_be_cut_never_breaks_and_stays_solid`).
- **A piece wears a copy of the shape or the sprite, and its `shard` says which part of it is shown.** Whole and pieces are one parcel, so breaking uploads nothing
  here either, and what still stands looks as the whole did
  (`what_is_flat_looks_in_pieces_that_still_stand_as_it_did_whole_under_either_lighting`). `inside` colours nothing: no face along a break is drawn.
- **A piece is solid by a form of its own laid on it** (`LaidForm`, `flat_pieces_are_formed`), as terrains are, since no file names it: its silhouette as any
  piece's in a flat scene, and in 3D a hull as deep as the solid
  (`flat_things_of_a_scene_that_is_not_flat_break_as_cards_as_deep_as_their_solid_is`). One whose form is not here yet waits where it is
  (`a_shard_without_a_model_waits_where_it_is_until_the_form_of_its_piece_is_laid_down`).
- **The rest is what models have**: the same to the bit at every frame rate and on a tape
  (`what_is_flat_breaks_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`), in a save
  (`what_was_flat_and_broke_comes_back_from_a_save_in_the_same_pieces`) and for who joined
  (`flat_things_struck_on_the_host_break_for_who_joined_into_the_pieces_the_host_has`). A tilemap does not break; its tiles are taken out by a script.

## What it costs

Measured in release on a Ryzen 7 7700 and an RX 9070 XT beside other work.

- **Cutting**: 4 milliseconds for a wall into 56, 6 for a crate of 216 triangles into 28, 20 for a ball of 2208 into 32 and 45 to 60 into 128; found on the
  shelf again, a tenth of that. A ball of 2208 triangles is held as 19 000 with its 32 pieces.
- **A step**: 5000 things that may break and do not are a third of a millisecond. A crate that breaks into 28 is about one, once. A loose piece
  is some 10 microseconds while it tumbles among others and 2 to 4 once it lies: 476 of them 4.5 to 7.5 milliseconds a step at the worst second and 1 to 3
  after, which is why `MOST_LOOSE_PIECES` is 512 and a scene that breaks much gives a shorter `goes_after`.
- **A step while pieces tumble in a flat scene** (`what_a_step_costs_while_pieces_tumble_in_a_flat_scene`), plates of 32 pieces falling on a floor and on one another, the
  least of five runs of each step: with 64 loose 0.47 milliseconds in the worst second, with 256 1.38 and with 512 2.9, the slowest step of all 5.4. The same plates in 3D take 0.52,
  1.6 and 3.4, so the plane saves a seventh while they tumble. By the seventh second it is 0.16, 0.18 and 0.22 milliseconds in the plane and
  0.3, 0.8 and 1.6 in 3D.
- **Cutting what is flat** (`what_cutting_what_is_flat_costs`): a rounded rectangle into 24 pieces is 0.9 milliseconds and into 128 is 16, a picture 2.1 and 18 for each
  frame of its sheet, the frames side by side on the machine's threads. A script that makes a shape of 128 pieces so makes one late frame, and one of a few dozen does not.
- **5000 wholes of a flat scene that stand still are looked through** in 7 microseconds a frame, and nothing is looked at in 3D
  (`what_it_costs_to_look_through_thousands_of_wholes_that_stand_still`).
- **Sixteen walls of 56 pieces struck together** (`what_a_row_of_walls_struck_together_costs`): the steps they break in take 1.1 to 1.9 milliseconds each. Broken all in one
  they took 7 in the step their pieces became solid and 8.5 when these met one another. What tumbles afterwards is 4 at the worst.
- **A frame at 1920 by 1080**: `scenes/breaking.toml` broken into some 130 pieces takes 0.07 milliseconds more to build its structure for and 0.6 more
  to trace than whole.

`scenes/breaking.toml` is the sample: a crate is dropped, a ball is thrown at a wall a second in, a crate under another is struck by the script
at two, and `G` throws more. `laurus plain crate <file.glb>` and `laurus plain wall <file.glb>` make its models.
