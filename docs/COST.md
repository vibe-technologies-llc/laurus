# Cost

What is shipped and slower than it should be, with what was measured. `ROADMAP.md` explains the entries.

## Rendering

- [M] **Culling that pays in open views** (`render.md`, *What is drawn*). Where little is hidden, looking for it costs more than it
  spares: 0.12 ms in the valley, and 0.28 ms over a hundred thousand things seen from 30 metres up. To be tried: the second
  pass left out where the last frames hid little.
- [S] **Two passes slower for no reason that is known.** In Sponza `drifted` and `merged` each take about 0.25 ms longer since
  the device culls, though neither was changed; each runs straight after a pass that traces (`fogged`, `bounced`). Ruled out: the
  pyramid, reading counts back, the layout of the structure, sizes of buffers and compression of pictures.

## Scene and runtime

- [S] **Models that ask every entity each frame what it lacks** (`scene.md`), where only those that changed need to.
