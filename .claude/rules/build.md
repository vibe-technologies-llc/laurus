---
paths:
  - "crates/xtask/**"
  - ".cargo/**"
  - ".config/**"
  - ".github/**"
  - "Cargo.toml"
  - "rust-toolchain.toml"
  - "rust-formatter.toml"
  - ".claude/settings.json"
---

# The gate, the checks and the profiles

## `cargo xtask`

`crates/xtask` is the repository's checks. It reaches no workspace crate, so a broken engine never stops the gate
from building.

- `check` is the gate before a push: format check, audit, clippy with `-D warnings`, nextest. It never rewrites what
  it checks. `--changed` narrows `lint`, `test` and `check` (*Narrowing to a change*); the pre-push gate stays whole.
- `ship` builds `laurus` and `laurus-editor` with `--release` into `target/ship`, for the processor what is shipped is
  built for (*Profiles*), by `RUSTFLAGS` in the environment, which overrides `.cargo/config.toml`. It is no part of `check`.
- `fuzz` runs the nextest profile `fuzz`, every module named `fuzzed` (`fuzzing.md`).
- A step's output is kept under `target/xtask/`. A missing tool is named before any step (`Error::ToolMissing`).
- The grammar is hand-written (`grammar.rs`) so the tool builds in a moment.
- **A new step** goes in `plan.rs`, `USAGE`, the order test and `.github/workflows/check.yml`, which runs steps by name.
- `.claude/settings.json` allows the commands this file names.

## The lexed checks

Checks that read the tree and run as tests of `xtask`'s `suite`. Logic is in the library; what belongs to this tree
(roots, crate graph, exceptions) is in the tests.

| Module | Holds | Rules file |
|---|---|---|
| `comments` | no source carries a comment | `rust-style.md` |
| `manifests` | pinning, inheritance, lints, membership, no minimum toolchain, no doctests, no profile with incremental off | `dependencies.md` |
| `layering` | no crate reaches one the graph keeps from it | `dependencies.md` |
| `rules` | a rule names only code that is written | `rust-style.md` |
| `variables` | every `LAURUS_*` variable the source names is in `README.md` (*Environment*), and back | `build.md` |
| `devices` | no test of the editor opens a device but through `a_device`, which honours `LAURUS_GPU` | `editor.md` |
| `decoders` | whatever reads what comes from outside is tried by a target or left out for a reason | `fuzzing.md` |
| `scratch` | no test outside `laurus-fuzz` and `xtask` calls `process::id()`, so every scratch folder goes through `Scratch` | `rust-style.md` |

A rule a machine can check becomes one of these: a library function returning findings, a test over the tree and
tests over inputs that break it.

## Narrowing to a change

`--changed` takes the files differing from the upstream's merge base, untracked too (`since_base`), and works out the
crates reached purely (`reached`), so it is tested without git.

- A file under a crate reaches it and all dependents; a source or manifest also reaches `xtask`, which reads them all.
- A file taken in by path (`#[path]`, `include!` and kin) reaches the taker (`inclusions.rs`). Not followed: a
  `#[path]` inside an inline module, and an out-of-line `mod` without `#[path]` in a file taken in by another crate.
- `.claude`, `CLAUDE.md`, `README.md`, `rust-formatter.toml` and non-member folders of `crates` reach `xtask` alone.
- A changed `Cargo.lock` reaches members whose resolved dependencies differ (`lock::difference`); a lock that cannot
  be compared reaches everything.
- The root manifest, toolchain, `clippy.toml`, `.cargo`, `.config`, `scenes` and **any unknown file reach
  everything**. `docs`, `.github` and the top-level project documents reach nothing.
- Formatting stays whole-tree; `audit` runs only where a manifest or lock changed.
- `lint` still runs over the workspace and `test` builds it, running only the crates reached (`only_of`). `-p xtask`
  is used only when nothing else is reached, building none of the engine.

## Sweeping build folders

`sweep` measures each worktree's `target` (hard links once) and lists the stale; `--remove` frees it. It follows no
symbolic link and removes only strictly inside a folder named `target` (`Error::OutsideATarget`).

Stale, untouched for `--days`: a build unit superseded by a newer one of its family, an incremental folder and a
scratch folder left under `target/tmp`. A unit with a file linked from elsewhere, or whose family cannot be read, is
never stale. Removal costs a rebuild at worst.

## Tests

- **`cargo nextest run`, never `cargo test`**: a process per test, so globals do not leak. `.config/nextest.toml` sets
  `test-threads = 6` and a fast `default-filter` for everyday runs and `--changed`, keeping the heavy GPU, hosted,
  editor, simulation and fuzz suites in `--profile full` (and explicit `-E` / test filters).
- A crate's integration tests are one `[[test]]` `suite` (`autotests = false`), modules being the files beside it.
- **Choose with `-E`, never `-p`**: `-p` settles other features and builds hundreds of crates twice.
- A test needing a GPU, compositor, sound server or reader bus fails without it unless `LAURUS_GPU`,
  `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND` or `LAURUS_HOSTED_READER` is `skip`. `LAURUS_FSR`,
  `LAURUS_VIRTUAL_PAD` and `LAURUS_LOG` are the other variables.
- **A test waits for what it waits for, never a fixed time**, against a generous deadline.
- **Pacing tests run alone** (group `alone-before-the-display`), holding pictures to real refreshes. Alone in a gate is
  not alone on the machine, so **they judge a pace by what the machine did to each frame** (`Judge`, `judged.rs`):
  - A wrong refresh count is excused only where the machine did something (a long frame, waiting for processor or
    card, a late compositor, `Upset`). Where it upsets most frames, the decisions are judged instead (`Misjudged`).
    No run is passed over.
  - **A card that is always shared is no excuse by itself**: such a judge passed a broken pace eight runs of eight.
  - They play the test pattern, not a scene, except for settings: a debug scene frame (13 ms shared) exceeds a refresh.

## CI

`.github/workflows/check.yml` runs on pushes to `master` and pull requests, in jobs `format`, `audit` and `build`.

- `format` installs `rust-formatter` from the Actions variable `RUST_FORMATTER_GIT`, else is skipped. **The URL is
  never written in the tree**, as where it lives is the owner's to say.
- `build` installs the linked libraries and a `slangc` checked by hash: `SLANG_VERSION` and `SLANG_SHA256` move
  together.
- Hosted runners have no devices, so the four variables are `skip`; a test not asking its variable fails there. CI is
  not the gate.
- Actions are pinned; `permissions: contents: read`.
- **Every job updates stable first**: a runner's image carries one weeks old, which neither reads a manifest using what
  was stabilized since nor lints as this machine does.
- **CI builds with `-C target-cpu=x86-64-v2`** (`RUSTFLAGS`): with `native`, cached proc-macros from a newer runner die
  of `SIGILL`.

## Profiles

- **Some crates are built for `dev` without checks that fire on sound or broken input**: `overflow-checks = false` in
  `dev` covers symphonia's readers, `basisu`, `skrifa`, `opus-rs` and `rav1e`; `ttf-parser` and **`rav1d`** stay
  without `debug-assertions`, one of which ends the process on sound films about one run in fourteen.
- `dev`: `opt-level = 0`, `overflow-checks = false`, **no debug info** (a third of `target`), with compute-heavy
  dependencies at 2, `laurus-asset`, `laurus-audio`, `laurus-core`, `laurus-interface`, `laurus-navigation`,
  `laurus-net`, `laurus-physics`, `laurus-scene`, `laurus-script` and `xtask` at 1, and
  the pure-Rust codecs (`opus-rs`, `rav1d`, `rav1e`) at 3 for fast builds and tests.
  `CARGO_PROFILE_DEV_DEBUG=line-tables-only` brings lines back for one build.
- `.cargo/config.toml` caps `jobs` and `.config/nextest.toml` caps `test-threads` so parallel worktree builds and test
  runs do not pin every core; `laurus-shader` caches compiled shaders by content under the user's cache folder across
  worktrees and profiles, embeds compiled SPIR-V directly via `include_bytes!`, and `xtask` strips its own
  `CARGO_MANIFEST_*` / `CARGO_PKG_*` environment variables when spawning nested `cargo` steps so build scripts do not
  rebuild across `cargo xtask` and direct `cargo` runs.
- `quick`: `release` for work on the engine and for pictures of a change, incremental, no LTO (`rustc` refuses both).
  **Incremental is never turned off**, by profile or variable.
- `release`: shipped and timed. `panic = "abort"`: **nothing from a script, file or network may reach a panic**: sort a
  clamp's outside bounds first, and stop a runaway script by budget, not `catch_unwind`.
- **No path of the machine that built it is in a program handed on** (`trim-paths` of `release`, which `quick` and `profiling`
  inherit): an exported game is that very program, and a home folder names its person.
- `profiling`: release with line tables.
- **Work on the engine is `target-cpu=native`; what is handed on is built for `x86-64-v3`** (AVX2, BMI, FMA: Haswell
  and Zen on): by `cargo xtask ship`, and by an export that builds a `program_package` (*Exporting* in `scene.md`). The
  baseline is `BASELINE` in `laurus-runtime`, which a test of `xtask` holds to what `ship` is given.
- **A program says for itself that a processor lacks what it was compiled for** (`refused_by_the_processor`, the first
  thing each `main` does): the features rustc was given are compared with what `cpuid` says, never with
  `is_x86_feature_detected!`, which is folded to true for them. It names what is missing and exits with a code of its own.
  `run` is kept out of `main` (`inline(never)`) and the check does scalar work alone, because it is itself compiled for
  what it asks about: `black_box` keeps its comparison from becoming BMI's `andn`. Nothing checks this; after a change
  to it, its machine code built for the baseline is read for instructions the baseline brought. The state XSAVE keeps for AVX is asked only as far as `OSXSAVE`; `XCR0` is not read. On another
  architecture than x86-64 it says nothing.
