# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Open decisions

Each is taken when the work it belongs to starts, and recorded with its reason in
`.claude/rules/dependencies.md`: hans never wrote down why it chose rhai or Jolt.

- [M] **The entity-component system.** `bevy_ecs` alone, as hans used it, or something
  smaller. Whichever it is, a component is declared once (hans wrote each as a struct, a stored
  mirror and a schema row, because the reflection crate it wanted pinned another maths
  version), and stored data names entities by stable id.
- [M] **Physics.** Rapier, pure Rust, is tried first. Hans used Jolt through a vendored and
  forked C++ build, one of the dependencies that kept it from cross-compiling.
- [S] **The PipeWire client.** `pipewire-native`, a pure-Rust client, against `pipewire`, the
  binding to the C library that resonate uses. Decided by whether the pure one holds a
  real-time stream without dropouts.
- [M] **The editor's interface toolkit.** It must be drawn by laurus's own renderer, in the
  working colour space, with the viewport and the panels one picture. egui met that in hans;
  a toolkit that owns the window and its renderer cannot.
- [S] **Compression of cooked data.** A pure-Rust codec is tried first; hans stayed on the C
  zstd and listed it as a defect.

## Rendering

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
- [L] **Sky, atmosphere and volumes.** A physical sky lit in photometric units, aerial
  perspective, clouds, fog and smoke as participating media the paths pass through.
- [M] **Transparent and refractive surfaces**, which a G-buffer of one surface a pixel does
  not describe: traced through rather than blended.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [M] **Animation in the traced world.** Skinned and deforming meshes refit or rebuild their
  structure each frame from the vertices that were drawn.
- [M] **Mesh shaders for the visibility pass**, optional and probed.
- [M] **Frame pacing on Wayland.** Presentation feedback, the fifo and commit-timing
  protocols, tearing where asked for. Hans timed its benchmarks under X11 because Wayland
  paced to the refresh; here Wayland is the only path and must be measurable.
- [S] **Latency.** The present-wait and vendor anti-lag paths.

## World and scale

Laurus is for open worlds. These are what "a frame's cost follows what is seen" asks for.

- [L] **Clustered geometry with continuous detail.** Meshes cooked into cluster hierarchies,
  level chosen per cluster on the GPU, with the traced representation kept close enough to
  the rasterized one that shadows and reflections do not betray the difference.
- [L] **Streaming acceleration structures.** Builds and compactions on a second queue under a
  per-frame budget, a top-level structure over what is near enough to matter, coarse stand-ins
  beyond it.
- [L] **Texture streaming.** Mip tails first, a memory budget read from the driver, feedback
  from what rays and pixels actually sampled.
- [L] **World streaming.** A world cut into cells that load off the frame's thread and spawn
  over several frames, admitted against budgets for memory and entities, with what the player
  changed in a cell kept when it unloads.
- [M] **Large coordinates.** Wide positions in the scene, a rebased origin for the GPU and
  for physics, nothing that assumes the origin is near.
- [L] **Many lights.** A structure over emitters and emissive geometry so sampling follows
  the lights that matter to a pixel.
- [L] **Terrain, vegetation and water** as first-class content: heightfields with clustered
  detail, instanced foliage in the millions, water the paths refract through.

## Assets

- [L] **Stored formats with migrations.** One header for every stored thing (magic, type,
  version, digest), the chain of migration steps and the test that drives each older shape
  through it. Authored files are text; cooked ones binary and chunked so they stream. Hans's
  header had no type and one global version, and a changed component vanished from every scene.
- [L] **The cook.** Import, convert, compress and pack, incremental by content digest, with
  the derived library kept apart from authored content and never committed.
- [M] **Import.** glTF first; images with their colour tags read; audio; fonts. Pure-Rust
  readers throughout (hans imported models through a C++ library).
- [M] **Texture compression.** Block compression for the GPU chosen per texture kind, encoded
  in the cook.
- [M] **Packs.** Archives whose every chunk is hashed and checked before a byte reaches a
  caller, written atomically, mounted over loose files.
- [M] **Reload while running**, in the editor and in a game alike, applied between frames.

## Scene and runtime

- [L] **The world and its schedule.** Phases in a fixed order, a fixed-step schedule beside
  the frame's, scaled and unscaled time, a test that the schedule has no ambiguity.
- [L] **Scenes and prefabs.** Entities with stable ids, components declared once, prefab
  instances that survive a reimport, overrides per field, unknown data kept and written back.
- [M] **The game plugin seam.** How a game adds components, systems, assets and passes, and
  one boot path shared by every game and the editor (hans copied its boot code into each).
- [M] **Session state the engine owns**: loading, playing, paused, in a menu.
- [M] **Saves**, versioned and migrated like every stored format.
- [L] **Animation**: skeletal clips, blending, graphs, retargeting.
- [L] **Physics** behind a seam, stepped in the fixed schedule (see *Open decisions*).
- [L] **Networking**: an authoritative server with replication, encrypted and authenticated
  from the first packet (hans shipped neither).
- [M] **Game interface**: authored layouts, text shaping and line breaking, drawn in the
  working space at reference white.

## Scripting

- [L] **The scripting seam and rhai behind it.** Scripts bound to entities by hooks, exported
  variables, reload that keeps state, an operation budget, a cap on what a script keeps and on
  what a call may emit. What hans learnt about rhai: a hook is found by name and exact arity,
  so a wrong arity must be an error rather than silence; `!=` is not derived from `==`; map
  keys are not counted by its size limits; positions carry no file. What to do differently:
  typed handles and queries instead of string-keyed fields on the script's own entity, which
  made hans's scripts too narrow to write gameplay in.

## Editor

- [L] **The editor shell.** Docked panels, a viewport that is an engine view, the scene tree,
  an inspector driven by each component's one declaration, an asset browser.
- [L] **Undo and redo** over stable ids, bounded in entries and memory.
- [M] **Play mode in a world of its own**, so stopping restores nothing and remaps nothing.
- [M] **Projects.** Creating one, opening one without relaunching, settings and preferences
  as text. Hans wrote absolute engine paths into a new project and read preferences as binary.
- [M] **Debug views that belong to the engine**, so a game can show them too: each G-buffer
  channel, ray counts, the reference accumulation beside the real-time frame.

## Input

- [M] **Actions and bindings**: contexts, rebinding, keyboard, pointer, gamepads, with a
  recorded tape of resolved values for replay.
- [M] **Text input**: the compositor's keymap, so a key says what it types and what its
  layout calls it, key repeat, and the text-input protocol for composed text. To decide here:
  the keyboard-map library, the pure-Rust `xkbcommon-rs` tried before the binding to
  libxkbcommon. Until then a key is only a place on the board (`platform.md`).
- [M] **Pointer capture**: relative motion and a constraint, given back when focus leaves.
- [M] **Tablets**, which a native Wayland client can finally have (hans's window library had
  no tablet events).

## Sound

- [L] **The mixer and the PipeWire sink.** A real-time callback that never locks or
  allocates, decoding by pure-Rust codecs, more than two channels (hans's mixer was stereo
  only).
- [M] **Acoustics traced against the same world** the renderer traces.

## Platform

- [M] **Our own decorations** where the compositor offers none, as on GNOME: until then a
  window there has no title bar.
- [S] **More than one window, and more than one seat.** A window is its own connection today
  and listens to the first seat alone.
- [S] **Session niceties**: idle inhibition, activation, cursor shapes beyond the default
  arrow and a hidden cursor, fullscreen and minimum sizes, the content-type hint, an icon.
- [L · blocked: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
