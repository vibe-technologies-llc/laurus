---
paths:
  - "crates/laurus-platform/**"
  - "crates/laurus-wayland/**"
  - "crates/laurus-input/**"
  - "crates/laurus-audio/**"
  - "crates/laurus-pipewire/**"
---

# Platform

Nothing here is built yet; these are the decisions the first code is written against.

## The seam

- **`laurus-platform` is vocabulary and contracts, with no backend in it**: a window, its
  surface handles, the events it delivers, the description of the display it is on
  (`color.md`), and the traits a backend fills. `laurus-audio` is the same for sound.
- **A backend is a crate of its own, empty off its system**: `laurus-wayland` and
  `laurus-pipewire` on Linux, their Windows counterparts later. Every module of one is
  compiled for its system alone, so the workspace builds everywhere.
- **Only `laurus-runtime` names a backend**, in one place. The renderer, the editor and a
  game see the seam, so a test can drive them with a backend that opens nothing.
- **The engine owns its event loop.** A frame is paced by the renderer and the compositor's
  feedback, not by a toolkit's callback.

## Wayland

- **Laurus is a native Wayland client**, written on `wayland-client` and `wayland-protocols`.
  There is no winit and no X11 path: colour management, presentation feedback, fractional
  scale and pointer capture are protocols the engine must speak itself, and an abstraction
  made for every platform hides exactly those. A Wayland session is required on Linux.
- **libwayland stays underneath** (`wayland-client`'s system backend). A Vulkan surface is
  created from libwayland's own display and surface pointers, and the driver calls libwayland
  on them, so the pure-Rust wire implementation cannot be used while presentation goes through
  the Vulkan swapchain (`dependencies.md`).
- **A protocol the compositor lacks costs the feature it carries, never the window.** The core
  (`wl_compositor`, `xdg_wm_base`, `wl_seat`) is required; everything else is bound when
  offered and its absence is reported once, by name, with what is lost. Colour management is
  the case that matters most (`color.md`).
- **The surface's size is the compositor's to say.** Fractional scale and the viewport decide
  the buffer's size in pixels; nothing rounds a scale to an integer or assumes one.
- **A game takes the pointer through the protocols for it** (relative motion and a constraint)
  and gives it back when focus leaves, never by warping.

## Sound

- **A native PipeWire client**, not PulseAudio or ALSA compatibility, as a sink behind
  `laurus-audio`. Which client library is open work: the pure-Rust one is tried before the
  binding to the C library (`dependencies.md`).
- **The sound callback is a real-time thread**: it takes no lock, allocates nothing and waits
  on nothing.

## Windows

Promised, not started. It arrives as backends filling the same two seams and nothing above
them changes. Until then, **a Linux-only assumption does not leave a backend crate**: a path,
a protocol name, a file descriptor or a system call in `laurus-platform`, `laurus-render` or
`laurus-runtime` is a defect. Once a Windows backend exists the workspace is cross-checked
from Linux before each push.
