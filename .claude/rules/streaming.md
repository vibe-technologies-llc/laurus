---
paths:
  - "crates/laurus-render/src/streaming.rs"
  - "crates/laurus-render/src/streaming/**"
  - "crates/laurus-render/src/wanted.rs"
  - "crates/laurus-render/src/world.rs"
  - "crates/laurus-render/src/studio.rs"
  - "crates/laurus-render/shaders/heeded.slang"
  - "crates/laurus-render/shaders/shared/wanting.slang"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-render/tests/streaming.rs"
  - "crates/laurus-asset/src/texture/apart.rs"
  - "crates/laurus-runtime/src/finer.rs"
  - "crates/laurus-runtime/src/capture.rs"
  - "crates/laurus-runtime/tests/sharpening.rs"
---

# Textures as they are wanted

Textures of models, of what is strewn and of a terrain's covers are brought in by their tails, the levels no longer
than `ACROSS_A_TAIL` texels, and a finer level comes once a pixel or a ray asked for it. Sprites, decals, particles, water,
films, the interface, portraits and a ground's own leans and shares are whole, and shed as `render.md` says.

## Who asks

- **The shaders ask, by the footprint they read with** (`shared/wanting.slang`): a word a slot of the table, how many
  texels a side in log two would do, pixels and rays apart. The number is of the side and not of a level, so it says the
  same whichever levels are held. What a surface shows asks for the pixels; what a path, a reflection or the fog's light
  meets asks for the rays. A ground asks for its covers by their share, and what is cut by its colour asks for the
  finest, since that is what a ray tests the cut by.
- **A path tells of one of its hits, once it ended** (`remembersWhatARayMet`, `tellsWhatTheRaysMet`): which of the first
  four turns from frame to frame. Told of inside the loop it cost `bounced` 2.5 ms of 14.8, and so nothing that
  can be measured. It tells by the footprint of the first set of coordinates, whichever set a texture is laid by.
- **One pixel of `ONE_OF_SO_MANY_PIXELS_ACROSS` squared asks a frame**, another each frame, and the buffer is written only
  where it would grow. `Tells::EveryPixel` asks of all, for a picture that must be right at once.
- **`Heeder` copies `SLOTS_HEEDED_AT_ONCE` slots a frame to where the processor reads and empties them**, in turn, so
  it costs the same however many there are, and they are read once the frame has landed and waited for by nothing.
- **Asked anisotropically a level is counted as the card may count it**: the ways along are rounded up to a power of
  two, at most sixteen, or a card that does so would read one level finer than was brought.

## Which come and which go

`Policy` (`streaming/policy.rs`) knows numbers alone and no device. It looks at no more than `LOOKED_AT_IN_A_TURN` textures a frame.

- **What any eye asks for is asked for.** Each has a table of what it wants of its own (`render.md`, *Other eyes*), and the largest
  want of a texture stands, so what one looks away from another still holds
  (`what_each_of_two_eyes_looks_at_is_brought_and_neither_takes_it_from_the_other`).
- **What was asked is remembered for one to two seconds** (`REMEMBERED_FOR`, two windows), so a want that flickers changes
  nothing (`a_want_that_comes_and_goes_changes_nothing`).
- **What is no longer asked for stays while there is room**, and goes first when there is none, the longest unasked
  before the others.
- **When all that is wanted does not fit, all make do with a level less, and rays before pixels**: the policy keeps what
  everything wanted would take at each step of coarseness, so the step that fits is read off and never sought. It
  grows finer again only with a sixteenth to spare (`KEPT_FOR_COPIES`), so it does not swing. What room that leaves is
  given to some of them, which keep it
  (`room_a_whole_level_of_all_would_not_fill_is_given_to_some_and_they_keep_it`).
- **The tail never goes**, though there be no room at all, nor is a texture read again that could not be read.
- **The room given is never passed**: what is held, what is coming and what frames on their way still read count together
  (`as_one_walks_what_is_looked_at_is_whole_and_the_room_given_is_never_passed`). A copy made to shed that has no room is
  made of the tail alone. The room is what the device has but an eighth, less all that is not streamed and a third more
  of what is, since two of the largest textures leave a third of a block over; `gives_streamed_textures` says it
  outright, for tests. Nothing is raised that the device could not hold beside what it has now
  (`nothing_is_raised_that_the_device_could_not_hold_beside_what_it_has`).
- At most `MOST_BYTES_RAISED_AT_ONCE` come at a time, one lot after another.

## How a level comes and goes

- **A texture with other levels is another image in another slot.** The materials that name it are written anew, in order
  with the frames, and the old one goes once every frame that reads it has landed. No image changes under a frame, nothing
  is bound sparsely, and every driver does it alike; the price is that the coarser levels are copied again, a third of the finest.
- **It is read and put on the card off the main thread** (`Raise::brought`, `FinerLevels`), on the lane of the loads, and
  only taken up between frames (`takes_up`).
- **It fades.** A material's word for a texture holds the slot in sixteen bits, and above them when a change began and
  over how many levels; `sampled` holds the footprint to a level that slides over `TICKS_OF_A_FADE` sixtieths of a second. A
  level that goes is faded out before it is let go
  (`a_level_that_comes_is_faded_in_and_one_that_goes_is_faded_out`). The denoiser is told nothing: at sixty frames a second no frame
  changes more than 15% of what the levels differ by, and it demodulates by what the surface shows now.
- The mean of a still view starts over when a level changed, or it would keep the coarse one in it for ever.

## Pictures

- **A capture has every level it wants before its first frame counts** (`Studio::brings_the_textures_wanted`): it asks with
  every pixel, waits, raises all at once and without a fade, and asks again, since a cut that sharpened lets rays past
  it. A walk is asked for at a few places along it. So a capture does not depend on what was played before
  (`a_capture_waits_for_every_level_it_wants_and_is_the_same_whatever_was_played_before`).
- What is left between it and a picture with everything resident is what a rare ray met that met nothing when it was
  asked. At 1920 by 1080 Intel's Sponza is the same to the last bit, over one frame and over 48; Bistro differs by more
  than 8 of 255 in 0.45% of its pixels, by 0.16 in the mean, and two runs of it alike differ in some.
- `frames_told` does not wait, since it is for frames as they are played.

## What it gives

At 1920 by 1080 on an RX 9070 XT, beside other work, from a warm library, whole before and streamed after:

| | Bistro | Intel's Sponza |
|---|---|---|
| the scene brought in | 1.0, 0.5 s | 1.4, 0.9 s |
| memory of a still view | 2262, 790 MB | 3350, 1494 MB |
| memory after a full turn | 2983, 1895 MB | 3815, 3623 MB |
| `surface` | 0.22, 0.28 ms | 0.24, 0.31 ms |
| `together`, walking | 33.8, 31.9 ms | 24.7, 23.5 ms |

Over 600 frames of a full turn while walking, with all of the card and with too little of it, in milliseconds:

| | middle | 95% | 99% | worst | most memory |
|---|---|---|---|---|---|
| Bistro, whole | 25.3 | 35.8 | 37.2 | 38.8 | 2983 MB |
| streamed | 25.6 | 35.9 | 37.5 | 38.6 | 1895 MB |
| Intel's Sponza held to 2200 MB, whole | 23.0 | 26.4 | 28.7 | 35.1 | 2215 MB |
| streamed | 24.0 | 26.5 | 27.8 | 28.3 | 2215 MB |

A capture takes 0.2 to 0.4 s longer from start to end, since it asks before it counts.

`--times` says `streamed`: what is held, what is wanted and how many levels all make do without. The Memory pane says
the first two of its textures.
