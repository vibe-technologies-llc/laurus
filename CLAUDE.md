# CLAUDE.md

Rules live in `.claude/rules/` and load where their `paths:` match:

| File | Scope | Covers |
|---|---|---|
| `rust-style.md` | always | formatting, imports, the no-comment rule and its test, paragraphs, collections, sync primitives, tests and their names, the check that rules name code that exists |
| `errors.md` | always | the `thiserror` architecture, findings against failures, the size guard |
| `dependencies.md` | `**/Cargo.toml`, `clippy.toml`, `laurus-vk` | version pinning, the workspace table, pure Rust first and the C that stays, the crate graph and its test, the `unsafe` exception |
| `build.md` | `crates/xtask`, `.cargo`, `.config`, `.github`, the root manifest, `.claude/settings.json` | the gate (`cargo xtask`), each step, the lexed checks, nextest, CI, the profiles |
| `fuzzing.md` | `laurus-fuzz`, `fuzzed.rs` everywhere | broken input for every decoder: what is watched, how a target is written, running it long, playing a failure back, the list of decoders |
| `color.md` | `laurus-color`, `laurus-wayland`, `laurus-platform`, `laurus-render`, `laurus-asset` | the colour contract: the working space, units and exposure, tagged assets, display mapping, what the surface declares, the fallback |
| `lens.md` | the lens and the shutter of a `view` in `laurus-render`, `laurus-runtime`, `scenes/lens.toml` | depth of field and motion blur: how a view asks for them, a still traced through the lens, what is worked out from the depth while played and where in the frame, what is smeared and whose turning is not, what a person turns off |
| `asset.md` | `laurus-asset`, `laurus-core` | the vocabulary shared with the renderer, import of glTF, OBJ and FBX, hierarchies of clusters, cooked textures, the library and its stored header, packs laid one over another |
| `materials.md` | materials in `laurus-scene`, `laurus-runtime`, `laurus-editor`, code in `laurus-shader`, `laurus-render` and `laurus-vk`, `scenes/dressed.toml`, `scenes/fabrics.toml`, `scenes/skins.toml`, `scenes/polished.toml`, `scenes/worked.toml`, `scenes/wired.toml`, `scenes/puddles` | materials that are files of a project: what one says, one made after another, what wears it slot by slot, how it is brought in and followed, making one in the editor, one whose surface is worked out by a project's own Slang and what such code can and cannot reach, one made of nodes on a canvas and going on from there in Slang, values of the project that all of them read |
| `render.md` | `laurus-render`, `laurus-vk`, `laurus-shader` | the frame (raster to G-buffer, path-traced lighting, display mapping), scale, the Vulkan baseline, shaders, materials of code called from every pass and what they cost, the invariants carried over from hans |
| `streaming.md` | what is streamed in `laurus-render`, `laurus-asset`, `laurus-runtime` | textures and geometry by their coarsest levels first and the rest as pixels and rays ask: who asks, what comes and goes when room is short, how a level fades, what a capture waits for |
| `scene.md` | `laurus-scene`, `laurus-runtime`, `laurus`, `scenes` | the authored scene file, its entities and their parts, the world and its schedule, the plugin seam, staging for the renderer, playing and capturing, what a crash leaves, packs a project takes in and what an export credits |
| `regions.md` | regions in `laurus-runtime` and `laurus-scene` | a world that is never loaded whole: what comes and goes as one nears it, what is kept of it, far from the origin |
| `2d.md` | sprites, flat shapes, tilemaps and figures of cut-out pieces in `laurus-scene`, `laurus-asset`, `laurus-render`, `laurus-runtime`, the flat view in `laurus-editor` | a scene seen straight on: why its eye stands far back, sprites as quads cut by their pictures, flat shapes without one, tilemaps in chunks of what is seen, kinds of tile chosen by their neighbours, figures of pictures that turn about joints, editing in the plane |
| `terrain.md` | terrain in `laurus-asset`, `laurus-render`, `laurus-runtime` | ground by a picture of its heights: its tiles and how they are chosen, terrains beside one another, roads and beds laid into it, holes cut out of it, what covers it, how repeats are hidden |
| `plants.md` | what is strewn in `laurus-asset`, `laurus-render`, `laurus-runtime` | plants and stones over a terrain: how they are sown, thinned, made lighter and moved by the wind |
| `along.md` | what is laid along a curve in `laurus-core`, `laurus-asset`, `laurus-runtime`, the editor's curves, `scenes/along.toml` | fences, walls, pipes and rows of lamps through a few points: models stood along them, outlines drawn out, the frame that does not twist, parts that meet, how they lie on the ground, are solid and are made again |
| `rooms.md` | blocks in `laurus-asset`, `laurus-scene`, `laurus-runtime`, the Rooms tool in `laurus-editor`, `scenes/rooms.toml` | boxes, ramps, stairs and doorways drawn in the view to try a level: the one part they are, how they are drawn and solid by themselves, how they are stretched and cut by pointer and by keys, how a model is made of them |
| `ropes.md` | cables in `laurus-runtime`, strands and catenaries in `laurus-physics`, `scenes/cables.toml` | ropes, cables and wires that are seen: what one goes between, one that only hangs and one that is solved, taut, laid over things, ropes that meet one another, themselves and cloths, what is drawn under a pixel, what it goes through, what it costs |
| `decals.md` | decals in `laurus-scene`, `laurus-render`, `laurus-runtime`, `scenes/marks.toml` | pictures laid over surfaces: what they lay and fall on, how the eye and every ray find them, marks a game leaves and how many live, what they cost |
| `particles.md` | particles in `laurus-scene`, `laurus-render`, `laurus-runtime`, `scenes/campfire.toml`, `scenes/spray.toml` | smoke, fire, sparks and dust: worked out from their birth and age, how they meet walls, ground and water when asked, splashes and marks of what strikes, how they are lit, sorted and told to the upscalers, what they cost, when a `murk` is meant instead |
| `effects.md` | effects in `laurus-scene`, `laurus-render`, `laurus-runtime`, steps in `laurus-core`, `scenes/effects.toml` | effects of particles that are files of nodes: what a node may settle and when, emitters that let one another go, told to the card as steps and never as Slang, values a scene and a script give, what is left out and why |
| `upscaling.md` | `laurus-pe`, upscaling in `laurus-vk`, `laurus-render`, `laurus-runtime` | FSR 4, XeSS, DLSS and our own upscaler: which runs on whose card, how the menus say what runs, what each is handed, how AMD's, Intel's and NVIDIA's libraries are taken in, pinned and loaded |
| `water.md` | the sea in `laurus-core`, water in `laurus-render`, `laurus-runtime`, `laurus-physics` | sheets of water, rooms that hold an amount of it and flood through their openings, waves raised by the wind, its patches and the sheet they lift, the surf at a shore, rivers, rings, wakes and foam, the clock they run on, how they are kept sharp while played, an eye under water |
| `weather.md` | weather in `laurus-scene`, `laurus-render`, `laurus-runtime`, tracks in `laurus-physics`, storms in `laurus-runtime`, `scenes/weather.toml` | rain and snow: the part a script or a cutscene turns, patches that say more or less within a box, the clouds, fog and wind it leads, what is under a roof, what falls, what is wet, white and trodden, lightning and thunder, how it is heard, what it costs |
| `motion.md` | motion in `laurus-runtime`, rigs in `laurus-asset`, clips made in `laurus-editor` | clips and what hangs from what moves: layers, gaits, what carries and turns a body, clips matched to what a body does, gazes and reaches, feet on the ground, bodies that land on a place, hair, tails and straps that swing after, lying limp and rising, clips of another model, clips made of others and the pane and the posing they are made by, marks, grips |
| `minds.md` | minds in `laurus-runtime`, `scenes` | behaviour of characters a script does not drive: states and the turns between them, what each does, what a mind sees and hears, keeping it, scripts |
| `cutscenes.md` | cutscenes in `laurus-runtime`, keys and curves in `laurus-scene`, the Timeline pane in `laurus-editor`, `scenes/arrival.toml` | shots, acts, cues, lines, prompts and lanes laid along a time: how it plays the same at any frame rate, skipping to where the end would be, saves made meanwhile, cameras led along a curve, laying one out in the editor |
| `story.md` | stories in `laurus-scene`, `laurus-runtime`, `scenes/gate.toml` | talks that branch: a file of nodes and wires and one of its people, how it goes by steps, skips and goes round, conditions and what it sets, how lines are shown, heard and answered, who decides among several |
| `script.md` | `laurus-script`, `laurus-runtime`, `scenes` | the seam scripts come through, hooks, variables, handles and verbs, what a script may take, reload |
| `game-tests.md` | trials in `laurus-script`, rehearsals in `laurus-runtime`, `laurus test`, `tests` of a sample | a game's own tests: scripts that lead the game and claim what has to hold, their verbs, time by whole steps, what is played and what is left out of it, tapes, what a failure says |
| `tools.md` | tools of a project's own in `laurus-script`, `laurus-runtime`, `laurus-editor`, `scenes/parkour/tools` | scripts of a project that change the scene as it is written when a person or an agent asks: what one says it takes, its verbs, one deed a run and its bounds, the pane, the palette and `run_tool` |
| `physics.md` | `laurus-physics`, `laurus-runtime`, `scenes` | solid shapes, loose and led bodies, what has the last word on a place, solid models, the walk and the person, vehicles, boats and their seats, ragdolls |
| `breaking.md` | breaking in `laurus-asset`, `laurus-physics`, `laurus-runtime`, `scenes/breaking.toml` | models cut into pieces by the cook, flat shapes and sprites cut as they come, how hard a blow breaks them, what comes loose and what holds, how pieces are thrown, go and are told, what they cost |
| `cloth.md` | cloth in `laurus-physics`, `laurus-runtime`, `scenes/cloths.toml`, `scenes/cape.toml`, `scenes/fabrics.toml` | flags, capes and sheets: what holds them, how they are solved, what they meet, the same at any frame rate, how they are drawn, what they cost |
| `soft.md` | soft bodies in `laurus-physics`, `laurus-runtime`, `scenes/soft.toml` | jelly, cushions and tyres: the lattice a model is filled with, how it is solved, what holds it, what it meets and pushes, resting, saves and who joins, how it is drawn, what it costs |
| `navigation.md` | `laurus-navigation`, navigation in `laurus-runtime`, `scenes` | where walkers can stand, laid in tiles around who needs them; ladders, drops, leaps, vaults, doors and passages between, kinds of ground a game names and what each costs whom, ways over it all, crowds that step around one another, walkers sent somewhere and scripts that send them |
| `rerun.md` | the rerun in `laurus-runtime`, the strip over the view in `laurus-editor` | going back through the last of a game that plays: what is kept of it, how a moment is played again, what strays and how it is told, its bounds and costs, what is seen and refused at an earlier moment |
| `making.md` | sketches, what is solid, what is this and the console in `laurus-runtime`, `--shows` in `laurus`, `scenes/sketches.toml` | what whoever makes a game has over it as it plays and no player does: which games have it, what scripts draw and watch, what is solid and what a thing is, how that lies in the picture, a console that runs lines of script |
| `interface.md` | `laurus-interface`, `laurus-runtime`, `scenes` | panels, words, pictures, labels and buttons as parts, their layout, how buttons are heard, words in every language and fonts for them |
| `accessibility.md` | bindings in `laurus-input`, `laurus-interface`, the menu in `laurus-runtime`, the correction in `laurus-color` and `laurus-render`, `laurus-atspi` | what a person changes to play at all: every action bound anew and held or pressed once, clashes, colours for those who tell fewer apart, what a screen reader is told and asks |
| `editor.md` | `laurus-editor` | the document and its deeds, the frame of the editor, the toolkit and what it is drawn by, the viewport and its handles, how the editor is tested and looked at |
| `editor-aloud.md` | `laurus-editor`, the seam it is read through in `laurus-runtime` | the editor for whoever does not see it or has no pointer: what is told to a screen reader, names for what is painted by hand, what every pane does by keys and what is left to the pointer |
| `mcp.md` | the server in `laurus-editor`, `laurus` | an AI agent at work on a project over the Model Context Protocol: the conversation, the tools, one deed a call, what is seen and played, paths, what is never said |
| `git.md` | `laurus-git`, git in `laurus-editor` | a project's repository: what changed, committing, moving the working files, merging and its conflicts, large files by Git LFS, pulling and pushing and over what, the Git pane |
| `sound.md` | `laurus-audio`, `laurus-pipewire`, `laurus-runtime`, `scenes` | the mixer and its real-time rules, what a place does to a sound, sounds in a world, voices in the language that is spoken, ears under water and what crosses its face, groups that make way or are treated as by a telephone, the PipeWire sink, the hosted server sound tests run in |
| `music.md` | `laurus-audio`, music in `laurus-runtime`, `scenes/tunes.toml` | music in layers that go in step, brought in by a script's variable or a mind's state, going over into another piece on the beat or the bar, its clock, the beat scripts hear, saves and who joins, what it costs |
| `filming.md` | filming in `laurus-runtime`, `laurus` and `laurus-editor`, writing in `laurus-video`, strips in `laurus-render`, taping in `laurus-audio` | a film made out of a cutscene or a tape: its clock, how a picture settles and is smeared, sound in step to a bound, WebM and folders whole or not at all, colour, the Timeline's entry |
| `lips.md` | mouths in `laurus-audio`, lips in `laurus-runtime`, `scenes/speaks.toml` | faces that speak by the sound of their voice: how a mouth is told from a sound, whose it is, the shapes and jaws known by name, the part that says the rest, what it costs |
| `voices.md` | talk in `laurus-audio`, microphones in `laurus-pipewire`, talkover in `laurus-runtime`, the network's part of it | voices of those who play together: when a microphone is open and how it is shown, what no game can do with it, what is never kept, how a voice is packed, passed on, bounded and heard, who hears whom, silencing |
| `video.md` | `laurus-video`, videos in `laurus-color`, `laurus-audio`, `laurus-render`, `laurus-runtime` | WebM read, AV1 decoded by the card or in pure Rust, turned into light on the card, colour from the stream's tags, a film rolled on a thread, the picture following the sound, over the whole screen or on a sheet, scripts |
| `mods.md` | mods in `laurus-runtime`, changes in `laurus-scene`, layers in `laurus-asset`, the greeting and saves | mods of a finished game: packs that say whose they are, what is on and in which order, files of changes to a scene or a table and what comes of two, one that keeps the game from opening, what is not let in, saves and joining with others, making one over an exported game |
| `fetch.md` | `laurus-fetch`, fetching in `laurus-editor` | assets given away under CC0 by Poly Haven and ambientCG, fetched when a person asks: what leaves the machine, the seam over a library, what is distrusted, where it lands, the Free assets pane |
| `net.md` | `laurus-net`, the network in `laurus-runtime` and `laurus` | the network: datagrams and the Noise handshake, cookies, the link and its channels, a bad network on purpose, a rendezvous and its relay, a world told to who joined it and what they hold played there under their number |
| `profiling.md` | spans in `laurus-core`, clocks and memory in `laurus-vk`, telling in `laurus-runtime`, the profiler in `laurus-editor` | where a frame's time went by thread and by pass, what recording costs, the frames kept, the Profiler pane, what memory is held for, what frames cost told to an agent and on the command line |
| `platform.md` | `laurus-platform`, `laurus-wayland`, `laurus-evdev`, `laurus-input` | the platform seam (the pumped window, sizes and scale, events, physical keys), pads and the players who have them, the native Wayland client and why libwayland stays, protocols, the hosted compositor window tests run in, Windows later |

## Project

Laurus: a game engine and editor in Rust, for open worlds and complex photorealistic scenes.
Fidelity and robust performance are the guiding constraints, in that order of what is never
traded away: a picture that is wrong is a defect, a frame that is late is a defect.

- A **hybrid path-traced renderer**: geometry is rasterized into a G-buffer with deferred
  texturing, and lighting is path traced from it as a second pass (`render.md`). A project may
  choose rasterized lighting instead, in 3D and in 2D alike. A device without hardware ray
  tracing is refused; running on one is to come (`docs/FEATURES.md`).
- **Colour managed end to end**: one wide-gamut working space, and a surface that tells the
  compositor exactly what its pixels are, so the picture is right on every display and
  compositor set up properly, in wide gamut and HDR (`color.md`).
- **Built for scale**: a world is streamed, never loaded whole; nothing a frame does grows
  with the size of the world, only with what is loaded and seen (`render.md`).
- A **functional editor** on the same renderer, and scripting in **rhai** behind a seam.
- **Linux first**, native on Wayland and PipeWire; **Windows** follows through the same seams
  (`platform.md`). These two have priority. **macOS, Android and iOS** are considered after them and hold nothing
  back meanwhile; no other platform is.

`docs/ROADMAP.md` is the roadmap, **open work only**: it holds `Next`, while anything is next, and points to
`FEATURES.md`, `DEFECTS.md`, `TESTING.md` and `COST.md` beside it, each of `## Category` headings of `- [S] Item`
bullets, most to least important. The bracket is the complexity (`S`, `M`, `L`) and, where the
entry is put off, `· deferred: <what it waits for>`. An entry is deferred or it is not; none belongs to a release.
Drop an item as it lands, add what the work uncovers; what a landed item established goes into
`.claude/rules/`. A file beside the roadmap exists only while it has entries.

`~/workspace/hans` is the earlier engine. It is read for what it learnt, never copied from
wholesale: its lessons are the *Settled* list below and the invariants in `render.md`.

## Commits

- **Commit messages are Conventional Commits**: `type(scope): imperative line` in lower case,
  the type one of `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `build`, `ci`, `chore` and
  `revert`, the scope optional and naming the area (`feat(render): trace shadows from the
  G-buffer`, `build(xtask): run the format, lint and test gate`), with a body where the why is
  not obvious.
- Work lands on `master` and is pushed as it lands, each commit passing `cargo xtask check`.

## Architecture

Twenty-seven crates, and `xtask` beside them. `laurus-core` is the only universal
dependency. A crate declares a dependency when its code imports it, never before.

```
laurus            bin: the laurus command
laurus-editor     bin: the editor, egui drawn through the renderer's overlay, and the server
  │                 an AI agent works on a project through (`laurus mcp`)
  ├── laurus-git        a project's repository through gitoxide: changes, diffs, commits,
  │                     branches, merges, large files, pulling and pushing; reaches no other
  │                     workspace crate
  ├── laurus-fetch      assets given away by libraries on the network, fetched over HTTPS when a
  │                     person asks; reaches no other workspace crate
  ├── laurus-runtime    the frame: world, schedules, fixed step, the game plugin seam; the one
  │     │               place a backend (Wayland, evdev, PipeWire) is named
  │     ├── laurus-scene      entities with stable ids, components' stored forms, prefabs
  │     ├── laurus-physics    solid shapes, bodies and the walk, rapier behind them
  │     ├── laurus-navigation where walkers can stand, ways over it and crowds; reaches no
  │     │                     other workspace crate
  │     ├── laurus-interface  panels, words, pictures and buttons: their layout and their triangles
  │     ├── laurus-asset      asset ids, stored formats and their migrations, import, cook
  │     ├── laurus-render     the frame's passes: G-buffer raster, path-traced lighting,
  │     │     │               display mapping
  │     │     ├── laurus-vk       Vulkan through ash behind a safe API: memory, pipelines,
  │     │     │     │             the frame graph every command is recorded through  [unsafe]
  │     │     │     └── laurus-pe   loads AMD's signed Windows libraries on Linux  [unsafe]
  │     │     └── laurus-shader   Slang to SPIR-V by `slangc`, run as a program: a build tool with
  │     │                       reflection to Rust mirrors, and what `laurus-runtime` works a
  │     │                       project's own surfaces out by where they are made
  │     ├── laurus-input      actions and bindings over platform events
  │     ├── laurus-audio      audio contracts and the mixer
  │     ├── laurus-net        the network: a sealed protocol over UDP, its channels, a rendezvous
  │     │                     and a relay; reaches no other workspace crate
  │     ├── laurus-pipewire   Linux: the PipeWire sink
  │     ├── laurus-atspi      Linux: what is on the screen told to a screen reader over AT-SPI
  │     ├── laurus-video      WebM read and written, AV1 parsed for the card to decode, decoded by rav1d and encoded
  │     ├── laurus-script     the scripting seam over the scene's parts, rhai behind it
  │     ├── laurus-wayland    Linux: the Wayland client filling the platform seam
  │     ├── laurus-evdev      Linux: gamepads from the kernel's event devices
  │     └── laurus-platform   the seam: windows, surfaces, events, display descriptions
  ├── laurus-color      primaries, transfer functions, image descriptions, gamut maths
  └── laurus-core       vocabulary two mutually blind crates share

laurus-fuzz       for tests alone: breaks the input a decoder is given and watches what it does;
                  reaches no workspace crate
xtask             bin and lib: the checks (`cargo xtask`); reaches no workspace crate
```

The Linux integration tests of `laurus-runtime` also reach `laurus-vk` to lend a frame of a hosted
window to a deliberately invalid graph. The runtime itself reaches Vulkan through the renderer.

The graph is a table, `ALLOWED` in `crates/xtask/tests/layering.rs`, and
`no_crate_reaches_one_the_graph_keeps_from_it` fails on an edge outside it; a new edge is a
change to that table and to this section in the same commit (`dependencies.md`).

Invariants the layering protects:

- **The renderer is blind to the scene, the assets and the runtime.** It is fed a description
  of a frame and GPU-ready resources through its own seam; `laurus-runtime` does the feeding.
  `the_renderer_is_blind_to_the_scene_and_the_runtime` holds it. Hans's runtime depended on its
  renderer and grew to about 140 000 lines around it.
- **`unsafe` lives in `laurus-vk` and `laurus-pe` alone**, behind APIs whose types make each call's
  preconditions true. Every other crate forbids it (`dependencies.md`).
- **A backend is named in one place.** Windows, surfaces and events reach the engine through
  `laurus-platform`, sound through `laurus-audio`; only `laurus-runtime` names
  `laurus-wayland`, `laurus-evdev`, `laurus-atspi` or `laurus-pipewire`, so a Windows backend fills the same seams
  (`platform.md`). What a Vulkan surface is made from is looked inside by `laurus-vk` alone.
- **Colour maths is written once, in `laurus-color`**, in Rust, tested against published
  values; a constant a shader needs is generated from it, never typed again (`color.md`).
- **Every stored format starts at one `V1` and is migrated, never rejected.** A format carries
  its type and version in its header; a change appends a migration step, tested against the
  older shape, and existing steps are never edited. Until 0.1.0 ships, `V1` may still be edited.
  What a person authors (a project, a scene, settings) is text a diff can read; only cooked,
  derived data is binary.
- **Nothing read from disk or the network is trusted**: lengths are capped before anything is
  allocated, recursion carries a depth guard, nothing non-finite leaves a loader, and a path
  stays inside the folder it was given.
- **A write goes through a temporary file, a sync and a rename**, and a write that fails
  leaves the work marked unsaved and tells the person.
- **An entity is named by a stable id in everything stored or held across frames** (scenes,
  undo, selection, the network), never by an ECS handle, so nothing is remapped after play
  mode or a reload.
- **The editor's state is not in the game's world.** Play mode runs a world of its own.
- **A component is declared once**, by `part!`. Its stored form, its inspector rows and its
  migrations derive from that one declaration (`scene.md`).
- **Scripts reach the engine through `laurus-script`'s seam**, which names no language; rhai
  sits behind it, bounded by an operation budget and a cap on what a script keeps.

## Settled

Decided; do not propose again without new evidence.

- **No dynamic resolution.** A game is traced whole and antialiased at its own size unless a
  person asks for less; nothing lowers it to keep a frame on time (`render.md`).
- **No VR.** Two eyes at 90 frames a second are not to be had of a path tracer that never lowers its resolution.
- **A native Wayland client, no winit and no X11.** Colour management, presentation timing and
  pointer capture need the protocols themselves, and winit stands between.
- **Slang, compiled offline.** Modules, generics and interfaces carry the variants a path
  tracer needs; `slangc` is a program run while building and by whoever makes a material, and is never linked. GLSL, WGSL through naga and
  rust-gpu were weighed and passed over.
- **Rhai, behind a seam that names no language.** Simple, pure Rust and slow; what must be
  fast is Rust behind the game plugin seam.
- **Stored formats are migrated.** Hans rejected them on any change and its authored content
  could not survive one.
- **Gameplay is the game's.** The engine gives what games are made of (what touches what and how hard, rays, impulses, clocks, parts,
  verbs) and not the games' own rules or feel: no footsteps or knocks of its own, no explosions, no picking up and carrying, no
  inventory.
- **No committed golden images.** Pictures are compared against references made on the
  machine that runs the test (`docs/TESTING.md`).

## Commands

- **`cargo xtask check` is the gate before a push**: `rust-formatter --check`, `cargo audit`,
  `cargo clippy --workspace --all-targets -- -D warnings` and `cargo nextest run --workspace`.
  Each step prints one line and keeps its output under `target/xtask/`, a failure showing its
  last lines; `--verbose` streams instead and `--keep-going` runs the rest after a failure.
  `cargo xtask fmt [--check]`, `audit`, `lint`, `test [-- <nextest args>]` and `help` are the
  rest, `fuzz [name] [--for 10m]` gives every decoder broken input for as long as one likes (`fuzzing.md`), `lint`, `test` and `check` take `--changed` to run only the crates a change reaches and
  what depends on them, `ship` builds `laurus` and `laurus-editor` to be handed on, for `x86-64-v3` processors and on
  (`build.md`), and `sweep [--remove] [--days n]` lists and frees the stale of every
  worktree's `target` (`build.md`).
- **CI runs what a hosted runner can**: `.github/workflows/check.yml` runs the format (where the
  repository's `RUST_FORMATTER_GIT` variable says where to install the formatter from), the
  advisories, clippy and the tests with `LAURUS_GPU`, `LAURUS_HOSTED_COMPOSITOR`,
  `LAURUS_HOSTED_SOUND` and `LAURUS_HOSTED_READER` set to `skip`, on every push and pull request. It sees no GPU, so
  `cargo xtask check` on a machine with all four stays the gate before a push (`build.md`).
- **Tests run through `cargo nextest run`, never `cargo test`**: every test is a process of
  its own. `cargo nextest run <name> --no-capture` runs one, `-E 'package(<crate>)'` those of a crate; a
  crate's integration tests are one binary, `suite`, a module a file, so `edges::` runs one file. **Not
  `-p <crate>`**: it builds most dependencies a second time, with other features (`build.md`).
- `rust-formatter` formats Rust and TOML, `rust-formatter --check` checks; never `cargo fmt`.
- `cargo run --profile quick -p laurus -- <scene>` plays a scene of `scenes/` or a project's folder;
  `-- new <folder>` begins a project, from `--from empty|walk|flat|several|plugin` (and `--mod-of <game>` a mod of one; `docs/guide/` is the guide to making games) and `-- export [project]` makes a folder of one that runs by itself, with `--program` or the one `project.toml` names for a game with a plugin, and says what takes the room, writes `SHA256SUMS` and, where the project has words for a shop, AppStream metainfo, `--one-file` also making one `.tar.gz` of it; the exported game takes `--install-entry` and `--remove-entry` to put itself into the person's menu where it lies, or out of it (`scene.md`),
  `-- serve <scene>` plays one with no window for others to join, `--hosts` and `--join <address or code>` in a window, `--network good|poor|far|<numbers>` with any of them for a bad network on purpose,
  `-- rendezvous` lets hosts be found, and `--rendezvous <address>` or `rendezvous` in `preferences.toml` says which to ask (`net.md`), `-- cook [project]` cooks all it needs ahead, `-- check [project|scene]` says what is named and missing, what nothing names and what is larger than it need be, and fails where something is broken, `--over <game>` checks one or more mod folders or packs in order against a game and each other (`mods.md`), `--mod <file.laurus>` plays or serves a game with that mod over it for one run, `check`, `test`, `words` and `cook` also say what they found as JSON with `--json [file.json]` (`scene.md`), `--version` says which laurus it is, `-- words [project]` says what its tables of words lack, which keys nothing asks for and which letters no font draws, `--out <folder>` and `--in <file or folder>` take them out as `.po` for translators and in again, and `--gather <scene|folder>` moves words written in scenes into them (`interface.md`), `-- test [project] [name]` plays its own tests with no window and says which claims do not hold, and `-- <scene> --tape <file>` writes a game played down for them (`game-tests.md`), `-- pack <folder> [--name …]` makes a pack of a folder for projects to take in and `-- sweep [--remove] [--days n]` frees what the library no longer needs
  (`scene.md`, `asset.md`); `-- mcp [project]` lets an AI agent work on one, or on a mod's folder over its game (`--over`), over standard input and output (`mcp.md`); `-- hills <file.png>` makes a picture of hills for a terrain (`terrain.md`) and
  `-- plant <what> <file.glb>` a plant to strew over it (`plants.md`); `-- plain <what> <file.glb>` one of the plain models and `-- block <WxHxD> <file.glb>` a painted box (`asset.md`); `-- dlss <folder>`, `-- fsr <folder>` and `-- xess <folder>` take NVIDIA's, AMD's and Intel's upscalers in from where they were downloaded (`upscaling.md`); `-- samples [name]` takes the pictures the editor's hub shows of its samples (`editor.md`); `-- film <scene> [--cutscene name | --tape file]` draws a cutscene or a tape as a film with its sound, `--out` a `.webm` or a folder (`filming.md`); `-- capture <scene>`
  writes a PNG of one once its grain is too fine to be seen, or after `--frames <n>`, which is how a change to the picture is looked at (`scene.md`), with
  `--shows <aspect>` of one part of it alone (`render.md`), `--costs [file.json]` with what the frames cost and with `--for <seconds>` of the scene as played instead (`profiling.md`), `--lighting rasterized` lit by raster and not by paths, `--language ar` in a language of its tables or `en-XA` in a made-up one that shows what is in no table or does not fit (`interface.md`), `--voices de` heard in one of its voices and `--graph <file>` for what its graph did, and
  `-- scripting` prints what scripts can do, `--reference <folder>` writes it with an example of each as Markdown and
  HTML and `--definitions <folder>` as rhai's definitions for an editor's language server (`script.md`).
- `cargo run --profile quick -p laurus-editor -- <scene>` edits one, and with none it opens on the hub; `--picture file.png`
  draws the editor into a file instead, which is how a change to it is looked at (`editor.md`).
- **Work with `--profile quick`, never `--release`**: it is `release` built incrementally. `--release` is for what is shipped and for timing a frame (`build.md`).
- `cargo build --profile profiling`: release with symbols. A `dev` build has no debug info (`build.md`).
- A window of either on the person's own screen is for when they ask: the skill `run-laurus`
  finds the session's environment and stops what it started by pid.
