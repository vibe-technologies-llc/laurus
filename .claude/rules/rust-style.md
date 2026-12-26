# Rust style

Strict: a violation is a defect.

## Formatting

- **`rust-formatter`, never `cargo fmt` or `rustfmt`**: it drives nightly rustfmt with settings
  the plain tools do not carry, and formats the manifests too. `--check` is read-only and
  exits 1 with a diff.
- `rust-toolchain.toml` keeps cargo on stable; `rust-formatter.toml` puts the formatter on
  nightly, since stable rustfmt lacks `StdExternalCrate` grouping and import merging.
- Imports: `std`, external, `crate`; one `use` per root crate. The formatter reorders, so
  re-read a `use` line before string-matching it.
- Edition 2024 everywhere and its idioms (let chains, `is_none_or`, `repeat_n`); no
  `rust-version`, held by `a_minimum_toolchain_is_refused_wherever_it_is_set`.

## Comments

**Never write a comment** (`//`, `///`, `//!`, `/* */`, `#`), invariants, hardware or protocol
constraints and footguns included. Instead:

- name the value (`const LINES_SHOWN_OF_A_FAILURE`);
- type the constraint (a newtype, a variant, `NonZero`);
- extract the step into a named function;
- put design facts in `CLAUDE.md`, `.claude/rules/` or `docs/`.

**A test refuses a comment anywhere in the tree**: `no_source_in_the_workspace_carries_a_comment`
(`crates/xtask/tests/comments.rs`) walks `crates`, `.cargo`, `.config`, `.claude`, `.github` and the
root manifests through `comments_in`, which tells a comment from a string, a raw string, a character
and a lifetime: `//`, `///`, `//!` and nested `/* */` in `.rs`; `//` and unnested `/* */` in
`.slang`; `#` in `.toml`, and in `.sh`, `.yml` and `.yaml` where it opens a word. A shebang is
allowed on the first line of a `.sh`. `target`, `.git` and `worktrees` are skipped; Markdown and
JSON are not walked. A new source language is added to `Tongue` before its first file lands.

## Paragraphs

Group statements by kind with a blank line between groups: the bindings, then the assertions,
then the next bindings. The subject under work is bound in a paragraph of its own, apart from
what is derived by working on it. Follow the data flow where that reads better.

## Collections and sync

- **`ahash` only where no key comes from outside**: the standard hasher for anything keyed by
  a file's, a script's or the network's data; `AHashMap` and `AHashSet` for keys the engine
  made.
- **`BTreeMap` and `BTreeSet`** where order matters or the output is shown, as every check in
  `xtask` reports in a stable order.
- **`parking_lot::{Mutex, RwLock}`, never `std::sync`'s**: `clippy.toml` disallows both and
  `disallowed_types` is denied workspace-wide.

## Tests

- A test's name is a sentence saying what holds: `a_slang_block_ends_at_its_first_close`.
- Unit tests sit in a `tests` module beside the code, in a file of its own once they are long
  (`source/tests.rs`). A crate's integration tests are one binary, `suite`, a module a file
  (`build.md`).
- **A test pinning a rule owes an input that breaks it.** Every check in `xtask` is driven
  over the tree and over inputs made to fail it, so a check that could never fire is caught.
- A scratch folder is made through `Scratch` of `laurus-fuzz` (`Scratch::named` in unit tests,
  `Scratch::under` with `CARGO_TARGET_TMPDIR` in integration tests), which names it by the process
  id and a counter, empties what lies there before use and removes it on drop; `xtask` keeps
  `scratch_folder` of its own. `no_test_calls_process_id_outside_fuzz_and_xtask`
  (`crates/xtask/tests/scratch.rs`) refuses `process::id()` in test code elsewhere.

## Rules name code that exists

**A test refuses a rule that names code that is gone**:
`every_name_a_rule_spells_as_code_is_written_in_the_source` (`crates/xtask/tests/rules.rs`) reads
every backticked name in `CLAUDE.md` and `.claude/rules/*.md` (a bare name, `name()` or
`Type::name`) that is spelled as code is: snake_case, UPPER_SNAKE or CamelCase of two humps or
more. It fails when no source under `crates`, `.cargo`, `.config` or `.github`, nor a root manifest, holds
it as a whole identifier or a file's stem. A name that belongs to another program, a protocol
or a crate's feature sits in the test's `WRITTEN_BY_OTHERS`, and a listed name no rule uses
fails too. So a rule describing what is not built yet says it in prose and names nothing.
