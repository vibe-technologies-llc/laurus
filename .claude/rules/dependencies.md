---
paths:
  - "**/Cargo.toml"
  - "clippy.toml"
  - "crates/laurus-vk/**"
---

# Dependencies and manifests

`crates/xtask/tests/manifests.rs` holds every rule of this file a manifest can break, through
`faults`; the test named beside a rule is the one that fails.

- **Whole versions, only the features used**: `foo = { version = "1.2.3", default-features =
  false, features = ["bar"] }`, never `"1"` or `"1.2"`
  (`a_version_short_of_three_parts_is_refused`). A new dependency takes the latest published
  version, looked up at that moment with `cargo search` or `cargo info`, never recalled. A git
  dependency names a `rev`.
- **Every version is pinned once, in `[workspace.dependencies]`**; a member writes
  `foo.workspace = true` in whichever table it needs it
  (`a_member_pinning_a_dependency_itself_is_refused_in_every_table`). A workspace crate is
  pinned there too, with its `path`.
- **A dependency is declared when code imports it.** One the workspace pins and no member asks
  for fails (`a_shared_dependency_nothing_asks_for_is_refused`).
- **Edition 2024, resolver 3, no `rust-version`.** Members inherit `version`, `edition` and
  `license` (`a_member_stating_its_own_version_edition_or_licence_is_refused`).
- **New code goes in `crates/<name>/`**, and the folders of `crates/` are exactly
  `workspace.members` (`the_members_listed_are_the_folders_of_crates_and_no_others`).
- **Every library sets `doctest = false`**: there are no doc comments to test
  (`a_library_that_would_run_doctests_is_refused`).
- **Every member: `[lints] workspace = true`**, else `unsafe_code = "forbid"`,
  `result_large_err` and `disallowed_types` do not apply
  (`a_member_outside_the_workspace_lints_is_refused_unless_it_is_an_exception`).

## Pure Rust first

A crate that links or builds a C or C++ library is used only where no Rust crate covers the
need, and a feature that switches a crate to its C backend stays off. Hans's C++ dependencies
(its physics, its model importer, its shader compiler) walled its Windows build off. What
stays, and why:

- **The Vulkan loader and driver**, reached through `ash`: there is no other door to the GPU.
  `ash` is the published 0.38.0, whose headers are Vulkan 1.3.281, and there is none newer. What 1.4 made core is in
  them under the names it had as an extension, with the same signatures and the same structures, so `laurus-vk` asks
  for 1.4 by number and loads each call by its core name (`calls.rs`, `as_the_core_spells_it`): a device owes the core
  names and may leave the extensions' out. The structures those headers lack, the features of 1.4 and those of the
  newer extensions laurus uses where it finds them (eight-bit floats, the second present wait, AMD's Anti-Lag), are written
  out by hand in `features.rs` and `latency.rs`. That is a few hundred lines, where a move would rewrite every call. What was passed over: a git revision of
  `ash` with 1.4 headers, as hans pinned one and then had to vendor a patched allocator to match it; `pixelforge-ash`,
  such a revision published by somebody else; `vulkane`, seventy-four versions in its first eight months; and
  **`vulkanalia`** (0.35.0), whose headers are current and which is the first to weigh once something is needed that no
  name of 1.3.281 stands for (present timing, unified image layouts, maintenance7 and after).
- **libwayland**, through `wayland-client`'s system backend: the Vulkan surface is made from
  libwayland's own display and surface pointers, so the pure-Rust backend cannot serve while
  presentation goes through Vulkan (`platform.md`). `wayland-protocols-plasma` is for the tests alone, whose
  compositor is KWin, and so is `wayland-server`, in pure Rust, for the compositor of their own.
- **libpipewire**, through the `pipewire` crate, reached by `laurus-pipewire` alone: the
  pure-Rust client (`pipewire-native`, at 0.2.0) says itself that it cannot send or receive sound
  yet, and it loads the C plugins of the server all the same. The binding is generated while
  building, so a build needs the headers of PipeWire and libclang. What is written in pure Rust
  for PulseAudio's protocol was passed over: it reaches PipeWire through its compatibility layer.
- **The system's C library**, through `libc`, in the two crates that may be unsafe. In `laurus-pe`: mapping an image's
  pages with the protection each asks for, finding a thread's stack and setting the register Windows code finds its
  thread by have no safe crate, and `rustix` offers none of the last two. In `laurus-vk`: opening the library NVIDIA's
  driver installs and finding its functions by name (`Core`, `upscaling.md`).
- **AMD's upscaler**, signed Windows libraries the person hands over themselves, loaded and never linked
  (`upscaling.md`): there is no other FSR 4, and where it is not, ours runs. **Intel's and NVIDIA's** come the same way,
  NVIDIA's a library of Linux that its driver's own core opens.
- **`slangc`**, run as a program while building (`render.md`) and by the editor for a project's own materials (`materials.md`), and never linked.
  A game that was exported runs none.

OBJ and MTL are read by us (`asset.md`). `tobj` was passed over: it cuts every polygon as a fan, leaves smoothing groups out and reads on
one thread; so was `earcut`, for eight uses of `unsafe` in what is a hundred lines.

**FBX is read through `fbx-rs`**, without its default features: `ufbx`, the one reader that has met what every program writes, carried over into safe Rust and held to the
original's own answers, with nothing below it but an unpacker of deflate in Rust, and caps on all it unfolds and allocates. What was passed over: `ufbx` itself, which is C; `fbxcel` and its document
layer, which hand over the tree of nodes and leave pivots, curves and materials to us; and a reader of our own, which would be the same
thirty thousand lines found out again file by file. It is young (0.1), so it is held by our own comparison with glTF and by broken input (`fuzzing.md`), and what it misses is
worked round beside it (`asset.md`).

Images, hashes and threads are pure Rust: `png`, `zune-jpeg`, `image-webp`, `blake3` with its `pure` feature,
which keeps it from building its C, and `rayon`. glTF is read over `serde_json`, and block
compression is our own (`asset.md`).

Cooked data in a pack uses **LZ4** through `lz4_flex` with its safe encoder and decoder in pure Rust.
Independent blocks let a sound seek and a model load without inflating the rest of the pack. Decoding
into a bounded slice needs no frame wrapper, dictionary or length supplied by the codec. A block that
does not shrink stays plain. The editor's build script stores the samples by it too (`editor.md`, *Samples*). The working library stays uncompressed for repeated local loads.

WebP is read by **`image-webp`**, of the `image-rs` project like `png`: it forbids `unsafe` and gave libwebp's very bytes for
thirty-two pictures of libwebp's making, with and without loss and alpha. Its encoder writes the pictures of the tests and of the samples (`as_small_webp`),
in whole blocks of sixteen where there is loss, as it spoils the rest of other sizes. Passed over: `zenwebp`, under the AGPL.

OpenEXR is read by **`exr`**, pure Rust and without its threads, by its reader of single blocks: its reader of whole pictures makes the
room a file asks for. A count it trusts within a block is checked by us before (`asset.md`). Radiance's HDR is small enough to be read by us.

What Basis Universal packed is unpacked by **`basisu`**, months old in December 2026, so it was taken for what it does: forty-eight pictures
came out bit for bit as from another port of the same transcoder, and seventy million damaged files took it nowhere it
should not go. It has ten uses of `unsafe` and brings only **`ruzstd`**, which undoes zstd wherever a KTX2 was packed by it.
The file around it is read by us (`ktx2.rs`), as is every block that is not Basis'. **`imgio`** writes the KTX2 files of the
tests of `laurus-asset` and is the other port: whole, but weeks old in December 2026 and with over a hundred uses of `unsafe`, so nothing that ships
reaches it. Passed over: `basis-universal`, which builds C++, and `ktx2`, which reads the header alone.

Draco's meshes are unfolded by **`draco-core`**, its decoder alone: fifty thousand lines that forbid `unsafe`, keep the
limits they are given and, over the meshes of ten of Khronos's folded samples and six hundred thousand damaged copies of
them, neither panicked nor took more than a few megabytes. Its encoder is asked for by the tests of `laurus-asset` alone. What decodes
streams older than 2.2, the one version glTF allows, stays off.

Tangents are **`bevy_mikktspace`**'s: normal maps are baked in that one algorithm, down to the order it meets corners
in, so it is taken and not written again. It forbids `unsafe`, is held to the C original by its tests, and its two
`corrected` features mend a comparison of the original's and what it makes of a corner that is no number. Ordering for the vertex cache is our own:
the ports of meshoptimizer in Rust (`meshopt-pure`, `meshoptimizer-rs`, `rmeshopt`) give exactly the C library's order,
and sixty lines of tipsify came within a hundredth of its misses on every sample model, so a crate would be carried for
nothing.

A hierarchy of clusters (`asset.md`) is climbed with **`meshoptimizer-rs`**: it simplifies with corners held and looks
weighed, cuts clusters and gathers them into groups. It forbids `unsafe` without its `simd`, which stays off, returns an
error of its own where it is given nonsense, and gives the very bytes of meshoptimizer 1.3. The climb is ours and not its
`clusterlod`: that one's error is a quadric's guess or a distance sampled by position alone, says nothing of a texture
that slid, and knows no border between two placings, and it stores a form of its own. Passed over: `meshopt-pure`, one
release, without limits or a hierarchy; `rmeshopt`, full of `unsafe`; `meshopt`, which binds the C++. It pins `libm` to one
version, so a crate that asks for a newer one would not resolve beside it.

The world is **`bevy_ecs` alone**, without the rest of Bevy and without its reflection: queries,
change detection, relationships and a schedule that can say where two systems could run either way
round, which `has_one_order` asks (`scene.md`). `hecs` is smaller and has none of the last three,
and an ECS of our own would need `unsafe`. Hans used it too; what it got wrong was declaring each
component three times, which `part!` ends.

Physics is **`rapier3d-f64`**, the build of rapier in doubles, without its threads or its
determinism across machines: pure Rust, and it lives behind `laurus-physics` (`physics.md`). Hans
used Jolt through a vendored binding and it was one of the three that kept it off Windows.

Navigation meshes are laid by **`rerecast`**, a port of Recast in pure Rust without `unsafe`, behind
`laurus-navigation` (`navigation.md`): what it does is what Recast has been proved by, so it is taken, and the joins,
ways and crowds after it are ours, in doubles. It brings glam of its own older version, which no signature of ours
names. Recast's C++ and landmass, in single floats, were passed over.

Scripts are **`rhai`**, pure Rust, behind `laurus-script` (`script.md`), without its modules, its
clock or its closures, whose shared values would let a script tie a knot in memory. Its `sync`
keeps an engine movable between threads, and its `debugging` lets the editor stand still at a line; what that costs
who does not is in `script.md` (*Standing still at a mark*).

How a language counts and writes numbers is **`icu_plurals`** and **`icu_decimal`**, Unicode's own ICU4X, with
`icu_locale_core` to name the language: pure Rust, with the tables of CLDR for every language compiled in, all of it
some hundred and fifty kilobytes of a program, and rules found in under a microsecond, so none are kept. Dates, sorting and
the rest of ICU stay out. **`unicode-bidi`** says which way a letter runs and **`unicode-script`** which script it is of; both were in the tree
already, through `cosmic-text`. Fluent was passed over: its files are a language of their own beside our TOML.
**`toml_edit`** writes a changed word into a table and leaves every other byte as it was; it was in the tree already, through `bevy_ecs`, and stands on the parser `toml` stands on. It is for text a person wrote and
a program amends, and no reader goes through it. Gettext's `.po` is read by us, some four hundred lines over text: of what crates.io has, `polib` 0.3 panics on a line cut
short, drops the words an entry had before and says what is wrong as a text without its line, and `rspolib` 0.2 brings four crates along for folding and sorting lines.

IES files of lamps are read by us (`asset.md`), some five hundred lines over text. Of what crates.io has, `eulumdat` 0.9 is kept up and reads them, but is AGPL-3.0, which nothing that ships an engine
into other people's games can take, brings `anyhow`, XML and JSON along and turns all into a document of its own; `lidrs` 0.2 says no licence that is known and is about writing them; `ies` is an empty name.

A screen reader is spoken to through **`accesskit_unix`**, by `laurus-atspi` alone, with `accesskit` for its vocabulary, which
`laurus-platform` names too since the editor's tree crosses the seam whole (`accessibility.md`). It is pure Rust down to the socket (`zbus`), brings some forty crates and is built without tokio. AT-SPI is a protocol of hundreds of calls whose readers lean on habits written down nowhere, so
it is taken from those who keep it in step with them. `egui` names the same `accesskit`, so there is one in the tree. Passed over:
`atspi` alone, which is the protocol without the tree or what changed in it.

Sound is read by **`symphonia`** with the formats `laurus-audio` takes and no others, and passed to the
real-time thread over `rtrb`'s rings, both pure Rust (`sound.md`).
`laurus-core` carries spans over the same rings (`profiling.md`).
**`rustfft`**, pure Rust, turns a voice into what the lips go by (`lips.md`), with its planner choosing AVX, SSE or NEON as it runs.

Opus is **`symphonia-opus`**, which forbids `unsafe`, is made for the symphonia we have and is offered to
symphonia itself. In December 2026 it was weeks old and every decoder of Opus in Rust was young, so it was taken for what it
does: the codec's twelve test vectors score 99.8 or more out of 100 in stereo and 96 in mono, with the range
coder's state right after every packet; whole files come within a 16-bit step of libopus; and no damage made
it panic, overflow or stall. A voice costs 0.2% of a core, two or three times Vorbis. It brings the older
`thiserror` along. What was passed over:

- **`opus-rs`**, which fails a vector, and **`rusty-opus`**, which fails half of them in mono.
- **`opus-decoder`**, which fails half of them in mono, takes a third of a core and overflows on damage.
- **`symphonia-adapter-opus-rs`**, whose reset does nothing, so a seek keeps what came before it, and the
  `ruopus` it wraps, as fast and nearly as right, with `unsafe` of its own and a crate of transforms.
- **`opuscule`**, right and safe, but it takes half as long again and overflows on a damaged packet.
- **`opura`** and Fabric Media's decoder, right, safe and whole under damage, but slower by as much and more, and
  as new.
- **`opus-pure`**, as right and as fast, with over a hundred uses of `unsafe`.
- **`ropus`**, whose build compiles C where it finds the reference.

**`kodecs-opus`**, as right and as fast behind a single `unsafe` call, is the first to weigh if this one is
let go. Once symphonia has a decoder of its own, that one replaces it, and what is trimmed here
(`sound.md`) is looked at again.

Video (`video.md`) is read by symphonia's **`mkv`** reader and decoded by **`rav1d`**, the port of dav1d to Rust by the
memorysafety project, BSD-licensed, without its assembly and with both depths. It is pinned to a git `rev`: what is
published (1.1.0) offers dav1d's C interface alone, and the revision pinned has the safe Rust one (`Decoder`, `Picture`),
which is what replaces the pin once it is released. It still has `unsafe` inside, as a port of C does; nothing of ours
calls it so. Its `opt-level` is raised in `dev`, or a frame of a test takes seconds. Passed
over: `rav1d-safe`, a fork under the AGPL, and `dav1d`, which binds the C.

Waiting on the compositor's socket, the clock it counts by and the memory an icon is shared through go through `rustix`, which
makes the system calls itself and links no C.

Gamepads are read through **`evdev`**, pure Rust over the kernel's own calls, and found through sysfs
rather than libudev. `gilrs` was passed over: it links libudev and keeps its own idea of a pad.
`laurus-runtime` has `evdev` for its tests alone, which make pads of the kernel's to play with.

The keyboard's map is read by **`kbvm`**, pure Rust and without the features that reach X11 or the
registry of layouts: it reads keymaps and compose files under a bound on their work. `xkbcommon-rs`, a
port of the C library, is older and states no licence, and the binding to libxkbcommon was not needed.

The editor's panels are **`egui`**, with **`egui_tiles`** for the docking, pure Rust and without any
of the crates that open its windows or draw for it: it is handed our events and gives back triangles,
which the renderer lays over the world (`editor.md`). It brings more crates than the rest of the list
(text shaping and a glyph rasterizer among them), reached by `laurus-editor` alone, so a game carries
none of them. A toolkit that keeps its widgets between frames would redraw less, and each weighed
owns its window or its renderer, which here must stay one picture in one colour space.

A game's own words are shaped by **`cosmic-text`**, pure Rust, with `swash` to rasterize and without
the feature that searches the system's fonts: what a game looks like does not depend on the machine.
It shapes every script, breaks lines and falls back between fonts, where egui's own text does
neither of the first two well, and egui stays out of games. The signs built in are those of
**`epaint_default_fonts`**, data alone, which the editor carries already. The letters are Inter 4.1, and the
editor's fixed-width ones JetBrains Mono 2.304: the regular weight of each as its makers released it, under
the SIL Open Font License, which lies beside it in the `fonts` folder of `laurus-interface` and `laurus-editor`.

The network is our own protocol over UDP, sealed by **`snow`**'s Noise with its pure-Rust resolver (ChaCha20-Poly1305,
BLAKE2s and `curve25519-dalek`), and its cookies by `blake3` (`net.md`). QUIC through `quinn` was passed over: its TLS is
`rustls`, whose providers that are not pre-release build C or assembly (`ring`, `aws-lc-rs`), and `rustls-rustcrypto` is
not yet released. `curve25519-dalek` is named by us only for its precomputed tables, without which 5.1.0 does not build
on a machine with AVX-512's IFMA. Nothing waits on a socket: `std::net` alone, turned by the game.

The Model Context Protocol (`mcp.md`) is spoken by hand over `serde_json`: a line in, a line out, five methods and a list of tools.
**`rmcp`**, the protocol's own crate, was passed over: it always brings `tokio` for its transports, and a runtime for one pipe
answered in order has no reason; it would also stand between a tool and its schema, which here are one declaration. Pictures go
through it as text by **`base64`**, which `reqwest` brings already, and `rustix` keeps the standard output for the answers alone.

Git is **`gix`**, gitoxide, pure Rust down to its zlib and its SHA-1, reached by `laurus-git` alone (`git.md`), with
the features that read a status, diff blobs, walk revisions, merge, and fetch over a blocking transport, HTTP's
included, and not its threads: the editor gives it one of its own. It cannot push, so **`gix-pack`**, of the same
project, writes the pack a push sends. Its HTTP transport is **`reqwest`** (gix's `blocking-http-transport-reqwest`,
which brings `hyper`, `h2` and a small `tokio` of reqwest's own), taken by us only to turn on its
`rustls-no-provider` feature: gix's own TLS flavours of it, `blocking-http-transport-reqwest-rust-tls` and the native one,
pull in `aws-lc-rs` and OpenSSL; its `blocking` is named because the client gix sends through is built by us, and `socks` for
proxies that speak it. TLS is **`rustls`** with the `ring` feature alone, its provider installed by
`laurus-git`, and certificates are checked by `rustls-platform-verifier` against the system's roots. No released
provider is pure Rust, so the C and assembly of ring's primitives is taken, as the smaller and longer proven of the two,
over `aws-lc-rs`; `snow` carries ring already. rustls 0.23.48 deprecated ring's provider for lacking post-quantum key
exchange, which `aws-lc-rs` has; until a pure-Rust provider is released, or the C of `aws-lc-rs` is judged worth it, the
deprecation is expected in the two calls that install it, `laurus-git`'s and `laurus-fetch`'s.
`cargo tree -i aws-lc-sys`, `-i openssl-sys` and `-i native-tls` find nothing. `git2`, which binds libgit2 and OpenSSL,
was passed over.

The certificates its tests show and ask for are made by **`rcgen`**, for tests alone, with the `ring` that is there.

Large files (`git.md`) are carried by the same `reqwest`, asked asynchronously on **`tokio`**'s runtime of one thread, for a
wait that can be given up at any moment. A file is sent as it is read by a body of our own (**`http-body`** over
**`bytes`**, both of which reqwest brings), rather than by its `stream` feature, which brings more. Their SHA-256 is
**`sha2`**, of the RustCrypto project as `md-5` is. Crates that speak Git LFS were not needed: the protocol is two JSON messages.

Free assets (`fetch.md`) come over the same `reqwest` and `rustls`, asked asynchronously, so that a wait can be given up at any
moment, which reqwest's blocking client cannot do. **`tokio`** is named for that alone, there and in `laurus-git`, with its network, its timer and its
single-threaded runtime, all of which reqwest brings already. The MD5 that Poly Haven says of each file is reckoned by
**`md-5`**, of the RustCrypto project: it tells a file cut short or changed on the way, and is no more than that. ambientCG's
archives are read by **`zip`**, with nothing on but deflate through `zlib-rs`, which gix brings already.

What the editor deletes goes into the trash of the desktop (`editor.md`), written by hand over `std` and `rustix`: a rename and a file of three lines that says where it was. The
crate **`trash`** was passed over, as it describes itself as unmaintained. The date in that file is the person's own time, told by **`jiff`**, which gix brings already.

Each further one is argued in this list when it lands. The pure-Rust
crate is tried first, every time.

## The crate graph

`CLAUDE.md` draws it and `ALLOWED` in `crates/xtask/tests/layering.rs` is its table: for each
crate, the workspace crates it may name in any dependency table.
`no_crate_reaches_one_the_graph_keeps_from_it` fails on an edge outside the table, on a member
the table does not place and on a placed crate that is not built. A new edge changes the table
and `CLAUDE.md` in the same commit, and says why in the commit message.

- `laurus-core`: nothing below it; no GPU, window, sound or file-format crate, or every crate
  would carry them.
- `laurus-color`: core alone. It is arithmetic and must stay testable with no device.
- `laurus-render` never reaches `laurus-scene`, `laurus-asset`, `laurus-runtime` or the editor
  (`the_renderer_is_blind_to_the_scene_and_the_runtime`).
- `laurus-pe` reaches no workspace crate and is reached by `laurus-vk` alone, on x86-64 Linux.
- `laurus-vk` reaches core and the platform seam, for the sizes a swapchain is made to. On
  Linux it also depends on `wayland-client`, to read libwayland's pointers out of the surface
  object a window hands over: the Vulkan extension it calls is Wayland's own, and the
  alternative is raw pointers crossing crates that forbid `unsafe`. Its build script reaches
  `laurus-shader`, for the shaders its own tests draw with.
- `laurus-script` reaches `laurus-scene`, whose registry of parts is all it knows of an entity.
- `laurus-interface` reaches `laurus-scene` for its parts and stays blind to the renderer: it gives
  back triangles and a sheet, and `laurus-runtime` lays them over the world.
- `laurus-wayland`, `laurus-evdev`, `laurus-atspi` and `laurus-pipewire` are reached by `laurus-runtime` alone.
- `laurus-navigation` reaches no workspace crate and is reached by `laurus-runtime` alone: it is handed triangles
  and walkers' sizes and gives back ways and velocities, so the physics and the world stay out of it.
- `laurus-git` reaches no workspace crate but `laurus-fuzz` for its tests, and is reached by `laurus-editor` alone: a
  game keeps no repository.
- `laurus-fetch` reaches no workspace crate but `laurus-fuzz` for its tests, and is reached by `laurus-editor` alone: a game
  fetches nothing. What it brings is made an asset by the editor, which knows the project.
- `laurus-shader` reaches core alone, for what a property is (`Property`), which the library stores and the runtime reads without a
  compiler. It is a tool of the build for `laurus-render` and `laurus-vk`, and `laurus-runtime` reaches it to work a project's own
  surfaces out of their code (`materials.md`).
- `xtask` reaches no workspace crate: it is a tool of the build.
- `laurus-fuzz` reaches no workspace crate, and whoever reads what it did not write reaches it as a
  dev-dependency alone (`fuzzing.md`): `nothing_that_ships_carries_what_is_for_tests` refuses it in every other table.

## The unsafe exception

`unsafe_code = "forbid"` is never downgraded locally. Two crates are excepted. **`laurus-vk`**
holds every `ash` call behind a safe API, so the renderer proper stays under `forbid`
(hans wrote `unsafe` about 385 times inline in its renderer). Its manifest states its own
lints, allowing `unsafe_code`, denying `unsafe_op_in_unsafe_fn`, and keeping every clippy lint
the workspace sets (`an_exception_keeps_every_clippy_lint_the_workspace_sets`). The exceptions
are `UNSAFE_EXCEPTIONS` in the manifests test, and each must be a member.

Inside it, an `unsafe` block is one foreign call whose preconditions the surrounding types
have already made true: a handle that cannot outlive its device, a size that was checked
when the value was built. A safe function of its API can never be called wrongly.

**`laurus-pe`** is the other, approved by the person who owns the project: it maps a Windows library,
answers its imports and calls into it (`upscaling.md`), none of which a type can make safe.
A further exception is approved the same way, not added in passing. The one foreseen: a crate for the
Win32 calls no safe crate wraps.
