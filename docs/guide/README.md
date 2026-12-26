# Making games with Laurus

This guide is for someone who has not made a game with this engine yet. Each page is one subject. Every step is something you do, followed by what you then see.

## Before you begin

Get the engine's source and build the two programs. What the machine needs is listed under [Requirements](../../README.md#requirements).

```sh
cargo build --release -p laurus -p laurus-editor
```

The programs are `target/release/laurus` and `target/release/laurus-editor`. Put that folder on your `PATH`, or write the whole path where the guide says `laurus`.

## Beginnings

A project is never started from an empty folder. It is started from a beginning, which is a small finished thing you can read in a quarter of an hour and then change.

```sh
laurus new first --from walk
```

The beginnings are `empty`, `walk`, `flat`, `several` and `plugin`. Without `--from` you get `walk`. The editor's hub offers the same five when you open `laurus-editor` with nothing named.

## Pages

1. [A first scene in 3D](first-scene-3d.md), from the `walk` beginning.
2. [A first scene in 2D](first-scene-2d.md), from the `flat` beginning.
3. [A first script](first-script.md).
4. [Playing together](playing-together.md), from the `several` beginning.
5. [A plugin](a-plugin.md), from the `plugin` beginning.
6. [Exporting a game](exporting.md).

Everything a script can do is printed by `laurus scripting`, and written out with an example of each by:

```sh
laurus scripting --reference reference
```
