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

A picture is made of its jittered frames by AMD's FSR 4.1.2, Intel's XeSS 2.0.2 (of the XeSS 3.0.2 SDK) or NVIDIA's DLSS
310.9.16 where it was taken in and the device runs it, and by our own `resolved` otherwise. Each is a `Brand`. A game
traces as many pixels as it shows, so any of them is there for the edges alone (DLAA, or XeSS's native antialiasing, its
preset 106); traced smaller, where a
person asks for it, the same pass makes the picture whole. All stand in the same place, after `composed` and before
`eased`, so nothing else of the frame knows which ran, and a still view is handed over to the mean of what was traced
whichever it was.

On Bistro in daylight at 2560x1440 with half of each side traced, walking at 1.5 m/s, the three measured on one walk
against the settled picture, pixel by pixel (the summed difference of the channels):

| | Off the reference | Nearer than ours | Its pass |
|---|---|---|---|
| ours | 0.118 | | 0.14 ms |
| FSR | 0.103 | 12.8% | 0.68 ms |
| XeSS (Balanced) | 0.107 | 9.7% | 0.84 ms |

Traced whole, XeSS is 1% nearer than ours (0.0906 against 0.0918) for 1.16 ms against 0.14. FSR keeps letters, bars and
lamps that ours smears at a run; a run of plants in a wind comes out a few percent darker in the shade than ours. A walk
meters darker than the settled picture, so the numbers are worth only beside one another. DLSS has been measured on
nothing (*What has not been tried*, below).

## Which one runs

- **`UpscaledBy` is asked for by `--upscaler`, else by `upscaler` in `preferences.toml`, else it is the card maker's
  own** (`upscalers_for`, `Upscalers`). Asked for by name on the command line and not to be had, it is an error;
  wished for by a preference, it is tried alone and what keeps it from running is logged before ours runs.
- **Asked for by nobody, the maker's own is tried first and then every other that was taken in**
  (`by_default_on`): the maker is the device's PCI number (`Vendor`), NVIDIA's DLSS, FSR, then XeSS, AMD's FSR then
  XeSS, Intel's XeSS then FSR, and every other maker FSR then XeSS. DLSS is in no order but NVIDIA's, since it runs
  nowhere else. The first that opens runs; one the device refuses is logged and the next tried, and ours is last
  (`the_default_is_the_vendors_own_and_then_every_other_that_was_taken_in`,
  `what_the_device_refuses_falls_to_the_next_and_last_to_laurus`).
- The game and editor share the Upscaler choice of DLSS, FSR, XeSS and Laurus, and show the one that runs. DLSS is among
  the choices only where the card takes it (`offers`); a choice after one that would not run goes on from that one and
  not from what runs in its place, so the row is never stuck
  (`the_choice_after_an_upscaler_that_would_not_run_is_the_one_after_it`). The change is
  applied at the next draw and stored by its word in the same preference. `upscale_by_laurus` drops the painter's
  upscaler and the view gives up its history as it prepares the next frame. The menus say why one is `Unavailable`
  (its libraries absent, the device refusing them, or no view for the frame size), and leave the row to Laurus alone
  only where nothing was taken in (`leaves_no_choice`).
- **The libraries are the person's.** Nothing is fetched and nothing of AMD's, Intel's or NVIDIA's is in the tree:
  `laurus fsr <folder>`, `laurus xess <folder>` and `laurus dlss <folder>` (`upscaler_taken_in`) know each by what it
  holds, whatever it is named there, and put it in the folder of data (`Folders`). A folder `fsr`, `xess` or `dlss`
  beside the program is looked in first, which is where an exported game may carry them. A part is read up to 96 MiB (`MOST_BYTES_OF_A_PART`), since
  XeSS is one library of 74.
- **A reconstruction that upscales sets the upscaler aside** where the light is traced (`ReconstructedBy::upscales`,
  `is_upscaled_here`): NVIDIA's Ray Reconstruction would make the shown picture itself, so no `Upscaling` is made while
  it runs, and a game lit by raster keeps the upscaler chosen for it. The menus are to say so once it can run; none
  that upscales does yet (`render.md`, *Behind a seam*).
- **A frame lost to the upscaler is not a game lost.** One that cannot be made for a new size is logged and dropped
  (`makes_ready`). One that fails while it runs is logged, its frame is shown as it was traced (`shown_as_it_was_traced`,
  `a_frame_an_upscaler_fails_at_is_shown_as_it_was_traced`) and it is let go before the next (`Lost`). Then the next in
  the order takes its turn where nobody asked for one by name, ours otherwise, and the menus go on saying why
  (`an_upscaler_lost_while_it_ran_is_passed_over_and_the_next_takes_its_turn`).
- A capture that settles is traced whole and never upscaled; `--walking` shows what is played.

## What runs, said in full

- **The menus and the log say what makes the picture now** (`MadeWhole`, `Runs`), beneath the Upscaler of the game's
  Graphics and of the editor's Settings, after "Now running:". It is of the frame last drawn and never of what was wished
  for: `is_made_whole_by` learns it from the `Upscaling` that frame went through, so a change of mode, model or brand is
  said with the first frame it makes, and the menu is written anew then. Each change is logged once
  (`the_upscaler_can_change_in_both_directions_in_a_running_session`,
  `the_graphics_page_says_what_upscales_in_full_and_anew_as_it_changes`).

  | What runs | Is said as |
  |---|---|
  | DLSS, traced whole | DLAA · asked for model K (transformer) · 310.9.16 |
  | DLSS, traced smaller | DLSS Quality · asked for model K (transformer) · 310.9.16 |
  | FSR | FSR · 4.1.2 |
  | XeSS | XeSS Native AA · 2.0.2 |
  | ours | Laurus |
  | no frame yet | Nothing drawn yet |

- **No more is said than is known.** The model is the one asked for. NVIDIA's driver, or its app, can put another in its
  place, and the one call that tells, NVIDIA's NvAPI_NGX_GetNGXOverrideState, is of Windows alone: on Linux neither NGX's
  headers nor its guide offer a way to read it. So the words are "asked for", and a line beneath says that the driver can
  put another in its place and does not tell (`MAY_RUN_ANOTHER_MODEL`). The library exports a callback of that name that no
  header NVIDIA publishes declares; it is not called.
- **The version is told only where its library is seen to run**: NVIDIA's core opens the file by itself, so once a view is
  made this process's own maps are read for it (`version_mapped`). The one vouched for gives its version, another is
  refused by its path (`AnotherLibraryInItsPlace`), and none seen is "version not told".

## The model of DLSS

- **It is always asked for by name, never as NGX's default**, which an update may change
  (`a_model_is_never_left_to_the_default_of_the_library`). It is told as the preset of the
  mode the view is made for (`hint_of`), which NGX is told as well.
- **By the mode unless a person says one** (`Mode::model`), as NVIDIA's own defaults stand in the 310.9 headers: K for
  DLAA, Quality and Balanced, M for Performance, L for Ultra Performance
  (`each_mode_has_the_model_nvidia_makes_its_own_by_default`).
- **Offered are K, L and M.** K is a transformer; L and M its second generation, which cost more on RTX 20 and 30 cards, as
  those have no eight-bit floats. J is left out: NVIDIA's headers recommend K over it, as it flickers more. The letters before
  it are removed, deprecated or say nothing.
- **The setting is *DLSS model*** (`MODEL`, `dlss_model` in `preferences.toml`), stored by its letter and by the mode where
  nothing is written, so older preferences load as they were
  (`the_model_of_dlss_goes_by_the_mode_until_a_person_names_one`). Left to the mode it shows the model that comes to. It can
  be chosen while DLSS runs, and otherwise says why not: the card, the library, a refusal, or another upscaler chosen
  (`the_model_is_chosen_only_while_dlss_runs_and_the_reason_is_said_otherwise`).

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
- **XeSS is handed the same**: its depth told reversed, its motion and jitter in the same pixels and signs, the light
  scaled by one, and the inputs read by its compute shaders as pictures to be sampled (`Takes`), where FSR's are
  handed over in `GENERAL`.
- **DLSS is handed the same pictures**, sampled as XeSS's are and written in `GENERAL`: linear light, depth told reversed,
  motion as traced and scaled by one, the jitter as drawn, and what the light was multiplied by as its pre-exposure while
  it meters by itself, as FSR does (`told_of_a_frame`,
  `dlss_is_told_the_light_is_linear_the_depth_reversed_and_the_motion_as_traced`).
- `a_view_passed_by_is_nearer_the_truth_made_whole_by_fsr_than_by_laurus_itself` and
  `a_view_passed_by_is_nearer_the_truth_made_whole_by_xess_than_by_laurus_itself` hold the whole of it (0.039 and 0.050
  off the reference, ours 0.078). The tests pass over where the libraries are not (`LAURUS_FSR`, `LAURUS_XESS` and
  `LAURUS_DLSS` name other folders).

## In `laurus-vk`

- **`Graph::upscale` is a pass like any other**: it reads three pictures, writes one, and the graph puts the
  barriers about it. Neither vendor's commands move a picture of ours: FSR's inputs are handed over ready for a
  shader to write (`HANDED_OVER`), XeSS's to be sampled at the compute stage (`Takes`), and the output in `GENERAL`
  to both, and each comes back so. Depth is told as a picture a shader reads or writes and not as a depth target, or it is
  looked at in a format it was not made in.
- **What each brand wants is enabled whole or not at all** (`OF_FSR`, `OF_XESS`, `OF_DLSS`, and each brand's extensions): FSR's
  cooperative matrices, eight-bit floats and their kin; XeSS's mutable descriptors, eight-bit integers and their dot
  products; DLSS's pushed descriptors and the two extensions NVIDIA's driver alone has. A device without them is not refused, it `takes` each brand or not. The structure of the eight-bit floats
  is newer than our headers and is written by hand (`SmallFloatFeatures`).
- **XeSS says what it needs and is held to it before it runs**: every extension it asks for must be one we enable
  and every feature one the device was given (`grants_what_it_asks`, `wanted_in`), or it is refused by name
  (`UpscalerWantsAFeature`). A context is made once on opening to learn this, and destroyed.
- **XeSS is fitted by preset**: each from Ultra Quality Plus to Native AA takes what is traced from its least up to
  what is shown, and the best that still takes it is chosen (`for_rendered`); a preset changed is a view made anew,
  since XeSS cannot be fitted again in place (`suits`). What none takes is `UpscaledTooFar`.
- **Versions are asked of the device**: without one the loader offers only what never learned. The newest by
  its numbers is taken, and one below 4 is `NoUpscalerThatLearned`, since ours serves as well.
- **An offer is no promise.** A device whose own memory is all seen by the host is offered an upscaler that then
  fails and leaks (`has_memory_the_host_never_sees` asks first).
- **A view it destroys outlives the frames on their way**: it lets go of its own while they are still read, so its
  destroying goes through our `Graveyard` (`destroyed_once_its_frame_has_landed`).
- **A picture it makes starts at nothing, as on Windows** (`cleared_on_first_moving`). FSR reads one picture of its own,
  a float for every 16 by 16 pixels shown, before it ever writes it, trusting Windows to hand out memory zeroed. RADV hands
  out what was there before, and where that held a NaN every frame of the context came out black, first to last, whatever
  `starts_over` said: one slats test in eight on an idle machine, nearly all under load. So each picture made through us
  that can be written by a copy (`made_to_start_at_nothing`) is cleared to zero in the same commands, just before its first
  move out of `UNDEFINED`, and every other move of it in that call waits for the clear. Which device the commands are for
  is set around each dispatch (`recording_for`).
  `an_image_the_upscaler_made_reads_as_nothing_once_moved_whatever_its_memory_held` fills its memory with NaN first.
  Only the first form of the barrier call is watched, the one FSR 4.1.2 records with; a library that records the second
  passes the clear by, and only the slats test would show it, some of the time. A library that takes its commands through
  the same table sets the device around its dispatch as `fsr.rs` does.
- **What validation says of AMD's own shaders is set aside by name, and only while inside a call**
  (`FAULTS_WITHIN_THE_UPSCALER`, `within_the_upscaler`). One that is not on that list is heard as ever.

## DLSS, through NGX

- **Nothing of NVIDIA's is linked or in the tree.** The core, libnvidia-ngx.so.1, comes with NVIDIA's driver, is opened
  with the system's `dlopen` as NVIDIA's own published loader opens it, and is asked for its functions by name (`Core`); a
  driver without one is `DriverWithoutNgx`. What the calls take is mirrored by hand from the public headers of SDK 310.9.16
  (`ngx.rs`, `what_is_handed_to_ngx_is_laid_out_as_its_headers_say`).
- **The feature library is the person's**: libnvidia-ngx-dlss.so.310.9.16, from the SDK's folder lib/Linux_x86_64/rel. The
  one of its folder dev writes over the picture and is refused, being another file. It is held to its `Pin` each time it is
  opened (`vouched`) and NGX is told of its folder alone. NGX opens it itself, so unlike AMD's and Intel's the bytes that were held
  are not the very bytes that run; whoever can change the file between the two can change the program as well, and the
  maps say afterwards which file it was.
- **NGX's updates over the air stay off.** They run only for a program that asks for them through its updating call, which is
  never made, and on Linux only where the system's nvidia-ngx-conf.json allows them besides.
- **NGX is told of the engine and of nobody**: a project id that is one constant of Laurus's own, the same for every game,
  and Laurus's version (`ngx_is_told_of_the_engine_and_the_folder_and_of_nobody`).
- **NGX is started once for a device** and let go by the last who uses it (`Started`), and every call to it holds one lock,
  since it is not made for several threads.
- **It is refused by its reason before a frame needs it**: every extension it asks for must be one we enable, the card, the
  driver and the system must do (`NotFitForDlss`, `DriverTooOldForDlss`), and a small view is made and let go as it is
  opened, so a library that will not run is passed over then and not in a game
  (`dlss_that_cannot_make_a_view_as_it_is_opened_is_not_opened`).
- **It is fitted by mode**: DLAA where as many pixels are traced as shown, else the best of Quality, Balanced, Performance
  and Ultra Performance whose sizes take what is traced, by the least it is off what the mode asks for (`mode_for`). A
  model or a mode changed is a view made anew.
- **A core of our own stands in for NVIDIA's in the tests** (`faked.rs`): it answers through the same table on this machine's
  device, so all of the above is held but what NVIDIA's own code does.

### What NVIDIA's licence asks

The NVIDIA RTX SDKs License (of March 14, 2024), which comes with the SDK, is what its library is used under. It lets the
library go out in object code as part of an application that does more than it, for systems with NVIDIA's GPUs, under terms
that protect it as well; it may not be changed, taken apart, handed on by itself, or put under an open source licence. So
the engine carries none of it, and each person takes it in under those terms. **A game that carries it owes more**, which
exporting neither does nor checks:

- NVIDIA told before a commercial release, by the form it names;
- NVIDIA named, with its marks as its guidelines have them, on the splash screen, in the about box and in the credits, and
  nothing said that sounds like its endorsement;
- the notices of others' software that the programming guide lists (9.5 and 9.6) in the game's documentation.

The menus write DLSS and DLAA as the names of what runs and show no mark.

### What has not been tried

No NVIDIA card has run any of this. Unknown are: whether NGX starts with our device and grants what it asks; whether the
picture is right, so the signs of motion and jitter, the reversed depth and the pre-exposure in NVIDIA's own hands; what it
costs and how it compares with FSR; whether validation is silent about its commands; whether its library shows in
the maps under the name it was vouched for; and which sizes its modes answer. The slats tests of `laurus-vk` and
`a_view_passed_by_is_nearer_the_truth_made_whole_by_dlss_than_by_laurus_itself` ask the first ones on the first card there is.

## Frame generation

Between two frames the engine makes, AMD's FSR frame generation makes one more, presented a refresh before the
second. It runs with FSR as the upscaler alone, since it is handed what FSR is handed.

- **The library is pinned beside the upscaler's** (`PINS`, `parts_that_generate_frames`): AMD's
  amd_fidelityfx_framegeneration_vk.dll of SDK 2.4 (BLAKE3 f99433525534220b1ee1e49259e42c253f084cd01af2cff33f74356a1d20e1bc, as AMD
  publishes it). `laurus fsr` takes it in where it lies beside the others and does without it where it does not. Asked
  through the loader, it offers this device 4.0.2 and 3.1.6.
- **The newest offered that is not refused is taken** (`newest_not_refused`). A version is refused by the driver it
  would crash (`Crash`): one that leaves nothing else is `GenerationRefused`, which says why.
- **4.0.2 is refused on RADV** (`RadvOnHalfFloatImages`): it crashes Mesa 26.3.2 as its context is made. Six of its
  487 shaders (passes 151, 152 and 190, of its 4k and its 8k sets) declare a storage image of 16-bit floats with no
  capability that allows it, which Vulkan forbids (VUID-StandaloneSpirv-OpTypeImage-04656). Mesa's reader of SPIR-V
  refuses the type and RADV goes on with the shader it did not get (radv_shader.c:547). A compute shader of 268 bytes
  that declares one such image and does nothing crashes the making of a compute pipeline by itself. What lifts the
  refusal is AMD writing valid SPIR-V or Mesa taking the type, and then a RADV version to hold it to.
- **3.1.6 runs here**, and validation hears nothing of it.
- **Loading the library asks more of Windows than FSR does**: threads of kernel32 (`threads.rs`, whose handles wait
  as XeSS's events do), nine calls of user32 for windows and screens (there are none to find), sqrt and sqrtf of the
  C runtime, and the two places vcruntime keeps the exception being handled.

### Our swapchain presents it

- **The context is told to leave the swapchain alone**: AMD's own presents from threads of its own, past what the
  surface declares and the latency seam. It is told of each frame (configured, then prepared with depth and motion,
  then dispatched) under one number that goes up by one a frame, and what it makes is ours to present.
- **A `Generation` is what one view remembers**, in the `Lasting` of its `Eye` beside its `Upscaling`, made for the size
  of the world and made anew when that changes.
- **What it is handed** (`Generable`): the world as developed before the interface is laid over it, in linear light
  where one is reference white, told as scRGB with the display's peak as its brightest; and the depth, motion and
  jitter FSR was handed (`Handed`). Depth of field and the smear of what moves are in the picture and not in the depth and motion, so
  what is made between two smeared frames is smeared as they are (`lens.md`). The picture is copied by AMD's commands, so it is handed over for copying as well
  (`HANDED_OVER_TO_COPY`).
- **Each frame is presented twice** while pictures wait their turn: the generated picture with the interface laid over
  it, then the frame's own (`follow_with_the_real_picture`), drawn by a second recorder from what the first kept. Where
  pictures tear or are not paced, nothing is generated.
- **The generated picture carries no present id and no marks** (`Frame::generated`): the latency seam counts the
  frames the engine makes, as Anti-Lag 2 and Reflex want, and waits on them. Being presented a refresh before the
  frame's own, it adds a refresh of latency.
- **The pace holds each frame for two refreshes at least** (`shows_pictures_a_frame`), so the generated picture and
  the frame's own are each shown a refresh.
- **A setting the person turns on** (`GENERATED`, `frame_generation` in `preferences.toml`, *Frame generation* in
  Graphics): off by default, offered only while FSR upscales, and shown with why it is not where the library is
  missing or refused (`Ungenerated`).
- `a_frame_generated_between_two_is_far_nearer_the_middle_than_either` holds what is made;
  `a_frame_generated_between_each_two_is_presented_and_validation_hears_nothing` holds the presenting. Both pass over
  where the libraries are not.

## The loader, `laurus-pe`

AMD ships FSR 4 and Intel ships XeSS as signed Windows libraries alone. `laurus-pe` loads an x86-64 Windows DLL into a Linux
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
- **An import nothing provides fails the load by its name**, so a newer SDK says what to add under `shim/`. XeSS
  imports more than it calls on this path (files, Direct3D 12's serialisers, locales); those alone are bound to a
  function of their own that logs the name and ends the process (`refused`), and none is also served
  (`nothing_refused_is_also_served`). What either throws ends the process: there is no unwinder, and it throws only
  when memory is out.
- **What XeSS asks Windows of its device has an honest no** (`devices.rs`): the registry, the configuration manager
  and DXGI find nothing, so it falls to Vulkan's own description. Its path for Intel's own cards, which reads the
  driver's store, has not been run.
- **A thread calls `enter` before it calls into an image.** Windows code reads its thread's block through
  `gs`, which Linux leaves empty; `enter` makes one and points `gs` at it. Every call of `laurus-vk` goes through
  `entered`.
- **Vulkan crosses two calling conventions** (`thunk.rs`): whole numbers and pointers only, so a
  command that takes a float by value is refused (`FLOAT_ARGUMENTS`). XeSS resolves some five hundred commands, so
  there are `SLOTS` for a thousand.

Moving to a newer SDK is its digests in `PINS` (`dlss.rs`, `fsr.rs`, `generator.rs`, `xess.rs`), the size and shape of what
`ffx.rs`, `intel.rs` or `ngx.rs` mirrors, and the tests; for DLSS its default models too (`Mode::model`). Intel's licence lets the library be carried with a game and forbids changing it or
how it works, which loading it whole does not.
