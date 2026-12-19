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
- [S] **A graph that fails while it holds a frame.** A graph that is wrong presents the frame it
  was lent cleared and then returns the error (`render.md`); the refusals are tested off screen,
  where no frame is held, and nothing drives one through a window. A test in the hosted
  compositor that runs such a graph and sees the window stay on screen and the next frame
  arrive.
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
  than the errors allow; and frame time is reported in percentiles with the governor on,
  against a budget.
- [M] **Mesh optimization that proves it changed nothing it should not.** For a set of
  source meshes: the optimized surface stays within the stated error of the source, every
  index is in range and no triangle is degenerate, a second cook gives the same bytes, and a
  mesh that forbids lossy steps comes out with its vertices exactly where they were.
- [M] **A scenario harness for gameplay.** A scripted session (input tape, expected world
  state) run headless. Hans recorded that nothing proved the half of the engine that was not
  the renderer.
- [M] **The packed build is run.** A cooked, packed sample game started and driven for a few
  frames as part of the checks; hans never ran one.
- [M] **Fuzz targets for every decoder** of stored or received data, from the format header
  on, runnable inside the gate at a small budget.
- [M] **Benchmarks against a machine-local baseline**, timed on Wayland through presentation
  feedback rather than by leaving it.

## Tools and plumbing

- [S] **A skill for running the engine in the live session.** An agent's shell does not
  inherit the desktop session; the environment (`WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`) can be
  read from the running session's processes, as resonate's `run-ui` skill does. Written when
  there is a window to open.
- [S] **Suite gates, checked.** A test that needs a GPU or a compositor fails without one,
  and a variable passes over it (`render.md`, `platform.md`). Left: the same for a sound
  server when its first test lands, and a check that every such variable a test reads is one
  the readme documents.
- [S] **`cargo xtask check --changed`**, narrowing lint and test to the crates a change
  reaches, once the workspace is slow enough to want it.
- [M] **Sweeping build folders**, once worktrees and profiles multiply them.
- [S · blocked: a Windows backend] **The cross-check**: `cargo xwin` over the workspace as a
  step of the gate.
