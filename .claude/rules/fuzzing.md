---
paths:
  - "crates/laurus-fuzz/**"
  - "crates/**/fuzzed.rs"
  - "crates/**/fuzzed/**"
  - "crates/xtask/**/decoders.rs"
---

# Broken input for every decoder

Whatever reads a file, socket, clipboard or script is a target of `laurus-fuzz`, our own fuzzer in safe Rust:
`cargo-fuzz` needs nightly and C++ and knows neither our seals nor what is sound.

## How it works

- **A target is a test**: a `Fuzzer` over seeds (`of_bytes`, `of_text`) and a closure giving a `Verdict`, in each
  crate's `src/fuzzed.rs`.
- The test runs itself as a child: memory limited (`limits.rs`), panics caught (`trial.rs`), input written down before
  tried, startup allowed `STARTS_WITHIN`.
- **A watched child asks for no core dump** (`asks_for_no_core_dump`, by making itself not dumpable): a crash on
  purpose would otherwise wait for the system's dump service. A limit of nothing does not hold back a core
  pattern that is piped to a program. One played by hand (`--play`) is dumped as any program.
- **Time is processor time** (`clocks.rs`), never more than the wall's, so a busy machine fails nothing; what sleeps is
  caught by the wall (`waits_for_what_sleeps`). Without `/proc`, wall only.
- **Every seed must be taken**, or it tests only the refusal. New acceptances and refusal reasons join the seeds.
- **A digest is made right again** (`sealed_by`) on all but one in `SEALED_BUT_ONE_IN`.
- The gate's dice seed is fixed; a run by hand takes the clock's and prints it.

## What is watched

No panic, overflow or out-of-range index, at most `within` memory (256 MiB) and `no_longer_than` (2 s). The closure
asserts the rest: finite numbers, valid indices, paths inside, and **what is taken is written and read back the same**,
which finds checks writer and reader do not share.

## Running it

- The gate gives each target 1000 inputs or a second. `cargo xtask fuzz [name] --for 10m`; `-- -p <crate>`.
- A failure is shrunk into `target/tmp/fuzz/` and played with `cargo xtask fuzz <target> --play <file>`.
- **A finding is mended with a test of its input beside the reader, never by narrowing the target.**

## Which decoders there are

`DECODERS` (`crates/xtask/tests/decoders.rs`) lists every reader of outside data as `TriedBy` or `LeftOut` with a
reason. They are found by their calls (`READS`), so **a new decoder fails the gate until it has a target**. One making
none of those calls goes unseen: add its call and file (the editor's raw layout is listed by hand).

- **Never break the driver or the compiler**: they are not ours. Checks stand before them (video bitstream,
  `laurus-runtime` gives the card only a few fixed broken films; shader text, reflection and SPIR-V, `materials.md`).
- Left out are what a digest vouches for, what the person or system gives, what our build made, and letters any bytes
  do for.
- The agent's tools that need a device, time or disk are left to the tests over the pipe (`mcp.md`).
- The editor's own memory, layout, unsaved work and id following have `fuzzed` modules too, as do scripts, marks,
  conditions and console lines.
- A seed that is taken may carry what the reader must drop (zero direction, escaping path), so a broken reader fails
  on the seed itself.
