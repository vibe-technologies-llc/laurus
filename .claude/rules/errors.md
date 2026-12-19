# Error handling

Per crate: one `thiserror` enum `Error` and `pub type Result<T>`. A variant names one failure
and carries the typed values that describe it; a foreign failure is a `#[source]` beside what
was being done.

## Rules

- **No stringly descriptions**: no `String`, `&str`, `Box<dyn Error>`, `anyhow` or `eyre` as an
  *explanation*, in a library or a binary; callers must be able to `match`. A string appears
  only to *identify* what was typed or named (`UnknownTask { word }`, a `PathBuf`).
- **A foreign error is kept, not flattened**: `Spawn { program, source }` names the program
  that would not start and keeps the `io::Error`; `Read { path, source }` names the file.
  Where one foreign type serves many calls, pair it with an enum of the operations.
- **Untypeable text goes to `tracing`** where a foreign API offers only `Display`.
- **A field named `source` is the `#[source]`**; name other values for what they are.
- **`transparent` only where the layer adds no context; `#[from]` only where the lower error
  has every field the upper would add.** Else write the wrapper with its context.
- **No `#[non_exhaustive]`**: internal, and it forces `_ =>` arms.
- **A variant lands with the code that raises it**, and one nothing constructs is removed.
- **`size_of::<Error>() <= 128`**: `result_large_err` is denied workspace-wide and every crate
  with an `Error` has a guard test, as `error_stays_small_enough_for_result_large_err`. Box
  the *named* foreign error (`Manifest`'s `Box<toml::de::Error>`), never `Box<dyn Error>`.
- **A binary prints the error and then each cause below it**, as `xtask`'s `main` does, so
  what a `#[source]` holds is never lost at the top.

## A finding is not a failure

What a check finds wrong in the tree is data it returns, not an `Error`: `Fault` (a manifest
breaking a rule), `Stray` (an edge outside the crate graph), `Gone` (a rule naming code that is
gone), `Comment`. Each is a plain enum or struct of typed values that says itself through
`Display`; a check returns every one it finds and the test prints them together. `Error` is
kept for what stopped the check from running at all.
