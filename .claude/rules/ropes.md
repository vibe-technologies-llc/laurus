---
paths:
  - "crates/laurus-physics/src/cloth.rs"
  - "crates/laurus-physics/src/cloth/**"
  - "crates/laurus-physics/tests/strings.rs"
  - "crates/laurus-physics/tests/crossed.rs"
  - "crates/laurus-runtime/src/cables.rs"
  - "crates/laurus-runtime/src/cables/**"
  - "crates/laurus-runtime/tests/cables.rs"
  - "crates/laurus-physics/src/walking/roped.rs"
  - "crates/laurus-physics/tests/roped.rs"
  - "crates/laurus-runtime/src/net/tests/climbing.rs"
  - "crates/laurus-editor/src/curves.rs"
  - "scenes/cables.toml"
  - "scenes/cables/**"
---

# Ropes and cables

One part, `cable`: a rope, cable or wire that hangs by its length, drawn round. `laurus-physics` hangs it (`Catenary`) or
solves it (`Hung::strung`); `crates/laurus-runtime/src/cables/` places, schedules and draws it.

## What it goes between

- **Beside a `rope` joint it goes from the joint to each body, as long as the joint says.** The joint stays the physics and the
  cable pulls on nothing, so there is one length. Once `is_broken` it hangs loose, unless it is parted.
- Otherwise from its own place or its `point`s by `rank`, `to` an entity. `length` is of the whole, a fiftieth over the way if
  unsaid. One end hangs down; a missing `to` draws nothing; too short is straight.
- In a flat scene it lies in the plane at its own depth; seen from above nothing falls.

## Parted

`parted` is where the one cut is, in metres along the whole from its beginning, said as `length` is; a value past either end
lets go there, and cleared it is whole. Being a field, saves, the network, undo, easing and scripts follow from it.

- From the beginning to the cut hangs by the first end, from the cut on by the last (`of_the_link`, `parted_at`), each as long
  as was left. Through `point`s, those before the cut hold the first half and those after the second.
- **A half no end holds** (it hung by one end, or its `to` is gone) falls where the cable `meets_solids` and is otherwise not
  there. A cable whose `to` is gone is drawn only once parted.
- **Beside a `rope` joint it breaks the joint** (`parted_ropes_let_go`, told as `broke` once) and the halves hang from the joint
  and the body. A joint broken by its load leaves the cable whole on the joint. Mending the joint leaves the cable parted;
  whoever mends clears both. A save of a mended joint with a parted cable breaks it again as it is read.
- **A solved one goes on as it was** (`goes_on_from`): it is split in the step its `parted` changes, after the steps due, so it
  is alike at any frame rate. Its halves keep the corners of the whole and have one at the cut; a corner within a quarter of
  a strand of it goes. A cut moved afterwards hangs anew.
- Its pictures go on along the second half from where they were, to a sixteenth of one (`begins_along`).
- **`part_rope(rope, at)`**, with a reach or without, cuts at the point of it nearest a place as it hangs (solved, else the
  catenary without its lean), once. No ray meets a cable, so a blade or a shot asks by the reach; the engine has no rule of
  blades.
- A length not said is taken from the way, so say it where an end moves.

## One that only hangs

Unless it `meets_solids`.

- A catenary by length, redone only as an end moves: no step, save or network message.
- **The wind leans it whole about its end line** (`leans`), by waves (`SQUALLS`) followed as a pendulum of its sag would, so long
  lines never tremble. Unseen leans (`PIXELS_IT_LEANS_UNSEEN`) are skipped. Flat scenes bend it anew.
- **It leans by what of the wind reaches it** (`ShelteredAlong`, `shelter/wires.rs`): looked at at a span's middle, and at
  its quarters too over `METRES_A_SPAN_IS_LONGER_THAN_TO_BE_LOOKED_AT_IN_THREE`, in turns of
  `MOST_WIRES_ASKED_IN_A_STEP`; the span leans whole by the mean. Where nothing shelters it is the whole wind to the bit.
- It goes through solids, and ends one above another are not turned.

## One that is solved

`meets_solids`: the cloth solver with its rules of steps, rest and eyes (`cloth.md`; `cables_feel_a_step`, `cables_hang`,
`METRES_ONE_IS_SEEN_TO_MOVE_FROM`), bit-alike at any frame rate.

- A `Weave` of strands (`Weave::strand`; `METRES_BETWEEN_ITS_CORNERS`, `FEWEST_STRANDS`, `MOST_STRANDS`).
- **Threads are solved all at once** (`pulled_all_at_once`); one by one, long ropes stretched and sagged.
- With less than `SLACK_THAT_IS_PULLED_OUT` to spare and nothing against it, it is pulled straight (`metres_as_it_is_pulled`),
  else it ripples.
- **Between steps a corner is carried by both ends by its share** (`goes_with`); the nearer end alone kinked it.
- It lies over solids and ground, pushes nothing, and passes the solids of what holds it.
- **It is laid clear of what it would begin within** (`is_laid_clear_of`), and again when a still thing turns solid in it
  (`is_run_through_by_what_came`).
- Wind as a flag, strand by strand, with `Sheltered` (`physics.md`, *Shelter from the wind*).
- A save keeps `SlungAs`, with how long it has lain still (`Still`), and is taken up before the next step
  (`kept_ones_are_hung_first`), so it goes on to the bit; the network tells nothing but who holds one (`net.md`).
- **Not done**: mesh thin bars and terrain are met by corners alone; the joint ignores what the
  rope lies over. Past `MOST_SPANS_WORKED_OUT` the rest hang, and it is said.

## Ropes that meet one another

`meets_itself` and `meets_cables`, off by default and heeded only with `meets_solids`. **Only one that says so gives way**: one that
says `meets_cables` lies over one that does not, which feels nothing of it. The two halves of a parted rope and the two pieces of a
climbed one are one rope (`RopePiece`), so they ask for `meets_itself`.

- **Strand against strand by their nearest places** (`cloth/crossed.rs`), found by sorted cells (`near_one_another`), a strand
  meeting the nearest `MOST_CROSSED_BY_A_STRAND`. Each turn it is followed along its way (`first_met`), so what is thrown at 10 m/s
  does not pass; where many push at once a turn parts them again, to `MOST_TIMES_THEY_ARE_PARTED_IN_A_TURN`.
- **What was laid through another is let out by `METRES_THEY_PART_IN_A_STEP`** and never flung. Tangles are not undone.
- Strands nearer along the rope than a half turn of its thickness never meet (`is_beside`).
- **Ones that lie along each other roll off** (`rolls`): with whole friction and no lean a heap stood as a pillar. For the same reason
  one that `meets_itself` is drawn aside by its lay, a 250th of its weight (`is_bent_by_its_lay`): a straight one falling
  straight would stand on its end.
- **With a cloth**: where the cable `meets_cables` and the cloth `meets_cloths`, corners of the rope against triangles, both ways by
  weight, and its strands against the threads. Two names, since each part says what it gives way to in its own words.
- **All that meet take each step together** (`what_crosses_goes_on`, before `cloths_hang` and `cables_hang`), in the order of their
  ids, so it is bit-alike at any frame rate, on a tape, over a save and on any number of threads. If one of them is climbed, cut,
  asked about or saved, all of them take what is due (`all_that_cross_take_what_is_due`). They wake and rest together.
- A new one is laid clear of those that hang already and draped with them lying still (`drape_what_is_new`).
- One left alone for want of an eye meets nothing until an eye is near.
- Past `MOST_SPANS_THAT_MEET_OTHERS` the rest go through the others, and it is said once.
- **A knot is not promised.** A simple one tied to begin with stays tied as it hangs and drawn to 0.84 of the rope's length; with
  corners 15 cm apart it is lost at 0.88. Strands as short as the engine makes them cannot draw one tight.
- **Not done**: the taut part above a climber's hands moves others and gives way to nothing.

## One that is climbed

`is_climbed`, for one that hangs by its beginning alone (`to` nothing, parted, or its joint broken), solved or not. How a walker
takes, climbs, swings and leaves it is in `physics.md`, *Ropes*; here is what the rope does.

- **`Dangles` is all the walk knows of ropes** (`ropes_to_climb_are_known`, right before `walkers_walk`): where each hangs from,
  how long, the body that bears it and, only with a walker near, the way it hangs. One nobody is near is passed over before its spans are worked out
  (`hangs_from_its_own_place`), and with no such cable it is one query a step.
- **While held it is two pieces with a corner at the hands** (`is_taken_hold_of`, `Grasp`): taut from the end to them, or a catenary
  with slack; below, a strand of its own hung from the hands. The state stays in the one whole strand, laid anew each step, so
  a save, a cut and letting go need nothing of their own, and the speeds go on. `parted` is not written and nothing is told.
- The drawn corner nearest the hands is moved onto them (`with_a_corner_at_the_hands`), in what is shown alone. The rope comes to
  the hands at a bounded speed, so one just taken does not hop.
- **It is worked out in the step, not on the frame**, unlike other solved ones, since the walk reads it; and never left alone for
  want of an eye.
- **One that only hangs is solved from being taken until it rests again**, through solids as ever, then is a catenary once more.
- A kept shape is taken up before anyone looks for a rope (`begins_to_hang_as_said`), so a swing saved midway goes on to the bit.
- **Walkers led by navigation climb it too**, by a link made from how it hangs at rest (`hangs_to_be_climbed`; `navigation.md`).
- **Not done**: held at both ends, seen from above, or past its first `point`, it is not climbed.

## Drawing

- **One straight round bent by rings as joints** (`Round`, `Rings`), like cloth, so no shader of its own and alike cables share
  one mesh. Frames do not twist; long ones are cut at `LONGEST_PIECE`.
- **Thinner than half a pixel it is drawn half** (`PIXELS_IT_IS_DRAWN_WIDE_AT_LEAST`, the least with no gaps), which darkens far
  wires, so it narrows below a sixteenth and is gone at a sixty-fourth. Width goes by the nearest eye.
- In an editor's still or unplayed capture a solved one hangs as a catenary through things (`capture --after` plays first).
  Nothing moves while nothing plays.

## In the editor

*Rope or cable* in the add menu, `parted` under *Cut*; points are edited as any curve's (`along.md`, *In the editor*), sagging as it hangs
(`way_of`).

## What it costs

Ten solved 6 m ropes (0.33 ms a frame) cost about what a hundred and more 41 m hanging lines do (0.25); one at rest nearly
nothing.

Of ropes that meet (`what_ropes_that_meet_cost_a_step`, a `quick` build on a busy machine, the least of three, in wind so that none
rests): ten that hang apart cost no more for `meets_itself`; ten of 6 m let fall in one heap 0.6 ms a step saying nothing and 5
saying both; a coil of 20 m 1 ms. What says nothing costs nothing. In the innermost steps of `cloth/crossed.rs` arrays are written
out, since `map` over them is not inlined in a `quick` build and took five times as long.

Fifty ropes that may be climbed, far from two hundred walkers, are lost in the noise of a step of 2.1 ms
(`what_ropes_to_climb_cost_who_is_near_none_of_them`); worked out before asking who is near, they took 0.4 ms.

Samples `scenes/cables.toml`, whose slack line a script cuts on a key, and `scenes/climbs.toml`, whose swinger climbs one and goes
over a gap by it.
