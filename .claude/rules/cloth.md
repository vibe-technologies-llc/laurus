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

`laurus-physics` holds the cloth (`Weave`, `Hung`), blind to figures and frames; `laurus-runtime` says what holds it, what is
near and when it goes on (`cloths.rs`). Ropes use the same solver (`ropes.md`).

## The parts

- **`cloth` beside a `model` makes the whole model one cloth.** Coincident corners are one, so picture seams are none. Posed by
  joints or over `MOST_CORNERS_OF_A_CLOTH` hangs stiffly and is told.
- **`pin` below holds the corners in a box** of the cloth's own model, standing with the pin (remove it and the cloth falls) or
  going with a `joint` of the figure above, from rest. A cape is made to fit its figure at rest. The same part
  holds what is soft (`soft.md`).
- Looks are the material's (`materials.md`); the part says only how it hangs.
- **No verbs, no push back, no hooks**, since nothing of the game may depend on what varies with frame rate.

## The solver

- **Our own XPBD**, `TURNS_A_STEP` turns a step, in singles about a moving origin. Rapier's soft bodies were passed over: poses
  known only in the frame, wind by triangle, cost by corner.
- Threads hardly give and are solved out from what is held and back, which halves stretch; cross ones fold by `stiff`; a tether
  to the nearest held corner stops long cloth stretching.
- **Wind is felt per triangle against its own motion** and can never give more than the air has (`FASTEST_AIR_FELT`). `Gusts` run
  with how far it blew. `drag` 0 keeps it off; shelter takes its share (`Sheltered`, `physics.md`, *Shelter from the wind*).
- **Limbs are capsules** (`Capsule`, `limbs_of`); solids are a copy of what is near (`Physics::nearby`, `Nearby`), without the
  wearer's own.
- A solid moving over half its thickness a step is met along its way (`sweeps_up`, `swept_across`), or it passes and pushes the
  cloth behind. Spin is left out.
- A solid thinner than the thread spacing is also met by whole triangles (`thin_solids`), only if convex: a thin bar in a `mesh`
  and limbs meet corners alone.
- `meets_itself` (off by default for cost): corner against triangle, sides as at the step's start, so tangles get no worse;
  neighbours at rest distance are skipped (`SHARE_OF_ITS_REST_AT_WHICH_IT_IS_FOLDED`). No thread against thread.
- `meets_cloths`: only those saying so give way, solved together (`go_on_together`), and with cables that say `meets_cables`
  (`ropes.md`, *Ropes that meet one another*). Meeting last step's shape shook for long.
- It rests after `STEPS_STILL_BEFORE_IT_RESTS` with nothing changed near (flutter within `METRES_ONE_AT_REST_FLUTTERS` is slow);
  those solved together rest together.

## Steps and frames

- The step notes holders, figure, surroundings and wind (`cloths_feel_a_step`); the frame takes them up after figures are posed
  (`cloths_hang`), all cloths a step at a time. Flags are bit-alike at any rate; a cape is the same on a tape, close at other
  rates.
- **What is shown is between the last two steps, carried by holders as shown, then pushed out of limbs**, so a pin never slides.
- A new pinned one is draped for `STEPS_IT_IS_DRAPED_FOR` first, in `BREATH_OF_AIR_IT_IS_DRAPED_IN` if windless, or a flat
  flag stands out as a board.
- **Where shelter is asked hangs on steps alone**: the middle of its reach from pins at rest joints; without a pin, where it was
  `STEPS_ALL_THAT_HANGS_HAS_TAKEN_BY_NOW` ago.
- Past `METRES_ONE_IS_SEEN_TO_MOVE_FROM` or behind every eye it is carried stiffly; a companion's person counts as an eye
  that looks every way (`platform.md`, *Players*).
- A save keeps `Lies` (`cloths`), with how long it has been still, and its wind share; the network tells nothing.
- An editor's still shows it as modelled, a chosen pin as its box (`bulk_of`).

## Drawing

- **A mesh with each corner a joint** (`woven`), so no shader of its own; no cluster hierarchy. `Guise` is part of a `Shade`, so
  one file can be both.

## What it costs

About 1 us a corner a step (651-corner flag, 0.6 ms); `meets_itself` as much again and a half; `meets_cloths` nothing until near.

`laurus plain flag` and `plain cape` make the models of `scenes/cloths.toml` and `scenes/cape.toml`; the cape fits
`Plain::Figure`.
