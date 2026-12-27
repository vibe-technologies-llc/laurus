# Laurus

A game engine and editor in Rust, for open worlds and complex photorealistic scenes.

Laurus is young: it imports glTF, path traces it under a physical sky with its own lamps, and
shows it in a Wayland window whose pixels are described to the compositor, in SDR or HDR. What is
in a scene can be solid and fall, be moved by rhai scripts and be heard where it stands. Scenes are
built in its editor, and a game has a menu for its graphics, sound and controls (F10).
[`docs/ROADMAP.md`](docs/ROADMAP.md) says what comes next.

- **Rendering**: geometry rasterized into a G-buffer with deferred texturing, and lighting path
  traced from it on Vulkan, or rasterized where a project chooses that.
- **Colour**: one wide-gamut working space end to end and a surface that tells the compositor
  what its pixels are, for correct wide-gamut and HDR output on Wayland.
- **Upscaling**: AMD's FSR 4, Intel's XeSS and NVIDIA's DLSS on cards that run them, on Linux too, the card's
  own maker's first, and an upscaler of its own elsewhere.
- **Scale**: worlds are streamed against budgets; a frame's cost follows what is seen.
- **Editor and scripting**: an editor on the same renderer, and rhai behind a scripting seam.
- **Platforms**: Linux on Wayland and PipeWire first; Windows to follow.

## Making games

[The guide](docs/guide/README.md) goes from a first scene in 3D and in 2D to a first script, playing together, a plugin
and an exported game.

## Requirements

- Stable Rust, plus nightly `rustfmt` for the formatter
- `rust-formatter`, [`cargo-nextest`](https://nexte.st) and `cargo-audit`
- A Wayland session, and `kwin_wayland` for the window tests, which host a compositor of
  their own (`LAURUS_HOSTED_COMPOSITOR=skip` passes over them)
- PipeWire with its headers, and `clang`, which the binding to it is generated with; the sound
  tests host a server and a `wireplumber` of their own (`LAURUS_HOSTED_SOUND=skip` passes over them)
- `dbus-daemon`, `busctl` and at-spi2-core for the test of what a screen reader is told, which hosts a
  bus of its own (`LAURUS_HOSTED_READER=skip` passes over it)
- A GPU and driver with Vulkan 1.4 and hardware ray tracing, and the Vulkan validation
  layers for the tests that open a device (`LAURUS_GPU=skip` passes over them)
- `slangc`, the Slang compiler (the `shader-slang` package), which builds the shaders

## Checking

```sh
cargo xtask check            # format, advisories, clippy and tests
cargo xtask check --changed  # tests only of the crates a change reaches
cargo xtask fuzz --for 10m   # broken input for every decoder, ten minutes each
cargo xtask sweep            # how large the build folders of the worktrees are, and what is stale
cargo xtask help             # the other tasks
```

`cargo xtask check` is the gate before a push. CI runs it on GitHub without the tests that need a
GPU, a compositor, a sound server or a bus of screen readers, which a hosted runner has none of.

### Environment

- `LAURUS_GPU`, `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND` and `LAURUS_HOSTED_READER` set to
  `skip` pass over the tests that need a GPU, a compositor, a sound server or a bus of screen readers
- `LAURUS_FSR` names the folder the tests look for AMD's FSR libraries in, before the data folder, and
  `LAURUS_XESS` and `LAURUS_DLSS` the ones for Intel's XeSS and NVIDIA's DLSS library
- `LAURUS_FUZZ` is how long each target is fuzzed, as `30s`, `10m` or `1h`, or how many inputs it is
  given, and `LAURUS_FUZZ_SEED` where its dice begin; `LAURUS_FUZZ_INPUT` names one input to give it
  instead. `cargo xtask fuzz` sets the three, and the fuzzer sets `LAURUS_FUZZ_WITHIN` for itself
- `LAURUS_SEED_OF_A_BAD_NETWORK` is the seed the tests of a joined game go over a bad network by, and
  `LAURUS_SEEDS_OF_A_BAD_NETWORK` over how many of them the ignored test that plays them all goes
- `LAURUS_VIRTUAL_PAD`, when set, runs the tests over virtual gamepads of the kernel's, which the
  desktop sees too
- `LAURUS_LOG` says what the game and the editor log: `warn` (the default, with what scripts print
  for `laurus mcp`), `laurus_runtime=debug`, or several with commas

`cargo xtask test` holds this list to the source: a variable read and not listed here, or listed and
read by nothing, fails it.

## Running

```sh
cargo run --release -p laurus -- sponza            # walk a scene of scenes/
cargo run --release -p laurus -- scenes/parkour    # play a game: over the rooftops, against the clock
cargo run --release -p laurus-editor               # start the editor on its hub: projects, templates and samples
cargo run --release -p laurus-editor -- sponza     # edit a scene
cargo run --release -p laurus -- capture sponza    # write sponza.png
cargo run --release -p laurus -- film arrival      # make a film of its cutscene, arrival.webm
cargo run --release -p laurus -- new my-game       # begin a project (--from says of what; with --mod-of a mod)
cargo run --release -p laurus -- export my-game    # make a folder of it that runs by itself
cargo run --release -p laurus -- cook my-game      # cook all it needs before it is opened
cargo run --release -p laurus -- sweep             # what can go of the library of cooked files
cargo run --release -p laurus -- words my-game     # what its tables of words lack; --out and --in for translators
cargo run --release -p laurus -- test my-game      # play its tests with no window and say which claims do not hold
cargo run --release -p laurus -- mcp my-game       # let an AI agent work on it
cargo run --release -p laurus -- help
cargo xtask ship                                   # build both programs to be handed on, in target/ship
```

A build of the engine is for the processor of the machine that made it. `cargo xtask ship` builds for every x86-64
processor from Haswell and Zen on (`x86-64-v3`) instead; export with that `laurus` what you give to others.

The samples on the editor's hub are the quickest way to see what the engine does: each opens as a project
of your own, copied to where your projects are, to play and take apart.

A scene names its models, which are looked for in `$XDG_DATA_HOME/laurus/sources`
(`~/.local/share/laurus/sources`) and are not part of the repository. WASD and a held mouse button
move the view, E and Q go up and down, the wheel sets the pace and the digits stand at the
scene's views. Without a scene the window shows a test pattern.

A pad's motion, which one can aim by (Settings, Controls), and its coloured light are not a person's to use on most
systems, though its buttons are; the game says so once and goes on. These rules in `/etc/udev/rules.d/71-pads.rules`, and
the pad plugged in again, let whoever sits at the screen feel the one and anyone set the other:

```
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_ACCELEROMETER}=="1", ATTRS{uniq}=="?*", TAG+="uaccess"
ACTION=="add", SUBSYSTEM=="leds", KERNEL=="input*:rgb:indicator", RUN+="/bin/chmod a+w /sys%p/multi_intensity /sys%p/brightness"
ACTION=="add", SUBSYSTEM=="leds", KERNEL=="input*:red|input*:green|input*:blue|input*:global", RUN+="/bin/chmod a+w /sys%p/brightness"
```

An AI agent works on a project through `laurus mcp`, which speaks the Model Context Protocol over its
standard input and output: it reads and changes scenes in deeds that can be undone, sees pictures of
them, plays them and checks scripts. It needs both programs built, `laurus` and `laurus-editor`, in one
folder. An agent is told of it as of any such server: the command is `laurus`, its arguments `mcp` and
the project's folder.

AMD's FSR 4 is not part of the repository either. Download the signed libraries of
[FidelityFX SDK 2.4.0](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK), then
`cargo run --release -p laurus -- fsr <folder>` takes the two it needs in from where they are, and
every scene is upscaled by them from then on. Intel's XeSS is taken in the same way from the `bin`
folder of [XeSS SDK 3.0.2](https://github.com/intel/xess/releases) by
`cargo run --release -p laurus -- xess <folder>`. NVIDIA's DLSS, which needs an RTX card and NVIDIA's driver, is taken in
from the folder `lib/Linux_x86_64/rel` of [DLSS SDK 310.9.16](https://github.com/NVIDIA/DLSS) by
`cargo run --release -p laurus -- dlss <folder>`, under NVIDIA's licence, which lies beside it. Where several are, the
card's maker says which runs first.

## Layout

| Crate | |
|---|---|
| `laurus`, `laurus-editor` | The command and the editor |
| `laurus-runtime` | The frame: world, schedules and the game plugin seam |
| `laurus-scene`, `laurus-asset` | Scenes and prefabs; stored formats, import and cook |
| `laurus-render`, `laurus-vk`, `laurus-shader` | The renderer, Vulkan behind a safe API, the shader build |
| `laurus-pe` | Loads AMD's signed Windows libraries on Linux |
| `laurus-color` | Colour science |
| `laurus-platform`, `laurus-wayland` | The platform seam and its Wayland backend |
| `laurus-input`, `laurus-audio`, `laurus-pipewire` | Input, sound and the PipeWire sink |
| `laurus-script` | The scripting seam |
| `laurus-core` | Shared vocabulary |
| `xtask` | `cargo xtask`, the repository's own checks |

## Licence

AGPL-3.0-or-later; see [`LICENSE`](LICENSE).
