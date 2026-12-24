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

One part, `cable`: a rope, cable or wire that hangs by its length, drawn round. `laurus-physics` hangs it (`Catenary`) or
solves it (`Hung::strung`); `crates/laurus-runtime/src/cables/` places, schedules and draws it.

## What it goes between

- **Beside a `rope` joint it goes from the joint to each body, as long as the joint says.** The joint stays the physics and the
  cable pulls on nothing, so there is one length. Once `is_broken` it hangs loose.
- Otherwise from its own place or its `point`s by `rank`, `to` an entity. `length` is of the whole, a fiftieth over the way if
  unsaid. One end hangs down; a missing `to` draws nothing; too short is straight.
- In a flat scene it lies in the plane at its own depth; seen from above nothing falls.

## One that only hangs

Unless it `meets_solids`.

- A catenary by length, redone only as an end moves: no step, save or network message.
- **The wind leans it whole about its end line** (`leans`), by waves (`SQUALLS`) followed as a pendulum of its sag would, so long
  lines never tremble. Unseen leans (`PIXELS_IT_LEANS_UNSEEN`) are skipped. Flat scenes bend it anew.
- It takes the whole wind (no shelter), goes through solids, and ends one above another are not turned.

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
- A save keeps `SlungAs`; the network tells nothing.
- **Not done**: mesh thin bars and terrain are met by corners alone; no self, cable or cloth contact; the joint ignores what the
  rope lies over. Past `MOST_SPANS_WORKED_OUT` the rest hang, and it is said.

## Drawing

- **One straight round bent by rings as joints** (`Round`, `Rings`), like cloth, so no shader of its own and alike cables share
  one mesh. Frames do not twist; long ones are cut at `LONGEST_PIECE`.
- **Thinner than half a pixel it is drawn half** (`PIXELS_IT_IS_DRAWN_WIDE_AT_LEAST`, the least with no gaps), which darkens far
  wires, so it narrows below a sixteenth and is gone at a sixty-fourth. Width goes by the nearest eye.
- In an editor's still or unplayed capture a solved one hangs as a catenary through things (`capture --after` plays first).
  Nothing moves while nothing plays.

## In the editor

*Rope or cable* in the add menu; points are edited as any curve's (`along.md`, *In the editor*), sagging as it hangs
(`way_of`).

## What it costs

Ten solved 6 m ropes (0.33 ms a frame) cost about what a hundred and more 41 m hanging lines do (0.25); one at rest nearly
nothing.

Sample `scenes/cables.toml`.
