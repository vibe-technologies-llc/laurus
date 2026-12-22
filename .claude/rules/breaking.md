---
paths:
  - "crates/laurus-asset/src/breaking.rs"
  - "crates/laurus-asset/src/breaking/**"
  - "crates/laurus-asset/src/plain/raised.rs"
  - "crates/laurus-asset/tests/breaking.rs"
  - "crates/laurus-physics/src/breaking.rs"
  - "crates/laurus-physics/tests/breaking.rs"
  - "crates/laurus-runtime/src/breaking.rs"
  - "crates/laurus-runtime/src/breaking/**"
  - "crates/laurus-runtime/src/models/broken.rs"
  - "crates/laurus-runtime/src/net/tests/breaking.rs"
  - "crates/laurus-runtime/tests/breaking.rs"
  - "scenes/breaking.toml"
  - "scenes/scripts/breaks.rhai"
---

# Things that break

A model is cut into pieces ahead, by the cook, and only taken apart while playing. `laurus-asset` cuts, `laurus-physics` holds
the parts and says how hard a thing was hit, `laurus-runtime` decides what comes loose and how it is thrown.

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
  above its foot they hold to where they stand (`holds_below`) and after how long they go (`goes_after`). It sits beside a `model` and a
  `solid`.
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

## What it costs

Measured in release on a Ryzen 7 7700 and an RX 9070 XT beside other work.

- **Cutting**: 4 milliseconds for a wall into 56, 6 for a crate of 216 triangles into 28, 20 for a ball of 2208 into 32 and 45 to 60 into 128; found on the
  shelf again, a tenth of that. A ball of 2208 triangles is held as 19 000 with its 32 pieces.
- **A step**: 5000 things that may break and do not are a third of a millisecond. A crate that breaks into 28 is about one, once. A loose piece
  is some 10 microseconds while it tumbles among others and 2 to 4 once it lies: 476 of them 4.5 to 7.5 milliseconds a step at the worst second and 1 to 3
  after, which is why `MOST_LOOSE_PIECES` is 512 and a scene that breaks much gives a shorter `goes_after`.
- **Sixteen walls of 56 pieces struck together** (`what_a_row_of_walls_struck_together_costs`): the steps they break in take 1.1 to 1.9 milliseconds each. Broken all in one
  they took 7 in the step their pieces became solid and 8.5 when these met one another. What tumbles afterwards is 4 at the worst.
- **A frame at 1920 by 1080**: `scenes/breaking.toml` broken into some 130 pieces takes 0.07 milliseconds more to build its structure for and 0.6 more
  to trace than whole.

`scenes/breaking.toml` is the sample: a crate is dropped, a ball is thrown at a wall a second in, a crate under another is struck by the script
at two, and `G` throws more. `laurus plain crate <file.glb>` and `laurus plain wall <file.glb>` make its models.
