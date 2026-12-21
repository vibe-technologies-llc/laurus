# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Rendering

- [L] **Rasterized lighting, further.** A project chooses it, and the sun with its cascaded shadows, lamps lit directly
  and the sky's light in nine terms are built (`render.md`). Left: what a device without hardware ray tracing runs,
  which means opening one and building no structures there; shadows of lamps; many lights at a cost that follows those
  that matter to a pixel, in place of the nearest few hundred; light that bounces, by probes or the screen, and
  something that keeps the sky out of a room; reflections beyond the sky's; light from what glows; what is seen through
  glass and water; and shafts in fog and murk of its own colour. To decide: how much of hans's rules for clustered
  lights and probes is taken over. Hans was not on the machine the shadows were built on, so what it learnt of shadow
  maps is still to be held against them.
- [M · blocked: headers of Vulkan newer than 1.3.281 in `ash`] **What came after Vulkan 1.4**: present timing and one
  layout for every picture. `dependencies.md` says what else to weigh once either is needed, `render.md` what of 1.4 was
  passed over.
- [L] **The frame graph, further.** It sorts passes, drops those nothing needs, derives every barrier and lays what a frame makes
  over one another in one stretch of memory (`render.md`). Left, once anything asks for it: state per subresource, for a pass that
  makes mip chains; and passes on the second queue, which loads already have to themselves, so work inside a frame can
  overlap its drawing. Who used a byte last is kept for one queue alone (`Trail`), so the second queue has to begin there.
- [M] **The shader build, further.** Debug information in debug builds and optimisation in
  release, parameter blocks, half-precision fields mirrored, variants chosen by
  specialisation, and reloading a changed shader in the editor without a rebuild.
- [M] **FSR 4, further** (`upscaling.md`). Left: carrying AMD's libraries with an exported game, which their
  licence allows with its notice beside them; telling the upscaler where a reflection or glass moves apart from
  its surface, by a mask; and thin wires, which neither upscaler holds together at half of each side.
- [M] **NVIDIA's DLSS and DLAA** (`upscaling.md`), a third `Brand` taken in, pinned and loaded as XeSS is, whose DLAA
  takes the first place of the default order on NVIDIA's cards, where the order now goes to FSR. The game's Graphics and
  the editor's Settings say what runs in full: DLAA or DLSS, the model by its letter and kind (J, K, L or M) and the
  library's version, and FSR's and XeSS's versions beside them, which `upscaled_by` knows and the menus drop today. A
  model is always asked for by name and never as NGX's default, which an update over the air may change, so the one
  shown is the one asked for; what the driver may put in its place is told where it can be known. It can be written and
  tested up to the card here, and tried on none.
- [M · blocked: an NVIDIA card] **NVIDIA's Ray Reconstruction**: DLSS's denoiser and upscaler in one, a second
  `Denoiser` behind the seam our `Filters` sit behind (`render.md`, *Behind a seam*), already first in the order on
  NVIDIA's cards and refused there as not taken in. Left: its library taken in, which is DLSS's and has a Vulkan path,
  so it follows the entry above; a pass handing it the guides its way (specular albedo from `specularShareOf`, normals
  and roughness, linear depth, the distance of mirrored paths on every pixel) and the noisy light composed; the
  upscaler set aside while it runs and its menus saying so; and a card to try it on.
- [M · blocked: an NVIDIA card] **NVIDIA's frame generation** (DLSS FG): a frame between each two on NVIDIA's cards, as
  FSR's is on the others, through NVIDIA's Streamline, whose frame generation runs on Vulkan, with Reflex beside it as it
  asks.
- [S] **XeSS, further** (`upscaling.md`). Left: running it on an Intel card, whose path through the driver's store and
  the configuration manager has not been; and the slats test moving, which XeSS passes at 0.152 against 0.16.
- [M · blocked: the Windows backend] **Intel's frame generation** (XeFG): the 3.0.2 SDK offers it for Direct3D 12 alone,
  through a swapchain of its own.
- [M] **FSR frame generation, further** (`upscaling.md`, *Frame generation*). It runs on 3.1.6. Left: 4.0.2, which
  is refused on RADV until AMD writes valid SPIR-V or Mesa takes storage images of 16-bit floats, then held
  to the RADV that does; a frame between where the refresh varies or pictures tear, where none is made yet; a hosted
  check that the generated picture and the frame's own are each shown a refresh, where only the pace's model holds it;
  and `Lags`, which counts a frame seen when its generated picture is.
- [L] **Reuse and reconstruction worth the name.** Reservoir reuse in space and time for
  direct and indirect light, and a denoiser built for it in place of `Filters`, behind the seam that is built
  (`render.md`, *Behind a seam*), each step kept only where `laurus capture --scored` says it helps. Scored at
  1280x720 with `--upscaler laurus`, the live picture is dark against the truth (sponza's arcade by 23 %,
  intel-sponza by 21 %, its atrium by 8 %, bistro by 5 %), and that loss is in the filters, not the reuse:
  `lit`'s raw light is within 5 % of the truth, `blended` loses about 9 % of it (its clamp on sparks and its lag)
  and `resolved` 12 % more, averaging what sparks remain where the picture is pressed. Left: the spatial
  output kept as the next frame's history for both reservoirs, generalized pairwise MIS in place of
  the counts `lit` weighs neighbours by, visibility reuse, and a denoiser that trusts its history by the reservoirs'
  confidence, follows specular light by hit distance and roughness, and hands `resolved` a picture clean enough
  to average. Clamping a bounce by its brightest channel, as the reference does, was measured and not kept: the
  arcade went from 0.125 to 0.167 relative error.
- [S] **A cut told to the reconstruction**: a view that jumps (a cut, a step across the world) starts nothing over
  today, and ours drops history pixel by pixel where facing and depth disagree; a vendor's reconstruction wants a reset
  flag on one, so the runtime is to say when a view does not follow from the last.
- [M · blocked: AMD's ray regeneration on Vulkan] **AMD's ray regeneration** on AMD's cards, as a `Denoiser` behind
  the same seam (`render.md`, *Behind a seam*), already first in the order on AMD's cards and kept from them as
  shipped for Direct3D 12 alone: FSR SDK 2.4 carries Ray Regeneration 1.2.1 for it and Windows 11 alone, on an RX
  9000 or later. Once a Vulkan one exists: its library taken in, pinned and loaded as FSR's is (`upscaling.md`), and a
  pass handing it the guides its way, the sun as a distance to what shades it and the distance of the diffuse bounce
  among them.
- [L] **Particles and effects**: fire, smoke, sparks, dust and splashes simulated on the graphics card, lit by the path
  tracer as everything else is, and made and tried in the editor.
- [M] **Decals**: pictures laid over surfaces and written into the G-buffer, for wear, dirt and marks a game leaves.
- [L] **A material model for photorealism.** Layered surfaces (coat, sheen, transmission,
  subsurface), grain along the tangent, thin films, hair and cloth, measured against a reference, each a Slang implementation of
  one interface; glTF's extensions say most of them (`asset.md`).
- [M] **Clouds, further** (`render.md`). Left: a second, thin layer high up; clouds lit from beneath once the sun is
  under the horizon, whose light is now never taken to stand lower than a steepness of 0.1; what a cloud takes of a
  lamp's light where the ray between them crosses the layer; and a scene of `scenes/` that has clouds.
- [M] **Smoke and mist, further** (`render.md`). Left: an uneven murk that drifts, since it is even and stands still;
  more than sixteen in a frame, chosen by what is seen and not only by what is near; and less grain in the dark parts
  of a smoky room while one walks, where history is heeded for few frames.
- [M] **The shadow of a mountain and of a cloud on the air before it**: shafts of light at dusk and dawn and through
  gaps in the clouds. The haze before the eye is lit as if nothing stood in the sun's way.
- [M] **Light of lamps that is lost live**: what comes back off the pool of a lamp or the spot of a tight beam is
  weaker than in the reference, and a floor seen straight down through a very narrow view is darker.
- [S] **The sky by night, further**: single stars in still water and in mirrors, which show their mean; seas on the
  moon's face, and the light of the earth on its dark side; and a fog that follows the curve of the ground, since a
  flat one covers the horizon seen from the edge of the air.
- [M] **Leaves lit by the sky alone** are darker live than in the reference: 0.76 of it at dusk, 0.79 under stars and
  0.88 under a moon.
- [M] **Refraction, further.** Solids bend and absorb (`render.md`). Left: light gathered into
  bright patches by glass and water, which shadow rays pass straight through; a solid inside
  another, a drink in a glass, bent by what they share; textures of transmission and
  thickness; and the colours of a prism.
- [M] **Water, further** (`water.md`). Left: waves that rise and fall at a shore and against what stands in
  the water, foam where they break, wakes and rings from what moves in it; rivers, which run down; bodies
  that ride the waves; and patches of wind on it.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [M] **Meshes that deform, further.** Skinned meshes are bent on the GPU and their structures
  refitted (`render.md`). Left: shapes blended into each other (glTF's morph targets), glowing
  triangles of a bent mesh weighed by the area they have now rather than at rest, and volume kept
  where a joint twists, by dual quaternions or a corrective shape.
- [M] **Mesh shaders for the visibility pass**, optional and probed.
- [S] **Pacing on displays no test has.** The hosted compositor neither varies its refresh nor tears, so
  both are worked out by numbers alone (`scene.md`). Look at a game on a display whose refresh varies and at
  one that fills the screen with *Allow tearing*, and at whether a card that slows its clock while frames are
  held to two refreshes comes back to one.

## World and scale

Laurus is for open worlds. These are what "a frame's cost follows what is seen" asks for.

- [L] **Streaming acceleration structures.** Builds and compactions on a second queue under a
  per-frame budget, a top-level structure over what is near enough to matter, coarse stand-ins
  beyond it.
- [L] **Texture streaming.** What does not fit sheds its finest levels, every texture alike
  (`render.md`). Left: mip tails first and the rest as it is wanted, by feedback from what rays and
  pixels actually sampled; levels brought back when there is room again; and a cooked texture read
  a level at a time.
- [M] **Regions, further.** Contents come and go as one nears them (`regions.md`). Left: a scene cut into
  regions by the editor, by a grid or by what is chosen, and their reach shown in the view; a
  budget of memory that goes before a reach does; and regions that come sooner the way one is going.
- [M] **Plants, further** (`plants.md`). Left: a box to strew in for what has no terrain; grass
  that bends under who treads on it; rays and sweeps of a script that meet a trunk nothing moves near; and thick
  growth that costs fewer rays.
- [M] **Terrain, further.** A terrain is one picture held whole (`terrain.md`). Left: several side by side that meet without a seam, each a region; stones
  and ledges that stand out of it by the relief of its covers; and roads and river beds laid into it.

## Level of detail

Detail is chosen every frame from what the view can resolve, never authored as a switch at a
distance. One system decides it for everything the frame pays for, by the error it shows and never by the
clock: nothing is made coarser to keep a frame on time (`render.md`).

- [L] **Dynamic detail for geometry.** Every mesh no joint holds is cooked into a hierarchy of clusters, and nothing is drawn
  from it yet (`asset.md`). Left: each frame the GPU cuts through the hierarchy, cluster by cluster, taking the coarsest
  whose error projects to under a pixel for that view, so detail follows distance, field of view and resolution with no
  level per object, no popping and nothing to cross-fade. Hans picked one level a mesh by screen coverage on the CPU and hid
  the swap with a ghost that was rasterized but never traced. `Hierarchy::cut` is what the shader is held to.
- [M] **Foliage lighter within its hierarchy.** Leaves, blades and twigs are pieces of a few triangles, and no piece is dropped, so
  280 000 of Bistro's 1.7 million triangles are left at the top (`asset.md`). Dropping pieces and widening the rest, as
  `Mesh::lighter` does, takes corners of their own, which no level has today.
- [L] **Detail the rays agree with.** An acceleration structure cannot follow a cut that
  changes per cluster per frame, so the traced world keeps a cut of its own: coarser, chosen
  per instance with hysteresis, rebuilt under the streaming budget. The distance between the
  surface a pixel shows and the surface its rays leave from is bounded by the two errors and
  is carried into the ray's offset, so a shadow or a reflection never betrays the difference
  as self-intersection or a floating contact.
- [L] **Detail that streams.** Clusters are stored in pages; the coarsest levels of
  everything loaded stay resident so any view has something correct to draw, and finer pages
  are asked for by what the cut wanted and could not have, loaded against a memory budget
  and dropped when nothing has wanted them for a while. The cut never waits on the disk.
- [L] **Stand-ins for the far field.** A cell of the world seen from far away is one object:
  its geometry merged and simplified, its materials baked down, built by the cook in a
  hierarchy so a whole region is a handful of draws and a handful of instances to trace.
  Vegetation beyond the reach of its geometry becomes impostors lit by the same paths. A
  stand-in is derived data with its sources named, so a change to a cell rebakes it. Hans
  baked proxies and impostors a scene at a time, by hand.
- [M] **Detail per view.** Each view cuts for itself: the game's camera, every editor
  viewport, each half of a split screen, a capture for a cutscene. Hans chose a level once a
  frame for all of them.
- [M] **The same idea for what is not a triangle.** A material sheds layers and samples a
  coarser texture level by the footprint of the path that reached it; distant lights are
  gathered into fewer emitters; a skeleton far away is posed less often and with fewer bones;
  foliage and particles thin by coverage, not by a hand-set distance. Each has an error it
  can state in pixels, so one threshold governs all of them.
- [M] **Simulation that follows attention.** Entities far from every view tick less often:
  scripts, animation graphs, physics asleep or on a coarser step, with the rule that nothing
  the player can observe changes its outcome because of it.
- [S] **Seeing the detail.** Views that colour clusters by level and by projected error,
  show where the traced cut and the rasterized one differ, and what is resident against what
  was wanted.

## Assets

- [S] **Packs, further** (`scene.md`, `editor.md`). Left: a pack kept in a project on another file system than the
  library is copied while the frame waits, where a file brought goes on a thread of its own; and a pack shows the
  picture its maker gives it, never one the engine makes of what it holds.
- [M] **Free assets fetched on request**: a browser in the editor of libraries that give assets away under CC0 (Poly
  Haven and ambientCG among them), fetched only when a person asks over HTTPS through `rustls` with ring as its
  provider (`dependencies.md`), imported and cooked as any asset, with where each came from and its licence kept.
  Nothing about the person goes with a request.
- [L] **Stored formats, further.** Cooked files have one header and a chain of steps
  (`asset.md`). Left: cooked files in chunks so they stream, and the authored text formats beyond
  the first. Hans's header had no type and one global version, and a changed component vanished
  from every scene.
- [M] **Import, further.** glTF is read, with textures in KTX2 and WebP, each going on past its edges and filtered as asked, and instances of a
  mesh (`asset.md`). Left: variants of a material chosen in a scene; clips that move more than joints (`KHR_animation_pointer`); transmission and the colour of diffuse transmission by
  texture, which want two more words in the material the GPU reads and a second diffuse colour in the G-buffer; KTX2 for panels and
  icons; images that are not glTF's with their colour tags read, and chromatic adaptation for a source whose white is not the working
  space's; fonts. Pure-Rust readers throughout (hans imported models through a C++ library).
- [M] **Meshes tidied, further** (`asset.md`). Left: corners kept smaller, whose coordinates are still eight whole
  bytes of twenty and whose indices are always of 32 bits; what is made lighter as it is loaded (`Mesh::lighter`,
  `Model::as_one_thing`) ordered and clumped too; and, with the first step that loses anything, its error stated
  per asset and an asset that can forbid it.
- [M] **Automatic optimization across a scene.** Meshes that are the same by content are
  stored once and placed as instances, however many files they came from; small static
  pieces that share a material are gathered by cell; a mesh larger than a cell is split so
  it streams; faces nothing can ever see are found and dropped. Each is derived data that
  names its sources, so an edit rebuilds only what it touched.
- [M] **Texture compression, further** (`asset.md`). Left: high dynamic range in BC6H, once something yields such texels;
  and roughness widened where a coarse normal level has lost its spread.

## Scene and runtime

- [S] **Motion in the editor, further** (`motion.md`): a layer looked at, where only the clip of the model itself is
  played; a mark set from the moment a motion is held at, where the clip of the motion is shown and not that of the
  mark; and feet on the ground, which an edited world has none of that is solid.
- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · blocked: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **A walk that does more, further** (`physics.md`): a save made on a ladder that comes back holding it; something
  loose, as a raft, climbed onto out of the water; and a `fluid` in the lake of `valley`, which is walked through on
  its bed.
- [M] **Minds, further** (`minds.md`): a mind drawn and edited as a graph in the editor, as motion's are.
- [M] **Navigation, further** (`navigation.md`): ladders and other ways the mesh does not lay, as links between its
  polygons that a walker is led across; what is strewn standing in it, as trunks do to the walk; its tiles shown
  by `--shows` and in the editor; and tiles cooked ahead, if a world is found whose tiles take too long to lay as it
  is played.
- [S] **Ragdolls, further** (`physics.md`, *Ragdolls*): limbs a `fluid` lifts and a wind pushes, a figure lying limp
  told to who joined a world over the network, and the time it has lain still and a rise half done kept by a save.
- [S] **Vehicles, further** (`physics.md`): an engine heard at the pitch of its rpm, a view that follows behind a car
  beside the eyes of who sits in it, and a car's wheels drawn in the editor's viewport where they touch.
- [L] **Cloth and things that break**: cloth simulated and drawn over a figure or hung in the world, and a model broken
  into pieces that fall as bodies of their own where it is struck hard enough.
- [L] **Networking, further** (`net.md`): the transport is there, a host's world is told to who joined it, scripts
  speak between them, and what each who joined holds is played on the host under their number. Left: what is played
  predicted and put right on the one who joined, only what lies near a player told to them, and changes written as
  binary rather than text.

## Animation

- [L] **Motion matching**, choosing the next moment of a library of clips by what the body does and is asked to do.

## Cutscenes and video

- [L] **AV1 on the graphics card**: Vulkan Video's AV1 decode where a device offers it (RADV does), a queue for it asked
  for when the device is made, its pictures turned into working light by a compute pass rather than on the processor,
  and rav1d kept where it is missing (`video.md`). Until then every video is decoded and converted on threads of the
  processor, and how large a video that keeps up with is still to be measured.
- [S] **Video, further** (`video.md`): a save that keeps where a video playing stands, which it keeps no record of now.
- [S] **Subtitles, further** (`video.md`): a font a project chooses for them, where they are in the interface's own
  letters now; leaning, heavy and underlined words shown so, which are read and shown plainly while the interface has
  no such letters; subtitles written again while a game plays read again, where they are read once each time it
  begins; and lifted above the keyboard on the screen while it is up.
- [L] **Cutscenes on a timeline**: cameras, motions, sounds, subtitles and video laid along a time in the editor, a
  camera led along a rail drawn in the scene, and all of it played by a script, skipped by a press.

## Interface

- [M] **What a game shows while it is played**: health, ammunition, a compass, a map, what was struck and by how much. Panels,
  words, pictures, bars and rings filled by a share, labels over entities, words that say and count up to a value they follow,
  and parts a script fades, slides, grows and shakes are there (`interface.md`). Left: looks written once and taken by many
  panels, as a style; a panel or a label made from a prefab many times and let go, for numbers that rise over who was struck;
  a view of the world from another eye shown in a panel, for a map or a mirror; and a heads-up display in `scenes/` that uses
  all of it.

- [M] **Words in every language**: every word a game shows looked up by a key in a table of each language, chosen in
  Settings by the language subtitles already follow (`video.md`), with fonts for every script and text that runs from
  right to left.
- [M] **Accessibility**: every binding changed by the player, colours for those who see them otherwise, text at the size
  asked for, and menus told to a screen reader.

## Editor

- [S] **Scripts written in the editor, further** (`editor.md`): a function of another file a script `use`s, offered,
  hinted and gone to as the file's own are; a fault the running game found (`Faults`) shown on its line beside those
  found as it is written; and the pane opened beside the view rather than among its tabs, where a script opened now
  hides the scene it acts on.
- [S] **Drag and drop, further** (`editor.md`): a video's `file` takes a model and refuses a video, and a font field takes
  no drop at all, since the Files pane knows no kind for either; and files carried in from another program show a
  ghost that names no file, since the platform tells their paths only as they are dropped.
- [M] **A profiler**: where each frame's time went on the processor and on the graphics card, thread by thread and pass
  by pass, kept over a while and looked through in the editor, beyond the Costs pane's averages; and a view of memory,
  what each kind of thing holds on the processor and on the card.
- [M] **Git in the editor, further** (`git.md`): a scene in conflict settled entity by entity, each entity taken from
  ours or theirs, where the pane settles a scene only as a whole file; large binary assets by Git LFS.
- [L] **A Laurus MCP server**: `laurus mcp` speaking the Model Context Protocol over its standard input and output,
  so an AI agent can work on a project as a person does in the editor: open a scene, list and read its entities
  and their parts, change them through the editor's deeds so each is undone as one, place a prefab, capture a
  picture of the scene or of one aspect of it, play it for a while and read its log, run a script, cook, and read
  what `laurus scripting` prints. Every change goes through the document the editor holds, never around it, and a
  path stays inside the project; nothing about the person is sent anywhere.
- [S] **An id that changes, followed further** (`editor.md`): into other scenes that place this one as a prefab, and into
  saved games.
- [S] **Things a game made without an id, kept** in the scene as those with one are.
- [M] **More than one view** of the scene at once, each an eye of its own.
- [L] **Siblings in an order the person chooses** (`editor.md`, `scene.md`): the scene keeps its entities by id, so a drop
  between rows of the tree says only under which parent it goes and the rows stand in the order of their ids. An order
  written in the scene, with its migration, would let a drop there put it where it was let go.
- [S] **A prefab made by dragging stands in for what it was made of** (`editor.md`): entities dropped on the Files pane are
  written as a prefab and stay as they were, where one placing the prefab could take their place in the same deed.
- [S] **Pictures of videos in the Files pane** (`editor.md`, *The Files pane*): a tile of a WebM showing a frame of it, as
  one of a picture shows the picture; the pane lists no videos yet.
- [S] **The look where no picture reaches** (`editor.md`): the question after a crash, the heading of several chosen, the menu of an entity,
  a file carried over the window with its ring and the field it would fill, the line that says what is copied, and pads the system does not know.
  They follow the look in code and have been seen by no one.

## Input

- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [S] **Several at one screen, further** (`platform.md`, *Players*). Left: one at the keyboard and another with the only pad, since the
  first pad pressed is the first player's; and a `person` that says whose it is, where the first player alone leads one and a script the rest.
- [S] **Input methods, further** (`platform.md`): the text around the caret told to them, so one can take letters back
  there; and one tried for real, since the tests have a compositor without any.
- [M] **Tablets**, which a native Wayland client can finally have (hans's window library had
  no tablet events).

## Sound

- [S] **Two ears, listened to** (`sound.md`): what headphones get is held to a sphere's numbers and has been heard by no one. To be tried with
  headphones in a socket and over Bluetooth, for whether they are known for what they are and how well ahead, behind and above are told apart.
- [S] **Acoustics, further** (`sound.md`): traced against the solids, so a model without a `solid` neither stops nor
  echoes a sound; echoes come from the listener's six sides and not from where each sound is; and nothing is told of a
  sound that moves through a door as the door turns.

## Platform

- [M] **Colour on compositors that take less.** Colour is managed only where a compositor
  takes explicit primaries and luminances, as KWin does. One that takes named primaries
  alone, or no luminances, could still be told of sRGB, Display P3 and BT.2020 pixels by
  name and of PQ by its own defaults; none is on the development machine to test against.
- [M] **Our own decorations for a game's window** where the compositor offers none, as on
  GNOME: a game asks the compositor for them, and there it has no title bar. The editor
  already draws its own in its application bar.
- [S] **More than one window, and more than one seat.** A window is its own connection today
  and listens to the first seat alone.
- [L · blocked: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
- [M · blocked: the Windows backend] **DirectStorage on Windows.** What is loaded is read through it there, batched past the
  file cache and into memory the graphics card copies from, behind the seam `laurus-asset` reads files through, so nothing above
  knows. To decide: what becomes of the digests and the LZ4 blocks of a pack (`asset.md`), which are checked and undone on the
  processor today, and whether it may write straight into memory shared with Vulkan, since it knows Direct3D 12 alone.
- [S · blocked: the Windows backend and XeLL for Vulkan] **Intel's XeLL.** The XeSS SDK (3.0.2) ships its low latency for
  Direct3D 12 alone, so laurus, drawing through Vulkan, cannot call it anywhere yet (`render.md`, *Latency*). Once Intel
  ships a Vulkan path it is one more of the vendor's marks beside Anti-Lag 2 and Reflex, its library taken in and pinned
  as FSR's and XeSS's are (`upscaling.md`).

- [M] **Platform services**: achievements, friends, saves kept online and what a storefront asks of a game it sells,
  through the storefront's own library behind a seam that names none, off unless a game asks and sending nothing about
  the person otherwise.

## Sample games

- [L] **A parkour game to play.** A sample of its own, a project in `scenes/`, that is fun to pick up for a few minutes:
  running, leaping, vaulting, sliding, running along walls and climbing ledges, with what one has gained kept from move to
  move, and a camera that follows close, smoothly and without ever cutting into a wall or shaking. Movement and camera are
  robust before they are many: no snag on a seam, no fall through a gap, the same from a tape at any frame rate. The look
  is not realistic, a coloured and simple world, but every feature of the picture is on (path-traced light, sky, fog,
  water, upscaling and frame generation), to show that a world not meant to look real looks its best through them too.
  The walk (`physics.md`) does on foot, in the air, climbing and swimming today; what parkour asks beyond it, and the
  camera, are found by making the game.

## 2D

- [L] **A 2D mode, further.** A flat scene with sprites and tilemaps, seen straight on, lit both ways and placed and
  moved in the editor's plane, with pixel art read nearest, sprites sized by their pictures, played from sheets of
  frames and followed by their ticks, and tiles painted in the editor from a palette of the set, is built (`2d.md`).
  Left: physics in a plane, bodies and the walk held to it; rules that choose a tile by its neighbours as it is painted
  (auto-tiling); flat shapes; fog, murk and clouds measured from the plane rather than from the far eye; a smooth
  tileset or sheet seen from afar that bleeds a tile or a frame into its neighbour, as one read nearest no longer does;
  and a view that keeps a height of its own.

