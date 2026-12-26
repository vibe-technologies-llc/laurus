# Playing together

The `several` beginning is a game for two: stand on both plates to light the beacon.

## Begin and play

```sh
laurus new pair --from several
laurus pair --hosts
```

A window opens and the line at the bottom says that you host, and the address others join by. `127.0.0.1` means this same machine, and 7337 is the port games are hosted on. Now open a second terminal:

```sh
laurus pair --join 127.0.0.1:7337
```

A second window opens, and each shows the other figure. Walk each onto a plate and the beacon lights in both. From another machine of the same network, use the address the host's line says.

One player alone can push the crate onto one plate and stand on the other.

## The menu

Escape or M opens a menu with *Host*, *Join* and *Play alone*, so players need no terminal.

## Who decides

The host decides what happens. A script that changes the world asks whether this machine is the one that joined, and does nothing there:

```rhai from=scripts/beacon.rhai
    if joined() {
        return;
    }
```

The script says how many may play:

```rhai from=scripts/beacon.rhai
fn begins() {
    asks_for_players(2);
}
```

The two figures are in the scene. `person.is_played` is the first player, and `person.player = 2` the second.

## Try a bad network

```sh
laurus pair --hosts --network poor
laurus pair --join 127.0.0.1:7337 --network poor
```

Both play as over a slow, lossy line.

## Over the internet

A rendezvous lets a host be found without its address. Run it on a machine that others can reach, then give its address to both. `203.0.113.7` stands for that machine's address:

```sh
laurus rendezvous
laurus pair --hosts --rendezvous 203.0.113.7:7337
```

The host then says a code of six letters in its terminal. Whoever joins gives that code in place of an address:

```sh
laurus pair --join K7QM2X --rendezvous 203.0.113.7:7337
```

## Add something for both

Put this at the end of `scenes/start.toml`:

```toml add=scenes/start.toml
[entities.ball]
place.at = [0.0, 0.5, 0.0]
model.file = "models/ball.glb"
solid.shape = "ball"
body = {}
```

Host and join again. A ball lies between the plates, and both see it roll.

```sh
laurus test pair
```

The tests of the beginning still hold, with a second player who is made up for them.

Next: [a plugin](a-plugin.md).
