---
paths:
  - "crates/laurus-render/src/streaming.rs"
  - "crates/laurus-render/src/streaming/**"
  - "crates/laurus-render/src/wanted.rs"
  - "crates/laurus-render/src/world.rs"
  - "crates/laurus-render/src/world/shapes.rs"
  - "crates/laurus-render/src/world/held.rs"
  - "crates/laurus-render/src/studio.rs"
  - "crates/laurus-render/shaders/heeded.slang"
  - "crates/laurus-render/shaders/shared/wanting.slang"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-render/tests/streaming.rs"
  - "crates/laurus-render/tests/shaping.rs"
  - "crates/laurus-asset/src/texture/apart.rs"
  - "crates/laurus-asset/src/model/pages.rs"
  - "crates/laurus-runtime/src/finer.rs"
  - "crates/laurus-runtime/src/skies.rs"
  - "crates/laurus-runtime/src/models/paged.rs"
  - "crates/laurus-runtime/src/capture.rs"
  - "crates/laurus-runtime/tests/sharpening.rs"
---

# Textures and geometry as they are wanted

Both are held coarse from the start, brought finer as asked and let go under one `Policy` and one room. **The coarsest
of everything loaded is always held, so a frame waits for no disk.**

## Textures

Textures of models, strewn things and terrain covers come by their tails (`ACROSS_A_TAIL`), finer on request.
Sprites, decals, particles, water, films, interface, portraits and ground leans are whole (`render.md`).

A sky's picture has a longer tail (`ACROSS_THE_TAIL_OF_A_SKY`), being behind everything at once. Pixels past
everything and mirrors ask for it (`tellsHowFineTheSkyIsWanted`); its word is made each frame
(`World::words_of_the_sky`). **A level wider than the card holds stays on disk** (`Tail::of_a_sky`; AMD stops at
16 384).

## Who asks

- **Shaders ask by the footprint they read with** (`shared/wanting.slang`): a word a slot, log2 texels a side (not a
  level number), pixels and rays apart. What is cut by colour asks for the finest, as rays test the cut by it.
- **A path tells of one hit, after it ends** (`remembersWhatARayMet`, `tellsWhatTheRaysMet`): told inside the loop it
  cost `bounced` 2.5 ms of 14.8.
- One pixel of `ONE_OF_SO_MANY_PIXELS_ACROSS` squared asks a frame; `Tells::EveryPixel` for pictures right at once.
- `Heeder` reads `SLOTS_HEEDED_AT_ONCE` slots a frame in turn, waited for by nothing.
- Anisotropic ways are rounded up to a power of two, or a card that does so reads finer than was brought.

## Geometry

- **A mesh with other pages is another mesh under the same number** (`StreamedShape`, `World::reshapes`), whole in
  itself (`asset.md`), so nothing that draws, traces or grounds knows more could come and there are no cracks. Built
  off the main thread; the old goes once frames reading it land. Outfit doubles follow.
- **The processor asks by the test of the cut** (`World::asks_for_shapes`), whatever stands in front; out of view asks
  as rays. `PLACINGS_LOOKED_AT_IN_A_TURN` a frame.
- **Short of room a level coarser lets a mesh be off twice as much** (`Want`), not one page per texture level: a page
  may be a door that no longer meets its frame.
- **Comes whole**: what glows, runs, waves, is posed or morphed, meshes under two pages and old packs' models.
- Weight is guessed (`Policy::weighs`, `BYTES_OF_A_TRACED_TRIANGLE`, a tenth high) until counted.
- A damaged page is not asked for again; the rest is shown.
- **It does not fade**, and the eye is told it has not moved (`World::reshaped`).
- A model's first pages are read with it (`models/paged.rs`); all where solids are cast of it (`Reads`).
- Strewn things have levels of their own (`plants.md`) and are whole.

## Which come and which go

`Policy` knows numbers alone, no device, and looks at `LOOKED_AT_IN_A_TURN` a frame.

- **The largest want of any eye stands** (`render.md`, *Other eyes*).
- Wants are remembered 1 to 2 s (`REMEMBERED_FOR`). Unwanted stays while there is room, longest unasked going first.
- **When all does not fit, all make do with a level less, rays before pixels**. It grows again only with a sixteenth
  spare (`KEPT_FOR_COPIES`); spare room goes to some, which keep it.
- The tail never goes, and what could not be read is not read again.
- **The room is never passed**: held, coming and still read by frames count together. It is the device less an eighth,
  less what is not streamed and a third of what is (block fragmentation); `gives_what_is_streamed` sets it for tests.
- At most `MOST_BYTES_RAISED_AT_ONCE` come at a time.

## How a level of a texture comes and goes

- **Other levels are another image in another slot**; materials are rewritten in order with frames. Nothing changes
  under a frame and nothing is sparse; the price is copying coarser levels again.
- Read and uploaded off the main thread (`Raise::brought`, `FinerLevels`), taken up between frames (`takes_up`).
- **It fades** over `TICKS_OF_A_FADE`, by bits in the material's word (`sampled`), in and out. The denoiser is told
  nothing.
- A still view's mean starts over on a change.

## Pictures

- **A capture has all it wants before its first frame counts** (`Studio::brings_what_is_wanted`), from nothing
  asked before: geometry first and finer-than-wanted given back (`shapes_finer_than_wanted`), then textures with every
  pixel, then again. So it does not depend on what was played. Rare rays may still differ slightly.
- `frames_told` does not wait.

## What it gives

Still views of Bistro and Intel's Sponza hold 790 and 1494 MB streamed against 2262 and 3350 whole, with frame times
within 1 ms and the scene brought in twice as fast; a capture takes 0.2 to 0.4 s longer.

## Seeing it

- `--times` (`streamed`) and the Memory pane say what is held and wanted.
- Aspects `clusters-held` and `textures-held` colour it (`render.md`, *Looking inside*; `told_held`): green as
  wanted, yellow to red short, blue more, grey whole (ground included).
