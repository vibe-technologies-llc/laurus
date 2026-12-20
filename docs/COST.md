# Cost

What is shipped and slower than it should be, with what was measured. `ROADMAP.md` explains the entries.

## Rendering

- [M] **Culling that pays in open views** (`render.md`, *What is drawn*). Where little is hidden, looking for it costs more than it
  spares: 0.12 ms in the valley, and 0.28 ms over a hundred thousand things seen from 30 metres up. To be tried: the second
  pass left out where the last frames hid little.
- [S] **AMD's upscaler stalls the first frame of a world by 0.8 s** on a first start: it compiles at its first dispatch
  (`upscaling.md`). Its context made early does not help; a dispatch over a small picture while the waiting one shows may.
- [S] **The fog slow to compile**: `fogged`, half a second, is the longest a closing window can wait while it compiles. Most of it is
  how a light is chosen, inlined three times.
- [S] **The still path tracer 0.6% slower in Bistro**, 135.4 ms where it was 134.6, and 0.2% in Intel's Sponza, since the table
  of materials is a `Ledger` or since calls are loaded by their core names; which of the two is not known.
- [S] **The top structure built slower where pictures lay before**: a third of a millisecond of 30 in the valley, since a frame's
  things share one stretch of memory (`render.md`). A stretch for buffers alone takes most of it back for 288 MB more there. Why
  is not known, and it was measured on one card.

## Scene and runtime

- [S] **What hangs from another asked at rest** (`scene.md`): `everything_stands` and `bodies_take_their_places` pass over every place that
  did not change, but still read the tick of each `ChildOf`, which is bevy's and carries no summary tick: 40 µs for 90 000.
