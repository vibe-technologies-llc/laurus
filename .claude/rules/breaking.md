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

A model is cut into pieces ahead by the cook and only taken apart while playing: `laurus-asset` cuts, `laurus-physics` holds
the parts and says how hard a hit was, `laurus-runtime` decides what comes loose and how it is thrown. A flat `shape` or
`sprite` is cut by the same cells (*Flat shapes and sprites*).

## Cutting

- **`chipped` cuts a closed model into Voronoi cells** (`Cutting`: 2 to `MOST_CHIPS` and a `seed`) by clipping and capping;
  caps are found by winding, so hollows stay hollow, overlaps are one solid and open sheets are not closed. Same numbers, same
  pieces to the bit; together they fill the whole.
- **What cannot be cut is said, not mended** (`Uncut`: posed, no closed part, nothing or kilometres), and never breaks.
- **A piece is a `Chip`** (middle, reach, size, placings, touches by face area), with cluster hierarchies (`render.md`). Break
  faces wear a last material in the part's `inside`, glass where light passes.
- **`Library::chips_of` keeps pieces on the model shelf**, named by packed model, variant and cutting. `laurus cook` cuts
  what scenes break and exports carry them; a script-only `breaks` is cut on the loading thread, and a blow waits for its cut.
- A hollow cell may hold parts that do not touch and fall as one. A fine cap may show a crack from very near.

### Pieces of pieces

- **`further` cuts each piece again**, up to `MOST_TIMES_A_PIECE_BREAKS` into `further_into` (`Further`), from exact
  polygons, never repacked corners.
- **Hierarchical cuts, not fine cells merged**: merged pieces are not convex (hulls press apart), show inner faces through
  glass and cost several placings. The cost is triangles held, so it is opt-in per `breaks`.
- **First pieces are the same to the bit with or without further.** Numbering is level by level; a `Chip` says only
  `breaks_into` (`InLevels` derives the rest).
- **At most `MOST_CHIPS_IN_ALL`** pieces; a level with no room is not cut and said once.
- A cut with levels has its own shelf name. Pieces of pieces touch nothing, since only loose ones break again.

## Drawing and touching

- **Whole and pieces are one held model** (`beside_its_chips`, `Guise::Broken`), so breaking uploads nothing; a `shard` wears
  its number's placings.
- **Each piece is solid as its own hull** (`keep_chips`, `of_a_shard`), whatever the whole's shape.

## Breaking

- **`breaks`**: `struck_over` newton-seconds, `carries_up_to` kilograms, `pieces`, `reaches`, `holds_below`, `goes_after`; beside a `solid`, `model`,
  `shape` or `sprite`, the first in that order breaks.
- **A blow is what a contact brings beyond the step before** (`jolted`), so resting never breaks, or what `strike` says; the
  hardest in a step counts.
- **A load breaks too**: `carries_up_to` kilograms (0, never) past which, for longer than the averaging (`Weighing`, *What is
  weighed* in `physics.md`), it gives way as a blow of one step's push at the middle of what presses (`given_way_under`), with no
  energy, so pieces fall and are not thrown. Standing pieces give way by it too, loose ones never. How long it has been over is
  not saved: the kept load makes it again within a quarter second, and one that would have broken had broken before the save.
- **What comes loose is what the blow reaches and all then held by nothing** (`comes_loose`); a loose body breaks wholly.
- **The whole stays as an entity** marked `is_broken` without model, solid or body; pieces are its `shard` children, standing
  ones with solid and no body. Children hang from the nearest piece; what stood on it falls.
- **Pieces carry the whole's motion and share the blow by nearness** (`thrown`), never more energy than the whole and striker
  brought less breaking (`kept_within`, `SHARE_OF_ENERGY_BREAKING_LEAVES`); script and led blows only cap speed.
- **Pieces of a loose thing weigh what it weighed** (`weighs`, `kilograms` or solid) shared by volume, or a full-box solid on a
  hollow model would fling them. A standing whole weighs by `density`.
- **What strikes goes through** (`goes_through`): the striker is given back, the same step, all but `struck_over` and what
  brings `kilograms_near` and it to one speed (`strikers_of`, loose only), never leaving faster than it came.
- **Pieces of what was struck slip past each other** for `SECONDS_PIECES_SLIP_PAST_ONE_ANOTHER` (`slips_until`,
  `KeptApart`) or they wedge; **a piece never strikes the rest of its own whole**, or one hole would take the wall.
- **A gone solid goes in the same step** (`lets_go_of_solids`, before bodies move) or it would stop all pieces.
- **Pieces go**: after `goes_after` they shrink, and at most `MOST_LOOSE_PIECES` lie loose, oldest first; standing stay.
- **At most `MOST_PIECES_BROKEN_IN_A_STEP` a step**, counted by pieces, never by clock, so tapes agree; first struck first,
  then those with something waiting to pass, then id. The rest are `AboutToBreak`, solid with the blow kept; after
  `STEPS_A_STRIKER_IS_WAITED_FOR` strikers are forgotten.
- **`broke` is told** to the thing and all above (`told`).
- **All is done by the fixed step** (`things_break`, `pieces_go`), alike at any rate and tape. A save keeps pieces as entities
  and waiting blows in `about_to_break`. Over the network the host breaks and tells pieces by derived ids
  (`name_of_a_piece`); joiners cut from their own files and break nothing. A whole with no id (script-made) is host only.

### Breaking again

- **A loose piece breaks by `further_over`**, the same at any size, so the chain stops by itself and at the last level; without
  `further` it never does. A standing piece is struck by `struck_over` and comes loose first.
- **It breaks wholly into pieces going on as it went**, new children of the same whole, `goes_after` begun anew. The chain
  obeys the step and loose bounds.
- **A piece breaking as it breaks something spends one blow once** (`GivenBack`): the struck breaks first, the striker keeps
  the rest; a chain of floors gains no energy (slip-pressing gives up to 0.3% of the fall).
- A `shard` keeps `further` and `further_into`, so save and network bring the same pieces; old saves break no further. After a
  load bodies touch anew, so what still tumbled ends nearly, not to the bit; what slept lies on to the bit.

### A heap comes to rest

Rapier sleeps only whole islands, so one stirring piece keeps all awake. Three things fix 3D, beside *Heavy on light* in
`physics.md`, and each is needed; heaps of about 500 sleep in 3 to 10 s, held to 15 (`STEPS_TILL_A_HEAP_SLEEPS`).

- **A piece is held by every corner of its side** (`WholeFacets`, *Solid models* in `physics.md`); by four it topples for good.
- **A piece is felt by fewer corners than drawn** (`Form::of_a_piece`, `hull_felt_around`): leaving none out further than a
  fiftieth of the longest side, a tenth of the narrowest or 2 cm, or it rocks between near-coplanar sides. Weight is by volume.
- **A piece that only rocks may sleep** (`rocking.rs`, `lets_pieces_that_only_rock_sleep`): farthest point within 5 cm for a
  second; no laxer than rapier's own. Loose pieces only, never in water, or slow doors and boats would stop.
- **Asleep, it wakes as any body** (support taken, hit, walked into, water, storm; too steep never sleeps).
- **Counted in steps**, so alike at any rate; how long a piece has stayed is not saved, that it slept is (*What slept when
  saved* in `physics.md`), so a heap saved asleep is asleep once loaded, no piece moved.
- **A heap falls the same however many entities were made before it** (`by_number`,
  `a_heap_falls_the_same_to_the_bit_however_many_things_were_made_before_it`). A millimetre more of height is another heap, so
  tests that hold of any heap drop several (`begun_lifted_by`).
- **Pieces a hundred times heavier than their neighbours sleep too**; a thousand times is not held, and in one in fifty of
  extreme heaps a chip wedged between heavy ones never sleeps.
- **Tried and mending nothing for equal weights in 3D**: higher sleep speed, more solver turns, stiffer or softer contacts,
  more damping, holding from rolling.

### What pieces strike is told

- **`tells_over` newton-seconds asks**; 0, the default, works out nothing. A loose piece's strike is `strikes` to its whole and
  above, `struck` to what it hit and above. The engine makes no sound or dust (`scenes/scripts/rubble.rhai` does).
- **It names wholes, never pieces** (`thing`, `other`, `at`, `hard`, `kilograms`), which may be gone by the frame and differ
  between machines.
- **`hard` is `jolted`**, so one landing once; several in a step are one, the hardest.
- **It costs only where something listens**, at most `MOST_STRIKES_TOLD_IN_A_STEP`, hardest first. Joiners tell nothing.

### What pieces go on doing

A loose piece is a body like any other.

- **It displaces its own matter's worth of water** (`fills_what_it_weighs`), not its hull's: density is the solid's, or said
  `kilograms` over true volume, so a heavy crate of boards floats in pieces.
- It splashes, rings and drifts (*Rings and wakes* in `water.md`), shoves walkers (`pieces_lean_on_walkers`), moves cloth
  without being held, and is laid into the nav mesh once it lies (*Tiles* in `navigation.md`).
- **What hung from it** (lamps, flames, effects, sounds) falls, goes out or stays by `what_hangs` (`Hangs`, `lets_go`) as it
  comes loose; out is `lumens` 0 and `plays` off. Roped or hinged bodies are let go (`lets_go_of_bodies`).
- **A vessel's water drains** (`vessels_drain`): a `basin` out by its holes (*Rooms that hold an amount* in `water.md`), other
  `water` or liquid `fluid` sinks a metre a second and is removed empty, even with a standing rim; hull, mesh or tile fluids
  and bare sheets vanish at once. Nothing is flooded.
- Who joined is told all of it.

## In a flat scene

A `[flat]` scene is felt in one plane, where pieces behind one another would press apart, so nothing there is cut in depth.

- **What breaks is cut front to back** (`Through`, `Plane::looks_through`): sites across it, cells prisms. Pieces with own
  depths would fall through each other.
- **The way depends only on how the whole is turned out of the picture**, in steps of 1/1024 with opposite ways alike;
  `LookedThrough` is redone only on `Standing` changes (`wholes_are_looked_through`); a turned whole is cut anew.
- **It is part of the cut's name only where present**; the cook reads it off the scene as written
  (`looked_through_as_written`). A `shard` keeps `through`, older ones are depth cuts.
- **A piece is solid as seen** (`Form::as_seen_through`): silhouette drawn out as deep as long, weighing its own volume, sides
  laid along the way to the bit (`Plane::leaning_out_of_it`) or a lean keeps the heap awake.
- **A blow reaches the pieces where seen**, at the whole's depth, dropping the part into the picture.
- **Seen from above there is no foot**: `holds_below` above nothing keeps what no blow reaches.
- They rest as in 3D; balanced pieces rock down (*In a flat scene* in `physics.md`), and the whole is felt as seen so pieces
  start where it was. Sample `scenes/smash.toml`.

## Flat shapes and sprites

- **What is flat is cut as a slab** (`Cutout`, `Solid::drawn_out`) with sites across Z whatever the scene, giving `FlatChip`s;
  `as_deep_as` makes a `Chip` of the solid's depth.
- **A picture is outlined by its opaque samples** (192 along the longer side, `Cover`, `CUT_BELOW`): a whole rectangle, else
  coarse squares trimmed by the picture's alpha. Traced contours were refused: thousands of corners nobody sees.
- **Pieces weigh, touch and are solid by samples**, not squares: nothing seen between, no support; solid half a sample less than
  drawn.
- A sprite is cut at its drawn size, every sheet frame; it keeps the frame it broke in.
- **A shape is cut where asked, a sprite on its picture's thread** (`FlatCuttings`); blows wait, and a scene that opens to
  play waits (`follow_until_what_breaks_is_cut`). Nothing is shelved or exported; the same numbers cut the same.
- What cannot be cut never breaks and is said once.
- A piece wears a copy of the shape or sprite with its `shard` choosing the part; one parcel; `inside` colours nothing.
- **Each piece's form is laid on it** (`LaidForm`, `flat_pieces_are_formed`), a silhouette when flat, a hull of the solid's
  depth in 3D; one not yet laid waits.
- Further cuts, rate, tape, save and network work as for models. A tilemap does not break.

## What it costs

- Cutting: a wall into 56 takes 4 ms, a ball of 2208 triangles into 128 about 50; each further level is about four times the
  previous, so one is enough for most (`what_cutting_further_costs`). A flat rounded rectangle into 128 is 16 ms, a picture 18
  per frame (`what_cutting_what_is_flat_costs`).
- A loose piece is 7 to 10 µs a step tumbling, half of one asleep: 512 are about 3 ms, hence `MOST_LOOSE_PIECES`; break much,
  shorten `goes_after`. 5000 unbroken breakables are a third of a ms. In water, or with walkers, the worst second is about 4 ms.
  Sixteen walls at once take 1 to 2 ms a step spread (8.5 ms if all in one).
- A wall broken into 130 pieces costs 0.07 ms more structure build and 0.6 ms more tracing at 1080p.

Samples: `scenes/breaking.toml` (`G` throws more; `laurus plain crate` and `wall` make models), `scenes/rubble.toml` (chains),
`scenes/smash.toml` (flat), `scenes/wreck.toml` (water and walkers).
