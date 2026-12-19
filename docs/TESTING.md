# Testing

Proof and plumbing that do not exist yet. `ROADMAP.md` explains the entries.

## Harnesses

- [L] **A GPU harness.** Headless frames under validation and synchronization validation with
  waivers keyed by message id; a fixed clock, seeded noise and a camera path indexed by frame,
  so two runs differ only by what the driver does. Pictures are compared against references
  made on the machine running the test, with a stated noise floor: committed golden images
  are settled against (`CLAUDE.md`). The accumulating reference renderer is the ground truth a
  real-time frame is scored against.
- [M] **A hosted compositor that is driven and read.** Window tests open in a hosted
  `kwin_wayland --virtual` (`platform.md`), but nothing there presses a key, moves the
  pointer, resizes or closes the window, or reads the screen back: the event paths for those
  are held only by the tables beneath them. A small client of KWin's fake-input protocol, as
  resonate's drag driver is, a script that resizes and closes, and a screen capture.
- [M] **Colour, checked end to end.** The test pattern's encoded pixels compared with what
  `laurus-color` predicts for the surface's description, in a hosted compositor with and
  without colour management. What the display then emits needs an instrument.
- [L · blocked: a colorimeter] **Colour measured off the glass**, on an SDR, a wide-gamut and
  an HDR display.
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
- [S] **Suite gates for the outside world.** A test needing a GPU, a compositor or a sound
  server skips without it, and a variable of its suite makes the skip a failure; the first
  such test brings the first variable, and a check that each is documented.
- [S] **`cargo xtask check --changed`**, narrowing lint and test to the crates a change
  reaches, once the workspace is slow enough to want it.
- [M] **Sweeping build folders**, once worktrees and profiles multiply them.
- [S · blocked: a Windows backend] **The cross-check**: `cargo xwin` over the workspace as a
  step of the gate.
