# Roadmap

Open work only. `Next` is below; the rest is split by kind into the files beside this one, each
of `## Category` headings of `- Item` bullets, most to least important within a category.

| File | Holds |
|---|---|
| [FEATURES.md](FEATURES.md) | what is not built, and the decisions that are still open |
| [TESTING.md](TESTING.md) | proof and plumbing: harnesses, tools, what cannot be checked yet |

A file for defects and one for cost join them when there is shipped behaviour to be wrong or
slow. An entry is cut when it lands, never ticked; what it established goes into
`.claude/rules/`, and what it left over becomes an entry of its own.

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

Chosen for 0.1.0, in the order they depend on each other: what is still missing between the editor
there is and a small game somebody else can play. Each is described in `FEATURES.md`.

- [M · 0.1.0] **Game interface** (*Scene and runtime*).
- [M · 0.1.0] **Session state the engine owns** (*Scene and runtime*).
- [M · 0.1.0] **Saves** (*Scene and runtime*).
- [S · 0.1.0] **What a project says of its own** (*Editor*).
- [L · 0.1.0] **Animation** (*Scene and runtime*), with **Animation in the traced world**
  (*Rendering*) and skins in **Import, further** (*Assets*).
- [M · 0.1.0] **Memory held to a budget** (*Rendering*).
