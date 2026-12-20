# Cost

What is shipped and slower than it should be, with what was measured. `ROADMAP.md` explains the entries.

## Rendering

- [M] **Culling that pays in open views** (`render.md`, *What is drawn*). Where little is hidden, looking for it costs more than it
  spares: 0.12 ms in the valley, and 0.28 ms over a hundred thousand things seen from 30 metres up. To be tried: the second
  pass left out where the last frames hid little.
- [M] **A first start that answers while it compiles** (`render.md`, *Pipelines*). The window is open for three quarters of
  a second with nothing in it, since the renderer is made whole before the first frame; with what draws the waiting picture
  compiled first and the rest on a thread of its own, it would be answered from the start.
- [S] **Two shaders slow to compile**: `fogged`, 0.61 s, which is now the floor of a first start, and `metered`, 0.25 s for
  a very small one, perhaps for a loop unrolled.
- [S] **The still path tracer 0.6% slower in Bistro**, 135.4 ms where it was 134.6, and 0.2% in Intel's Sponza, since the table
  of materials is a `Ledger` or since calls are loaded by their core names; which of the two is not known.

## Scene and runtime

- [S] **Models that ask every entity each frame what it lacks** (`scene.md`), where only those that changed need to.
