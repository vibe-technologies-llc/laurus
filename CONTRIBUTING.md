# Contributing

Laurus is a game engine and editor in Rust for open worlds and photorealistic scenes. A wrong
picture is a defect, and so is a late frame: a change is held to both.

## Before you start

- What is planned is in `docs/ROADMAP.md` and the files beside it. For something larger than a
  fix, open an issue first, so the shape can be agreed before the work is done.
- `CLAUDE.md` is the map of the project: its crates, what the layering protects and what is
  settled. The design of each part is in `.claude/rules/`, one file a subject. Read the one for
  the code you touch; a change that makes a rule untrue changes the rule in the same commit.
- `README.md` lists what the build needs.

## Writing the change

- Rust 2024 on a current stable toolchain, formatted by `rust-formatter`, never `cargo fmt`.
- No comments, in any language. What one would say goes into a name, a type or a function, and
  what belongs to the design goes into `.claude/rules/`. A test refuses a comment anywhere in the
  tree.
- Errors are a `thiserror` enum per crate, a variant for each failure carrying its typed values.
- A stored format is migrated, never rejected: a change to one ships with a migration and a test
  of the older shape.
- `unsafe` lives in `laurus-vk` and `laurus-pe` alone.
- A test's name is a sentence saying what holds. Tests run through `cargo nextest run`.
- A dependency is written with its full version, at the latest release, with only the features
  the code uses, and a pure Rust crate is chosen over one that builds C.

## Checking it

`cargo xtask check` runs the format, the advisories, clippy and every test, and is the gate
before a change lands. The tests that need a GPU, a compositor, a sound server or a bus of screen readers are passed
over with `LAURUS_GPU`, `LAURUS_HOSTED_COMPOSITOR`, `LAURUS_HOSTED_SOUND` or `LAURUS_HOSTED_READER` set to `skip`; CI runs
without them, so say in the pull request which of them you could not run. A change to the
picture or the editor is shown with `laurus capture` or `laurus-editor --picture`.

## Commits and pull requests

- Commit messages are Conventional Commits in lower case: `feat(render): trace shadows from the
  G-buffer`, with a body where the reason is not obvious.
- A finished roadmap entry is cut from the roadmap, never ticked.
- Keep a pull request to one subject. History is kept linear, so a pull request is rebased
  rather than merged.

## Licence

Laurus is under the GNU Affero General Public License, version 3 or later. What you contribute is
under the same licence.

Everyone taking part is held to the [code of conduct](CODE_OF_CONDUCT.md).
