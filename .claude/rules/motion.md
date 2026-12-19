---
paths:
  - "crates/laurus-runtime/src/motion.rs"
  - "crates/laurus-runtime/src/motion/**"
  - "crates/laurus-asset/src/rig.rs"
  - "crates/laurus-asset/src/rig/**"
  - "crates/laurus-editor/src/moving.rs"
  - "scenes/**"
---

# Motion

`laurus-asset` knows how a skeleton stands and nothing of time or a world: `Rig::stands_under` blends
clips, lays others over them and hangs the joints together, and `bending.rs` and `wearing.rs` are arithmetic on
what comes of it. `motion.rs` of `laurus-runtime` holds what is played from frame to frame (`Posture`).

- **A `motion` plays a clip of the model beside it** (`motion.rs`): which by name, whether it `plays` and
  `loops`, its `pace`, backwards below nothing, where in it it is in `seconds`, and how long another
  `blends_over` it. What it plays is written in the part itself, so a save comes back to the moment
  and a script steers it by setting fields.
- **What has ended goes on with `next`**, round and round, if it names a clip, so a blow falls back into standing
  without a script.
- **Another clip starts at its beginning unless `seconds` was set with it**, and fades in over the ones
  before, which go on underneath, `MOST_BLENDED` at most. One that does not loop stops at its end and
  sets `plays` to false, which is how a script hears of it; whoever asks for the next clip then sets
  `plays` again.
- **Motions go on after `Move` and before `Settle`**, so what a frame asked for is seen in it, and by the
  frame rather than the step, since nothing solid is made of a pose: a solid model keeps the shape
  it has at rest.
- **A `mark` is a moment of a clip**, on a child of what moves: when the clip it names, or any where it
  names none, comes by its `seconds`, its entity and everything it hangs from is `told` what it
  `tells`, in the order of the moments and once each time round, backwards too
  (`a_mark_is_come_by_once_each_time_round_whichever_way_a_clip_is_played`). Only the clip that is on top
  has marks; one fading out under it says nothing more.
- **A `grip` puts a child where a joint of its parent's model is**: its `Place` is written each frame,
  whether the scene gave it one or not, so what it should be offset by hangs from it as a child with a place of its own
  (`a_clip_goes_round_and_what_grips_a_joint_goes_with_it`).
- **`Rigs` is what the world knows of the models on the device**: `Models` puts it there as they come
  in. Until then a motion waits and loses no time of its clip.
- **A world being edited stands at the `seconds` its motions are written with**, and nothing is
  written back to them. The editor may hold one motion at another moment (`HeldAt`) to look at it.

## What hangs from what moves

Everything more than one clip after another is a child of the model with a part of its own, so a prefab holds it,
the inspector edits it and a script finds it by its id:

```toml
[entities.fox]
model.file = "models/fox.glb"
motion = { clip = "goes", along = 1.4, carries = "b_Root_00" }

[entities.walks]
parent = "fox"
gait = { of = "goes", clip = "Walk", along = 1.0 }

[entities.runs]
parent = "fox"
gait = { of = "goes", clip = "Run", along = 5.0 }

[entities.tail]
parent = "fox"
over.joint = "b_Tail01_012"
motion.clip = "Wag"

[entities.looks]
parent = "fox"
gaze = { joint = "b_Head_05", at = "player" }

[entities.left-hind-foot]
parent = "fox"
foot.joint = "b_LeftFoot01_017"
```

- **`gait` gives a clip its place among others of one name**, by a speed `along` and `across`, and a `motion`
  whose `clip` is that name plays them shared by how near its own `along` and `across` are to theirs. **They keep step**: it
  is the share of the round that goes on and not the seconds, so clips of other lengths never drift
  (`gaits_of_other_lengths_keep_step_while_the_speed_changes`), and its marks are those of the one that counts most.
- **`over` beside a `motion` lays it over the model's own**, in the order of `rank`: from a `joint` outward or all of
  it, `adds` what its clip changes since its first moment in place of taking over, and as much of it as its `share`.
- **`carries` names the joint that goes from where it began**: how far its clip takes it over the ground moves the
  entity instead, as a place is moved, or as the wish of a `walker`, which still stops at walls. Feet stay where they
  are put (`a_body_is_carried_as_far_as_its_clip_goes_round_after_round`). Height stays in the clip.
  **How far the clip turns it about the upright turns the entity**, the leaning stays in the clip. What has gone (`Gone`)
  is taken out of each clip before they are blended, and over the loop's end whole rounds are put one after another
  (`a_body_turns_as_far_as_its_clip_turns_it_however_the_frames_fall`). Where hips sway, so does the entity and what
  hangs from it, so name the joint at the root where a skeleton has one. A `walker` is given the turn in its bearing
  alone, at both ends of its step, so it shows at once.
- **`gaze` turns a joint to see** where its own entity stands, or the one it names by `at`, found as `find` finds
  one; no further than `most` from where the clips have it. `ahead` is the way the joint faces in the model at
  rest. **`reach` puts a joint there** by bending the two above it, the bend on the side it was. Both come after
  the clips and the feet, in the order of their ids, and cost nothing where there are none.

## Feet

A `foot` names the joint at the ankle, one a child (`footing.rs`). The ground under each is asked of physics
(`ground_under`, one ray down), the hips are let down by what the lowest foot lacks, each leg is bent as `reach` bends one
and the sole is turned to the slope, no further than `most`
(`soles_lie_on_a_slope_whichever_way_it_falls`).

- **What counts is how the ground differs from level at the entity's own place**, so on flat ground the clip is played
  to the bit as it was made (`on_flat_ground_a_clip_is_played_to_the_bit_as_it_was_made`). The centimetre a walker keeps
  from the ground is left as it is there, and taken back where the ground is not level.
- **A foot is down by as much as its joint is no higher than at rest**, or than `height` where a skeleton does not rest on
  its feet, and is lifted once it is `lifted_by` over that. A lifted one goes by its clip over the hips and asks nothing.
- **Hips are the nearest joint over every leg** (`what_legs_hang_from`), or the one any of the feet names in `hips`: a pelvis
  beside the spine and not under it is let down without the rest of the body.
- **Nothing lags on a slope and nothing jumps on a stair**: what is eased, over `eases_over`, is the part of a step the
  plane last stood on does not foretell, carried along with whatever is stood on. So is the body's own jump when a walker
  steps up (`who_goes_up_and_down_stairs_does_so_smoothly_and_puts_soles_on_them`).
- **In the air it fades** into the clip and back (`Walking` says when); what is no walker is always on its feet.
- **The ground is nothing of the walker above, nor of what hangs from it, nor another walker**, and heeds the layers the walker
  does. What moves by steps is trodden where it is shown and not where physics has it.
- **Farther than `METRES_FEET_ARE_SEEN_FROM` from who looks, nothing is asked.** A figure with two feet costs about two
  microseconds. The renderer says nothing of what is in view, so one behind the eyes costs the same.
- **Nothing of it is saved or written**, and a world being edited has no solid ground, so it shows the clip alone.

## Clips of another model

`clips_of` names a file whose clips are worn by this skeleton. Joints are paired by name, without what is before a colon and
whatever the case; a joint turns from its rest as much as the one it is paired with, in the model and not in its own
axes, so bones may be laid otherwise, and the first pair takes the place along, as much as it is taller. The file is
read for its skeleton alone, off the frame (`only_moves`), and a clip is worn through when first played (`Worn`), at
thirty moments a second.

**They may rest in other poses and face other ways** (`pairing.rs`), found once for two files (`Pairing`):

- **Which way they face is the one turn about the upright that brings the paired joints nearest to each other**, taken as
  a whole quarter where it is nearly one.
- **A joint is first brought into their pose by where its bone points at rest**, toward the next joint that is paired. One
  with several bones, as a hand, is turned about the longest until the others fit. One with none, as a fingertip, is
  turned as the joint it hangs from
  (`a_clip_made_in_one_pose_puts_hands_where_they_belong_in_another_that_faces_elsewhere`).
- **A bone less than `DEGREES_WITHIN_ONE_POSE` off is of one pose** and nothing is corrected, as where a limb points
  there as a whole though its first bone does not: people are built otherwise without standing otherwise.
- **Which way a bone is turned about itself cannot be seen from where it points**, so palms end as the shorter way round
  from pose to pose leaves them.
- **What cannot be paired keeps still and is named once in the log** (`Unpaired`): one that points the other way, hangs
  the other way round or hangs from one that is not paired.

## Marks of a model

None are read. glTF has no word for a moment of a clip: no extension of Khronos's or a vendor's names one, and Blender
writes an action's own properties into its `extras` but leaves its markers out. A scene says them, with a `mark` each.
