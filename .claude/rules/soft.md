---
paths:
  - "crates/laurus-physics/src/soft.rs"
  - "crates/laurus-physics/src/soft/**"
  - "crates/laurus-physics/tests/soft.rs"
  - "crates/laurus-runtime/src/softs.rs"
  - "crates/laurus-runtime/src/softs/**"
  - "crates/laurus-runtime/src/models/filled.rs"
  - "scenes/soft.toml"
---

# Soft bodies

Jelly, cushions, tyres: a model that gives where it is pressed and springs back. `laurus-physics` holds and solves them (`Soft`,
`Innards`, `Softened`, `soft_ones_give`); `laurus-runtime` fills models, shows them and keeps them.

## The parts

- **`soft` beside a `model`** makes the whole model one lump, in 3D only. `body`, `solid` or `cloth` beside it is a clash
  (`stays_stiff_beside`): it stays stiff and is told once.
- **`pin` below holds the nodes in its box**, standing with the pin, which pushes and is pushed by the body it hangs under, so a
  tyre hangs under its hub. A pin's `joint` is for cloth alone and is told.
- Posed by joints, flat, or over `MOST_CORNERS_OF_A_SOFT_ONE` stays stiff and is told.
- Verbs are those of bodies: `ray` finds it, `push` pushes it as a whole or at a place, and what it strikes is heard as for bodies.

## What it is made of

- **A grid of cells about the model, five tetrahedra a cell**, `fine` cells along the longest side (`FINEST_LATTICE` at most),
  only where the model is, so a ring keeps its hole if a cell fits in it. Unclosed surfaces do; bits that touch no other are joined.
- **`MOST_NODES_OF_A_SOFT_ONE` each and `MOST_NODES_OF_ALL_SOFT_ONES` in all**: past the first it is made coarser, past the
  second it stays stiff, both said once.
- Made off the frame with the model and shared by all of one file, size and `fine` (`Guise::Soft`).

## The solver

- **Our own XPBD in the fixed step**, eight turns a step in singles about a moving origin, so it is bit-alike at any frame rate.
  Rapier's soft bodies were passed over: what its solver starts from is not told, so one saved while squeezed would not go on the
  same, and contacts, rest and forms kept would be a second copy of the cloth's.
- Edges and volumes of tetrahedra are held, and the whole is drawn towards its shape as turned now. Without that last one, very
  soft ones fold for good.
- **Drawing back is capped in speed** (`METRES_A_SECOND_IT_IS_DRAWN_BACK`): what is stronger than its contacts leaks through a
  press. While inside out or fast, inner nodes meet solids too.
- `settles` slows wobbling and never the fall or the turning of the whole; a held one swings against its holders and loses a little.
- **Every turn sweeps in one order.** Going back and forth, a loaded one never settled: the two orders end apart and light
  nodes hop between.
- **What presses it keeps it from rolling a little** (`rolls_less`), or a jelly rocks for half a minute.
- **All momentum of a push is kept**: what one place cannot take is given to the whole.

## What it meets

- Surface nodes meet solids, and whole triangles meet what is thinner than the nodes are apart. The search widens by how fast
  solids near move, or a thrown crate passes between two steps.
- **Both ways**: bodies are lent to its turns and given back what they were pushed. How much of a body's weight it bears is worked
  out in each turn; borne nodes' own motion is not counted, or a light cushion throws a heavy crate.
- **What it is pinned to is solved with the pinned nodes as one stiff thing**; node by node blew a hub apart.
- Soft meets soft, node against surface, where both say `meets_soft`. It does not meet itself.
- People and walkers stand on its hull and press it with little more than their weight. Wheels stand on it and press nothing.
- Wind and water do nothing to it, and it is never torn, cut or left dented.

## Rest, saves and the network

- Still for `STEPS_STILL_BEFORE_IT_RESTS` it rests, costs nothing and is not looked at until something near moves. It is still
  by how its mass moves, since one light node may flutter for good. Far away it goes to rest as loose bodies do (`at_rest.rs`)
  and lies as it lay (`LiesSoft`).
- A save keeps nodes, speeds and turn (`softs`), to the bit, and its size as well, since that read off a turned
  place rounds otherwise. Kept with another number of nodes than it has now, it begins as made.
- **The host tells the place of its middle as of a loose body; who joined works out its shape about that place**, so shapes may
  differ a little and only the host's pushes bodies. A push by the script of one who joined is not sent.

## Drawing

Each corner is held by the four nodes of its tetrahedron as joints (`filled`), its shares summing to one, and each node carries a turn
from its neighbours, so no shader of its own. Shown between the last two steps.

## What it costs

About 4 us a node a step: 0.55 ms for 125 nodes (`fine` 4 in a cube) and 1.3 ms for 343 (`fine` 6), optimised, on one thread; several
go beside one another. At rest nothing that can be measured. `what_it_costs_is_told` prints it.

`laurus plain cushion` makes the cushion of `scenes/soft.toml`.
