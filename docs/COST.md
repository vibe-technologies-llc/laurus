# Cost

What is shipped and slower than it should be, with what was measured. `ROADMAP.md` explains the entries.

## Rendering

- [M] **What is mirrored on a wet street, lit by raster** (`render.md`, *Rasterized lighting*): `followed` takes 2.3 to 2.7 ms and `glimpsed` 0.3 to 0.7 in `scenes/street` at 1920x1080. More than half of a ray's cost was the light of the lamps on what it meets.
- [M] **Culling that pays in open views** (`render.md`, *What is drawn*). Where little is hidden, looking for it costs more than it
  spares: 0.12 ms in the valley, and 0.28 ms over a hundred thousand things seen from 30 metres up. To be tried: the second
  pass left out where the last frames hid little.
- [M] **A wet street by night, traced at 60 frames a second at 1920x1080** (`scene.md`, *Staging*, where its passes are timed): `scenes/street` takes 21.8 to 27.8 ms on an RX 9070 XT held to 250 W, 5 to 11 over. No one pass
  is dear: `bounced` 6.9, `fogged` 3.8, `reused` 3.5, `lit` 3.2; without fog it is 5 less, with nothing glowing 8.
- [S] **AMD's upscaler stalls the first frame of a world by 0.8 s** on a first start: it compiles at its first dispatch
  (`upscaling.md`). Its context made early does not help; a dispatch over a small picture while the waiting one shows may.
- [S] **An effect that meets things as cheap as `particles`** (`effects.md`): `flown` takes three fifths more for one, 0.093 ms against 0.058 for 30 400 that bounce.
- [S] **The still path tracer 0.6% slower in Bistro**, 135.4 ms where it was 134.6, and 0.2% in Intel's Sponza, since the table
  of materials is a `Ledger` or since calls are loaded by their core names; which of the two is not known.
- [S] **The top structure built slower where pictures lay before**: a third of a millisecond of 30 in the valley, since a frame's
  things share one stretch of memory (`render.md`). A stretch for buffers alone takes most of it back for 288 MB more there. Why
  is not known, and it was measured on one card.
- [S] **Parts of a curve drafted off the frame** (`along.md`): the parts near the eye that a drag changes are drafted and uploaded in the frame.
  Near a wall of ten kilometres that took about 100 ms a frame with Vulkan in software; what it is on a card is not measured.

## Sound

- [S] **Music at 44.1 kHz as cheap as it was** (`music.md`): eight stereo layers take 9.8% of a core read whole and 5.2 streamed, where
  1.7 was once measured; at 48 kHz it is 1.0, for 0.4. It was so before pieces had a range to go round. Why is not known, nor why what
  is read whole costs more than what is streamed.
