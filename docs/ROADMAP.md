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

- [L · 0.1.0] **The frame graph, further.** A frame is declared as a graph, planned and recorded
  through `laurus-vk`, with passes that fill, rasterize, compute, build the top structure and
  read back (`render.md`). Left: state per subresource, for mip chains; and passes on a second
  queue, with the dependency carried on a timeline, so acceleration-structure builds can leave
  the main queue without a second graph. A `Load` waits for what it copied; streaming needs one
  that is asked whether it has landed instead, and a heap that grows.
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
- [L · 0.1.0] **Three sample scenes, lit.** Amazon Lumberyard Bistro, Intel's new Sponza and
  Crytek's Sponza, each imported, lit with a sun, a sky and its own lamps in photometric units,
  with a camera placed, and opened by name from the `laurus` command. The scenes are large and
  licensed on their own terms, so they are fetched into a folder outside the tree and never
  committed. Both Sponzas are on the development machine already, in hans's fixtures.
