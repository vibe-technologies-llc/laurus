# Laurus

A game engine and editor in Rust, for open worlds and complex photorealistic scenes.

Laurus is at its beginning: the workspace, its rules and its checks exist, a window opens on
Wayland, tells the compositor what its pixels are, and a Vulkan device that can trace rays
presents into it. What it presents is a calibrated test pattern, encoded for the display it
is on: the renderer proper does not exist yet. [`docs/ROADMAP.md`](docs/ROADMAP.md) says what comes next.

- **Rendering**: geometry rasterized into a G-buffer with deferred texturing, and all lighting
  path traced from it on Vulkan. There is no raster lighting path.
- **Colour**: one wide-gamut working space end to end and a surface that tells the compositor
  what its pixels are, for correct wide-gamut and HDR output on Wayland.
- **Scale**: worlds are streamed against budgets; a frame's cost follows what is seen.
- **Editor and scripting**: an editor on the same renderer, and rhai behind a scripting seam.
- **Platforms**: Linux on Wayland and PipeWire first; Windows to follow.

## Requirements

- Stable Rust, plus nightly `rustfmt` for the formatter
- `rust-formatter`, [`cargo-nextest`](https://nexte.st) and `cargo-audit`
- A Wayland session, and `kwin_wayland` for the window tests, which host a compositor of
  their own (`LAURUS_HOSTED_COMPOSITOR=skip` passes over them)
- A GPU and driver with Vulkan 1.4 and hardware ray tracing, and the Vulkan validation
  layers for the tests that open a device (`LAURUS_GPU=skip` passes over them)
- `slangc`, the Slang compiler (the `shader-slang` package), which builds the shaders

## Checking

```sh
cargo xtask check    # format, advisories, clippy and tests
cargo xtask help     # the other tasks
```

There is no CI; `cargo xtask check` is the gate.

## Running

```sh
cargo run -p laurus
```

opens the window and presents into it until it is closed.

## Layout

| Crate | |
|---|---|
| `laurus`, `laurus-editor` | The command and the editor |
| `laurus-runtime` | The frame: world, schedules and the game plugin seam |
| `laurus-scene`, `laurus-asset` | Scenes and prefabs; stored formats, import and cook |
| `laurus-render`, `laurus-vk`, `laurus-shader` | The renderer, Vulkan behind a safe API, the shader build |
| `laurus-color` | Colour science |
| `laurus-platform`, `laurus-wayland` | The platform seam and its Wayland backend |
| `laurus-input`, `laurus-audio`, `laurus-pipewire` | Input, sound and the PipeWire sink |
| `laurus-script` | The scripting seam |
| `laurus-core` | Shared vocabulary |
| `xtask` | `cargo xtask`, the repository's own checks |

## Licence

AGPL-3.0-or-later; see [`LICENSE`](LICENSE).
