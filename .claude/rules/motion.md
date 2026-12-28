---
paths:
  - "crates/laurus-runtime/src/motion.rs"
  - "crates/laurus-runtime/src/motion/**"
  - "crates/laurus-runtime/src/ragdolls.rs"
  - "crates/laurus-runtime/src/ragdolls/**"
  - "crates/laurus-physics/src/trailing.rs"
  - "crates/laurus-physics/src/trailing/**"
  - "crates/laurus-asset/src/rig.rs"
  - "crates/laurus-asset/src/rig/**"
  - "crates/laurus-runtime/src/models/made.rs"
  - "crates/laurus-scene/src/made_clip.rs"
  - "crates/laurus-editor/src/moving.rs"
  - "crates/laurus-editor/src/bending.rs"
  - "crates/laurus-editor/src/panels/bending.rs"
  - "crates/laurus-editor/src/clipping.rs"
  - "crates/laurus-editor/src/clipping/**"
  - "crates/laurus-editor/src/document/clips.rs"
  - "crates/laurus-editor/src/panels/clips.rs"
  - "crates/laurus-editor/src/panels/clips/**"
  - "crates/laurus-editor/src/panels/posing.rs"
  - "crates/laurus-editor/src/editor/tests/clips.rs"
  - "scenes/**"
---

# Motion

`laurus-asset` knows how a skeleton stands and nothing of time or a world (`Rig::stands_under`; `bending.rs` and
`wearing.rs` are arithmetic on its result). What plays from frame to frame is `Posture`, in `motion.rs` of `laurus-runtime`.

- **What a `motion` plays is written in the part itself**, so a save comes back to the moment and a script steers it by
  setting fields. `next` goes on after an end without a script, from that very moment and not from the frame it falls in
  (`what_follows_a_clip_begins_as_it_ends_at_any_frame_rate`).
- **Another clip starts at its beginning unless `seconds` was set with it**, fading over those before (`MOST_BLENDED` at
  most). One that does not loop stops at its end and sets `plays` false, which is how a script hears of it; whoever asks
  for the next clip sets `plays` again.
- **A loop shows its first pose at its very end, backwards its last** (`all_the_way_round`), however the frames' seconds were
  rounded on the way there: an end missed by no more than their rounding is come to. A clip that goes once is not helped so,
  or what it carries would be cut short.
- **Motions go on after `Move` and before `Settle`**, by the frame and not the step, since nothing solid is made of a pose:
  a solid model keeps its rest shape.
- **An act of a cutscene leads what its clip carries** (`cutscenes.md`): `LedByAnAct` is moved by the cutscene's steps.
- **A `mark` is a moment of a clip**, on a child of what moves. It is `told` to its entity and everything that hangs from,
  in order, once each round, backwards too. Only the clip on top has marks
  (`a_mark_is_come_by_once_each_time_round_whichever_way_a_clip_is_played`).
- **A `grip` writes a child's `Place` each frame** from a joint of its parent's model, so an offset hangs below it as a child.
  That place is neither told to who joined nor put back: it goes with the joint of the figure they see
  (`goes_with_a_joint`).
- **`Rigs` is what the world knows of the models on the device.** Until `Models` puts one there a motion waits and loses no
  time.
- **A world being edited stands at the `seconds` written, and nothing is written back.** The editor may hold another moment
  or clip (`HeldAt`, `HeldClip`), a held layer faded as far as it would be by then.

## What hangs from what moves

Everything beyond one clip after another is a child of the model with a part of its own (`gait`, `over`, `gaze`, `foot`), so
a prefab holds it, the inspector edits it and a script finds it by id.

- **`gait` places a clip in a blend space** at `x` and `y`, over the values its `space` names, else the motion's `along` and
  `across` (`GAITS_STAND_AT_X_AND_Y` migrates version 1). **Gaits keep step by the share of the round, not by seconds**, so
  clips of other lengths never drift (`gaits_of_other_lengths_keep_step_while_the_speed_changes`). Marks are those of the
  heaviest.
- **`over` lays a clip over the model's own**, in the order of `rank`. One that `adds` lays what its clip changes since its
  first moment, or since that of the clip it names `from`. One that `leaves` is despawned when its motion stops. It may play
  a graph, by the model's values.
- **`carries` names the joint whose travel moves the entity**, or becomes the wish of a `walker`, which still stops at
  walls. Height, unless a landing `climbs`, and leaning stay in the clip; turn about the upright turns the entity (a `walker` in its bearing alone, at
  both ends of its step). What has gone (`Gone`) is taken from each clip before blending, and whole rounds add up over a
  loop (`a_body_turns_as_far_as_its_clip_turns_it_however_the_frames_fall`). Name the root joint where there is one, or
  swaying hips sway the entity.
- **A figure hangs below its `walker` with `place.bearing = 180.0`**: a model faces +Z and a walker goes toward its own -Z.
  Beside the `walker` itself it faces away and hears `going_along` below nothing, so its gaits leave it standing
  (`every_figure_of_the_samples_faces_where_its_walker_goes`).
- **`gaze` turns a joint to see** its own entity or the one `at` names, no further than `most`. **`reach` puts a joint
  there** by bending the two above it. Both come after the clips and feet, every gaze before every reach and then in id
  order (`Bend::comes`), so a hand ends at its place however the back under it was turned.
- **A figure of cut-out pieces moves by all of this** (*Figures of cut-out pieces* in `2d.md`). Its joints look along X, so a
  `gaze` on one says `ahead = [1.0, 0.0, 0.0]`. A straight limb of one bends within its plane (`any_side_of`), forward; give an
  elbow a small `turned` at rest to bend it the other way.
- **`along` shares a gaze** among the named joints that the seeing one hangs from and itself, each an even share of one
  turn, so `ahead` still points at the thing: the turn is found again from where the shares have carried the seeing joint
  (`turn_to_see_along`). `most`, `share` and `eases_over` work on that whole turn, so nothing more is kept. Other names are
  passed over and logged once.
- **`toward` of a `reach` or `foot` is where the elbow or knee points**: the middle joint lies in the plane of top, end and
  it, lengths and end as without. A foot's knee points whatever the ground does, so it does not pop in the air or far off.
  Near the line from top to end it goes over to how the limb would bend anyway (`ON_THE_LINE` to `PLAINLY_OFF_THE_LINE`,
  in lengths of the upper bone). Some way of crossing that band has to swing quickly, as no rule is continuous all round
  the line: it is put off the far side, so that straight through the line does not snap.
- **A model's morph shapes are blended as its joints are** (`Rig::weights_nudged`), through fades, spaces, graphs and
  layers; an inertial switch eases each with a decay of its own (`Weight`, `inertia.rs`), which a save keeps. A layer from a
  joint outward weighs that branch's shapes. A limp figure keeps its face.
- **A `morph` child sets a shape by name** (`shaped.rs`) over the clips by its `share`: every morph of that name, `morph`s
  in id order, let go by removing it. It shows without a motion and in a scene only looked at. A voice's mouth
  (`lips.md`) comes between clips and `morph`s (`Weighs`); a jaw without shapes comes after the clips (`Bend::Opens`).
  Scripts have `morphs`, `morph` and `set_morph`.
- **What else a clip turns is worked out with the weights** (`Posture::dials`, the `Dial` of `asset.md`), so fades and
  layers blend a colour as a joint; an inertial switch turns it at once, and clips of another model turn nothing. Its player
  wears materials of its own (`Models::follow_the_dials`) once they differ from rest. A lamp that gives nothing
  (`Dimmer`) is not told to the renderer.
- **A model with shapes and no joints is posed only from the first time one shows**, then always
  (`Posture::has_ever_weighed`), so at rest it costs a still mesh and a blink does not rebuild it each time.
- **`keeps_volume` of a `model` keeps twists from narrowing** (`render.md`; `Rig::pivots`). Off by default, for most models
  are painted to bend as glTF bends them.

## Graphs of motion

A motion whose `clip` names states (their `of`) plays a graph (`graph.rs`), one naming gaits a space, else a clip. `state`,
`way` and `value` are children of the model.

- **`motion.state` is where the graph is**, names outermost inward joined by `/` (`WITHIN`), at most `MOST_NESTED`; a save
  returns there and a script that writes it is obeyed, eased as a way is. A graph begins in the state that `begins`, else
  the first by name.
- **A `way` leads `from` a state, or from any but its own `to`**. Outer graphs' ways come before inner, then lower `rank`;
  the first that holds is taken. `ended` waits for the clip's end and `marked` for a mark; those are asked after the clips
  move, the others before. A step takes at most one way of each kind, so a graph never runs round in one.
- **A `value` is a number, flag, trigger or colour**, so network and save carry it as any part (colour is for
  `effects.md`; no condition reads it). **A trigger is kept until a way fires on it, which takes it back.**
- **A condition is clauses joined by `and`** (`condition.rs`): a name, `not` a name, or a comparison with a number. Empty
  holds; an unknown name reads as nought and unset. It is read once (`Heeded`); an unreadable one is logged once and never
  taken. Text is held to `MOST_SAID`, `MOST_CLAUSES` and `LONGEST_NAME`, and fuzzed.
- **A name is looked for among the values, then `along` and `across`, then the walk** (`Walked`: `going_along`,
  `on_foot`, `climbing` and the rest of `Walking`). On a rope `climbing` holds, `on_a_rope` tells it from a ladder, and `going_up` is
  the pace along the rope, not the rise of the swing.
- A state's `x` and `y` are only where the editor draws its box (`editor.md`, *Graphs of motion*).
- **The editor reads a graph whole by `graphed`** (`Graphed`). A model named in `GoesOnAlone` goes on in a world held
  still, so values tried by hand move it.

### Blend spaces

A `space` names the values its gaits are placed over; with no `y` it is a line (`space.rs`, `Laid`).

- **Each axis is measured by the spread of its samples**, so metres a second and degrees weigh alike.
- **On a plane shares come from a Delaunay triangulation**, built once per set and kept (`MOST_KEPT`); a point outside is
  held to the hull's edge. Collinear samples share as on a line, coincident ones count as the first, shares always sum to
  one, `MOST_SAMPLES` at most.
- **A ladder is a space over `going_up`**: climb down, still and up, all one length with still a moment of the climb, so
  half the pace moves half as far and nothing slides
  (`a_figure_on_a_ladder_holds_on_without_sliding_and_never_goes_through_it`). The plain figure's go at 0.7 m/s;
  `scenes/climbs/climber.toml` is the prefab.

### In step by marks

- **What keeps a space in step is the mark words every clip has exactly once, in the same order** (`steps_of`): between two
  each clip is a stretch of its own length, weighted by the shares (`Synced`, `in_step.rs`). Clips whose marks differ keep
  step by the share of the round alone.
- **An `in_step` way starts its clip at the same moment of the marks**, so a walk becomes a run on the same foot.

### Easing a switch

- **A way eases by inertialization** (`inertia.rs`, Bollo, GDC 2018): the new state plays at once and the old pose's
  offset, joint by joint in the parent's frame, decays over `over` by a quintic (`Decay`) keeping its speed, never passing
  nought. The speed is read from the old clips a moment apart, so it is right at any frame rate. Sizes are not eased. It
  costs one pose of the old clips at the switch and nothing after. One that `fades` cross-fades; `over` nought switches at
  once. What the old clips carried in their last frame is kept.
- **A save keeps a posture midway** (`midway.rs`, `Midway`), in a `midway` table by entity id, only where something is
  under way: easing, fading way, clip played over, rise from limp. It is taken up on the first frame that goes on, before
  any way is asked (`midways_are_taken_up`).
- **The easing is kept, not worked out again**: a way taken mid-ease, mid-fade or from a moved space starts from a pose no
  single clip gives (`what_is_under_way_is_written_and_read_back_to_the_bit`).
- **A broken entry is dropped, not refused** (non-finite, more than `MOST_BLENDED` clips or a rig's joints); a broken
  easing drops the easing alone. A save without the table shows the new state at once; it is an optional section of the
  unreleased `V1`.

### Played over

**`play_over(entity, clip)`, with or without a joint**, is a child with an `over` that fades in and out over
`SECONDS_A_CLIP_PLAYED_OVER_FADES` at `HIGHEST_RANK` (the most a save can load), and leaves when the clip ends.

### Played the same

Ways are asked in a fixed order, children are read sorted by entity and only the frame's seconds are the clock, so a tape
replays a graph and two frame rates end alike (`a_graph_ends_where_it_would_whatever_the_frame_rate`).

**What a step writes into a `motion` is obeyed with that step**, not with the frame it falls in: another `clip`, `state` or
graph, whoever wrote it (`is_sent_elsewhere`, `is_sent`). The figure is led to the step by what it obeyed until then
(`obeyed`) and is sent on from there, so each step of a long frame may ask for its own. What is written between frames is
obeyed from the moment last shown (`ways_were_opened`). A figure sent in a step takes no open way in it.

**A way of a graph is taken with the step that opened it** (`a_step_opens_ways`), or with the step an end or a mark falls in,
at its very moment and by what held before that step (`Foreseen`), so a landing in the step still has its clip. What is
written between frames is heeded by the next step. Clips still go by frames: a step leads to itself only who is sent
elsewhere, comes to its `next`, or has a way open or due (`Awaits`), `Meanwhile` keeping what the frame then need not do
again.

**Still by the frame**: `seconds`, `pace` and `plays` written without a clip, `plays` of a `state` and `clip` of a `gait`
rewritten under a figure, what an `each_frame` script writes, and acts of cutscenes (`Latecomers`).

**What a fade carries is added up over the frame** (`went_fading`): each clip's travel in pieces no longer than a step, each
at the fade's share in its middle, so no frame rate changes how far a body goes. Without a fade it is taken whole.

**Fades within fades each go on by their own time** (`fades_on`): a newer one neither holds an older one still nor ends it,
in the pose and in what is carried alike, and what is wholly hidden is dropped
(`the_older_of_two_fades_goes_on_by_its_own_time`).

A thousand figures with a graph of two states and a space of three gaits take about 1.0 ms of a frame against 0.5 ms
playing one clip each (`what_a_crowd_with_a_graph_each_costs`).

## Matched to what a body does

A `repertoire` is the clips a figure's next moment is chosen from by what it does and is asked to do (motion matching). A
`motion` or a graph's `state` plays it by name, as a clip.

- **A moment is where the body is about to go and how it stands** (`Moments`, `matching.rs` of `laurus-asset`), thirty a
  second: way and turn over `SECONDS_AHEAD`, hip speed, each foot's place and speed, in the body's frame. Each kind is
  measured by its spread over the repertoire, so the weights `way`, `faces`, `hips`, `stance` and `steps` mean the same for
  any clips; the choice hardly changes around one.
- **Moments are made in memory and never written**: about 2 ms a minute of clips. `Matchings` shares them.
- **A search skips blocks of thirty-two by their bounds** and reads eight at once
  (`what_is_skipped_by_its_bounds_is_never_what_would_have_been_nearest`).
- **The way ahead asked for is the walk's** (how quickly the walker `gathers` pace, how it turns), and the hips go as the
  body does, not the clip. With no walker and `carries`, `along` and `across` ask and the clips move it.
- **The hips are held over the entity** (`Carried::from_rest`), so a travelling clip and one in place are led alike; `root`
  names what is held, else what the legs hang from.
- **What is chosen plays until something is nearer by more than `stays`**, looked for `every` so often, at once on a change
  of `A_SUDDEN_CHANGE` and before a clip runs out. Figures take turns by id, spreading searches. A switch is inertial over
  `over`; the clip runs up to `gives` quicker or slower to keep to the ground.
- **A clip that ends as it begins goes round** (`Rig::goes_round`, found, not said); another is not entered in its last
  0.45 s. A `mark` that `lasts` sets how readily it is `entered` meanwhile (`rather`, `seldom`, `never`).
- **`motion.state` ends in the clip chosen** (`goes/walk left`), so a save returns to it and a script writing one sends the
  figure there. `chosen` in `midway` keeps it for a fading clip; the walker's pace and wish are saved too (*The walk* in
  `physics.md`), so a walking figure loads in its stride.
- **It goes by the fixed step and is shown between two** (`matched.rs`, `choosing.rs`, `strides_are_taken`, `Matched`): the
  share of a step shown ahead is taken back next frame, so a tape plays the same clips to the bit at any frame rate.
- **The network tells nothing of it**: each machine matches by how the walker goes there.

A foot that is down slides half as fast as under a graph of three gaits
(`a_figure_matched_to_its_walk_slides_no_farther_than_one_led_by_a_graph`), and under a centimetre when held (*Feet*). The
rest is the walk doing what no clip does: give a walker a `gathers` its clips can follow. A search of twenty minutes of
clips takes 47 µs and a minute holds 210 KiB (`what_a_search_and_a_minute_of_clips_cost`).

## Feet

A `foot` names an ankle joint, one a child (`footing.rs`). One ray down per foot (`ground_under`), the hips drop by what
the lowest foot lacks, legs bend as `reach` does and soles turn to the slope, at most `most`.

- **What counts is how the ground differs from level at the entity's own place**, so on flat ground the clip plays to the
  bit. The walker's centimetre of skin is taken back only where the ground is not level.
- **A foot is down while its joint is no higher than at rest**, or than `height`; it is lifted `lifted_by` above that and
  then goes by its clip.
- **`holds` keeps the ball of a foot where it was trodden** until the clip has it that far off (`holding.rs`); off by
  default.
- **Hips are the nearest joint over every leg** (`what_legs_hang_from`) or the one a foot names in `hips`, for a pelvis
  beside the spine.
- **Only the step not foretold by the last ground plane is eased** (`eases_over`), carried with what is stood on, so nothing
  lags on a slope or jumps on a stair, a walker's own step up included.
- **In the air it fades to the clip** (`Walking`). The ground is never the walker above, what hangs from it or another
  walker; it heeds the walker's layers, and what moves by steps is trodden where shown.
- **Past `METRES_FEET_ARE_SEEN_FROM` nothing is asked.** Two feet cost about 2 µs, behind the eyes too.
- **Nothing is saved.** An edited world has no bodies, so feet find the ground by `Groundwork` (`physics.md`).

## What swings after

A `swing` child names a joint; it and all below (or `to`) lag behind the clips and swing past: hair, tail, strap
(`swings.rs`; sample `scenes/swings.toml`).

- **`stiff` is kilograms a metre can carry against what it `weighs`**: equal (the defaults) keeps it as modelled at rest,
  less sags, nought hangs as rope, whatever the bone count. `slowed` is the share of what does not swing past, `most` bounds
  each joint's angle.
- **A chain follows the longest way down** (`Chains`); branches are chains of their own. A last joint goes on half as far as
  the one above. At most `MOST_BONES_OF_A_TRAIL` bones; the rest go with the last.
- **It comes after all else that poses a figure** (`what_hangs_swings`, last in `move_on` but for grips), limp included. It
  swings about `Posture::settled` and shows `Posture::stood`; `share` blends the two, and a grip follows what is shown.
- **The solver is our own** (`Trail`, `trailing.rs`): all of a chain's bends solved at once into the coming step, lengths
  re-laid from the root, so no number bursts it (`no_number_a_scene_can_say_bursts_it_or_changes_its_lengths`). Bone-to-bone
  springs were refused: soft or bursting by step length, and sagging by bone count. Stiffer than
  `TIMES_ITS_WEIGHT_IT_HOLDS_AT_MOST` does nothing. It works about its root, so it is alike far from the origin.
- **It goes by fixed steps and is shown by frames** (`swings_feel_a_step`), alike to the bit standing still; on a runner
  within `METRES_APART_AT_ANOTHER_FRAME_RATE`, just after a hard halt in wind too. Where a clip leaps from one
  step to the next, as the end of the sample's `turn` does, it feels the pose of the step itself and not one between two
  frames (`settled_as_it_leapt`), within `METRES_APART_WHERE_A_CLIP_LEAPS`. A frame that falls on the very end of a loop
  shows its last pose or its first, as rounding has it.
- **A root that leaps takes the chain along** (`leaps`: a change of going or a turn past a radian no body makes), only one
  step in a row, so a quick halt is felt over a few. It is at rest from the first frame and costs a comparison unmoved.
- **It is kept out of the limbs**, the ragdoll's capsules (`limbs_of`), at each step and again in the shown pose
  (`turned_clear_of_limbs`). A bone modelled inside one gets no deeper (`apart_at_rest`). A head's limb is as wide as the
  skin about it (`Skull`, measured by the cook); a `bone` that says a `width` wins. **What swings is no limb** (`all_below`)
  unless a `bone` names it.
- **It keeps to the side of a limb it lay on** (`Sides`, by bone and limb): a limb that has come past the middle of a bone in one step
  pushes it back the way it came from. The whole chain is pushed out at once (`pushes_all_out`), so that one between two others
  gives way along all its length and not at the last bone alone. This holds as far as the limbs leave room between them; one
  that goes clean through two others takes the chain along.
- **What a limb pushes it by is not speed** (`thrown_by`): a push stops what goes into the limb and throws nothing off it, or a
  chain wedged between chest and arm would be shot over the shoulder.
- **Air holds it** by `thick`, `drag` and speed: the scene's wind and shelter (`physics.md`, *Shelter from the wind*) and a
  flowing `fluid` lighter than water (`blown_through_at`).
- **A steady wind makes it flutter** (`Flutter`): a push across the wind that runs down the chain as a wave of
  `WAVES_FOR_EACH_OF_ITS_LENGTHS` of its length, told from the wind that has gone by (`blown`) and the figure's id, so every
  frame rate and a save agree. Heavy or stiff ones barely move; still air moves nothing.
- **It lies over what is solid** (`trailing/solids.rs`, the meeting cloth uses), without friction, where `meets_solids`
  (on unless said) and the chain is over `METRES_OF_THE_MODEL_A_CHAIN_IS_LONGER_THAN_TO_MEET_SOLIDS` of the model or its
  figure lies limp: a strap of a hand's length is not looked for, hair and scarves are. What the walker of its figure owns is
  not met; the limbs are all it keeps off there. Looked for once a step (`what_is_near`), and only about figures that are
  not left alone.
- **Chains that say `apart` keep clear of one another** by the sum of how thick they are (`kept_apart`), or as near as they
  were modelled; at most `MOST_PAIRS_KEPT_APART` pairs, nearest first. None by default.
- **A step taken before the figure went limp or rose is shown with the pose of then**, and the figure's turn then moves no
  chain (`does_not_turn_along`): the body does not turn, only the frame it is told in.
- **Past `LENGTHS_ONE_IS_SEEN_TO_SWING_FROM` or behind the eyes it is left alone**, keeping its bends.
- **A save keeps it** (`swings`, `Hung`); the network tells nothing. In the editor it swings while a clip goes on, not when
  scrubbed or shown alone, with no wind: an editor's still shows cloth as modelled too (`cloth.md`).
- **It meets no water.** Cloth has no water behaviour to take the numbers from.
- A hundred running figures cost 0.3 ms a frame more with a ponytail each, a cape each 6.5
  (`what_swinging_costs_beside_a_cape_and_in_a_hundred_figures`).

## Landing on a place

A `landing`, a child of the model, bends the way and the turn a clip gives over a stretch of it, so that the body or a
`joint` is at a place as the stretch ends (`motion/landing.rs`; `bending.rs` is the arithmetic). Scripts have `land`;
`scenes/touches.toml` shows it.

- **It is led by the fixed steps, not by frames** (`landings_are_led`, just before `walkers_walk`, so lifts and led bodies have
  moved already). A place is a function of the clip's moment alone: where the clip would be, and that share of what is
  missing at the end. So the way is one at any frame rate, a target that moves is followed, and nothing adds up.
- **What a clip shows at a frame lies between two steps**, so the step laid while the clock says `n` is for the clip's
  moment at `n + 2`. An end inside a step is met by laying the step so that what lies between goes through the place
  (`drawn_out`): the step it falls in when that is its later half, else the one before. It goes past by half a step's way at
  most and is set right the step after (`is_off_its_way`).
- **What is missing is spread as the clip itself goes** (`Measured`): over the ground, in height and in turn, each by its own. A
  clip that rises or turns by nothing worth going by does it as it goes over the ground, and one that goes nowhere eases in
  and out.
- **Who is moved is the `walker` the model hangs below, else the model.** `bearing` is that body's. A joint's turn is told
  from how it is turned at rest, and is the body's where it leans too far to say. A named joint needs its clip alone by then:
  fades into such a clip are cut to end with the stretch (`settled_within`).
- **`climbs` takes the clip's height out of the pose and gives it to the body**, for a clip that rises in itself. Without it
  the body is brought to the height and the clip rises besides.
- **A place farther than `most` times the clip's own way is refused** (`cannot land`), and the clip plays as it is. The way
  counts as a metre a second at least, for clips that go nowhere. A target that runs off past it is let go the same.
- **It ends as `landed` or `landing cut short`**, told to the `landing` and all it hangs from. Another clip, a stop, a limp
  body, a seat, an act of a cutscene, a landing or a target gone, a place set by another hand or over
  `METRES_HELD_UP_AT_MOST` of something in the way cut it. The body stays where it is and goes on by itself.
- **A graph's clip lands as a plain one**: the walker is carried while the graph plays a clip that is landed, and is stood
  still once it plays none (`CarriesItsWalker`), else it would walk on for ever by the last wish.
- **Before, between and after its stretches a walker is told its walk by the steps** (`walks_on`), to the clip's very end and
  no farther, so it stops at one place at any frame rate
  (`a_walker_stops_at_one_place_after_a_landing_that_ends_early_at_any_frame_rate`). A walker no landing leads, or one whose
  clips fade or blend, is told it by the frame. What is no walker is led to the end of the clip. Between stretches it goes with the entity it landed on.
- Only a clip that plays alone is led, plainly or as a state of a graph: not a blend space, a repertoire or one backwards.
- A save keeps it (`LandsAgain`), holding the body one step until the model is there. The clip goes on meanwhile, which
  is not a place set by another hand: an end come by in that step is landed by the next one. Who joined leads nothing: the host
  says where the body is.

## Lying limp and rising

A limp `ragdoll` is posed by physics (`physics.md`, *Ragdolls*).

- **`Posture` holds how it lies** (`Lying`, `lying.rs`). While limp it follows no gait and treads nothing;
  `limp_figures_are_posed` lays joints between the last two steps before motions go on, non-limbs hanging as they did at the
  fall (but for a `swing`). `figures_are_glimpsed` keeps the last two poses, which a fall starts from.
- **Rising blends each joint in its own space** from how it lay (`risen`), so limbs turn about joints and never cut across,
  over `rises_over` with the graph playing under; `rises_with` is a clip played over. The lying pose is re-expressed from
  where the walker stood up.
- **A save keeps a rise half done** (`rising` in `midway`), even with no clip playing. One of another skeleton or with a
  joint pressed flat is dropped.

## Clips of another model

`clips_of` names a file whose clips this skeleton wears. Joints pair by name, ignoring case and what is before a colon; a
joint turns from rest as much as its partner, in model space, and the trunk takes the travel, scaled by height and unit.
The file is read for its skeleton alone (`only_moves`) and a clip is worn when first played (`Worn`).

- **The trunk is the first pair with another below and on down by the joint that holds more than half of what is paired under it**
  (`OfTheTrunk`), so what an armature does goes to the armature, what the hips do of themselves to the hips, and what a root between
  them that has no pair does to the hips too. Limbs keep their lengths. Height is told from the first of the trunk off the ground in
  both, as an armature stands at nought.
- **Different rest poses and facings are handled once per file pair** (`pairing.rs`, `Pairing`): facing is the one turn
  about the upright that fits the paired joints best (snapped to a quarter); each joint is brought into the pose by where
  its bone points, a many-boned one about its longest, one with none as its parent.
- **A bone under `DEGREES_WITHIN_ONE_POSE` off needs no correction**, nor does a limb that points right as a whole.
- **Roll about a bone cannot be seen**, so palms end as the shortest arc leaves them.
- **What cannot be paired keeps still and is logged once** (`Unpaired`).

## Clips made of others

A `MadeClip` (`made_clip.rs`, text of kind `clip`) changes a clip or makes one; the model is never written.

- **It begins as a clip that came with a model** (`from`, with `begins`, `ends`, `pace`, `mirrored`) or as nothing that
  `lasts`; never as another made clip, so none go round in a ring.
- **Keys per joint** (`turn`, `place`, `size`, the `Keys` of `cutscenes.md`) replace or, with `adds`, add. A turn goes the
  short way, so more than a half turn needs a key between.
- **A piece of a figure is keyed under `pieces`** (`KeyedPiece`: `order`, `shows`), keys that hold and never ease or join. They
  are cut, sped up and mirrored with the rest; a piece or picture that is not there is said once (`Unworn`) and passed over.
  Without them the file is as it was.
- **A shape is keyed by name under `shapes`**, one weight a key, within `MOST_OF_A_WEIGHT` either way, eased as any number. Its
  keys replace that shape's weight over the whole clip on every mesh that has a morph of the name, as a `morph` child does,
  and join like joints. A shape no mesh has is said once and passed over. The table is left out when empty, so there is no
  new version.
- **`joins_over` leads the end back to the start**, except the travel and upright turn of the joint that `travels`. `pairs`
  names left and right where names do not.
- **Its path says what it is of**: `models/fox.clips/leap.toml` is `leap` of `models/fox.glb` (`file_of_a_made_clip`), the
  nearest of scene, project and sources. It joins the model's `Rig`, so anything naming a clip names it; one named as a
  model's own stands in for it. Models of one stem in one folder share theirs.
- **It is worked out once into plain keys** (`made`, `models/made.rs`) and costs what any clip costs. Cuts keep the curve;
  eased and bent stretches are sampled at sixty a second. Nothing changed is the clip to the bit. **Order: cut, sped up, mirrored,
  keyed, joined**, so keys and marks are in the made clip's seconds.
- **A mirror is told by name pairs and rest positions** (`Rig::sides`), each joint taking the other's change from its own
  rest, so differently laid bones mirror as seen. Morph weights swap too.
- **What makes no sense is left out and said, the model's own clips stay** (`NoClipToMakeItFrom`, `NoJointInCommon`). A
  missing joint is logged once and passed over. `laurus check` tells both ahead (`scene.md`, *What uses a file, and what is
  broken*).
- **Files are watched** (`Models`): the rig is re-read off the frame, meshes stay, postures are remade and go on from their
  `seconds`. `HeldOver` lays the editor's held clips over the files (`holds_clips`), in the same frame.
- **A clip being made is shown alone** (`Stage::shows_a_clip_alone`): no layers, gaits, reaches or feet, else they would be
  keyed with it.
- An export and a pack take the clips and their source models (`takes_the_clips_made_of`); nothing is cooked.

## The Clips pane

`panels/clips.rs` makes and changes the clips of the chosen model. Its ruler, scale and diamonds are the Timeline pane's.

- **Curves of the chosen joint's channel or shape** stand in place of the rows when asked (*The Timeline pane* in
  `cutscenes.md`), turns unwrapped as they play. A bend is of every number of a key; Delete and *Smooth* change the channel seen alone.
- **It shows the file, nothing worked out** (`Sheet`); joints the model lacks come last, in `WARNING`.
- **Clips are part of the document** (`document/clips.rs`): edits are deeds with a `Hand`, undone in order with the scene's,
  kept by crash recovery and written when the scene is saved. A second way to save would be one more thing to forget.
- **Outside writes are merged joint by joint, piece by piece and shape by shape.** A file that is no clip is said so and never written over.
- **Moving a model moves its clips, and undo brings them back** (`with_the_clips_beside`); an unsaved changed clip keeps the
  model where it is.
- **A clip renamed in the Files pane or the Clips pane takes its sayings with it** (`renaming_a_clip`, `renames_the_clip`,
  *The Files pane* in `editor.md`), and a model moved takes the `from.file` of clips of other models with it. The Files pane
  follows the name into other scenes and prefabs on disk. In the Clips pane the rename happens in one deed with the clip's own,
  without touching the disk until the scene is saved, so it is refused where another scene or a prefab says the name
  (`NamedWhereTheFilesPaneFollows`); an unsaved clip is looked for in the open scene alone.
- **A lane whose `sets` is a field that names a clip says the clips its keys quote.**
- **A drag is worked out from the clip as the press found it** (`changes_the_clip_by_hand`), so keys dragged over stay.
- **Moments are whole thousandths** (`thousandths`), so a key is found again after undo.
- **Cutting or speeding keeps keys and marks at the same moment of the source** (`takes_otherwise`).
- **A first key adds in a clip made from another and replaces in one from nothing**; switching rewrites keys to stand the
  same (`is_added_or_not`).
- **Pieces of a figure are rows below the joints** (`clipping/swapping.rs`): order and picture are set at the playhead, a joint or a
  piece stood on and never both. A key set of a piece takes what is keyed of it, or both.
- **Keyed shapes are rows below those**, and one is begun by choosing it among the model's. The side sets its weight at the
  playhead, a slider over the whole of a shape and a number out to the bounds, one deed a drag.
- **Copied keys are a clip in text**, so they paste into any clip and editor.

## Posing in the view

While the pane holds a moment, joints are drawn over the model (`Joints`, `panels/posing.rs`) and the view's tools hold the
chosen joint.

- **A drag turns a joint or leads it** (`Posed`, `clipping/posing.rs`, `Rig::leads`, `Rig::led`): a hand or foot takes its
  limb and keeps its turn, the hips carry all, any other swings the bone above. A limb is two bones of like length with a
  named opposite, or in one line.
- **In a flat scene the handles are held to the plane**: a joint turns about Z alone.
- **It is keyed at the playhead, once a drag**; Escape gives it up.
- **A click beside every joint lets go of the joint, and only the next is the view's**, or a miss would lose the clip.
- **`mirrors_the_pose` mirrors the joint and below** (from the hips, the whole), keying only what differs.
- Near a joined end a key is joined too, so a pose keyed there is not wholly the one shown.

## Marks of a model

glTF has no word for a moment of a clip and Blender's exporter leaves markers out. A scene says them with `mark`s, or a made
clip does for its players (`marks_of_its_clips`); they keep step and draw a repertoire as a scene's do.
