---
paths:
  - "crates/laurus-pe/**"
  - "crates/laurus-vk/src/upscal*.rs"
  - "crates/laurus-vk/src/upscaler/**"
  - "crates/laurus-vk/tests/upscaling.rs"
  - "crates/laurus-render/src/lasting.rs"
  - "crates/laurus-render/shaders/handed.slang"
  - "crates/laurus-render/shaders/resolved.slang"
  - "crates/laurus-render/tests/upscaling.rs"
  - "crates/laurus-runtime/src/upscaling.rs"
---

# Upscaling

A picture is made of its jittered frames by AMD's FSR 4.1.2 where it was taken in and the device runs it, and
by our own `resolved` otherwise. A game traces as many pixels as it shows, so either is there for the edges
alone; traced smaller, where a person asks for it, the same pass makes the picture whole. Both stand in the same place, after
`composed` and before `eased`, so nothing else of the frame knows which ran, and a still view is
handed over to the mean of what was traced either way.

On Bistro in daylight at 2560x1440 with half of each side traced, walking, what FSR makes is 16%
nearer the reference pixel by pixel (0.205 against 0.244) and keeps letters, bars and lamps that ours
smears at a run; it takes 0.8 to 1.5 ms where ours takes 0.15 to 0.2. A run of plants in a wind comes
out a few percent darker in the shade than ours.

## Which one runs

- **`UpscaledBy` is asked for by `--upscaler`, else by `upscaler` in `preferences.toml`, else FSR**
  (`upscaler_for`). Asked for by name on the command line and not to be had, it is an error; wished
  for by a preference or by nobody, what keeps it from running is logged and ours runs.
- The game and editor share the Upscaler choice. The change is applied at the next draw
  and stored in the same preference. `upscale_without_fsr` drops the painter's upscaler
  and the view gives up its history as it prepares the next frame. The menus show Laurus
  and why FSR is unavailable if the libraries are absent, the device refuses them or a
  view cannot be made for the frame size.
- **The libraries are the person's.** Nothing is fetched and nothing of AMD's is in the tree:
  `laurus fsr <folder>` (`upscaler_taken_in`) knows each by what it holds, whatever it is named there,
  and puts it in the folder of data (`Folders`). A folder `fsr` beside the program is looked in first,
  which is where an exported game may carry them.
- **A frame lost to the upscaler is not a game lost.** One that cannot be made for a new size is
  logged and ours goes on (`makes_ready`).
- A capture that settles is traced whole and never upscaled; `--walking` shows what is played.

## In the renderer

- **An `Upscaling` is what one view remembers**, so it lies in the `Lasting` of its `Eye`, made for the
  size shown and made anew when that changes, which takes a millisecond or two. It starts over
  wherever our own histories do, and on its first frame.
- **What it is handed** (`Rendered`): the light of `composed`, jittered; depth and motion written by
  `handed`, since ours are metres and four numbers. Depth is `NEAREST` over how far it is, nothing for
  the sky; motion leads from now to before in pixels of the traced size, y down, as `surface` has it; the
  jitter is the one the frame was drawn with, unturned. `slats_at_half_the_size_are_made_whole_still_and_moving`
  tells each sign from its opposite on detail finer than a traced pixel.
- **What the light was multiplied by is told against the metered exposure**
  (`against_the_metered`): one while metering by day, so told once and not divided away. Told as it is, a
  six hundredth, the shade came out darker for want of digits.
- `a_view_passed_by_is_nearer_the_truth_made_whole_by_fsr_than_by_laurus_itself` holds the whole of it.
  The tests pass over where the libraries are not (`LAURUS_FSR` names another folder).

## In `laurus-vk`

- **`Graph::upscale` is a pass like any other**: it reads three pictures, writes one, and the graph puts the
  barriers about it. AMD's commands move no picture of ours: each is handed over ready for a shader to
  write (`HANDED_OVER`) and comes back so. Depth is told as a picture a shader writes and not as a depth
  target, or it is looked at in a format it was not made in.
- **The features it wants are enabled whole or not at all** (`OF_AN_UPSCALER`): cooperative
  matrices, eight-bit floats and their kin. A device without them is not refused, it `takes_an_upscaler` or not.
  The structure of the eight-bit floats is newer than our headers and is written by hand (`SmallFloatFeatures`).
- **Versions are asked of the device**: without one the loader offers only what never learned. The newest by
  its numbers is taken, and one below 4 is `NoUpscalerThatLearned`, since ours serves as well.
- **An offer is no promise.** A device whose own memory is all seen by the host is offered an upscaler that then
  fails and leaks (`has_memory_the_host_never_sees` asks first).
- **A view it destroys outlives the frames on their way**: it lets go of its own while they are still read, so its
  destroying goes through our `Graveyard` (`destroyed_once_its_frame_has_landed`).
- **What validation says of AMD's own shaders is set aside by name, and only while inside a call**
  (`FAULTS_WITHIN_THE_UPSCALER`, `within_the_upscaler`). One that is not on that list is heard as ever.

## The loader, `laurus-pe`

AMD ships FSR 4 as signed Windows libraries alone. `laurus-pe` loads an x86-64 Windows DLL into a Linux
process; nothing in the image is changed. It is empty on any other system, where `laurus-vk` puts a
stand-in that cannot be made (`absent.rs`).

- **Nothing is mapped that no `Pin` vouches for.** A pin is a file's name and its BLAKE3 `Digest`, taken of the very
  bytes that are then mapped. What an image loads by itself is held to the pins of what loaded it
  (`an_altered_image_is_refused_before_it_is_mapped`,
  `an_image_asked_for_by_another_is_held_to_the_pins_of_what_is_loaded`). A library is opened by its whole path, never by
  a name the working directory could answer.
- **An image is untrusted bytes until it is mapped**: every offset goes through `rva_plus`, `offset_of` or `read`, and
  every size it declares is capped, so a crafted one is an `ImageError`. Tables may share their rows, so what an image
  imports, exports and names is capped too (`MOST_IMPORTS`, `MOST_EXPORTS`, `LONGEST_NAME`).
- **The version a library tells is read from files no pin vouches for**: `version_resource` gives no more than the block
  says it is, and text is cut to the room its reader was told to bring (`narrowed`), as UTF-8 may outgrow UTF-16.
- **An import nothing provides fails the load by its name**, never a stub, so a newer SDK says what to add
  under `shim/`. What AMD throws ends the process: there is no unwinder, and it throws only when memory is out.
- **A thread calls `enter` before it calls into an image.** Windows code reads its thread's block through
  `gs`, which Linux leaves empty; `enter` makes one and points `gs` at it. Every call of `laurus-vk` goes through
  `entered`.
- **Vulkan crosses two calling conventions** (`thunk.rs`): whole numbers and pointers only, so a
  command that takes a float by value is refused (`FLOAT_ARGUMENTS`).

Moving to a newer SDK is its digests in `PINS`, the size and shape of what `ffx.rs` mirrors, and the tests.
