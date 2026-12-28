---
paths:
  - "crates/laurus-fetch/**"
  - "crates/laurus-editor/src/fetching.rs"
  - "crates/laurus-editor/src/fetching/**"
  - "crates/laurus-editor/src/panels/free.rs"
  - "crates/laurus-editor/src/editor/tests/free.rs"
---

# Assets given away, fetched on request

The Free assets pane brings CC0 work from libraries into the project. `laurus-fetch` is reached by `laurus-editor`
alone, so no game carries it and no agent reaches it (`mcp.md`).

## What leaves the machine

- **Nothing is asked until a person asks**: no thread or connection before the first search is sent off.
- **A request says `laurus/<version>` and nothing else** (`SAYS_IT_IS`): no contact, cookie, referer or anything of the
  project. A library that asks for more is left out.
- What is typed leaves only where the library searches (ambientCG, not Poly Haven).

## The seam

- **A library is a `Giver` behind it a `Gives`** (`offers`, `forms`); how a form is made up (`Holds`) stays inside.
- Poly Haven: files with length and MD5; **its API asks that it be named where its work is shown**, which the pane
  does. ambientCG: zips with a length and no digest; for a model, the highest mesh quality (HQ, then SQ, then LQ)
  is offered for each picture size and coding.
- A sky is offered in its smaller coding (`skies_of`; HDR loses less than cooking does), none wider than
  `MOST_THOUSANDS_OF_A_SKY`, nothing over `MOST_BYTES_OF_AN_ASSET`, no coding not read. Relief is OpenGL's.

## What is received is distrusted

- **An `Address` is HTTPS to the library's hosts only**, redirects too (`MOST_TIMES_SENT_ON`, followed by us).
- Lengths are capped before anything is kept; a file of another length or digest than said is refused.
- Names are letters, digits, `-`, `_` (`names.rs`); side files stay in the folder, four deep, of linkable kinds.
  Archive entries are bounded (`archive.rs`): materials and skies are written under our names, while a model archive's
  OBJ, MTL and linked pictures keep the names by which they name one another (refused if any fails `names.rs` or is
  missing; where several OBJ files lie in one archive, the largest by uncompressed size is taken).
- A model is not taken without all it links to, nor a sky unreadable to its last row (`is_whole`).
- Readers have fuzz targets.

## Whole or not there

- **Fetched into a hidden folder, synced, renamed** (`staged`, `Standing::lands`); dropped or crash leftovers are
  removed.
- One thread looks and one fetches in order (`Fetching`). Waits are cut into `LOOKS_WHETHER_IT_IS_WANTED_EVERY` so
  stop is immediate; `LONGEST_SILENCE` gives up.
- **`tokio` turns inside `Reach` alone.**

## Where it lands

- `models|materials|skies/<library>/<name>-<size>/`, ordinary project folders. What is there is not fetched again,
  known by where it lies.
- A material lands as a `Swatch` (a metre wide if unsaid) with a material file `<name>.toml` beside it (`materials.md`)
  and pictures `colour`, `relief`, `rough`; alpha and metal are joined as glTF has them.
- A sky stays the file it came as.
- **A `pack.toml` beside it credits it** (name, page, maker, CC0-1.0), so exports and packs do.

## From one project to another

- **What another project fetched is copied from there** (`Lent`, `fetched/<library>/` in the person's settings).
- **Only as it came**: every file hashed on copy (`standing_as_in`), else the next project, then the library. A form
  given anew differs (`Form::told_apart_by`). A copy, not a link, as either may be worked on.
- That record is a hint: unreadable is none, and its names stay inside (`within_a_folder`).

## The pane

- Every state says what is so; unreachable is told from a wrong answer (`is_out_of_reach`). A sky's size is remembered
  apart (`WANTED_OF_A_SKY_AT_FIRST`).
- **Tests reach no network**: `served.rs` answers on 127.0.0.1 through `Through::Loopback`, so hosts are still checked.
- `--picture` waits up to a minute for a library, and asks it in earnest.
