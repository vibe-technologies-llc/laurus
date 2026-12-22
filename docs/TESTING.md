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
- [L · blocked: a colorimeter] **Colour measured off the glass**, on an SDR, a wide-gamut and
  an HDR display.
- [M] **Detail that can be held to a number.** A camera path flown through a dense scene,
  scored three ways: the picture's change between neighbouring frames stays under a bound
  where a pop would break it; the rasterized and the traced silhouettes disagree by no more
  than the errors allow; and frame time is reported in percentiles.
- [S] **A lamp's shadow with holes in it.** Leaves and fences are drawn into a lamp's map by a pipeline of their own
  (`render.md`), and no test lights a floor through a cut-out to hold it.
- [S] **More runs of clusters than there is room for** (`render.md`, *Drawn by clusters*): a pass then draws whole pages at their
  finest. It was seen to work with the room made small by hand, and no test holds it.
- [S] **A fuzzed input is timed by the clock on the wall** (`fuzzing.md`), so on a machine with much else to do a sound one is
  said to hang: `a_stack_that_overflows_is_found_though_the_process_ends` failed so once in a full run and passes alone. The
  time its process had on a processor would tell the two apart.
- [S] **Broken input, run long** (`fuzzing.md`). Twelve of the asset crate's targets have had five minutes each and found nothing
  more; the rest, the editor's among them, have had the gate's second and whatever they were written with. Run all for ten minutes,
  on a machine nothing else is building or drawing on, since they take every core.
- [M] **Benchmarks against a machine-local baseline**, timed on Wayland through presentation
  feedback rather than by leaving it.
- [S · blocked: an NVIDIA card] **Reflex, tried** (`render.md`, *Latency*). It is built from the registry and held by
  tests of its order alone. On an NVIDIA card: validation silent with it on and off, `laurus <scene> --frames 600` with
  `--latency low` and `usual` on a light scene and on one the device is bound by, with tearing and without, and whether its
  sleep with the present wait beside it does better than its sleep alone.
- [S] **Headphones heard after the default moves, under load.** With the machine six times oversubscribed, laurus-pipewire's
  `heard::headphones_bring_both_ears_what_is_at_the_side_while_it_goes_on_playing` fails about one run in fifteen: after the
  default sink moves, what is heard keeps the mix of the sink before (a headphone mix on `two`, a speaker mix on `headset`)
  for the whole twenty seconds the test waits, while the server already names the new default. Its recordings now wait for
  their sound, which is what failed most (an empty recording read after a fixed 0.6 s). Not found: whether the sink's `Room`
  misses a change of `default.audio.sink` or WirePlumber does.
- [S] **Particles through XeSS and DLSS** (`particles.md`): `campfire` played with each on a machine that has it, looked at
  for smears and ghosts. Both are handed the depth and motion FSR and ours are, which show none.
- [S] **Git against real remotes** (`git.md`): pull and push are held against a bare repository on disk and over plain
  HTTP against `git http-backend` served by the test; over SSH and HTTPS to a real host, with the person's agent, a
  certificate checked against the system's roots and a credential helper asked, they have not been tried.
- [S] **Super-resolution under rav1d in a debug build** (`video.md`): its own check of overlaps in `cdef` panics in a thread that
  cannot unwind and ends the process, on sound films, so no such film is among the fixtures. A release build is not known to.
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

- [M · blocked: a self-hosted runner] **The suites CI skips, run in CI**: a runner of our own with a GPU,
  `kwin_wayland` and PipeWire, so the tests behind `LAURUS_GPU`, `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND` and `LAURUS_HOSTED_READER`
  run on every push as the hosted job runs the rest (`build.md`, *CI*).
- [S · blocked: a Windows backend] **The cross-check**: `cargo xwin` over the workspace as a
  step of the gate.
