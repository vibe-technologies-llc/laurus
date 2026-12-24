---
paths:
  - "crates/laurus-asset/src/breaking.rs"
  - "crates/laurus-asset/src/breaking/**"
  - "crates/laurus-asset/src/model/levels.rs"
  - "crates/laurus-asset/src/plain/raised.rs"
  - "crates/laurus-asset/src/texture/unfolded.rs"
  - "crates/laurus-asset/tests/breaking.rs"
  - "crates/laurus-core/src/further.rs"
  - "crates/laurus-core/src/through.rs"
  - "crates/laurus-physics/src/bearing.rs"
  - "crates/laurus-physics/src/breaking.rs"
  - "crates/laurus-physics/src/facets.rs"
  - "crates/laurus-physics/src/felt.rs"
  - "crates/laurus-physics/src/leant_on.rs"
  - "crates/laurus-physics/src/rocking.rs"
  - "crates/laurus-physics/src/rolling.rs"
  - "crates/laurus-physics/tests/breaking.rs"
  - "crates/laurus-physics/tests/loose_pieces.rs"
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
  - "scenes/rubble.toml"
  - "scenes/wreck.toml"
  - "scenes/scripts/rubble.rhai"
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

### Pieces of pieces

- **`further` cuts each piece again, and those again**, up to `MOST_TIMES_A_PIECE_BREAKS` times into `further_into` each (`Further`), as the whole is cut: sites sown
  within the piece, cells clipped, caps wound. Each piece's faces are cut from the exact polygons of the one it is of and never from corners packed again, so
  the smaller ones fill it (`pieces_cut_further_fill_the_piece_they_are_of_and_leave_the_first_cut_as_it_was`).
- **It is a hierarchy of cuts and not fine cells merged into coarse pieces.** Cells of one flat cut were weighed: a piece made of several is not convex, so the
  hulls of neighbours would lie in one another and press apart as they came loose; the faces between its cells would be drawn, and seen through glass; and each
  coarse piece would be several placings to every ray. Nested, a piece has one hull, one placing and no face inside it at every size. What it costs is triangles held
  for sizes that may never be seen, and so it is asked for by each `breaks` and none is cut unasked.
- **The first pieces are the same to the bit whether they are cut further or not.** Pieces are numbered the whole's own first, then those of the first of them, those of
  the second and so on, level by level; a `Chip` says only how many it `breaks_into`, and `InLevels` tells the rest from that. What was stored before breaks into none.
- **All pieces of one thing are at most `MOST_CHIPS_IN_ALL`**: 128 may be cut once more into 8, 56 once and not twice into 5, 37 twice. Where there is no
  room for a whole level it is not cut, and that is told once (`no_more_levels_are_cut_than_there_is_room_for`, `times_there_is_room_for`).
- **A cut with levels has a name of its own on the shelf**, so what was cut without is found as before, and the cook and an export carry both
  (`what_breaks_is_cut_ahead_and_its_pieces_are_carried_in_an_export`).
- **Pieces of pieces touch nothing** (`touches`): none ever stands, for only what came loose breaks again.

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
- **`broke` is told** to the thing and all above it (`told(what, with_it)`), each time pieces come loose, those of a piece too.
- **All of it is done by the fixed step on its own clock** (`things_break`, `pieces_go`), so it lies the same to the bit at every frame
  rate and on a tape (`what_breaks_lies_the_same_to_the_bit_at_every_frame_rate`). A save keeps the pieces as the entities they are
  (`what_broke_comes_back_from_a_save_in_the_same_pieces_and_goes_on_from_there`), and what is struck and has not broken yet in its section
  `about_to_break` (`walls_waiting_for_their_turn_to_break_break_after_a_save_as_they_would_have`).
- **Over the network the host breaks things and tells the pieces** as it tells any entity, by ids made from the whole's
  (`name_of_a_piece`); who joined breaks nothing by itself and cuts the same pieces from its own files
  (`a_wall_struck_on_the_host_breaks_for_who_joined_into_the_pieces_the_host_has`). One whose whole has no id, as what a script makes, is
  seen by the host alone.

### Breaking again

- **A loose piece feels blows as a whole does, by `further_over`** newton-seconds, the same at every size. A smaller piece is lighter and brings less to what it strikes,
  so breaking stops by itself where nothing is heavy or fast enough, and for good at the last size cut
  (`a_piece_struck_hard_breaks_into_smaller_ones_down_to_the_size_said_and_no_further`,
  `what_comes_down_breaks_again_only_where_its_pieces_strike_hard_enough`). One of a `breaks` that does not say `further` never does
  (`pieces_that_do_not_say_they_break_further_lie_as_they_came_loose_however_hard_they_are_struck`). A piece that stands is struck by `struck_over` and comes loose first.
- **It comes apart wholly, as any loose body**, into pieces that go on as it went (`what_flies_of_a_piece_flies_on_from_where_it_was_as_fast_as_it_went`). It is gone, and they
  are new children of the same whole, named as its others are; what hung from it hangs from the nearest of them
  (`what_hung_from_a_piece_hangs_from_the_one_of_its_pieces_it_was_at`). Their `goes_after` begins anew.
- **A piece breaks what it falls on as anything loose does**, and so on down: `each_of_three_floors_is_broken_by_the_pieces_of_the_one_above_it`. Nothing carries the chain but
  the blows. It keeps to the same bounds: `MOST_PIECES_BROKEN_IN_A_STEP` counts pieces of pieces with the rest, and `MOST_LOOSE_PIECES` holds
  (`a_storm_of_blows_breaks_no_more_a_step_and_leaves_no_more_loose_than_may`).
- **Where a piece breaks in the step it breaks something else, one blow is spent once** (`GivenBack`). What is struck breaks first and says what it gave back to the
  piece and how much it took; the piece then breaks with the blow it is left with, and shares out no more than it has after that
  (`a_piece_that_breaks_as_it_breaks_something_goes_through_it_with_no_more_than_it_brought`). What broke is forgotten by whatever it struck that waits its turn, for
  there is nothing left to give back to. A chain of floors gains nothing in any step something breaks in; pressing apart pieces that slipped through one another gives up to
  three thousandths of the whole fall in one step (`a_chain_of_floors_never_has_more_energy_than_its_height_gave_it`).
- **It is the same to the bit at every frame rate and on a tape**
  (`pieces_that_break_again_lie_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`), and a `shard` says how it was cut further (`further`, `further_into`), so a save brings
  back the same pieces, one that was about to break too (`what_broke_again_comes_back_from_a_save_and_what_was_about_to_does_so_after_it`), and so does the network
  (`pieces_that_broke_again_on_the_host_are_the_same_smaller_ones_for_who_joined`). A save from before says neither and its pieces break no further
  (`a_save_that_says_nothing_of_breaking_further_comes_back_as_it_lay`). After a load bodies touch anew, so what tumbles on from there comes to lie nearly, not to the
  bit, where it would have, as anything loose does.

### A heap comes to rest

Rapier puts to sleep only a whole island at once, so one piece that stirs keeps awake every piece it lies among. In 3D three things are done about it beside what is done for the heavy on the light everywhere (`physics.md`, *Heavy on light*). The
last of the three mends nothing alone, since it lets nothing sleep that is thrown up again and again, and without it some heaps never sleep. With all three, heaps of 448 to 512 pieces, of heavy crates, of splinters, of crates broken twice and of
walls, are asleep 3 to 6 seconds after they are let fall, and of flat plates 6 to 10. The tests hold all of them to 15 (`STEPS_TILL_A_HEAP_SLEEPS`;
`as_many_heavy_pieces_as_may_lie_fall_asleep_in_a_heap_however_they_are_numbered` and those beside it,
`what_is_flat_falls_asleep_in_a_heap_where_there_is_depth_however_it_is_numbered`), and they stay so.

- **A piece is held up by every corner of the side it lies on** (`WholeFacets`, `physics.md`, *Solid models*). By four of them alone it leans over the rest, topples, digs in and is
  thrown up again, for good.
- **A piece is felt by fewer corners than it is drawn with** (`Form::of_a_piece`, `hull_felt_around`): the fewest of its own such that none left out stands further out than a fiftieth of its longest
  side, a tenth of its narrowest or 2 cm, whichever is least. The hull of a piece cut from a model has some forty corners and sides a fraction of a degree from one another, and a thing on
  such a side rocks from one to the next. What a piece weighs comes from its volume, never from what is felt.
- **A loose piece that only rocks where it lies may sleep** (`lets_pieces_that_only_rock_sleep`, `rocking.rs`): one whose farthest point has stayed within
  5 cm of one place for a second, however fast it shakes there. A thin piece pressed between others swings to and fro by
  millimetres for good, at a speed that never lets rapier call it still. It asks nothing of who it lies among: each piece answers for itself and the island sleeps
  once all may. It is no laxer about what goes somewhere than rapier, which lets anything sleep that goes 5 cm in half a second
  (`a_piece_that_only_shakes_where_it_is_sleeps_within_two_seconds_and_nothing_else_does`, `a_piece_that_goes_somewhere_however_slowly_never_sleeps`,
  `a_piece_thrown_up_is_not_caught_where_it_turns_to_fall`). It holds for loose pieces alone and never for one in water: a slow door, a rail or a boat would be stopped by it.
- **What is asleep wakes as any body does**: it falls when what bore it is taken, and is stirred by what is thrown at it, who walks into it, water that comes and a storm, and a slope too steep for it never lets it sleep
  (`a_heap_asleep_falls_when_what_bore_it_is_taken_and_sleeps_again_below`, `a_heap_asleep_is_woken_by_who_walks_into_it`, `a_heap_asleep_is_lifted_by_water_that_comes_and_bobs_on_it`,
  `a_heap_asleep_in_a_breeze_is_blown_apart_by_a_storm`, `a_heap_sleeps_on_a_slope_that_holds_it_and_never_on_one_too_steep_for_it`).
- **Counted in steps, so it is the same to the bit at every frame rate and on a tape** (`a_heap_falls_asleep_the_same_to_the_bit_at_every_frame_rate_on_a_tape_and_after_a_save`). How long a piece has stayed is not saved:
  a heap loaded is judged afresh and sleeps a second later, a few pieces in a hundred having shifted as contacts begin anew.
- **Pieces a hundred times as heavy as those they lie among sleep too**, 324 of them mixed at random, on ground in 3D and in a plane alike
  (`pieces_a_hundred_times_as_heavy_as_others_fall_asleep_among_them_however_they_are_numbered`), which none did while the light were crushed. Of 49 ways of numbering them all in
  a plane sleep 6 to 9 seconds after they are let fall, and in 3D 48 within 11 and one after 18. Of heaps of 516 pieces put otherwise 147 times over, one in fifty takes longer than 15 seconds and some of those
  never sleep: a chip is wedged there between two that weigh a hundred times what it does, or was pressed through the ground. A thousand times as heavy is not held.
- **For what weighs alike nothing else helped in 3D**: raising the speed below which things sleep, more turns of the solver, stiffer or softer contacts, more damping and holding pieces back from rolling, as is done
  in a plane, were each tried and mend none of what the three do.

### What pieces strike is told

- **`tells_over` newton-seconds asks for it**, and at 0, which is what a `breaks` says unless told otherwise, nothing is worked out and no script hears anything new. What a loose
  piece strikes at least as hard, or is struck by, is told as `strikes` to the whole it is of and all above it, and as `struck` to what it struck and all above that
  (`what_a_loose_piece_strikes_is_told_to_what_broke_to_what_it_struck_and_to_all_above_them`). With both under one entity, that one hears both. The engine makes no sound, dust or wound of it:
  `scenes/scripts/rubble.rhai` does.
- **It says the wholes and never the piece** (`thing`, `other`, `at`, `hard`, `kilograms`): a script hears it in the frame, when at a low frame rate the piece may have broken or gone in a later step,
  and a handle to it would be good on one machine and not on another. A piece of something else that broke is told as that
  (`a_piece_that_strikes_what_broke_already_tells_the_whole_that_was_and_never_a_piece`); pieces of one whole that strike each other are silent.
- **How hard is what the contact brings beyond the step before** (`jolted`), so one landing is told once and lying there never. Where a piece strikes several things in one step
  they are one blow, told of the one it struck hardest.
- **It costs only where something listens**: the pieces are looked at if any script has `told`, and one is told only if somebody above either side does. At most
  `MOST_STRIKES_TOLD_IN_A_STEP` are told a step, the hardest (`of_many_strikes_in_one_step_the_hardest_few_are_told`), whatever the frame rate. Asking moves no piece
  (`nothing_is_told_of_strikes_unless_it_is_asked_for_and_asking_moves_no_piece`). Who joined over the network breaks nothing and tells nothing of it, as with `broke`: the host's scripts hear.

### What pieces go on doing

A piece that came loose is a body like any other, so what it does to the rest of the world is what any body does. What follows is only what had to be made true of it.

- **A piece pushes aside in water its own matter's worth** (`fills_what_it_weighs`): its kilograms by the density of what it is made of. Its hull is no measure, for the hull of
  a hollow corner fills its hollow. Where the whole was weighed by the `density` of its solid that is what it is made of, so its pieces lie as deep as it did; where the whole
  said its `kilograms`, it is made of what those weigh over what it truly fills, so a crate of 100 kg of thin boards floats in pieces and one of 700 kg goes down
  (`pieces_float_or_sink_by_what_they_are_made_of_however_their_weight_was_told`). Its air was in the whole and not in the boards.
- **They splash, ring the water and go with a stream as anything loose does** (`water.md`, *Rings and wakes*;
  `pieces_splash_and_ring_the_water_they_fall_into_and_those_that_sank_let_it_lie`, `a_stream_carries_the_pieces_that_float_in_it`), the same to the bit at every frame rate and on a tape
  (`pieces_float_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`), and float on from a save (`pieces_afloat_come_back_from_a_save_and_float_on`).
- **A piece shoves a walker it strikes or leans on** (`pieces_lean_on_walkers`, `physics.md`, *The walk*). What the walker does about it, stagger, fall or be hurt, is the game's: `tells_over` tells it how hard.
- **A cloth gives way to a piece however fast and thin that is** (`cloth.md`, *The solver*) and never holds one back.
- **Who finds a way goes around what lies of it** (`navigation.md`, *Tiles*), not over it and not through it: a heap is laid into the mesh once it lies and taken out as it goes
  (`a_walker_finds_its_way_through_what_is_left_and_moves_none_of_it`, `a_walker_goes_on_around_what_lies_after_a_save`), the same to the bit at every frame rate and on a tape
  (`a_way_through_a_heap_is_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`).
- **What hung from a piece falls with it and goes on, goes out or stays where it was, as `what_hangs` says** (`Hangs`, `lets_go`): lamps, flames, effects and sounds, and all below them, as the piece comes
  loose and not before, so a lamp on what still stands burns on
  (`what_burns_on_a_piece_falls_with_it_and_burns_on_unless_told_otherwise`,
  `what_hangs_from_a_piece_that_comes_loose_goes_out_and_from_one_that_stands_burns_on`, `what_is_told_to_stay_burns_on_where_it_was_after_its_piece_is_gone`). Going out is `lumens` of 0 and
  `plays` off, so a script lights it again. A lamp beside the `breaks` itself stays with the whole, which stays too, and goes out with the first piece where that is asked.
- **A body that hung by a rope or a hinge from a piece is let go as the piece goes** (`lets_go_of_bodies`) and does not go with it
  (`a_lantern_on_a_rope_falls_with_the_piece_it_hung_from_and_lies_there_once_that_is_gone`).
- **Water in a vessel hangs from no piece and drains** (`vessels_drain`): a `basin` runs out by the holes there are (`water.md`, *Rooms that hold an amount*,
  `a_tank_that_breaks_floods_the_cellar_it_stands_in_by_the_holes_there_are`); all else that is under what broke and holds a `water`, or a `fluid` as heavy as a liquid, sinks a metre a second, its foot where it was,
  and its parts are taken off once it is empty (`the_water_of_a_vessel_that_breaks_sinks_to_its_foot_and_is_gone`). What it is worked out from is what is left of it, so a save goes on from
  there (`water_drains_the_same_to_the_bit_at_every_frame_rate_and_goes_on_from_a_save`). It runs nowhere: nothing is flooded. A `fluid` of a `hull`, a `mesh` or tiles has no level to lower and is gone at
  once, as is a sheet with no `fluid` under it. It drains whole, though `holds_below` leaves a rim standing.
- **Who joined is told all of it** (`for_who_joined_a_lamp_goes_out_a_tank_drains_and_pieces_float_as_on_the_host`).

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
- **They come to rest as in 3D**, within a millimetre of one another as they part and 5 mm as they lie, however small they are and however they are numbered (`physics.md`, *In a flat scene*, on how
  contacts spring there), and no step gives them more speed than
  gravity does but for a thousandth of the fall, which is what pressing them apart after the crash gives
  (`what_is_dropped_in_a_plane_falls_to_pieces_that_lie_still_on_the_floor_and_beside_one_another`), four thousandths at the worst of the ways a crate was turned, and the same to the bit at every frame rate
  (`what_breaks_in_a_plane_lies_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`).
- **A piece that lies on a ball rocks there less and less and rests**, as whatever balances on something round does (*In a flat scene* in `physics.md`), or it would keep the heap around it
  awake for as long as it lay there. Of 49 ways of numbering the same entities all rest within 250 steps (`a_heap_about_a_ball_comes_to_rest_however_its_things_are_numbered`).
- **Pieces of pieces are prisms as their pieces are**, and break again, tell and come to rest by all of the above
  (`pieces_seen_from_the_side_and_from_above_break_again_the_same_to_the_bit_and_on_a_tape`,
  `pieces_of_pieces_in_a_plane_come_to_rest_beside_one_another_with_no_more_energy_than_the_fall`). Of 49 ways of
  numbering the crate of the tests all rest within 4.5 seconds, and pressing them apart gives less than three thousandths of the fall in most, and six in the worst of them.
- **The whole is felt as it is seen as well** (`physics.md`, *In a flat scene*), so its pieces begin where it was felt, no deeper in the floor it struck than it fell in that step
  (`a_crate_turned_out_of_the_picture_any_way_breaks_into_pieces_no_floor_presses_out_of_itself`), and the `solid` of a wall seen from its end is given its true size.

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
- **A shape and a sprite are cut further as a model is** (`FlatChip`), and their pieces break again
  (`pieces_of_a_flat_shape_and_of_a_sprite_break_again_the_same_and_come_back_from_a_save`). A small piece of a picture may show few of its samples and be ragged for it.
- **The rest is what models have**: the same to the bit at every frame rate and on a tape
  (`what_is_flat_breaks_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape`), in a save
  (`what_was_flat_and_broke_comes_back_from_a_save_in_the_same_pieces`) and for who joined
  (`flat_things_struck_on_the_host_break_for_who_joined_into_the_pieces_the_host_has`). A tilemap does not break; its tiles are taken out by a script.

## What it costs

Measured in release on a Ryzen 7 7700 and an RX 9070 XT beside other work.

- **Cutting**: 4 milliseconds for a wall into 56, 6 for a crate of 216 triangles into 28, 20 for a ball of 2208 into 32 and 45 to 60 into 128; found on the
  shelf again, a tenth of that. A ball of 2208 triangles is held as 19 000 with its 32 pieces.
- **Cutting further** (`what_cutting_further_costs`), and what it holds in corners and indices beyond the whole: a wall into 56 is 3.8 milliseconds, 1800 triangles and 73 KiB, and once
  further into 5 each 10, 9800 and 410; a crate into 28 is 6, 5800 and 200, once further 21, 24 000 and 810 and twice 74, 85 000 and 2900; a ball of 2208 triangles into 32 is 14, 17 000 and
  520, once further 46, 63 000 and 2000 and twice 143, 197 000 and 6400. So each level is about four times the one before it: one is enough for most, and twice is for what
  breaks into few pieces at first and is looked at closely.
- **Pieces that may break again or tell what they strike** (`what_a_step_costs_while_pieces_that_may_break_again_tumble`): sixteen crates of 28 dropped at once, 448 loose, take 3.3 to
  3.8 milliseconds a step in the worst second, no more where each is asked what struck it than runs differ by, and 0.2 to 0.6 in the seventh second.
- **A step**: 5000 things that may break and do not are a third of a millisecond. A crate that breaks into 28 is about one, once. A loose piece
  is some 7 to 10 microseconds while it tumbles among others and half of one once its heap sleeps: 512 of them 2.9 to 3.6 milliseconds a step at the worst second and 0.23
  after, which is why `MOST_LOOSE_PIECES` is 512 and a scene that breaks much gives a shorter `goes_after`.
- **Pieces a hundred times as heavy as others among them** (`physics.md`, *Heavy on light*), 516 in 3D and 504 in a plane, the least of three runs: 4 to 4.6 and 1.5 milliseconds a step over the first fifteen seconds, 8.5 to 10.6 and 4.6 in the worst second, and
  0.1 once they sleep. With the turns and springs of any other step it was 6 to 7 and 3.5, for as long as they lay there. Where all weigh alike nothing is asked of who touches whom, and a heap or a yard costs what it did.
- **A step while pieces tumble in a flat scene** (`what_a_step_costs_while_pieces_tumble_in_a_flat_scene`), plates of 32 pieces falling on a floor and on one another, the
  least of five runs of each step: with 64 loose 0.5 milliseconds in the worst second, with 256 1.5 and with 512 3, the slowest step of all 5.2. The same plates in 3D take 0.6,
  1.8 and 3.8, so the plane saves a fifth while they tumble. By the seventh second it is 0.18, 0.21 and 0.26 milliseconds in the plane. In 3D it is 0.18 and 0.19, and 2.3 for
  512, which sleep two seconds later.
- **Cutting what is flat** (`what_cutting_what_is_flat_costs`): a rounded rectangle into 24 pieces is 0.9 milliseconds and into 128 is 16, a picture 2.1 and 18 for each
  frame of its sheet, the frames side by side on the machine's threads. Once further into 5 each is some 9 and 11 for 24, and 65 for 128 of either. A script that makes a shape of 128 pieces so makes one late frame, and one of a few dozen does not.
- **5000 wholes of a flat scene that stand still are looked through** in 7 microseconds a frame, and nothing is looked at in 3D
  (`what_it_costs_to_look_through_thousands_of_wholes_that_stand_still`).
- **Sixteen walls of 56 pieces struck together** (`what_a_row_of_walls_struck_together_costs`): the steps they break in take 1.1 to 1.9 milliseconds each. Broken all in one
  they took 7 in the step their pieces became solid and 8.5 when these met one another. The slowest step of all, with what tumbles, is 7, as other work goes on beside it.
- **512 pieces in water** (`what_a_step_costs_while_as_many_pieces_as_may_float`), 43 crates that break as they fall on a pond, the least of three runs of each step: 3.9 milliseconds in the
  worst second and 2.9 as all of them float, where the same over dry ground are 2.9 and 0.24. The slowest step is 6.2. What floats jostles and is awake still.
- **512 pieces in the mesh** (`what_a_step_costs_while_somebody_walks_among_as_many_pieces_as_may_lie`), as one walks among them: 3.4 milliseconds in the worst second and 0.38 as they lie, where the same are
  3.6 and 0.23 with nobody to go around them. The worst second is the same with and without one, and runs beside other work differ by more. The tiles themselves are laid on threads. A scene where nobody finds a way pays nothing.
- **A frame at 1920 by 1080**: `scenes/breaking.toml` broken into some 130 pieces takes 0.07 milliseconds more to build its structure for and 0.6 more
  to trace than whole.

`scenes/breaking.toml` is the sample: a crate is dropped, a ball is thrown at a wall a second in, a crate under another is struck by the script
at two, and `G` throws more. `laurus plain crate <file.glb>` and `laurus plain wall <file.glb>` make its models.

`scenes/rubble.toml` is the sample of pieces that break on: a ball falls on the uppermost of three floors, whose pieces break the next and theirs the last, breaking again where they
strike hard, and `scenes/scripts/rubble.rhai` raises dust and a knock where it is told that one struck. In `scenes/smash.toml` the crate, the disc and the wheel break again.

`scenes/wreck.toml` is the sample of what pieces go on doing: a weight falls through a bridge of timber, whose pieces float in the pool under it, and a slab of brick comes down in the way of somebody
who walks up and down there and goes around what is left of it.
