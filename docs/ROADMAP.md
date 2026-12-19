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
- [L · 0.1.0] **The frame on time.** The live picture is right (`render.md`, *Reconstruction*)
  and late: at 1920x1080 the development machine takes 12 ms over Crytek's Sponza, 23 over
  Intel's and 32 over Bistro, two thirds of it in rays. Left: tracing fewer pixels than are
  shown, with `resolved` gathering the difference from the jitter; then a governor that moves the
  traced size and the `Turns` by the time the device took.
- [S · 0.1.0] **Cloth where it has just come into view.** A heavily woven curtain sparkles for the
  first dozen frames after it is uncovered: the filter asks its neighbours for the same shading
  normal and finds none.
- [L · 0.1.0] **Three sample scenes, lit.** Amazon Lumberyard Bistro, Intel's new Sponza and
  Crytek's Sponza, each imported, lit with a sun, a sky and its own lamps in photometric units,
  with a camera placed, and opened by name from the `laurus` command. The scenes are large and
  licensed on their own terms, so they are fetched into a folder outside the tree and never
  committed. Both Sponzas are on the development machine already, in hans's fixtures.
