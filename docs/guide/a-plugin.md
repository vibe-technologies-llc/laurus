# A plugin

Scripts cannot do everything, and they are slow where much must happen every step. A game can bring its own Rust: a plugin, which adds parts, verbs and systems to the engine.

## Begin

```sh
laurus new game --from plugin
laurus test game
```

The tests say `passed over`: plain `laurus` does not have the game's plugin.

## Give the package the engine

The folder `game/program` is a cargo package. It builds the engine along with your plugin, so it needs to find the engine's source. It looks for it at `program/engine`. Make that a link to where you keep the source, and copy the engine's lock file so that both build the same crates:

```sh
ln -s /path/to/laurus game/program/engine
cp /path/to/laurus/Cargo.lock game/program/Cargo.lock
```

`program/.gitignore` already keeps the link out of your repository. Whoever builds your game makes their own.

## Build and run it

```sh
cd game/program
cargo run --release -- test ..
cargo run --release -- ..
```

The first build takes a while. The tests now say `holds`. The second command plays the game: a box turns on a post, and walking over the plate makes it turn faster.

## What the plugin adds

A part, in `program/src/spins.rs`:

```rust from=program/src/spins.rs
laurus_scene::part! {
    "spins" => Spins says "Turns its entity about the upright for as long as the game goes on." {
        degrees_a_second: f32 = 90.0, Kind::number(-FASTEST, FASTEST, "°/s"), "How far it turns in a second, clockwise seen from above.";
    }
}
```

A part is written in a scene like any of the engine's:

```toml from=scenes/start.toml
[entities.top]
place.at = [0.0, 1.6, -3.0]
model.file = "models/box.glb"
spins.degrees_a_second = 45.0
```

And a verb that scripts call:

```rhai from=scripts/faster.rhai
fn touches(other) {
    if other.person == () {
        return;
    }

    spin_faster(find("top"), 2.0);
}
```

The plugin itself says what it adds:

```rust from=program/src/spins.rs
impl Plugin for Spinning {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.part::<Spins>()?.verbs(&[SPIN_FASTER]);
        into.every_step(Fixed::Step, spins_turn);

        Ok(())
    }
}
```

Change `45.0` in the scene, or the `2.0` in the script, and run again.

## The editor

The plain editor does not have your plugin. It keeps the parts it does not know and saves them back unchanged.

Next: [exporting](exporting.md).
