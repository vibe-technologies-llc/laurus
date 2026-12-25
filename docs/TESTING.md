# Testing

Proof and plumbing that do not exist yet. `ROADMAP.md` explains the entries.

## Harnesses

- [L] **A GPU harness.** A picture is drawn through a graph under validation and read back
  (`render.md`), and the test pattern is held to the colour arithmetic that way. Left for
  frames of a scene: validation waivers keyed by message id; a fixed clock, seeded noise and a
  camera path indexed by frame, so two runs differ only by what the driver does; and pictures
  compared against references made on the machine running the test, with a stated noise floor:
  committed golden images are settled against (`CLAUDE.md`). The accumulating reference renderer
  is the ground truth a real-time frame is scored against.
- [M] **A display that changes under the window.** Nothing yet drives the compositor's
  preference: a hosted KWin's virtual output stays SDR however its layout is seeded, so the
  preferred description read in tests is always sRGB at 80 nits, and following a change (HDR
  switched on, a move to another output) is held only by the tables beneath it. A second
  virtual output with another description, or a compositor made for the test that speaks
  the colour protocol and says what it is told to.
- [M] **Colour, checked through the compositor.** The pattern's pixels are compared with what
  `laurus-color` predicts as the shader writes them (`color.md`); what the compositor then does
  with the declared description is not: a capture of the hosted compositor's output, with and
  without colour management, compared the same way.
- [L · deferred: a colorimeter] **Colour measured off the glass**, on an SDR, a wide-gamut and
  an HDR display.
- [M] **Detail that can be held to a number.** A camera path flown through a dense scene,
  scored three ways: the picture's change between neighbouring frames stays under a bound
  where a pop would break it; the rasterized and the traced silhouettes disagree by no more
  than the errors allow; and frame time is reported in percentiles.
- [S] **Pacing on a card another program keeps busy** (`scene.md`, `build.md`): beside a capture at 1920x1080 the test of low latency failed
  three of fourteen times. The pace does not see that a card finishes a picture only every 1.7 refreshes, since it measures its own passes
  alone, nor that two frames on their way are too few where each is held for two and kept waiting 44 ms. Learning from how long
  pictures were shown leaves at most 60 of 300 uneven in a model where 186 were, and passed fourteen of sixteen live, too few to tell.
  Then twenty rounds of all the pacing tests beside a build and a capture.
  Beside three builds, some 60 threads waiting for 16, one run never came nearer to real time than 303 ms and failed on that bound,
  which `Judge` does not weigh.
- [S] **A pacing test that fails on a quiet machine** (`scene.md`): `frames_that_keep_up_but_for_one_in_eight_are_shown_at_every_refresh_where_the_queue_is_let_fill`
  failed two of eight runs with nothing beside it, with every picture held for one refresh as asked and some twenty not shown in their place. Not looked into.
- [M] **A picture held back until its turn** (`scene.md`): frames held for two refreshes come one early or late where the card takes 12 to
  24 ms by turns, as nothing holds a finished picture back. Beside a capture 71 to 73 of a hundred were shown for as long as held.
- [S] **Broken input, run long** (`fuzzing.md`). Twelve of the asset crate's targets have had five minutes each and found nothing
  more; the rest, the editor's among them, have had the gate's second and whatever they were written with. Run all for ten minutes,
  on a machine nothing else is building or drawing on, since they take every core.
- [S] **A crash on purpose waits for the system** (`fuzzing.md`): `a_stack_that_overflows_is_found_though_the_process_ends` was once asleep for its whole 20 s beside other work, where it takes half a second. Each of its crashes is handed to the system's
  service for core dumps, which is likely what it waited for; a process that asks for no core dump would tell.
- [M] **Benchmarks against a machine-local baseline**, timed on Wayland through presentation
  feedback rather than by leaving it.
- [S · deferred: an NVIDIA card] **Reflex, tried** (`render.md`, *Latency*). It is built from the registry and held by
  tests of its order alone. On an NVIDIA card: validation silent with it on and off, `laurus <scene> --frames 600` with
  `--latency low` and `usual` on a light scene and on one the device is bound by, with tearing and without, and whether its
  sleep with the present wait beside it does better than its sleep alone.
- [S] **Particles through XeSS and DLSS** (`particles.md`): `campfire` played with each on a machine that has it, looked at
  for smears and ghosts. Both are handed the depth and motion FSR and ours are, which show none.
- [S] **Git against real remotes** (`git.md`): pull and push are held against a bare repository on disk and over plain
  HTTP against `git http-backend` served by the test; over SSH and HTTPS to a real host, with the person's agent, a
  certificate checked against the system's roots and a credential helper asked, they have not been tried.
- [S] **A film with super-resolution among the fixtures** (`video.md`): there is none, since rav1d ended the process on one in a
  debug build, by a check that is now off (`build.md`).
- [S] **A test of a paused film that counts its sleeps** (`video.md`): `films::tests::a_paused_video_holds_its_place_and_its_sound_and_one_played_out_is_over` waits for the decoder's thread a fixed number of times and failed once on a loaded machine.
- [S] **What a film playing costs a frame** (`video.md`): stills a second and the processor's share were measured, the frame time of
  a game beside a film decoded on the card was not.
- [S] **A video in a real window** (`video.md`): films are tested hosted; one played on the desktop with PipeWire's sound,
  for the picture following the sound by eye and ear.
- [S] **Latency on a real display.** The figures in `render.md` are of the hosted compositor at 60 Hz; the same with
  `--frames` on the desktop's own output, at its own refresh, where a light frame was seen about 75 ms after it was begun
  before the queue was kept short.

- [S] **A session heard with Orca** (`accessibility.md`): what is told to a reader is read by a test over a bus of its own; a real
  window has not been listened to, in a language that runs right or one that runs left.

## Tools and plumbing

- [S] **Scratch folders emptied before they are used**: about a hundred test files name one by the process id and a counter and
  never empty it, so where ids come round a test meets what an earlier run left, as one of `xtask` did before it emptied its own
  (`rust-style.md`, *Tests*). Left: the same in every other crate, by one way of making them, and leftovers under `target/tmp` freed.
- [M · deferred: a self-hosted runner] **The suites CI skips, run in CI**: a runner of our own with a GPU,
  `kwin_wayland` and PipeWire, so the tests behind `LAURUS_GPU`, `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND` and `LAURUS_HOSTED_READER`
  run on every push as the hosted job runs the rest (`build.md`, *CI*).
- [S · deferred: a Windows backend] **The cross-check**: `cargo xwin` over the workspace as a
  step of the gate.
