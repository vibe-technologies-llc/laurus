# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Open decisions

Each is taken when the work it belongs to starts, and recorded with its reason in
`.claude/rules/dependencies.md`: hans never wrote down why it chose rhai or Jolt.

- [S] **Compression of cooked data.** A pure-Rust codec is tried first; hans stayed on the C
  zstd and listed it as a defect.

## Rendering

- [M] **Vulkan 1.4, further.** The baseline is 1.4 with dynamic rendering, synchronization2 and timelines, and the
  rest of the layer is older than that. To be weighed and measured: push descriptors in place of the pools a
  flight starts over, what maintenance5 and maintenance6 make shorter, textures copied in by the processor
  without staging, and a cache of pipelines on the disk; `ash` carries the headers of 1.3.281, which is
  where it starts.
- [S] **Holes closed in memory.** Blocks that are mostly empty keep their size until the last thing
  in them goes (`render.md`). What is live in them can be moved as textures are made coarser, by a
  copy into another slot.
- [M] **A floating-point swapchain.** A compositor that prefers extended linear light is
  answered with gamma 2.2 in ten bits (`color.md`). Half-float images in the pass-through colour
  space carry it as asked, and values past one with it; to decide then whether it is also the
  better carrier of PQ.
- [L] **The frame graph, further.** It sorts passes, drops those nothing needs, derives every barrier and shares an image
  between pictures of one shape (`render.md`). Left, the first two before anything asks for the rest: memory shared
  between things of different shapes that are never alive at once, pictures, records and structures alike, which is
  shared today only where size and format are the same; an order that puts work between a writer and who waits for it, where
  the order of declaration breaks every tie; state per subresource, for a pass that makes mip chains; and passes on the
  second queue, which loads already have to themselves, so work inside a frame can overlap its drawing.
- [M] **The shader build, further.** Debug information in debug builds and optimisation in
  release, parameter blocks, half-precision fields mirrored, variants chosen by
  specialisation, and reloading a changed shader in the editor without a rebuild.
- [M] **FSR 4, further** (`upscaling.md`). Left: carrying AMD's libraries with an exported game, which their
  licence allows with its notice beside them; telling the upscaler where a reflection or glass moves apart from
  its surface, by a mask; thin wires, which neither upscaler holds together at half of each side; and frame
  generation, whose 4.0.2 crashed Mesa 26.2.5 in pipeline creation and is to be tried again.
- [L] **Reuse and reconstruction worth the name.** Reservoir reuse in space and time for
  direct and indirect light, a denoiser built for it, and a ray-reconstruction path if one
  becomes available on Vulkan: FidelityFX SDK 2.4 ships its ray regeneration for Direct3D 12
  alone, and hans noted `ffx_denoiser.h` as the interface to bind when a Vulkan one exists.
- [L] **A material model for photorealism.** Layered surfaces (coat, sheen, transmission,
  subsurface), hair and cloth, measured against a reference, each a Slang implementation of
  one interface.
- [M] **Clouds, further** (`render.md`). Left: a second, thin layer high up; clouds lit from beneath once the sun is
  under the horizon, whose light is now never taken to stand lower than a steepness of 0.1; what a cloud takes of a
  lamp's light where the ray between them crosses the layer; and a scene of `scenes/` that has clouds.
- [M] **Smoke and mist, further** (`render.md`). Left: an uneven murk that drifts, since it is even and stands still;
  more than sixteen in a frame, chosen by what is seen and not only by what is near; and less grain in the dark parts
  of a smoky room while one walks, where history is heeded for few frames.
- [M] **The shadow of a mountain and of a cloud on the air before it**: shafts of light at dusk and dawn and through
  gaps in the clouds. The haze before the eye is lit as if nothing stood in the sun's way.
- [M] **Light of lamps that is lost live**: what comes back off the pool of a lamp or the spot of a tight beam is
  weaker than in the reference, and a floor seen straight down through a very narrow view is darker.
- [S] **The sky by night, further**: single stars in still water and in mirrors, which show their mean; seas on the
  moon's face, and the light of the earth on its dark side; and a fog that follows the curve of the ground, since a
  flat one covers the horizon seen from the edge of the air.
- [M] **Leaves lit by the sky alone** are darker live than in the reference: 0.76 of it at dusk, 0.79 under stars and
  0.88 under a moon.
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
- [M] **Frame pacing on Wayland.** Each picture says when it was seen (`platform.md`). Left: the fifo and commit-timing protocols,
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
- [M] **Plants, further** (`plants.md`). Left: a box to strew in for what has no terrain; grass
  that bends under who treads on it; rays and sweeps of a script that meet a trunk nothing moves near; and thick
  growth that costs fewer rays.
- [S · 0.1.0] **Strokes that never hold a frame up** (`terrain.md`). The renderer's table of materials is sent with a
  wait for the graphics card whenever a parcel is taken in: 70 to 180 ms of a stroke while the card is busy, and
  as much of anything else that streams. A brush of 400 m cuts 60 tiles anew, each with builds and waits of its own,
  where the nearest could be shown first; and a picture is encoded and written within the frame that saves it.
- [M] **Terrain, further.** A terrain is one picture held whole (`terrain.md`). Left: several side by side that meet without a seam, each a region; stones
  and ledges that stand out of it by the relief of its covers; and roads and river beds laid into it.

## Level of detail

Detail is chosen every frame from what the view can resolve, never authored as a switch at a
distance. One system decides it for everything the frame pays for, by the error it shows and never by the
clock: nothing is made coarser to keep a frame on time (`render.md`).

- [L] **Dynamic detail for geometry.** A mesh is cooked into a hierarchy of clusters: groups
  of triangles simplified together with their shared borders locked, so two neighbours drawn
  at different levels still meet without a crack. Each frame the GPU cuts through the
  hierarchy, cluster by cluster, taking the coarsest whose error projects to under a pixel
  for that view, so detail follows distance, field of view and resolution with no level per
  object, no popping and nothing to cross-fade. Hans picked one level a mesh by screen
  coverage on the CPU, hid the swap with a ghost that was rasterized but never traced, and
  refused a level past 32 767 clusters; here the count is not a limit a mesh can meet. The
  cook cuts meshes into clumps where the hierarchy will be built (`asset.md`). To decide: the simplifier and
  the cluster builder; `meshoptimizer-rs`, in pure Rust, is weighed first.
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
- [M] **Meshes tidied, further** (`asset.md`). Left: corners kept smaller, whose coordinates are still eight whole
  bytes of twenty and whose indices are always of 32 bits; what is made lighter as it is loaded (`Mesh::lighter`,
  `Model::as_one_thing`) ordered and clumped too; and, with the first step that loses anything, its error stated
  per asset and an asset that can forbid it.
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
- [S] **Motion in the editor, further** (`motion.md`): a layer looked at, where only the clip of the model itself is
  played; a mark set from the moment a motion is held at, where the clip of the motion is shown and not that of the
  mark; and feet on the ground, which an edited world has none of that is solid.
- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · blocked: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **Joints, further** (`physics.md`): a socket that swings only so far, a hinge that closes by itself, and
  joints and the reach of solids drawn in the editor's viewport, which shows only where they stand.
- [S] **A walk that does more, further** (`physics.md`): a save made on a ladder that comes back holding it; something
  loose, as a raft, climbed onto out of the water; and a `fluid` in the lake of `valley`, which is walked through on
  its bed.
- [L] **Networking**: an authoritative server with replication, encrypted and authenticated
  from the first packet (hans shipped neither).

## Interface

- [S] **Letters on the screen for who has a pad**, to type into a box with (`interface.md`).
- [S] **Boxes to type in, further** (`interface.md`): what was chosen last pasted by the middle button.
- [S] **Panels chosen by a click in the editor's viewport** and outlined there, and words shown larger
  as a person asks for it.
- [S] **Sliders, ticks and buttons that shine**, as panels, words and pictures do, and a picker in the editor for
  colours outside of BT.709.

## Scripting

- [S] **Parts of the scene as a whole for a script to ask for**, by a name of their own.
- [S] **The pointer held for a script**: one that asks for `Pointer` hears its push (`script.md`) and cannot keep it
  in the window while one looks around by it.
- [S] **What a scene's scripts ask for in `laurus bindings`**, which prints the engine's own and the
  project's: it opens no scene, so it does not know what `asks` adds.

## Editor

- [M] **The frame graph, seen.** A pane that draws the graph a frame ran as it was planned: passes in their order with
  what each reads and writes, which were dropped and why, the barriers between them, how long each picture and buffer
  lives and which share an image, what each weighs, what is kept for the next frame, and what the device took over each pass,
  which the Costs pane lists alone (`editor.md`). A pass or a picture chosen there is shown, the picture as it was right after
  that pass. The planner hands it over as plain data, so `laurus capture` can write the same to a file and a test can hold a
  frame to it; asked for only while the pane is open, so a frame nobody looks into pays nothing.
- [S] **How many rays each pixel cast**, beside what a frame cost in the editor (`editor.md`); no shader counts them yet.
- [S] **An id that changes, followed further** (`editor.md`): into other scenes that place this one as a prefab, and into
  saved games.
- [S] **Things a game made without an id, kept** in the scene as those with one are.
- [S] **A project's new keys heard at once**: the Controls page shows them after the scene is played or opened again.
- [M] **More than one view** of the scene at once, each an eye of its own.

## Input

- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [S] **Pads that claim a gamepad's buttons in the wrong order.** The kernel takes them for known, so they are
  not offered for naming and `pads.toml` does not reach them.
- [M] **A pad each** for several people at one screen: all the pads there are make one person's today.
- [S] **Files dropped on the window** from a file manager, as a model brought into the scene; the
  data device that carries text already is the protocol for it.
- [S] **Input methods, further** (`platform.md`): the text around the caret told to them, so one can take letters back
  there; and one tried for real, since the tests have a compositor without any.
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
