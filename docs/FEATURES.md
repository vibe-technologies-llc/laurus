# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Open decisions

Each is taken when the work it belongs to starts, and recorded with its reason in
`.claude/rules/dependencies.md`: hans never wrote down why it chose rhai or Jolt.

- [S] **The PipeWire client.** `pipewire-native`, a pure-Rust client, against `pipewire`, the
  binding to the C library that resonate uses. Decided by whether the pure one holds a
  real-time stream without dropouts.
- [S] **Compression of cooked data.** A pure-Rust codec is tried first; hans stayed on the C
  zstd and listed it as a defect.

## Rendering

- [S] **Holes closed in memory.** Blocks that are mostly empty keep their size until the last thing
  in them goes (`render.md`). What is live in them can be moved as textures are made coarser, by a
  copy into another slot.
- [M] **A floating-point swapchain.** A compositor that prefers extended linear light is
  answered with gamma 2.2 in ten bits (`color.md`). Half-float images in the pass-through colour
  space carry it as asked, and values past one with it; to decide then whether it is also the
  better carrier of PQ.
- [M] **The frame graph, further.** State per subresource, for a pass that makes mip chains; and
  passes of a graph on the second queue, which loads already have to themselves (`render.md`), so
  work inside a frame can overlap its drawing. Nothing needs either yet.
- [M] **The shader build, further.** Debug information in debug builds and optimisation in
  release, parameter blocks, half-precision fields mirrored, variants chosen by
  specialisation, and reloading a changed shader in the editor without a rebuild.
- [L] **Upscaling with FSR 4.1.2, on Linux through a PE translation layer.** AMD ships its
  upscaler only as signed Windows DLLs, with no Linux library and no source for the model, so
  the path traced frame is upscaled by running those DLLs as they are. As hans does: load the
  signed FidelityFX SDK images in-process on x86-64 Linux by mapping and relocating the PE
  image, binding its imports to shims of the Windows runtime it expects, giving every thread
  that calls in a thread environment block, and bridging its Vulkan calls across the calling
  convention, with nothing of AMD's patched; on Windows the same DLLs load directly. What it
  needs here: an upscaler seam in the renderer, placed after reconstruction; the device
  features FSR 4 asks for (cooperative matrices, 8-bit floats and their kin) enabled whole or
  not at all; a loader crate that is a second `unsafe` exception, to be approved when it
  starts. What hans learnt: every image is loaded by full path against a pinned SHA-256,
  effect DLLs included; the version is asked of the device after it exists, where SDK 2.4.0
  offers an RX 9070 on RADV 4.1.2; an image view the runtime destroys must outlive the frames
  in flight; validation raised inside the vendor's code is attributed and demoted by a table,
  never waived wholesale; frame generation 4.0.2 crashed Mesa 26.2.5 in pipeline creation and
  is to be tried again.
- [L] **Reuse and reconstruction worth the name.** Reservoir reuse in space and time for
  direct and indirect light, a denoiser built for it, and a ray-reconstruction path if one
  becomes available on Vulkan: FidelityFX SDK 2.4 ships its ray regeneration for Direct3D 12
  alone, and hans noted `ffx_denoiser.h` as the interface to bind when a Vulkan one exists.
- [L] **A material model for photorealism.** Layered surfaces (coat, sheen, transmission,
  subsurface), hair and cloth, measured against a reference, each a Slang implementation of
  one interface.
- [L] **Atmosphere and volumes.** The sky is physical and seen from the ground, and fog is a
  medium the paths pass through (`render.md`). Left: the clear air between the eye and what it
  looks at, an eye that climbs, clouds, and smoke and fog that fill a place of their own rather
  than the whole world; a moon and stars for a night that is not black.
- [M] **Refraction, further.** Solids bend and absorb (`render.md`). Left: light gathered into
  bright patches by glass and water, which shadow rays pass straight through; a solid inside
  another, a drink in a glass, bent by what they share; textures of transmission and
  thickness; and the colours of a prism.
- [M] **Water, further** (`water.md`). Left: waves that rise and fall at a shore and against what stands in
  the water, foam where they break, wakes and rings from what moves in it; rivers, which run down; bodies
  that ride the waves; and patches of wind on it.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [M] **Meshes that deform, further.** Skinned meshes are bent on the GPU and their structures
  refitted (`render.md`). Left: shapes blended into each other (glTF's morph targets), glowing
  triangles of a bent mesh weighed by the area they have now rather than at rest, and volume kept
  where a joint twists, by dual quaternions or a corrective shape.
- [M] **Mesh shaders for the visibility pass**, optional and probed.
- [M] **Frame pacing on Wayland.** Each picture says when it was seen and the governor keeps to
  the display's refresh (`platform.md`, `render.md`). Left: the fifo and commit-timing protocols,
  so a frame that takes two refreshes is shown at an even two; motion stepped by when a picture
  will be seen rather than by when it was begun; tearing where asked for. Hans timed its
  benchmarks under X11 because Wayland paced to the refresh; here Wayland is the only path and
  must be measurable.
- [S] **Latency.** The present-wait and vendor anti-lag paths.

## World and scale

Laurus is for open worlds. These are what "a frame's cost follows what is seen" asks for.

- [L] **Streaming acceleration structures.** Builds and compactions on a second queue under a
  per-frame budget, a top-level structure over what is near enough to matter, coarse stand-ins
  beyond it.
- [L] **Texture streaming.** What does not fit sheds its finest levels, every texture alike
  (`render.md`). Left: mip tails first and the rest as it is wanted, by feedback from what rays and
  pixels actually sampled; levels brought back when there is room again; and a cooked texture read
  a level at a time.
- [M] **Regions, further.** Contents come and go as one nears them (`regions.md`). Left: a scene cut into
  regions by the editor, by a grid or by what is chosen, and their reach shown in the view; a
  budget of memory that goes before a reach does; and regions that come sooner the way one is going.
- [M · 0.1.0] **Light through leaves.** A leaf or a blade of grass against the sun glows, and is dark here: a share of
  the light that lands on one side must leave by the other, in the paths and in what is remembered of
  them.
- [M · 0.1.0] **Trunks one cannot walk through**: what is strewn and large enough to stop a person is solid around
  who walks and what rolls, and not as bodies a million.
- [M] **Plants, further** (`plants.md`). Left: painting them in the editor; a box to strew in for what has no terrain; grass
  that bends under who treads on it; and thick growth that costs fewer rays.
- [L · 0.1.0] **Shaping terrain in the editor**: raising, smoothing and flattening it with a brush, and painting
  its covers and what is strewn over it.
- [M] **Terrain, further.** A terrain is one picture held whole (`terrain.md`). Left: several side by side that meet without a seam, each a region; stones
  and ledges that stand out of it by the relief of its covers; and roads and river beds laid into it.

## Level of detail

Detail is chosen every frame from what the view can resolve, never authored as a switch at a
distance. One system decides it for everything the frame pays for, and one governor spends it.

- [L] **Dynamic detail for geometry.** A mesh is cooked into a hierarchy of clusters: groups
  of triangles simplified together with their shared borders locked, so two neighbours drawn
  at different levels still meet without a crack. Each frame the GPU cuts through the
  hierarchy, cluster by cluster, taking the coarsest whose error projects to under a pixel
  for that view, so detail follows distance, field of view and resolution with no level per
  object, no popping and nothing to cross-fade. Hans picked one level a mesh by screen
  coverage on the CPU, hid the swap with a ghost that was rasterized but never traced, and
  refused a level past 32 767 clusters; here the count is not a limit a mesh can meet. To
  decide: the simplifier and the cluster builder, a pure-Rust one tried before the C++
  library hans used.
- [L] **Detail the rays agree with.** An acceleration structure cannot follow a cut that
  changes per cluster per frame, so the traced world keeps a cut of its own: coarser, chosen
  per instance with hysteresis, rebuilt under the streaming budget. The distance between the
  surface a pixel shows and the surface its rays leave from is bounded by the two errors and
  is carried into the ray's offset, so a shadow or a reflection never betrays the difference
  as self-intersection or a floating contact.
- [L] **Detail that streams.** Clusters are stored in pages; the coarsest levels of
  everything loaded stay resident so any view has something correct to draw, and finer pages
  are asked for by what the cut wanted and could not have, loaded against a memory budget
  and dropped when nothing has wanted them for a while. The cut never waits on the disk.
- [L] **Stand-ins for the far field.** A cell of the world seen from far away is one object:
  its geometry merged and simplified, its materials baked down, built by the cook in a
  hierarchy so a whole region is a handful of draws and a handful of instances to trace.
  Vegetation beyond the reach of its geometry becomes impostors lit by the same paths. A
  stand-in is derived data with its sources named, so a change to a cell rebakes it. Hans
  baked proxies and impostors a scene at a time, by hand.
- [M] **Detail per view.** Each view cuts for itself: the game's camera, every editor
  viewport, each half of a split screen, a capture for a cutscene. Hans chose a level once a
  frame for all of them.
- [M] **The same idea for what is not a triangle.** A material sheds layers and samples a
  coarser texture level by the footprint of the path that reached it; distant lights are
  gathered into fewer emitters; a skeleton far away is posed less often and with fewer bones;
  foliage and particles thin by coverage, not by a hand-set distance. Each has an error it
  can state in pixels, so one threshold governs all of them.
- [M] **Simulation that follows attention.** Entities far from every view tick less often:
  scripts, animation graphs, physics asleep or on a coarser step, with the rule that nothing
  the player can observe changes its outcome because of it.
- [M] **The governor, over everything.** It moves the traced size and the paths a pixel by the
  device's time (`render.md`). Left, as each lands: the depth of a path, the pixel error the cuts
  aim for, the work streaming may do in a frame, and the processor's own time; and a quality
  setting that is a target for it, not a switch.
- [S] **Seeing the detail.** Views that colour clusters by level and by projected error,
  show where the traced cut and the rasterized one differ, and what is resident against what
  was wanted.

## Assets

- [L] **Stored formats, further.** Cooked files have one header and a chain of steps
  (`asset.md`). Left: cooked files in chunks so they stream, and the authored text formats beyond
  the first. Hans's header had no type and one global version, and a changed component vanished
  from every scene.
- [M] **The cook, further.** Textures and models are cooked by digest into a library
  (`asset.md`). Left: sweeping out what nothing names any more, a report of what was made, and
  cooking a whole project ahead of time.
- [M] **Import, further.** glTF is read (`asset.md`). Left: morph targets, vertex colours,
  texture transforms and a second set of coordinates, sparse and compressed meshes, the other
  material extensions; images that are not glTF's with their colour tags read, and chromatic
  adaptation for a source whose white is not the working space's; fonts. Pure-Rust
  readers throughout (hans imported models through a C++ library).
- [L] **Automatic mesh optimization.** The cook optimizes every mesh with nothing authored
  and nothing to remember to run. It welds vertices that are the same and drops degenerate
  and duplicate triangles; generates the normals and tangents a source left out, tangents by
  the convention normal maps are baked in; orders indices for the vertex cache and vertices
  for fetch; quantises each attribute to the precision the mesh needs (positions on a grid
  per cluster, normals in two components, coordinates over their own range) and compresses
  the streams; orders and splits triangles so the acceleration structure built over them is
  a good one, and marks as opaque what no texture cuts out, so its rays skip the test; then
  builds the cluster hierarchy the level-of-detail system cuts through. Whatever changes the
  surface is bounded by an error in the mesh's own units, defaulted and stated per asset,
  and an asset can forbid it where a script reads its vertices. The same source cooks to the
  same bytes, and the cook reports what it removed, merged and saved. Hans stored 64 bytes a
  vertex. To decide with dynamic detail: one pure-Rust library for both, tried first.
- [M] **Automatic optimization across a scene.** Meshes that are the same by content are
  stored once and placed as instances, however many files they came from; small static
  pieces that share a material are gathered by cell; a mesh larger than a cell is split so
  it streams; faces nothing can ever see are found and dropped. Each is derived data that
  names its sources, so an edit rebuilds only what it touched.
- [M] **Texture compression, further.** Colour is BC7 in one mode, a line through each block
  (`asset.md`); a block of several hues needs the modes with partitions. High dynamic range in
  BC6H, and roughness widened where a coarse normal level has lost its spread.
- [S] **Exports, further.** `laurus export` makes a folder that runs by itself (`scene.md`). Left: the same
  from the editor; a desktop entry and an icon; the files only a script names; several packs at once,
  one over another, for what is added to a game later; and the pack compressed, once a codec is chosen.
- [S] **Reload, further.** Every file a scene names is followed as it is written (`scene.md`). Left:
  `project.toml` and `bindings.toml`; the editor's list of files, which is looked through only as a scene
  is opened; and shaders, in the editor.

## Scene and runtime

- [S] **A picture while a scene is opened**: a panel of the game's own with how far it has come, over
  the moving one the engine shows.
- [S] **Saves, further**: what a plugin holds outside parts, which it would hand over and take back by
  name; a picture beside each save; and a save written off the frame, since a large scene is compared whole.
- [S] **Animation, further** (`motion.md`): feet set on ground that is not flat, by a `reach` each and the hips let down;
  a body that turns as far as its clip turns it; skeletons that rest in other poses wearing each other's clips; and
  a layer looked at in the editor, which plays only the clip of the model itself.
- [S] **Marks, further**: ones a model brings with it, and one set from the moment a motion is held at in
  the editor, which shows the clip of the motion and not that of the mark.
- [S] **Joints, further** (`physics.md`): a socket that swings only so far, a hinge that closes by itself, and
  joints and the reach of solids drawn in the editor's viewport, which shows only where they stand.
- [S] **A walk that does more**: crouching under what is low, ladders, swimming and being blown about by a
  `fluid`, which a walker does not feel.
- [L] **Networking**: an authoritative server with replication, encrypted and authenticated
  from the first packet (hans shipped neither).

## Interface

- [S] **Labels, further** (`interface.md`): one that shrinks as it goes farther, one held to the edge of
  the screen that points at what is out of sight, and one that cannot be chosen while it is hidden.
- [S] **Boxes to type in, further** (`interface.md`): choosing a part of the text, copying and pasting, the
  input methods that languages of many signs are written with, and letters on the screen for who has a pad.
- [S] **A list without buttons gone through by keys or a stick**; only the wheel moves it today.
- [S] **Panels chosen by a click in the editor's viewport** and outlined there, and words shown larger
  as a person asks for it.
- [S] **Wide-gamut and brighter than white colours.** The ink is eight bits of BT.709.

## Scripting

- [S] **More for a script to ask for**: an axis and the pointer rather than a button alone, gamepad
  sources once there are any, parts of the scene as a whole by a name of their own.
- [S] **What a scene's scripts ask for in `laurus bindings`**, which prints the engine's own and the
  project's: it opens no scene, so it does not know what `asks` adds.

## Editor

- [S] **What a frame costs, in the editor**: how long the device took over each pass, as
  `laurus capture --times` prints it, and how many rays each pixel cast, which no shader counts yet.
- [S] **The keys of a project, in the editor**, which shows the rest of what a project says and leaves
  `bindings` to its file.
- [M] **Changes made while playing, kept.** The inspector shows the scene as it is written while it
  plays; showing what the playing world holds, and taking a value of it over into the scene, is left.
- [S] **An entity given another id**, with every place that names it following: parents, what is hung
  inside a prefab, and the scripts that ask for it by its id, which can only be pointed out.
- [M] **More than one view** of the scene at once, each an eye of its own.

## Input

- [S] **Rebinding from inside a game**: a screen that listens for the next source, says what it was
  bound to before, and writes `bindings.toml`; a file for each game, since two may ask for one action.
- [S] **Rumble**, which the kernel's event devices take as effects (`platform.md`).
- [M] **Pads the kernel has no driver for.** They come as the order their buttons are wired in, so which is
  which has to be said by the person, in a file beside the bindings, from the screen that rebinds.
- [M] **A pad each** for several people at one screen: all the pads there are make one person's today.
- [S] **Files dropped on the window** from a file manager, as a model brought into the scene; the
  data device that carries text already is the protocol for it.
- [M] **Input methods**: the text-input protocol, for what is composed outside the window, as Chinese
  and Japanese are.
- [M] **Tablets**, which a native Wayland client can finally have (hans's window library had
  no tablet events).

## Sound

- [M] **Two ears.** Headphones get the same panning as two speakers; a sink that says it is
  headphones could be given the delay, the shadow of the head and the colour of the ear.
- [S] **Opus.** Several decoders in pure Rust are published now (`symphonia-opus`,
  `symphonia-adapter-opus-rs`, `opus-rs`), all young: one is chosen by decoding the codec's own test
  vectors and by what it does with files cut short.
- [M] **Acoustics traced against the same world** the renderer traces.

## Platform

- [M] **Colour on compositors that take less.** Colour is managed only where a compositor
  takes explicit primaries and luminances, as KWin does. One that takes named primaries
  alone, or no luminances, could still be told of sRGB, Display P3 and BT.2020 pixels by
  name and of PQ by its own defaults; none is on the development machine to test against.
- [M] **Our own decorations** where the compositor offers none, as on GNOME: until then a
  window there has no title bar.
- [S] **More than one window, and more than one seat.** A window is its own connection today
  and listens to the first seat alone.
- [S] **Session niceties**: idle inhibition, activation, cursor shapes beyond the default
  arrow and a hidden cursor, fullscreen and minimum sizes, the content-type hint, an icon.
- [L · blocked: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
