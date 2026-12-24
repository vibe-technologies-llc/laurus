---
name: run-laurus
description: Play a scene or open the editor in a window on the person's live Wayland session, then stop it by its pid. Use only when the person asks to see the engine run for real; the agent shell does not inherit the desktop session, so a bare `cargo run` finds no compositor. A picture of a change is looked at with `capture` and `--picture`, which need no window.
---

# Running Laurus in the live session

**A window appears on the person's own screen and takes their GPU.** Run one only when asked to. To
look at what a change does to the picture, write a PNG and read it, no window and no session
needed:

```bash
cargo run --profile quick -p laurus -- capture sponza --out /path/to/scratch/sponza.png
cargo run --profile quick -p laurus-editor -- sponza --picture /path/to/scratch/editor.png
```

`capture --shows <aspect>` shows one part of the picture (`-- aspects` lists them). The window
tests of the suites host a compositor of their own (`LAURUS_HOSTED_COMPOSITOR`, `platform.md`) and
need none of this.

## Recover the session environment

`laurus-wayland` connects through `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` and nothing else. Look at
the shell first: `echo "$WAYLAND_DISPLAY $XDG_RUNTIME_DIR"`. When they are empty, read them from a
process of the session that is this user's own (`plasmashell` or `kwin_wayland` on KDE, the
compositor's own name elsewhere; `-u` since the greeter's `kwin_wayland` is another user's and its
environment is unreadable):

```bash
for pid in $(pgrep -u "$(id -u)" -x 'plasmashell|kwin_wayland'); do
    session=$(tr '\0' '\n' < /proc/$pid/environ 2>/dev/null | grep -E '^(WAYLAND_DISPLAY|XDG_RUNTIME_DIR)=')
    case "$session" in *WAYLAND_DISPLAY=*XDG_RUNTIME_DIR=*|*XDG_RUNTIME_DIR=*WAYLAND_DISPLAY=*)
        eval "$(printf '%s\n' "$session" | sed 's/^/export /')"
        break ;;
    esac
done
ls "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
```

The `ls` must show the socket (`/run/user/1000/wayland-1` here). Nothing found means there is no
session to show on: stop and say so; do not start a compositor on the person's behalf.

## Play a scene or open the editor

Build the profile the binary runs from first (`cargo build --profile quick -p laurus -p laurus-editor`),
then start it in a session of its own, writing its pid to a file so it can be stopped by that pid
alone. Shell variables do not carry from one Bash call to the next, so recover the session
environment and start the engine in the same call:

```bash
export RUN=/path/to/scratch/run
mkdir -p "$RUN"
setsid sh -c 'echo $$ > "$RUN/laurus.pid"; exec ./target/quick/laurus sponza' \
    > "$RUN/laurus.log" 2>&1 < /dev/null &
sleep 2
cat "$RUN/laurus.pid"
```

The editor is the same with `./target/quick/laurus-editor sponza`. A scene is a file of `scenes/`
by name, a path, or a project's folder; `laurus help` and `laurus-editor help` list the flags.
`setsid` and the `exec` are load-bearing: a plain `&` dies with the tool call's shell, and the
`exec` makes the recorded pid the engine's own. `LAURUS_LOG=laurus_runtime=debug` in front of the
command says more in the log, which is where its errors go. The models a scene names are looked for
in `~/.local/share/laurus/sources` and are not part of the repository, so a scene that opens
empty is read in the log first.

A window that is up is read by the log and by its process (`ps -o pid,etime,comm -p <pid>`); a
screenshot of the person's screen is not taken. F10 opens settings in a game and Escape returns;
F11 fills the screen.

## Stop it

By the pid it wrote, never by name: the person may have an engine of their own running.

```bash
RUN=/path/to/scratch/run
kill "$(cat "$RUN/laurus.pid")"
sleep 1
ps -p "$(cat "$RUN/laurus.pid")" || echo gone
```

`kill -9` only when `ps` still shows it after a few seconds. Closing the window is as good. Check
that nothing the run started is left, and remove the scratch `$RUN`.
