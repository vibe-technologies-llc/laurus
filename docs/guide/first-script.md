# A first script

A script is a text file that one thing wears. You will make a ball that jumps when you press E beside it, and a test for it.

## Begin

```sh
laurus new first --from walk
```

## Write the script

Make `scripts/hop.rhai` in the project:

```rhai new=scripts/hop.rhai
let speed = 4.0;

fn begins() {
    asks("hop", "KeyE, PadWest");
}

fn each_frame(seconds) {
    if pressed("hop") {
        let away = me.place.at - find("person").place.at;

        if away.x * away.x + away.z * away.z < 9.0 {
            set_velocity(me, vec(0.0, speed, 0.0));
        }
    }
}
```

`begins` runs when the game starts. It asks for a key by what the key does, so the player can bind it anew. `each_frame` runs for every picture. `me` is the thing that wears the script.

## Give it to a thing

Put this at the end of `scenes/start.toml`:

```toml add=scenes/start.toml
[entities.hopper]
place.at = [0.0, 0.5, 1.0]
model.file = "models/ball.glb"
solid.shape = "ball"
body = {}
script.file = "scripts/hop.rhai"
```

```sh
laurus first
```

A second ball lies in front of you. Press E and it jumps. (Beside a car with a free seat, E gets in instead.)

## Change it while it runs

Leave the game running. Change `let speed = 4.0;` to `8.0` in the script and save. Press E again: the ball jumps higher. If the script has a mistake, the terminal says the file and the line, and the old script goes on.

## Test it

Make `tests/hop.rhai`:

```rhai new=tests/hop.rhai
fn the_hopper_jumps_when_asked() {
    wait(1.0);
    tap("hop");
    wait(0.2);

    claim(find("hopper").place.at.y > 0.6);
}
```

```sh
laurus test first
```

It says `holds` for the test, with no window. A test leads the game as a player would, and `claim` says what has to be true.

## What else a script can do

```sh
laurus scripting
```

This prints every hook, verb and part.

Next: [playing together](playing-together.md).
