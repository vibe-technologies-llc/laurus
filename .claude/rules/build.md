---
paths:
  - "crates/xtask/**"
  - ".cargo/**"
  - ".config/**"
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
- A step prints one line. Its output is kept under `target/xtask/NN-<name>.log`; a failure
  shows the last `LINES_SHOWN_OF_A_FAILURE` lines without the build's progress and names the
  log. `--verbose` streams instead. The first failure stops the run unless `--keep-going`.
- **A tool that is not installed is named before any step runs** (`Error::ToolMissing`, with
  its remedy): `rust-formatter`, `cargo-audit`, `cargo-nextest`.
- The grammar is hand-written in `grammar.rs` (no argument-parsing crate: the tool that checks
  the build should build in a moment). A flag is refused on a task it does not change
  (`Error::NotForTask`), and what follows `--` goes to nextest untouched.
- There is no CI. A step is added to `plan.rs` and to `USAGE`, and the order test moves with it.
- `.claude/settings.json` allows the commands this file names, so the checks run unprompted.

## The lexed checks

Four checks read the tree and run as tests of `xtask`'s `suite`, so `cargo xtask test` and the
gate run them. The logic is in the library (`source.rs`, `manifests.rs`, `layering.rs`,
`rules.rs`); what belongs to this tree (the roots walked, the crate graph, the exceptions, the
names set aside) is in the tests.

| Module | Holds | Rules file |
|---|---|---|
| `comments` | no source carries a comment | `rust-style.md` |
| `manifests` | pinning, inheritance, lints, membership, no minimum toolchain, no doctests | `dependencies.md` |
| `layering` | no crate reaches one the graph keeps from it | `dependencies.md` |
| `rules` | a rule names only code that is written | `rust-style.md` |

A rule a machine can check becomes one of these rather than prose: a function in the library
returning findings, a test over the tree asserting none, and tests over inputs that break it.

## Tests

- **`cargo nextest run`, never `cargo test`**: a process per test, so a global one test sets
  never reaches another. `.config/nextest.toml` keeps the store under `target/nextest`, runs
  every test though one fails, and ends a test that hangs.
- A crate with integration tests sets `autotests = false` and one `[[test]]` named `suite` at
  `tests/suite.rs`, whose modules are the files beside it: one binary to link, and `-p <crate>
  <module>::` runs one file.
- A test needing the outside world (a GPU, a compositor, a sound server) fails without it, and an
  environment variable of its suite set to `skip` passes over it: `LAURUS_GPU`,
  `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND`.

## Profiles

- `dev`: no optimisation, line tables only, debug info split out of the link; dependencies at
  `opt-level = 1` with no debug info. A crate with hot code gets its own `opt-level` override
  when it lands, as a renderer or a decoder at level 0 is not usable.
- `release`: `opt-level = 3`, one codegen unit, thin LTO, symbols stripped, `panic = "abort"`.
  **A panic ends the process**, so nothing a script, a file or the network supplies may reach
  one: a clamp with bounds from outside sorts them first, and a budget, not `catch_unwind`,
  stops a runaway script.
- `profiling`: release with line tables, for a profiler.
- `target-cpu=native` is set for every build in `.cargo/config.toml`; a build meant for other
  machines will set its own baseline when packaging starts.
