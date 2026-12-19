# Roadmap

Open work only. `Next` is below; the rest is split by kind into the files beside this one, each
of `## Category` headings of `- Item` bullets, most to least important within a category.

| File | Holds |
|---|---|
| [FEATURES.md](FEATURES.md) | what is not built, and the decisions that are still open |
| [TESTING.md](TESTING.md) | proof and plumbing: harnesses, tools, what cannot be checked yet |

A file for defects and one for cost join them when there is shipped behaviour to be wrong or
slow. An entry is cut when it lands, never ticked; what it established goes into
`.claude/rules/`, and what it left over becomes an entry of its own.

## Reading an entry

`- [M · 0.1.0] text` or `- [L · blocked: a Windows machine] text`: complexity first, then the
release the entry is aimed at, then the blocker when there is one. An entry with no release is
not scheduled yet.

| Complexity | Meaning |
|---|---|
| `S` | one function or file, a test beside it |
| `M` | several modules of one crate, or a design choice inside it |
| `L` | several crates, a stored format, a new subsystem or open-ended work |

Each entry says what is to be built, then what is already known about it: a decision taken, a
fact measured on the development machine (an RX 9070 XT on RADV, KWin 6.8 on Wayland), or what
hans (`~/workspace/hans`, the earlier engine) learnt the hard way.

## Next

Chosen for 0.1.0, in the order they depend on each other: a path-traced frame of an imported
scene, in a window whose colour is right.

- [M · 0.1.0] **A window on Wayland.** The platform seam's first contracts and the Wayland
  client behind them: a toplevel that resizes and closes, fractional scale through the
  viewport, keyboard and pointer events delivered through the seam, the engine owning the
  loop. To decide here: the keyboard-map library (the pure-Rust `xkbcommon-rs` is tried before
  the binding to libxkbcommon), and decorations (the compositor's where it offers them, as KWin
  does; a title bar of our own where it does not, as on GNOME). `platform.md`.
- [L · 0.1.0] **The Vulkan device, in `laurus-vk`.** Instance, device choice, queues, memory,
  a swapchain, all behind the safe API that keeps `unsafe` in the one crate. A device without
  ray tracing is refused with an error naming each missing extension and feature. Validation
  and synchronization validation on in debug builds. To decide here: where `ash` comes from.
  The published 0.38.0 carries Vulkan 1.3.281 headers; hans pinned a git revision for 1.4 and
  then had to vendor a patched allocator to match it. `render.md`.
- [L · 0.1.0] **Colour-managed presentation.** The arithmetic in `laurus-color` (primaries,
  derived matrices, transfer functions, tested against published values), the surface's image
  description set through the colour-management protocol, the output's preferred description
  read and followed as it changes, and a calibrated test pattern to see it by: primaries at
  the gamut edge, a luminance ramp past reference white, a neutral grey scale. To prove first:
  that under the pass-through colour space the Vulkan driver attaches no colour object of its
  own to the surface (RADV offers pass-through on every format here; the behaviour is assumed
  from the protocol allowing one object a surface). To decide: the encoding, 10-bit PQ in
  BT.2020 or half-float extended linear, by what the preferred description asks for. Without
  the protocol, sRGB and one report of why. `color.md`.
- [M · 0.1.0] **The Slang build step.** `laurus-shader` runs `slangc` from a build script,
  writes SPIR-V and the reflection beside it, and generates the Rust mirror of every shared
  struct. A missing `slangc` is an error with its remedy (the `shader-slang` package; it is not
  installed on the development machine yet). Shader constants for colour come out of
  `laurus-color`. `render.md`.
- [L · 0.1.0] **The frame graph.** Passes declare what they read and write; order, barriers,
  lifetimes, transient reuse and the queue follow. State is tracked per subresource and across
  queues from the start, so acceleration-structure builds can leave the main queue without a
  second graph. Objects replaced mid-frame are retired, not dropped. `render.md`.
- [L · 0.1.0] **A G-buffer of an imported scene.** glTF read by a pure-Rust loader into
  GPU-ready resources through the renderer's own seam; a visibility pass; the deferred
  texturing pass that fills the G-buffer. Textures have global bindless handles (hans gave
  each material a run of descriptor slots), vertices are quantised (hans used 64 bytes each),
  and every colour texture is tagged and converted once. Reverse depth, infinite far plane.
- [L · 0.1.0] **Path-traced lighting.** Bottom-level structures built and compacted, a
  top-level structure that follows every instance each frame, then rays from the G-buffer for
  direct light, shadows and bounces, with emissive surfaces and a sky. First an accumulating
  reference mode that converges on a still view and is the ground truth later work is compared
  to; then reuse across pixels and frames, and a denoiser. Hans stopped at per-pixel
  resampling with a variance-guided filter and sampled hit textures at one fixed level; here
  rays carry a footprint so the right texture level is read.
- [M · 0.1.0] **Display mapping.** Exposure, then the operator that maps luminance into the
  display's range without shifting hue and compresses colour toward its primaries, then the
  encoding the surface declared. One path for SDR and HDR. `color.md`.
