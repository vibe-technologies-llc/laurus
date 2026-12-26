# A first scene in 3D

You will begin a project, play it, add two things to it and look at it in the editor.

## Begin and play

```sh
laurus new first --from walk
laurus first
```

A window opens. You stand on a lit ground with a box, a ball and a reed that sways. Move the mouse to look. W, A, S and D walk, Shift hurries, Space jumps and F flies. Walk into the box and it moves. F10 opens the settings. Close the window to stop.

## What is in the folder

- `project.toml` says the project's name and which scene it opens.
- `scenes/start.toml` is the scene.
- `models/` holds the models the scene names.
- `definitions/` tells a script editor what scripts can do. You do not edit it.

Open `scenes/start.toml` in a text editor. Each `[entities.name]` is one thing. The lines below it are its parts: where it stands (`place`), what it looks like (`model`), what it is to the touch (`solid`) and whether it falls (`body`).

## Add a box that falls

Put this at the end of `scenes/start.toml`:

```toml add=scenes/start.toml
[entities.tower]
place.at = [2.0, 1.5, -5.0]
model.file = "models/box.glb"
solid = {}
body = {}
```

Play again with `laurus first`. A second box drops to the ground behind the ball.

## Add a lamp

```toml add=scenes/start.toml
[entities.lantern]
place.at = [0.0, 2.5, -3.0]
lamp = { lumens = 800.0, kelvin = 2400.0 }
```

To see its light, make it evening: in the same file, change `sun_height = 38.0` to `sun_height = 3.0` under `[sky]`. Play, and the ground near the box is lit warm.

## Check it

```sh
laurus check first
```

It says `nothing is broken`. Above that it may name models nothing uses yet; they are there for you to use. Where a file is missing or a part is wrong, it names the file and the thing.

## The same in the editor

```sh
laurus-editor first
```

The scene is shown. Click a thing in the view and drag its arrows to move it. The pane at the side lists its parts, which you can change. Ctrl+S saves what you changed into the scene file. F5 plays the game where you are, and Escape stops it.

Next: [a first script](first-script.md).
