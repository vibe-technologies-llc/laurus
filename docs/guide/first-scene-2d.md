# A first scene in 2D

You will begin a small level seen from the side, play it, and add a coin.

## Begin and play

```sh
laurus new coins --from flat
laurus coins
```

A figure stands on the ground. A and D walk, Space jumps and Shift runs. Take the coins and walk to the flag. The line at the top counts the coins. Jump into the gap and you are set back at the start.

## What makes it flat

`scenes/start.toml` begins with this:

```toml from=scenes/start.toml
[flat]
high = 8.0
```

With `[flat]` the scene is seen straight on, 8 metres high. Ground, coins and the figure are flat shapes (`shape`). A shape is solid by its outline:

```toml from=scenes/start.toml
[entities.ledge]
place.at = [4.0, 1.15, 0.0]
shape = { wide = 2.4, high = 0.3, round = 0.1, colour = [0.3, 0.18, 0.08] }
solid = { shape = "mesh", is_a_platform = true }
```

A platform bears from above only, so you jump up through it.

## Add a coin

Put this at the end of `scenes/start.toml`:

```toml add=scenes/start.toml
[entities.coin-4]
place.at = [7.0, 0.55, 0.02]
shape = { wide = 0.45, high = 0.45, form = "disc", colour = [1.0, 0.7, 0.05], nits = 300.0 }
solid = { size = [0.5, 0.5, 0.5], lets_through = true }
script.file = "scripts/coin.rhai"
```

Play. There is a new coin on the ground before the gap. `lets_through` means nothing bumps into it; the script hears who is in it.

The line at the top still counts to three. In `scripts/score.rhai`, change `let coins_there_are = 3;` to `let coins_there_are = 4;`.

## Let the tests tell you

The beginning came with tests. Run them:

```sh
laurus test coins
```

After your change to `scripts/score.rhai`, the tests that read the line at the top fail, since they still say `of 3`. Change `of 3` to `of 4` in `tests/level.rhai` and run them again until they hold.

## Check it

```sh
laurus check coins
```

It says `nothing is broken`.

Next: [a first script](first-script.md).
