# Roadmap

Open work only. `Next` is below; the rest is split by kind into the files beside this one, each
of `## Category` headings of `- Item` bullets, most to least important within a category.

| File | Holds |
|---|---|
| [FEATURES.md](FEATURES.md) | what is not built, and the decisions that are still open |
| [DEFECTS.md](DEFECTS.md) | what is shipped and wrong |
| [TESTING.md](TESTING.md) | proof and plumbing: harnesses, tools, what cannot be checked yet |
| [COST.md](COST.md) | what is shipped and slower than it should be |

An entry is cut when it lands, never ticked; what it established goes into `.claude/rules/`, and what it left over becomes an entry
of its own.

## Reading an entry

`- [M · 0.1.0] text` or `- [L · blocked: a Windows machine] text`: complexity first, then the
release the entry is aimed at, then the blocker when there is one. An entry with no release is
not scheduled yet.

| Complexity | Meaning |
|---|---|
| `S` | one function or file, a test beside it |
| `M` | several modules of one crate, or a design choice inside it |
| `L` | several crates, a stored format, a new subsystem or open-ended work |

Each entry says what is to be built, then what is already known about it: a decision taken, a
fact measured on the development machine (an RX 9070 XT on RADV, KWin 6.8 on Wayland), or what
hans (`~/workspace/hans`, the earlier engine) learnt the hard way.

## Next

What is taken next, in order, each described in `FEATURES.md`, `DEFECTS.md`, `TESTING.md` or `COST.md`:

1. Materials made of nodes, which open as Slang.
2. Depth of field and motion blur, of what a camera does to a picture.
3. Weather that is seen, heard and felt.
4. A running game takes what is changed in the editor.
5. Layers that go by more slowly, and what the wind moves.
