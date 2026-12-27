---
paths:
  - "crates/laurus-core/src/steps.rs"
  - "crates/laurus-scene/src/effect.rs"
  - "crates/laurus-scene/src/effect/**"
  - "crates/laurus-scene/src/nodes/sorts/**"
  - "crates/laurus-render/src/particles/**"
  - "crates/laurus-render/tests/effects.rs"
  - "crates/laurus-render/shaders/effected.slang"
  - "crates/laurus-render/shaders/{flown,splashed}.slang"
  - "crates/laurus-render/shaders/shared/coursing.slang"
  - "crates/laurus-runtime/src/particles/**"
  - "crates/laurus-runtime/src/stage/aside.rs"
  - "crates/laurus-editor/src/offering.rs"
  - "crates/laurus-editor/src/document/to_an_effect.rs"
  - "crates/laurus-editor/src/panels/inspector/offered.rs"
  - "crates/laurus-editor/src/noding.rs"
  - "crates/laurus-editor/src/noding/**"
  - "crates/laurus-editor/src/panels/nodes.rs"
  - "crates/laurus-editor/src/panels/nodes/**"
  - "crates/laurus-editor/src/editor/tests/effecting.rs"
  - "scenes/effects.toml"
  - "scenes/effects/**"
---

# Effects made of nodes

An effect is a file of a project (`laurus = "effect"`) laying particles out as wired nodes: up to `MOST_FLOWS`
emitters, which may let one another go. An `effect` part plays it where its entity stands. Its particles are those of
`particles.md`, met, lit, sorted and drawn by the same passes. `scenes/effects.toml` plays two.

## The file

- **Text that says nothing but `[nodes]`** (`EffectFile`), in the nodes, wires, groups and faults of a material's
  (`materials.md`). `Making` tells them apart; each refuses the other's sorts.
- **No end node**: an effect is all its `emitter` nodes, each taking `births`, `motion`, `look` and `strikes`.
- **A part of its own**, not a field of `particles`, whose every field would lie dead beside a file.
- A file may play another by an `effect` node, never itself.
- **Followed on the disk** (`EffectFiles`): a change is taken up as it plays, each emitter going on by its node's name.
  A fault is said once and what played before plays on. An export takes in what is named.
- A picture waits until every effect has begun, as a held world takes no later step.

## What a node may settle, and when

A particle has no state (`particles.md`), which decides what may change:

| | Same for all | Settled as it is let go | All along its life |
|---|---|---|---|
| **What** | `drag`, `varies`, `ragged`, `streaks`, all of `births`, `let-go` and `strikes` | `life`, `toward`, `speed`, `spread`, `weight`, `swirls`, `spin` | `size`, `colour`, `opacity`, `nits` |

A wire bringing what changes where it may not is a fault at its node: `chance`, `born` and `handed` go into movement,
`life`, `life-curve` and `life-colours` into looks alone.

**Left out as not following in one step**: speed or pull changing along a life, orbiting or attraction to a point,
values by the clock, one let go by a strike letting others go, a striker letting others go except at its strikes, and
speed handed on from a strike.

## Told as steps, never as Slang

**The processor walks the graph and tells each emitter as a short list of `Steps`**, which one ever-present shader runs
(`coursing.slang`). Nothing compiles, a change shows next frame, an export needs no compiler and a file cannot reach
past what a step does. Slang nodes are of materials alone.

- What is the same for all is reckoned before (`Woven`). Past `MOST_STEPS` or `MOST_KEPT` is a fault.
- **Each step is written twice**, in Slang and by hand in Rust, and held alike
  (`every_step_gives_on_the_card_what_it_gives_by_hand`). None gives what is no number.
- **A new step owes its `Reach`** (least and most), which the culling ball is made of.
- A striker's size is linear between birth, half life and end, so a curve bent elsewhere is solid otherwise than seen.
- Effects run through `effected` and variants of `flown` and `splashed`, only while one is in view, so `particles`
  alone run the shaders they did. They fly as the part does.

## Emitters that let others go

A `let-go` node takes the place of `births`. It hands on place, speed by `keeps_speed` and look (`handed`).

- **At birth, along the way and at the end nothing is kept**: the one's number says which let it go, so it is alike at
  any frame rate.
- At a strike it is the splash of `particles.md`, bounded as one.
- **`carried` is the one that goes by itself's to say** (the `emitter` node's setting, the part's field of the same
  name): all it lets go goes as it does, whatever theirs say, since where they were let go follows from its own place.
  One that strikes is not carried, nor is what it lets go.
- A chain is at most `DEEPEST_CHAIN` long, a ring is refused, and each emitter has at most `MOST_EACH` alive, as numbers
  multiply.
- Its culling ball has room for the way of what lets it go.

## In a scene and a script

- **What an effect offers is given by a `value` below its entity** (`motion.md`), by node name, held within what is
  offered. So `set_value`, saves and the network work unaided; it is heeded as it plays, by those aloft too.
- `burst`, `start_particles` and `stop_particles` work on an effect; a burst repeats all its nodes' bursts.
- Emitters have one trail each (none if let go by another) and go by the fixed step.

## In the inspector

- **A row is a view of the `value` below the entity, which stays how it is stored** (`offers_an_effect`). A drag is one
  deed; *Reset* removes it and an entity that held nothing else. One dragged onto the usual stays.
- A name no node offers is said so and can be removed. An entity with a `motion` or `mind` shows none, as a `value`
  may be theirs. A `value` of another kind is marked.
- Rows show what the scene says, not what a game or cutscene has made of it.

## Made of the particles of an entity

*Make an effect of its particles* (`MAKES_AN_EFFECT_OF_IT`) writes `effects/<id>.toml` and puts an `effect` in their
place, one deed; the file stays on undo.

- **`EffectFile::of_particles` says all the part does, pixel for pixel**, `number` going on the `effect` part.
- Where colour and glow change together the `nits` curve has up to eight stops, to keep the light the same.
- **What it cannot say is told before** (`Unsaid`), with what would break elsewhere (`Forgone`).
- Not offered for several chosen, nor beside an `effect`.

## On the canvas

The Nodes pane of `materials.md`, with `Making` telling what is offered. It shows one file at a time (`Noding`). A
single click on an effect leaves it be, and one dragged into the view is placed, unlike a material.

- One made from nothing plays at once (`plain_effect`).
- **The document owns it as a material** (`OwnFiles`): written with the scene, followed node by node, kept through a
  crash. A moved file is renamed in the open scene and other effects, and is not moved where a prefab or another scene
  would lose it. One named by another is taken into the document too.
- What is not saved plays in the scene too (`drafts_an_effect`); its faults go to the node, not the log.
- **It plays beside the canvas** (`EffectAlone`) as one more eye (`shows_an_effect_alone`): own sky, a floor only where
  something strikes. It is no onlooker (wakes no region, sowing or streaming) and bounces no light, so probes never
  learn from it. `an_effect_pictured` draws the same for `mcp.md`.
- It may take the canvas's place (`plays_over_the_canvas`, kept in `editor.toml`), and is never a sliver
  (`LEAST_HIGH_PLAYED_IN`).
- It goes by the fixed step, trails gone over again wherever it is stood in time.
- Framed by where its particles mostly are (`where_it_is_mostly_seen`), on opening and when asked, never on change.
- Stops are dragged on a strip, for materials too; a stop keeps between its neighbours, as steps read them in order.
- No Slang text or compile time, and node icons rather than pictures.

## What it costs

At 1080p on RDNA 4, an effect costs about 0.01 ms over the part (`effected` is a pass more), not by how many it lets
go. **One that meets things costs three fifths more in `flown`** (0.093 ms against 0.058 for 30 400). Drawing costs the
same (`particles.md`). Beside its canvas one is under 0.6 ms of device, nothing once the pane is left.
