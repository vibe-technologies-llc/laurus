---
paths:
  - "**/Cargo.toml"
  - "clippy.toml"
  - "crates/laurus-vk/**"
---

# Dependencies and manifests

`crates/xtask/tests/manifests.rs` holds every manifest rule here (`faults`).

- **Whole versions, only features used**, `default-features = false` where defaults are more. A new dependency takes the
  latest, looked up with `cargo search` or `cargo info`. A git dependency names a `rev`.
- **Every version pinned once in `[workspace.dependencies]`**, members write `foo.workspace = true`; workspace crates too, by
  `path`. Declared only when code imports it; unused pins fail.
- **Edition 2024, resolver 3, no `rust-version`.** Members inherit `version`, `edition`, `license`.
- New code goes in `crates/<name>/`; its folders are exactly `workspace.members`.
- Every library sets `doctest = false`. Every member has `[lints] workspace = true`.

## Pure Rust first

A C or C++ library only where no Rust crate covers it, C-backend features off; hans's C++ walled off Windows. Kept:

- **Vulkan loader and driver through `ash` 0.38.0** (headers 1.3.281, none newer). 1.4 calls are loaded by core name
  (`calls.rs`, `as_the_core_spells_it`), missing structures written by hand (`features.rs`, `latency.rs`). Passed over: a git
  `ash`, `pixelforge-ash`, `vulkane`; **`vulkanalia`** is first to weigh when something 1.3.281 lacks is needed (present
  timing, unified image layouts, maintenance7).
- **libwayland** (`wayland-client` system backend), as Vulkan surfaces need its pointers (`platform.md`).
  `wayland-protocols-plasma` and `wayland-server` are for tests.
- **libpipewire** via `pipewire`, `laurus-pipewire` only; `pipewire-native` cannot do sound yet. Needs headers and libclang.
  PulseAudio-protocol crates go through the compatibility layer.
- **`libc`** only in the two unsafe crates: `laurus-pe` (mapping, stacks, `gs`), `laurus-vk` (NVIDIA's `Core`).
- **AMD's, Intel's, NVIDIA's upscalers**, loaded from the person's files, never linked (`upscaling.md`).
- **`slangc`**, run, never linked; exported games run none.

Choices, each with what was passed over:

- **OBJ/MTL** read by us: `tobj` cuts fans, drops smoothing groups; `earcut` has `unsafe`.
- **FBX by `fbx-rs`** (no default features), young, held by comparison with glTF and fuzzing (`asset.md`); over `ufbx` (C),
  `fbxcel`, or our own.
- Images, hashes, threads: `png`, `zune-jpeg`, `image-webp`, `blake3` `pure`, `rayon`; glTF over `serde_json`; block
  compression ours.
- **Packs use LZ4** by `lz4_flex` safe codec, independent blocks for seeking; blocks that do not shrink stay plain; the
  editor's build script too; the library stays uncompressed.
- **WebP** `image-webp` (`as_small_webp` encodes in 16-blocks); `zenwebp` is AGPL.
- **Aseprite** ours; its zlib by `fdeflate`, which `png` brings anyway and which stops at a length given.
- **EXR** `exr` without threads, single-block reader (its whole reader makes what a file asks); counts checked first. HDR ours.
- **Basis** `basisu` (young, verified bit-for-bit, fuzzed), with `ruzstd`; KTX2 container ours (`ktx2.rs`). `imgio` for tests
  only (much `unsafe`). `basis-universal` builds C++.
- **Draco** `draco-core`, decoder only, streams older than 2.2 off.
- **Tangents** `bevy_mikktspace` (baked normals need it exactly). Vertex cache order ours (ports match C order for a sixty-line
  tipsify).
- **Clusters** `meshoptimizer-rs` without `simd`; the climb is ours (its `clusterlod` error ignores textures and placing
  borders). `meshopt-pure`, `rmeshopt`, `meshopt` passed over. It pins `libm` to one version.
- **World** `bevy_ecs` alone (`has_one_order`); `hecs` lacks change detection, relationships and schedules.
- **Physics** `rapier3d-f64`, no threads or cross-machine determinism (`physics.md`).
- **Navigation** `rerecast` (`navigation.md`); brings its own old glam.
- **Scripts** `rhai`, without modules, clock or closures (they let scripts tie knots), with `sync` and `debugging`
  (`script.md`).
- **Words** `icu_plurals`, `icu_decimal`, `icu_locale_core`; no other ICU; `unicode-bidi`, `unicode-script`; `toml_edit` only
  for amending a person's text; `.po` read by us (`polib` panics, `rspolib` brings four crates). Fluent passed over.
- **IES** read by us (`eulumdat` is AGPL).
- **Screen reader** `accesskit_unix` in `laurus-atspi`, `accesskit` also in `laurus-platform` (same as `egui`'s);
  `atspi` alone lacks the tree.
- **D-Bus** `zbus` in `laurus-editor` to show a file in the desktop's files; `accesskit_unix` brings it anyway. RUSTSEC-2026-0724 of zbus 5
  is passed over in `.cargo/audit.toml` until `accesskit_unix` is on 6.9 (`docs/DEFECTS.md`); no other vulnerability is.
- **Sound** `symphonia` with only the taken formats, `rtrb` rings (`sound.md`, spans in `profiling.md`), `rustfft` (lips).
- **Opus** `symphonia-opus` (safe, passes test vectors, 0.2% a voice, brings older `thiserror`). Passed: `opus-rs`,
  `rusty-opus`, `opus-decoder` (fail vectors), `symphonia-adapter-opus-rs` (reset is a no-op), `ruopus`, `opuscule`,
  `opura`, `opus-pure` (much `unsafe`), `ropus` (C). **`kodecs-opus`** is next to weigh; symphonia's own replaces it.
- **Video** symphonia `mkv`, **`rav1d`** at a git `rev` (safe Rust API unreleased), no assembly, raised `opt-level` in
  `dev`. `rav1d-safe` is AGPL, `dav1d` binds C.
- **Films written** `rav1e` with `threading` alone (no `asm`, so no nasm; slow, `filming.md`) and **`opus-rs`**, which fails
  vectors as a decoder but whose encoder every decoder reads; it packs what is said in `laurus-audio` too. Weighed: `zenrav1e` (AGPL), `zenav1-svt` and rusty_av1e (young),
  `kodecs-opus` (next to weigh), `webm-muxer` (cannot say colours).
- **Ctrl+C** `signal-hook` flags, Linux, `laurus` only: safe, its registry in the lock already.
- **`rustix`** for compositor socket, clocks, shared memory.
- **Pads** `evdev` and sysfs (`gilrs` links libudev); `laurus-runtime` uses it for tests only.
- **Keymaps** `kbvm` without X11 features; `xkbcommon-rs` states no licence.
- **Editor** `egui`, `egui_tiles`, no windowing or renderer crates; only `laurus-editor` carries them.
- **Game text** `cosmic-text` with `swash`, no system fonts; `epaint_default_fonts`; Inter 4.1 and JetBrains Mono 2.304
  under OFL beside them.
- **Network** our UDP protocol with `snow` (pure resolver), `blake3` cookies; `curve25519-dalek` named for precomputed
  tables (else no build with IFMA). `quinn` needs `rustls` providers that build C. `std::net` only.
- **MCP** by hand over `serde_json`; `rmcp` brings `tokio`. `base64`, `rustix`.
- **Git** `gix` (no threads, cannot push, so `gix-pack`), `reqwest` with `rustls-no-provider`; TLS `rustls` with `ring`
  alone and `rustls-platform-verifier`. No released provider is pure Rust, so ring's C is taken over `aws-lc-rs`; its
  deprecation is expected in the two installing calls (`laurus-git`, `laurus-fetch`). `cargo tree -i aws-lc-sys`,
  `openssl-sys`, `native-tls` find nothing. `git2` passed over. `rcgen` for tests.
- **LFS and free assets** over `reqwest` async on `tokio` single-thread (so waits can be given up), own body on `http-body`
  and `bytes`, `sha2`, `md-5` (integrity only), `zip` with `zlib-rs` deflate only.
- **Trash** written by hand (`trash` unmaintained), dated by `jiff`.

Each further one is argued here when it lands. Pure Rust is tried first.

## The crate graph

`CLAUDE.md` draws it, `ALLOWED` in `crates/xtask/tests/layering.rs` is its table (fails on an edge, unplaced or unbuilt
member). A new edge changes both in one commit, saying why.

- `laurus-core`: nothing below; no GPU, window, sound or format crate.
- `laurus-color`: core only.
- `laurus-render` never reaches scene, asset, runtime or editor.
- `laurus-pe`: no workspace crate, reached by `laurus-vk` only, x86-64 Linux.
- `laurus-vk`: core and platform; on Linux `wayland-client` to read libwayland pointers without raw pointers crossing safe
  crates; its build script reaches `laurus-shader` for tests.
- `laurus-script`: scene only. `laurus-interface`: scene, blind to the renderer.
- Wayland, evdev, atspi, pipewire and `laurus-navigation` are reached by `laurus-runtime` alone; navigation reaches nothing.
- `laurus-git`, `laurus-fetch`: only `laurus-fuzz` (tests), reached by `laurus-editor` only.
- `laurus-shader`: core only (`Property`); a build tool for render and vk, used by runtime for project surfaces
  (`materials.md`).
- `xtask` and `laurus-fuzz` reach no workspace crate; fuzz is a dev-dependency only (`fuzzing.md`,
  `nothing_that_ships_carries_what_is_for_tests`).

## The unsafe exception

`unsafe_code = "forbid"` is never downgraded locally. Excepted: **`laurus-vk`** (all `ash` behind a safe API; own lints allow
`unsafe_code`, deny `unsafe_op_in_unsafe_fn`, keep every clippy lint) and **`laurus-pe`** (maps and calls Windows libraries,
approved by the owner). Listed in `UNSAFE_EXCEPTIONS`. An `unsafe` block is one foreign call whose preconditions the types
made true, so a safe function can never be called wrongly. Any further exception needs the owner's approval; the one
foreseen is a Win32 wrapper crate.
