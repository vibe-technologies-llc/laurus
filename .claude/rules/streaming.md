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

Both are held coarse from the start, brought finer as they are asked for and let go under one `Policy` and one room. The
coarsest of everything loaded is always held, so a frame waits for no disk: it draws and traces what is there.

## Textures

Textures of models, of what is strewn and of a terrain's covers are brought in by their tails, the levels no longer
than `ACROSS_A_TAIL` texels, and a finer level comes once a pixel or a ray asked for it. Sprites, decals, particles, water,
films, the interface, portraits and a ground's own leans and shares are whole, and shed as `render.md` says.

The picture of a sky is brought in by a longer tail (`ACROSS_THE_TAIL_OF_A_SKY`, 0.7 MB), since it is behind everything from the first frame, and what is
read from afar of it is whole (`asset.md`). It is asked for as a texture is, though no material names it: a pixel past everything asks by the angle of
a pixel, and one that mirrors or lets through by the angle its surface spreads what it mirrors over, for the rays
(`tellsHowFineTheSkyIsWanted`,
`the_picture_of_a_sky_is_brought_as_finely_as_it_is_seen_or_mirrored_and_goes_when_room_is_short`). A `SkyPicture` names its textures and the word for
one is made a frame, its fade included (`World::words_of_the_sky`), so an exchange rewrites nothing for it. Levels come whole: a frame 1920 across that sees 60
degrees up and down wants 4600 texels around, so a sky of 24 576 holds 25 MB of its 402. **A level wider than the card can hold is left on the
disk** (`Tail::of_a_sky`): AMD's stop at 16 384, and there a sky of 24 576 is shown from its second
(`a_sky_wider_than_the_card_can_hold_is_streamed_from_the_finest_level_it_can`).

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

## Geometry

- **A mesh with other pages is another mesh under the same number** (`StreamedShape`, `World::reshapes`). A beginning of its
  pages (`asset.md`) is a whole mesh with a hierarchy of its own and a bottom structure of the finest triangles it reaches, so
  nothing that culls, cuts, draws, traces or grounds knows that more could come, and there is no crack where a page is missing,
  since all of a mesh is as fine as its pages reach. The new one is made beside the old, off the main thread, and the old goes
  once every frame that reads it has landed. An outfit's doubles are reshaped along with it
  (`a_shape_worn_in_another_material_is_brought_along_with_its_own`).
- **The processor asks, by the test of the cut** (`World::asks_for_shapes`): as many pages as leave no group unserved at one
  pixel of what is shown, by the ball about all that a page brings. It costs the card nothing, and a mesh is asked for
  whatever stands before it, so what comes out from behind a corner is there. What may be in view asks as pixels do and what is not as
  rays do, being where they may reach (`a_shape_out_of_sight_is_brought_as_fine_for_the_rays_that_may_reach_it`). It looks at
  `PLACINGS_LOOKED_AT_IN_A_TURN` placings a frame, or a thirty-second of them where that is more, in turn.
- **How far off a mesh may be is asked along** (`Want`), in its own metres, for when room is short: a level less of a texture is
  half its texels, but a page less may be a door that no longer meets its frame. So each step coarser lets a mesh be off by twice as much and it gives up what
  pages that allows, few or none (`a_shape_gives_up_pages_by_how_far_off_it_would_be_and_not_one_for_one`). An eye within the
  ball asks as from `AS_NEAR_AS_ONE_LOOKS`.
- **What glows, runs or waves, and what a pose or a morph bends, comes whole**: its triangles are lights by number, or it has no
  hierarchy. So does a mesh of fewer pages than two, and a model of a pack from before there were any.
- **What it weighs is guessed until it is there and then counted** (`Policy::weighs`), its structure included. The guess of
  `BYTES_OF_A_TRACED_TRIANGLE` is a tenth more than Bistro and Intel's Sponza turn out to take, so the room is not passed
  (`as_one_walks_what_is_near_is_whole_and_the_room_given_to_shapes_is_never_passed`).
- **What cannot be read whole is shown as far as it can be** and not asked for again
  (`a_model_whose_finest_page_is_damaged_is_shown_by_the_rest`).
- **It does not fade**: what comes differs by less than a pixel from what is wanted, and the eye is told that a placing stands in
  another shape and has not moved (`a_shape_that_comes_while_it_is_looked_at_seems_to_have_moved_nowhere`). `World::reshaped`
  is what an eye, its berths and what it keeps of lamps' shadows compare.
- **How the runtime has it** (`models/paged.rs`): the first pages of a model are read with it, as many more as its solid shapes and what sounds
  meet need are read once and not kept, and all of them where solids are cast of the model, broken pieces and cloths being whole
  on the card as well (`Reads`).
- What is strewn has levels of its own (`plants.md`) and is whole.

## Which come and which go

`Policy` (`streaming/policy.rs`) knows numbers alone and no device, and of textures and meshes alike only how much each level
weighs and how far off it is. It looks at no more than `LOOKED_AT_IN_A_TURN` of them a frame.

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
  of what is, since two of the largest textures leave a third of a block over; `gives_what_is_streamed` says it
  outright, for tests. Nothing is raised that the device could not hold beside what it has now
  (`nothing_is_raised_that_the_device_could_not_hold_beside_what_it_has`).
- At most `MOST_BYTES_RAISED_AT_ONCE` come at a time, one lot after another.

## How a level of a texture comes and goes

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

- **A capture has every page and level it wants before its first frame counts** (`Studio::brings_what_is_wanted`). What was asked
  before is forgotten. The geometry comes first, for every placing at once, and what is held finer than wanted goes back to it
  (`shapes_finer_than_wanted`), since rays see how fine a mesh is and a texture held too fine reads the same. Only then it asks with
  every pixel for textures, or what a coarse triangle stretches would ask for more of them, waits, raises all at once and without a fade, and asks again, since a cut that sharpened lets rays past
  it. A walk is asked for at a few places along it. So a capture does not depend on what was played before
  (`a_capture_waits_for_every_level_it_wants_and_is_the_same_whatever_was_played_before`,
  `a_capture_of_a_model_in_pages_is_the_same_whatever_was_played_before`).
- What is left between it and a picture with everything resident is what a rare ray met that met nothing when it was
  asked. At 1920 by 1080 Intel's Sponza is the same to the last bit, over one frame and over 48; Bistro differs by more
  than 8 of 255 in 0.45% of its pixels, by 0.16 in the mean, and two runs of it alike differ in some.
- `frames_told` does not wait, since it is for frames as they are played.

## What it gives

At 1920 by 1080 on an RX 9070 XT, beside other work, from a warm library. Geometry, whole before and in pages after:

| | Bistro | Intel's Sponza |
|---|---|---|
| the scene brought in, the median of five | 0.9, 0.7 s | 1.6, 0.8 s |
| geometry held as it is brought in | 159, 30 MB | 459, 10 MB |
| geometry a still view wants | 142 MB | 370 MB |
| memory of a still view | 790, 792 MB | 1494, 1560 MB |

What a still view wants of so small a place is nearly all of it, so what is spared is the wait and what a world larger than
what is near would take. Intel's Sponza asks for 168 MB more of its textures than with the finest triangles everywhere: rays that meet a
coarser one ask by how it is stretched.

Over 600 frames of a full turn while walking through Bistro, by turns, three times, in milliseconds and with room for all or for
80 MB of textures and geometry together, which leaves geometry a third of what it wants:

| | middle | 95% | 99% | worst | most geometry |
|---|---|---|---|---|---|
| room for all | 35.3 | 44.3 | 45.2 | 50.2 | 155 MB |
| a third | 32.5 | 40.9 | 41.7 | 47.2 | 50 MB |

Textures, whole before and streamed after:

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

## Seeing it

- `--times` says `streamed` of textures and of meshes, what is held and what is wanted, and how many levels all make do without where
  any do. The Memory pane says the first two under its textures and its meshes, where what is said of meshes holds their
  structures too.
- **Two aspects show it on the picture** (`render.md`, *Looking inside*): `clusters-held` a mesh at a time and
  `textures-held` by the worst of what a material reads. Green is as much as is wanted, yellow to red ever less, blue more than is
  asked for now, and grey what comes whole. What each is short of is worked out by the processor (`told_held`), and only while it is looked at. A
  capture waits for what it wants, so it is green unless room is short (`--memory`); the editor and a game show it as it comes
  (`what_of_a_shape_is_held_against_what_is_wanted_is_shown_by_its_colour`,
  `what_of_a_texture_is_held_against_what_is_wanted_is_shown_by_the_colour_of_its_material`). A ground is grey, its covers
  being materials of their own.
