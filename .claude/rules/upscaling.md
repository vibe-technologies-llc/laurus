---
paths:
  - "crates/laurus-pe/**"
  - "crates/laurus-vk/src/upscal*.rs"
  - "crates/laurus-vk/src/brand.rs"
  - "crates/laurus-vk/src/runs.rs"
  - "crates/laurus-vk/src/upscaler/**"
  - "crates/laurus-vk/tests/upscaling.rs"
  - "crates/laurus-vk/tests/generating.rs"
  - "crates/laurus-render/src/lasting.rs"
  - "crates/laurus-render/src/reconstructor.rs"
  - "crates/laurus-render/shaders/handed.slang"
  - "crates/laurus-render/shaders/resolved.slang"
  - "crates/laurus-render/tests/upscaling.rs"
  - "crates/laurus-render/src/renderer.rs"
  - "crates/laurus-runtime/src/upscaling.rs"
  - "crates/laurus-runtime/src/upscaling/**"
  - "crates/laurus-runtime/src/pace.rs"
  - "crates/laurus-runtime/src/stage/settings.rs"
  - "crates/laurus-runtime/tests/generating.rs"
---

# Upscaling

Jittered frames are made into a picture by AMD's FSR 4.1.2, Intel's XeSS 2.0.2 or NVIDIA's DLSS 310.9.16 (each a `Brand`)
where taken in and run, else by our `resolved`. At native size one is for edges alone (DLAA, XeSS preset 106). All sit after
`composed`, before `eased`, so a still view goes over to the traced mean whichever ran. FSR is nearest the reference (12.8%
nearer than ours, 0.68 ms against 0.14); DLSS is unmeasured.

## Which one runs

- **`UpscaledBy` comes from `--upscaler`, else `upscaler` in `preferences.toml`, else the card maker's** (`upscalers_for`,
  `Upscalers`). A command-line ask that cannot be had is an error; a preference logs why and runs ours.
- **Unasked, the maker's (by PCI `Vendor`) is tried first, then every other taken in** (`by_default_on`): NVIDIA DLSS, FSR,
  XeSS; AMD FSR, XeSS; Intel XeSS, FSR; others FSR, XeSS. Ours last; a refusal falls to the next.
- **Menus offer DLSS only where the card takes it** (`offers`); a choice after one that would not run goes on from it, so the
  row never sticks. Unavailable ones say why (`Unavailable`); the row is Laurus alone only where nothing was taken in
  (`leaves_no_choice`). `upscale_by_laurus` drops the upscaler and history.
- **The libraries are the person's**: nothing fetched or in the tree. `laurus fsr|xess|dlss <folder>` (`upscaler_taken_in`)
  knows them by content; a folder `fsr`, `xess`, `dlss` beside the program is looked in first; parts up to
  `MOST_BYTES_OF_A_PART` (XeSS is 74 MiB).
- **A reconstruction that upscales sets the upscaler aside** where traced (`ReconstructedBy::upscales`, `is_upscaled_here`);
  none does yet (*Behind a seam* in `render.md`).
- **A frame lost to the upscaler is not a game lost**: it shows as traced (`shown_as_it_was_traced`), is dropped (`Lost`),
  the next takes its turn unless named, and menus say why. Failing to make for a size is logged (`makes_ready`).
- A settling capture is traced whole; `--walking` shows what is played.

## What runs, said in full

- **Menus and log say what made the last frame** (`MadeWhole`, `Runs`, `is_made_whole_by`), never what was wished: "DLSS
  Quality · asked for model K (transformer) · 310.9.16", "FSR · 4.1.2", "Laurus".
- **No more is said than known**: the driver may substitute a DLSS model and only Windows NvAPI tells, so "asked for", with
  `MAY_RUN_ANOTHER_MODEL` beneath. The library's undeclared callback is not called.
- **A version is told only where its library is mapped** (`version_mapped`, read from our maps); another is
  `AnotherLibraryInItsPlace`, none "version not told".

## The model of DLSS

- **Always asked by name, never NGX's default** (`hint_of`), which an update may change.
- **By mode unless the person says** (`Mode::model`): K for DLAA, Quality, Balanced; M Performance; L Ultra Performance.
- **Offered K, L, M** (L and M cost more without eight-bit floats). J is left out: it flickers more. Earlier letters are
  removed or deprecated.
- **The setting `dlss_model`** (`MODEL`) is a letter, or by mode where unwritten so old preferences load; changeable only
  while DLSS runs, else says why.

## In the renderer

- **`Upscaling` is per view** (`Lasting` of its `Eye`), remade on a size change (1 to 2 ms), restarting with our histories.
- **Handed** (`Rendered`): jittered light of `composed`; depth `NEAREST` over distance (0 for sky) and motion now-to-before
  in traced pixels, y down, from `handed`; jitter unturned. `slats_at_half_the_size_are_made_whole_still_and_moving` catches
  wrong signs.
- **Pre-exposure is told against the metered one** (`against_the_metered`), one by day, or shade loses digits.
- XeSS gets the same with depth reversed, light scale one, inputs sampled (`Takes`) where FSR wants `GENERAL`. DLSS the same,
  inputs sampled, output `GENERAL` (`told_of_a_frame`).
- `a_view_passed_by_is_nearer_the_truth_made_whole_by_fsr_than_by_laurus_itself` and the XeSS twin hold it, passing over
  without libraries (`LAURUS_FSR`, `LAURUS_XESS`, `LAURUS_DLSS`).

## In `laurus-vk`

- **`Graph::upscale` is a pass like any**; inputs handed (`HANDED_OVER`, `Takes`), output `GENERAL`, all returned so. Depth is
  given as a shader picture, not a depth target.
- **Each brand's features are enabled whole or not at all** (`OF_FSR`, `OF_XESS`, `OF_DLSS`); a device without them is not
  refused (`takes`). `SmallFloatFeatures` is written by hand.
- **XeSS is held to what it asks** (`grants_what_it_asks`, `wanted_in`, `UpscalerWantsAFeature`), asked by a context made and
  destroyed on opening.
- **XeSS is fitted by preset** (`for_rendered`); a change remakes the view (`suits`); none is `UpscaledTooFar`.
- **Versions are asked of the device** (else only the non-learning); below 4 is `NoUpscalerThatLearned`.
- **An offer is no promise**: a device whose memory is all host-visible is offered and then fails and leaks
  (`has_memory_the_host_never_sees`).
- **A destroyed view outlives frames in flight** through `Graveyard` (`destroyed_once_its_frame_has_landed`).
- **A picture it makes starts zeroed, as on Windows** (`cleared_on_first_moving`, `made_to_start_at_nothing`,
  `recording_for`): FSR reads a picture before writing, and RADV memory with a NaN blacks every frame. Only the first barrier
  form is watched (FSR 4.1.2's); a new library sets the device as `fsr.rs` does.
- **Validation noise from AMD's shaders is set aside by name, inside its calls only** (`FAULTS_WITHIN_THE_UPSCALER`,
  `within_the_upscaler`).

## DLSS, through NGX

- **Nothing of NVIDIA's is linked or shipped**: the driver's libnvidia-ngx.so.1 is `dlopen`ed (`Core`, `DriverWithoutNgx`),
  calls mirrored by hand (`ngx.rs`).
- **The feature library is the person's** (lib/Linux_x86_64/rel; the dev one draws over the picture and is refused), held to
  its `Pin` (`vouched`); NGX opens it itself, so the maps say which ran.
- **OTA updates stay off** (never the updating call). **NGX is told only a constant project id and the version.** Started
  once per device (`Started`), all calls under one lock.
- **Refused by reason before a frame needs it** (`NotFitForDlss`, `DriverTooOldForDlss`); a small view is made on opening.
- **Fitted by mode** (`mode_for`): DLAA at native, else the best that takes the size; a change remakes the view.
- Tests fake the core (`faked.rs`).

### What NVIDIA's licence asks

The RTX SDKs License lets the library ship in object code inside an application, for NVIDIA GPUs, under protective terms;
never changed, alone or open-sourced. So each person takes it in. **A game carrying it owes, unchecked by export**: notice to
NVIDIA before commercial release, NVIDIA named with marks on splash, about and credits with no endorsement implied, and the
third-party notices of programming guide 9.5 and 9.6. Menus show names, no marks.

### What has not been tried

No NVIDIA card has run this: NGX start and grants, signs of motion, jitter, depth and pre-exposure, cost, validation, the
mapped name and mode sizes. The slats tests and `a_view_passed_by_is_nearer_the_truth_made_whole_by_dlss_than_by_laurus_itself`
ask on the first card.

## Frame generation

FSR frame generation makes one frame between two, presented a refresh before the second, only with FSR upscaling.

- **Pinned beside the upscaler's** (`PINS`, `parts_that_generate_frames`: framegeneration DLL of SDK 2.4), optional.
- **The newest not refused is taken** (`newest_not_refused`, `Crash`, `GenerationRefused`). **4.0.2 is refused on RADV**
  (`RadvOnHalfFloatImages`): six shaders declare 16-bit float storage images with no capability (invalid SPIR-V) and Mesa
  26.3.2 crashes. Lifts when AMD or Mesa fixes it, with a version to hold. **3.1.6 runs.**
- Its loading also needs kernel32 threads (`threads.rs`), user32 calls, `sqrt`, `sqrtf` and vcruntime exception places.

### Our swapchain presents it

- **The context leaves the swapchain alone** (AMD's presents past the surface's declaration and latency seam); told each
  frame under one rising number.
- **A `Generation` is per view**, beside its `Upscaling`.
- **Handed** (`Generable`): the developed world without the interface, linear with reference white one, as scRGB with the
  display peak, plus FSR's depth, motion, jitter (`Handed`); copied, so `HANDED_OVER_TO_COPY`. Lens blur is not in depth and
  motion (`lens.md`).
- **Each frame is presented twice**, the generated first with the interface, then the real (`follow_with_the_real_picture`);
  not where tearing or unpaced.
- **The generated one has no present id or marks** (`Frame::generated`), so latency counts real frames; it adds a refresh.
- **Each frame is held two refreshes** (`shows_pictures_a_frame`).
- **`frame_generation`** (`GENERATED`) is off by default, only with FSR, saying why not (`Ungenerated`).

## The loader, `laurus-pe`

Loads x86-64 Windows DLLs into Linux unchanged; empty elsewhere (`absent.rs`).

- **Nothing is mapped that no `Pin` vouches for** (name and BLAKE3 of the mapped bytes), loads of loads too; by whole path.
- **An image is untrusted**: offsets through `rva_plus`, `offset_of`, `read`, sizes and counts capped (`MOST_IMPORTS`,
  `MOST_EXPORTS`, `LONGEST_NAME`).
- A library's told version is read from unpinned files (`version_resource`, `narrowed`).
- **A missing import fails the load by name** (add under `shim/`); XeSS's unused ones are bound to `refused`, which logs and
  ends the process. There is no unwinder.
- XeSS's Windows questions of its device get an honest no (`devices.rs`); Intel-card path is untried.
- **A thread calls `enter` before calling in** (`gs` block; `entered`).
- **Vulkan crosses conventions** with whole numbers and pointers only (`thunk.rs`, floats refused `FLOAT_ARGUMENTS`), `SLOTS`
  for XeSS's commands.

A newer SDK means new digests in `PINS`, the mirrors of `ffx.rs`, `intel.rs`, `ngx.rs`, the tests, and for DLSS
`Mode::model`. Intel's licence allows carrying the library but not changing it.
