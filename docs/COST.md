# Cost

What is shipped and slower than it should be, with what was measured. `ROADMAP.md` explains the entries.

## Rendering

- [M] **Culling that pays in open views** (`render.md`, *What is drawn*). Where little is hidden, looking for it costs more than it
  spares: 0.12 ms in the valley, and 0.28 ms over a hundred thousand things seen from 30 metres up. To be tried: the second
  pass left out where the last frames hid little.
- [M] **Pipelines compiled side by side** (`render.md`). A first start, or one after a change of the driver or the shaders,
  compiles them one after another for four seconds; every later one takes them from the disk.
- [S] **Textures laid out by more than one thread.** One writes the 1.9 GB of Bistro at 7 to 9 GB/s, where eight reached 29.
- [S] **The still path tracer 0.6% slower in Bistro**, 135.4 ms where it was 134.6, and 0.2% in Intel's Sponza, since the table
  of materials is a `Ledger` or since calls are loaded by their core names; which of the two is not known.

## Scene and runtime

- [S] **Models that ask every entity each frame what it lacks** (`scene.md`), where only those that changed need to.
