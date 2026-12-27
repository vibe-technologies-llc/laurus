# Exporting a game

An export is a folder that runs by itself: the program and your game, packed.

## Export

```sh
laurus new first --from walk
laurus export first
./first/export/first
```

The first line of what `export` says is the folder, how many files it holds and how large they are. Running the program in it plays your game. Give the whole folder to whoever plays.

An export needs the programs built with `--release`, as at the start of this guide. It is refused where something in the project is broken, which `laurus check` tells you about.

## For other people's machines

The programs built at the start of this guide are for the processor of your machine, and may not start on an older or a different one. The export says which processors its program runs on. To give the game away, build the programs from the engine's source like this, and export with the `laurus` it makes:

```sh
cargo xtask ship
```

The programs are `target/ship/release/laurus` and `target/ship/release/laurus-editor`. They run on every x86-64 processor from Intel's Haswell and AMD's Zen on. A package in `program/` is built for the same processors by the export itself. A program started on a processor that lacks what it needs says what is missing and ends.

## One file

```sh
laurus export first --one-file
```

Beside the folder there is now a `.tar.gz` of it, and a `.sha256` to check it by.

## Into the menu

Whoever has the exported game can put it into their desktop's menu, and take it out again:

```sh
./first/export/first --install-entry
./first/export/first --remove-entry
```

## From the editor

```sh
laurus-editor first
```

Open the *Scene* menu and choose *Export project…*. Choose where the folder goes, and tick *As one file too* if you want the archive.

## Words for a shop

A software centre shows a game by what `project.toml` says of it. Add these lines, in your own words:

```toml add=project.toml
summary = "A small walk in the evening"
description = "Walk about a lit ground, and push a box and a ball."
made_by = "A made-up studio"
homepage = "https://example.org"
licence = "CC-BY-4.0"
```

Export again. The export now writes a metainfo file beside the game. With none of these lines it writes none, and nothing is filled in from your machine.

## A game with a plugin

`laurus export game` builds the package in `program/` itself, with `cargo`. It needs the link to the engine that [a plugin](a-plugin.md) makes, and the `laurus` that exports must be of the same version as that source.
