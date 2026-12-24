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

`crates/xtask` is the repository's own checks, a binary over a library. It reaches no workspace
crate, so a broken engine crate never stops the gate from building. The alias is in
`.cargo/config.toml`.

- `check` is the gate before a push, four steps in order: `rust-formatter --check`, `cargo
  audit`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run
  --workspace` (`the_gate_formats_audits_lints_and_tests_in_that_order`). It never rewrites
  what it checks. `fmt [--check]`, `audit`, `lint` and `test [-- <nextest args>]` run one step.
- **`fuzz [name] [--for 10m] [--seed n] [--play file]`** runs the tests of the nextest profile `fuzz`,
  which are those of every module named `fuzzed`, and streams what they say (`fuzzing.md`). A step carries what
  it sets in the environment beside its arguments (`given`).
- **`--changed` narrows `lint`, `test` and `check`** to what a change reaches, for the work between
  gates; the gate before a push stays whole. See *Narrowing to a change*.
- **`sweep` lists, and with `--remove` frees, the stale of every worktree's `target`.** See
  *Sweeping build folders*.
- A step prints one line. Its output is kept under `target/xtask/NN-<name>.log`; a failure
  shows the last `LINES_SHOWN_OF_A_FAILURE` lines without the build's progress and names the
  log. `--verbose` streams instead. The first failure stops the run unless `--keep-going`.
- **A tool that is not installed is named before any step runs** (`Error::ToolMissing`, with
  its remedy): `rust-formatter`, `cargo-audit`, `cargo-nextest`.
- The grammar is hand-written in `grammar.rs` (no argument-parsing crate: the tool that checks
  the build should build in a moment). A flag is refused on a task it does not change
  (`Error::NotForTask`), and what follows `--` goes to nextest untouched.
- A step is added to `plan.rs` and to `USAGE`, and the order test moves with it; CI runs
  the steps by name, so a new one is added to `.github/workflows/check.yml` too.
- `.claude/settings.json` allows the commands this file names, so the checks run unprompted.

## The lexed checks

Seven checks read the tree and run as tests of `xtask`'s `suite`, so `cargo xtask test` and the
gate run them. The logic is in the library (`source.rs`, `manifests.rs`, `layering.rs`,
`rules.rs`, `variables.rs`, `decoders.rs`); what belongs to this tree (the roots walked, the crate
graph, the exceptions, the names set aside, the list of decoders) is in the tests.

| Module | Holds | Rules file |
|---|---|---|
| `comments` | no source carries a comment | `rust-style.md` |
| `manifests` | pinning, inheritance, lints, membership, no minimum toolchain, no doctests, no profile with incremental off | `dependencies.md` |
| `layering` | no crate reaches one the graph keeps from it | `dependencies.md` |
| `rules` | a rule names only code that is written | `rust-style.md` |
| `variables` | every `LAURUS_*` variable the source names is in `README.md`, and every one it lists is named | `build.md` |
| `devices` | no test of the editor opens a device but through `a_device`, which honours `LAURUS_GPU` | `editor.md` |
| `decoders` | whatever reads what comes from outside is tried by a target or left out for a reason | `fuzzing.md` |

A rule a machine can check becomes one of these rather than prose: a function in the library
returning findings, a test over the tree asserting none, and tests over inputs that break it.

`variables` reads every source of `crates`, `.cargo` and `.config` but `xtask`'s own, whose tests
spell made-up names. A variable is a whole word of capitals, digits and underscores after
`LAURUS_`. A new one is written in the readme's *Environment* in the commit that reads it.

## Narrowing to a change

`--changed` asks git for the files that differ from the branch's upstream (`origin/HEAD` when it
has none) at their merge base: committed, staged, unstaged and untracked (`since_base`), and
`cargo metadata` for the crates and what depends on them (`Graph`). Which crates those files reach
is a pure function of the two and of the lock's difference (`reached`, over `Reach`, `Scope` and
`Difference`), so it is tested without git:

- A file under a crate reaches it and, through every kind of dependency, each crate that depends
  on it. A source or manifest there also reaches `xtask`, whose tests read every source of
  `crates` for comments and names.
- A file that a source takes in by its path (`#[path]`, `include!`, `include_str!`,
  `include_bytes!`, or `concat!` under `CARGO_MANIFEST_DIR`) also reaches the crate that takes it,
  and whoever takes that source in turn, beside what it reaches by where it lies
  (`inclusions.rs`). The sources are lexed, so a path spelled in a string is not one, and a test
  holds that each path taken in the tree names something there. A path is read from the folder
  of its source: a `#[path]` inside an inline module, and an out-of-line `mod` with no `#[path]`
  in a file another crate takes in, are not followed.
- `.claude`, `CLAUDE.md`, `README.md`, `rust-formatter.toml` and a folder of `crates` that is no
  member reach `xtask` alone.
- A changed `Cargo.lock` reaches the members whose resolved dependencies differ and what depends
  on them. `since_base` keeps the lock as it was at the merge base (`Changes::lock_before`) and
  `lock::difference` parses both (`Lock`), resolves each entry of `dependencies` to one package of
  its own lock (a name, a name and version or a full source are the same dependency however it
  is abbreviated), and walks from each member over the packages it reaches, each told by name,
  version, source and checksum, with the edges between them. A member is changed when that set
  or an edge in it differs, or when it is missing from either lock. The lock unites normal,
  build and dev dependencies, so it errs toward more. A lock missing at the base, unreadable,
  of a version other than 3 or 4, or with a dependency that resolves to no package or to
  several reaches everything.
- The root manifest (a lock beside it too), `rust-toolchain.toml`, `clippy.toml`, `.cargo`,
  `.config`, `scenes` and any file this list does not know reach everything: what is not known
  is not skipped. `docs`, `.github`, `LICENSE`, `.gitignore`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and
  `SECURITY.md` reach nothing.
- Formatting stays whole-tree. `audit` runs only where a `Cargo.toml` or `Cargo.lock` changed.
  What follows `--` is given to nextest after the crates reached.
- With nothing changed it says so and passes; with a change that reaches no crate only the
  formatting runs. It prints what it reached before it runs.

What is reached is still built as a part of the whole: `lint --changed` runs over the workspace, since cargo checks again only
what changed, and `test --changed` builds the workspace and has nextest run the crates reached (`only_of`). `-p xtask`
is passed only where nothing but the checks is reached, which then builds nothing of the engine
(`a_change_that_reaches_the_checks_alone_builds_nothing_of_the_engine`).

## Sweeping build folders

`sweep` reads `git worktree list` and measures each worktree's `target`, counting a hard-linked
file once. One walk gathers the fingerprints and output names while measuring every folder,
carrying the latest modification and the presence of a hard link up to its parents. A shared
file protects every folder containing it, even where it added no bytes. It never follows a symbolic link (a `target` that is one is left alone) and `remove`
refuses any path that is not strictly inside a folder named `target` (`Error::OutsideATarget`).
Without `--remove` it only lists. Stale is:

- **a unit superseded by a newer build**, in cargo's per-unit layout
  (`target/<profile>/build/<package>/<hash>`): units of one family (the same package, kind of
  unit, first source, built or only checked, and the features, profile, flags and target their
  fingerprint records) of which this is not the newest, untouched for `--days` (3 unless said).
  A unit with a file linked from elsewhere, as the finished binaries and libraries are, is
  never stale, nor is one whose family cannot be read.
- **an incremental folder** (`target/<profile>/incremental/<crate>`) untouched for `--days`.

Removal costs a rebuild at worst, never data, and what is in use is touched. The profile folders
looked into sit directly under `target` or one level down for a target triple.

## Tests

- **`cargo nextest run`, never `cargo test`**: a process per test, so a global one test sets
  never reaches another. `.config/nextest.toml` keeps the store under `target/nextest`, runs
  every test though one fails, and ends a test that hangs.
  The tests that need the machine to themselves (`pacing`) go first, when there is nothing to wait for, and the
  modules with the longest tests after them, so that none is left running alone at the end.
- A crate with integration tests sets `autotests = false` and one `[[test]]` named `suite` at
  `tests/suite.rs`, whose modules are the files beside it: one binary to link, and
  `cargo nextest run <module>::` runs one file.
- **What runs is chosen by nextest and never by `-p`** (`-E 'package(<crate>)'`, `test(<name>)`). Cargo settles the
  features of a dependency by what is built together, so `-p <crate>` asks for other ones of `syn`, `serde`, `rustix` and
  what stands on them than the workspace does: it builds hundreds of crates over beside those already there, and keeps both.
- A test needing the outside world (a GPU, a compositor, a sound server, a screen reader's bus) fails without it, and an
  environment variable of its suite set to `skip` passes over it: `LAURUS_GPU`,
  `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND`, `LAURUS_HOSTED_READER`. The readme lists these and the other
  variables (`LAURUS_FSR`, `LAURUS_VIRTUAL_PAD`, `LAURUS_LOG`), and `variables` holds the list to
  the source.
- **A test waits for what it waits for, never a fixed time**: a file written again is waited for
  until the stage has let go of what it read, a film until its decoder has caught up past its first
  still, a recording until it holds the sound asked of it, each against a generous deadline, so a
  busy machine slows it and does not fail it.
- **The tests of pacing run alone** (the group `alone-before-the-display` in
  `.config/nextest.toml`, which takes every test thread): they hold pictures to the display's real
  refreshes, which no wait can stand in for, and add their own length, about half a minute, to the gate. Alone in one gate is not
  alone on the machine, so **they judge a pace by what the machine did to each frame** (`Judge`, `judged.rs`, arithmetic over
  what a run saw, held by tests of its own):
  - Sixty pictures in a row shown for the refreshes their work calls for, with the world in its place, are right. So are sixty of
    seventy-five where something the machine did stands beside or shortly before each of the others: a frame that worked longer than it
    was asked to and usually does over it, that stood in line for a processor (`schedstat`) or for the card (its marks on the
    processor's clock), or a compositor that showed a finished picture later or told of one late (`Upset`).
  - Where the machine upsets more than half of the last 225 pictures, no stretch may come out even whatever the pace does, so it is
    judged by what it decided over them (`Misjudged`): that the world stepped by whole refreshes, that no frame was begun before its
    turn or left idle past it, that no more than eight waited before input for so long that they were shown a refresh later for it,
    and that frames were held for as long as their work calls for. A wait while the card was still at the frame before delayed
    nothing and is not counted.
  - Wrong is a quarter of seventy-five pictures with nothing to explain it, a quarter decided wrongly (a third for waits), waits in
    vain in every stretch of the last five hundred pictures, or none of them held for what their work calls for; it fails at once.
    A pace never seen to be right fails after a minute. What fails says what each picture was shown for and what the machine did to
    it. No run is passed over.
  - **A card that is always shared is no excuse by itself**: with two frames let on their way where more are needed, a judge that
    took it for one passed eight runs of eight. The bounds are from recordings of both paces, alone, beside a capture and beside a
    build as well.
  - How many refreshes are right comes from how long the frames were seen to work and to be on the card, so frames a busy machine
    made too heavy for one refresh are held to an even two, and may stay at two where being held for one proved too little before.
  - **They play no scene but where they need its settings**: a frame of a scene works 8 ms on the main thread in a debug build and
    13 or more once its core is shared, which with what the tests ask on top was more than a refresh, so whole runs failed for as
    long as others built. The test pattern works 2.5 ms.

## CI

`.github/workflows/check.yml` runs on every push to `master` and every pull request, on GitHub's
hosted Ubuntu, in three jobs:

- **`format`**: `cargo xtask fmt --check`, with nightly rustfmt and `rust-formatter` installed
  from the git URL in the repository's Actions variable `RUST_FORMATTER_GIT`. The formatter is not
  on crates.io and where it lives is the owner's to say, so the URL is never written in the tree;
  with the variable unset the job is skipped.
- **`audit`**: `cargo xtask audit`.
- **`build`**: `cargo xtask lint` and `cargo xtask test`, after the libraries the build links
  (PipeWire and SPA, Wayland, and `clang` for the PipeWire binding) and a pinned `slangc`, whose
  release archive is checked against its SHA-256 before it is unpacked. A new version of Slang
  moves `SLANG_VERSION` and `SLANG_SHA256` together.

A hosted runner has no GPU, compositor, sound server or bus of readers, so CI sets `LAURUS_GPU`,
`LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND` and `LAURUS_HOSTED_READER` to `skip`, and a test that needs one of them
and does not ask its variable fails there first. CI is not the gate: `cargo xtask check` on a
machine with all four is. Actions are pinned to a release, and the workflow reads the repository
and nothing else (`permissions: contents: read`).

**CI builds for a portable processor.** `.cargo/config.toml` builds for the machine it runs on
(`target-cpu=native`), which is right where that machine is the gate; on hosted runners a cached
`target` built on one with a newer processor holds proc-macros the next one cannot run, and rustc
dies of `SIGILL` loading them. So the workflow sets `RUSTFLAGS` to `-C target-cpu=x86-64-v2` for
every job: the variable wins over `build.rustflags`, and `rust-cache` keys on it, so a cache of
native builds is never restored there.

## Profiles

- **The crates of `symphonia` that read FLAC, Vorbis, Ogg and RIFF are built for `dev` with
  `overflow-checks` off**, as their arithmetic wraps on damaged files and is meant to: in `release` it does,
  and in a test the check would call a sound file's reader broken.
- **So is `skrifa`**, which fits letters to pixels as FreeType does and wraps where a font is broken, and `ttf-parser` is
  built without its `debug-assertions`: one of them calls a count no table could hold a mistake of the caller, where
  in `release` it is simply nothing read.
- **`rav1d` is built without its `debug-assertions` too.** One of them ends the process where two threads hold overlapping
  pieces of a buffer, and at the left edge of a picture `cdef` takes a piece two pixels wider than it reads, into the row
  another thread is writing: on sound films, in about one test in fourteen on a busy machine. Nothing reads those two.
- **And `basisu`**, whose count of blocks alike wraps where a file is damaged, as the C++ it follows does.
- `dev`: everything at `opt-level = 1` and **no debug info**. The tests are what a build is for most of the day, and they
  run in half the time at 1 that they do at 0, where an edit is built again no slower. The crates that do little work of
  their own and are long to compile (the manifest lists them) stay at 0. Debug info was a third of what lay in `target`, so
  a panic names its file and line but the lines of a backtrace are left out; `CARGO_PROFILE_DEV_DEBUG=line-tables-only`
  brings them back for one build, as does `profiling`.
- `quick`: `release` for whoever works on the engine, and what every picture of a change is taken with. **It is built incrementally**, with no LTO and many
  codegen units. Cargo builds `release` anew at each edit unless told otherwise, and `rustc` refuses incremental together with LTO, so it is a profile of its own.
  **Incremental is never turned off**: no `incremental = false` in a profile (`a_profile_that_turns_incremental_builds_off_is_refused`) and no variable that does the same.
- `release`: what is shipped, and what a frame is timed in. `opt-level = 3`, one codegen unit, thin LTO, symbols stripped, `panic = "abort"`.
  **A panic ends the process**, so nothing a script, a file or the network supplies may reach
  one: a clamp with bounds from outside sorts them first, and a budget, not `catch_unwind`,
  stops a runaway script.
- `profiling`: release with line tables, for a profiler.
- `target-cpu=native` is set for every build in `.cargo/config.toml`; a build meant for other
  machines will set its own baseline when packaging starts.
