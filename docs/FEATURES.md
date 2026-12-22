# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Rendering

- [L] **Rasterized lighting, further.** A project chooses it, and the sun with its cascaded shadows, lamps gathered by
  the cell of a pixel with shadows of their own, and the sky's light in nine terms are built (`render.md`). Left: what a
  device without hardware ray tracing runs, which means opening one and building no structures there; light that
  bounces, by probes or the screen, and something that keeps the sky out of a room; reflections beyond the sky's; light
  from what glows; what is seen through glass and water, and the tint glass gives the light of a lamp; penumbrae of
  lamps, which are points to their maps; and shafts in fog and murk of its own colour. To decide: how much of hans's
  rules for probes is taken over.
- [S] **Terrain in deep shade, lit by raster**: darker patches with hard edges on the ground, seen in the `river` view of
  `scenes/cove.toml`, with no water in it either.
- [S] **A walk lit by raster, captured**: `laurus capture --lighting rasterized --walking 1.5` fails with "a graph upscales
  pictures of other formats or sizes than an upscaler takes" where FSR reconstructs; `--upscaler laurus` avoids it.
- [S] **A still capture without grain** (`scene.md`): it is the mean of 256 frames as traced, which is not enough where little
  light comes from small things, as a fire at dusk: it was grainy there and nearly clean at 2048. It is to go on until what is left
  of the noise is under a bound, or to say how much is left.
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
- [S · blocked: an NVIDIA card] **NVIDIA's DLSS and DLAA, tried** (`upscaling.md`, *What has not been tried*). They are
  built and tested up to the card. Left: running the slats and the walk on one, which tell whether the signs, the depth
  and the pre-exposure are right; its cost and its distance from the reference beside FSR's; whether validation is silent
  about it; and whether its version is told. A game exported with its library owes NVIDIA's marks, credits and notices,
  which exporting does not check.
- [M · blocked: an NVIDIA card] **NVIDIA's Ray Reconstruction**: DLSS's denoiser and upscaler in one, a second
  `Denoiser` behind the seam our `Filters` sit behind (`render.md`, *Behind a seam*), already first in the order on
  NVIDIA's cards and refused there as not taken in. Left: its library taken in and run through NGX as DLSS's is
  (`upscaling.md`); a pass handing it the guides its way (specular albedo from `specularShareOf`, normals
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
- [M] **Particles, further** (`particles.md`). Left: splashes; sparks and drops that meet what the depth picture shows;
  smoke that shades the ground and itself; particles seen in mirrors, through glass and in water; flames that light what
  is around them without a lamp hung in them.
- [M] **Decals, further** (`decals.md`). Left: marks told to who joined, by their part, their place and what they hang from, which
  the host alone sees until the game is saved; marks on skin that stretches, which go stiffly with one joint and slide; a mark across a
  crack, which stays on one piece as the thing breaks; and a dropped picture whose box has the proportions of the picture, and not a
  square's.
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
- [M] **Rivers, further** (`water.md`). Left: rivers that part and meet; rings in them and foam against banks and rocks; bends sharper than
  half the width, whose inner side folds; and water over water, where a wave that runs up over a mouth shows a patch a little darker
  with a straight edge.
- [M] **What is beneath water, lit by raster** (`water.md`): only the mirror of the sky and the water's own colour are shown.
- [S] **Wakes that are felt** (`water.md`): nothing rides the wake of another, since rings lie about the eye of who sees them.
- [S] **Where a river meets the sea** (`water.md`): seen from above, the end of the river's sheet is a hard straight edge and the
  reach the two share is plainly darker (the `above` view of `scenes/cove.toml`), and a hollow of dry sand below the sea's level holds a
  pool no wave reaches.
- [S] **Shores of large waters** (`water.md`): a sheet over three kilometres has none.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [S] **Solid shapes follow the shapes of a mesh** (`motion.md`): what is solid, how far a model reaches and what is strewn of it go
  by the weights it rests at.
- [S] **A switch eased by inertia keeps its speed** (`motion.md`): for one taken as a frame starts, `eased` is given a time before
  it and takes the speed of the joints for nought; weights of shapes do it right.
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
- [M] **Textures as they are wanted, further** (`streaming.md`). Left: the pictures of sprites, decals, particles and portraits, which
  are whole; large textures packed closer in memory, where two of 4096 texels a side leave a third of a block of 64 MB over; and a
  ray that asks by the coordinates each texture is laid by, where it asks by the first set.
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

- [M] **Foliage lighter within its hierarchy.** Leaves, blades and twigs are pieces of a few triangles, and no piece is dropped, so
  280 000 of Bistro's 1.7 million triangles are left at the top (`asset.md`). Dropping pieces and widening the rest, as
  `Mesh::lighter` does, takes corners of their own, which no level has today.
- [S] **Glowing meshes by their hierarchies.** What glows is drawn at its finest, since its triangles are lights by number
  (`render.md`, *Drawn by clusters*).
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
- [S] **Another eye lit by raster holds less** (`interface.md`): 90 to 200 MB whatever its size, for its cascades and its lamps' atlas are
  those of a whole screen. Cascades of 512 texels blurred away the shadows on a map seen from high up.
- [M] **The same idea for what is not a triangle.** A material sheds layers and samples a
  coarser texture level by the footprint of the path that reached it; distant lights are
  gathered into fewer emitters; a skeleton far away is posed less often and with fewer bones;
  foliage and particles thin by coverage, not by a hand-set distance. Each has an error it
  can state in pixels, so one threshold governs all of them.
- [M] **Simulation that follows attention.** Entities far from every view tick less often:
  scripts, animation graphs, physics asleep or on a coarser step, with the rule that nothing
  the player can observe changes its outcome because of it.
- [S] **Seeing the detail.** `--shows levels` colours clusters by level. Left: views that colour them by projected error,
  show where the traced cut and the rasterized one differ, and what is resident against what
  was wanted, of clusters and of the levels of textures alike (`streaming.md`).

## Assets

- [S] **Packs, further** (`scene.md`, `editor.md`). Left: a pack kept in a project on another file system than the
  library is copied while the frame waits, where a file brought goes on a thread of its own; and a pack shows the
  picture its maker gives it, never one the engine makes of what it holds.
- [S] **Free assets, further.** Poly Haven and ambientCG are looked through and fetched from in the editor (`fetch.md`). Left:
  skies from both, ambientCG's models, which come as OBJ and USD alone, and what one project fetched being taken from
  there by another.
- [L] **Stored formats, further.** Cooked files have one header and a chain of steps
  (`asset.md`). Left: models and their geometry in chunks so they stream, as textures do, and the authored text formats beyond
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
- [S] **A walk that does more, further** (`physics.md`): something loose, as a raft, climbed onto out of the water; and a
  `fluid` in the lake of `valley`, which is walked through on its bed.
- [S] **Walkers who have arrived step aside** (`navigation.md`): one who stands where it was sent is still in the way of the
  others, even at the foot of a ladder.
- [S] **Navigation seen by an agent** (`mcp.md`): the server's `aspect` does not offer what `--shows navigation` draws.
- [S] **Figures that climb** (`motion.md`, `asset.md`): the plain figures have no clip for a ladder, so they glide up it.
- [S] **Ragdolls, further** (`physics.md`, *Ragdolls*): limbs a `fluid` lifts and a wind pushes, and the time it has
  lain still and a rise half done kept by a save.
- [S] **Breaking many things at once** (`breaking.md`): what breaks in one step spread over several, so a row of walls
  struck together does not make a late frame.
- [S] **What strikes goes through** (`breaking.md`): what breaks a thing carries on with the speed it has left, where it
  now bounces off as it would from the whole.
- [M] **Cloth, further** (`cloth.md`): cloth that meets itself and other cloth, and thin solids met by its triangles and
  not by its corners alone.
- [S] **What a driven vehicle tows, put right with it** (`net.md`): a trailer tied by a joint is not driven again with the vehicle of
  one who joined when the host corrects it.
- [S] **What a guest's own script changes** (`net.md`) in a part, other than a place, stays until the host next changes it.

## Animation

- [M] **Motion matching, further** (`motion.md`): moments over uneven ground and stairs, and a repertoire tried on captured
  clips, where only made ones were.

## Cutscenes and video

- [M] **AV1 on cards that show what they refer to** (`video.md`): a device whose decoder writes the picture shown over the one
  later pictures refer to is left to rav1d.
- [S] **Films with no colour on the card** (`video.md`): monochrome AV1 goes to rav1d.
- [S · blocked: RADV tells no status of a decode] **Damage told by the card** (`video.md`): damage inside a tile ends a film
  decoded by rav1d, and on the card the film plays on wrong until its next key picture. The status of a decode asked for where
  the queue offers it would hand such a film to rav1d.
- [S] **Subtitles, further** (`video.md`): a project's own leaning and heavy faces, or the weights of a variable font, for
  emphasised words, which are slanted and thickened out of one font now.
- [S] **The timeline, further** (`cutscenes.md`, `editor.md`): a cue drawn as long as its sound or video lasts, with its
  waveform, where one without `lasts` is drawn to the end; the subtitles of what is cued shown at a moment, as the cutscene's own
  lines are; and a place typed in the inspector while the timeline stands at a moment set as a key.
- [S] **Who has asked to skip, shown** (`cutscenes.md`): while a skip waits for the others nothing is shown by itself; a game asks
  `asked_to_skip` and shows it as it likes.

## Interface

- [S] **Another eye in a world one joined** (`net.md`): far from who plays it sees only what the host tells of around them.
- [S · 0.1.0] **Languages, further** (`interface.md`, *Words in every language*): the engine's menus in further languages, a
  table each once somebody can vouch for it.
- [M] **The editor told to a screen reader** (`accessibility.md`): egui already describes itself through accesskit; what it says
  is to be handed to `laurus-atspi`, and the painted panels and the viewport need names.
- [S] **Accessibility, further** (`accessibility.md`): an action bound to a key held with another; a colour named by a scene or a
  script by what it means, and another given to who sees otherwise; the keyboard on the screen told to a reader; and better words
  for the wheel's actions, as "Wheel at nothing less" says little.

## Editor

- [S] **Scripts written in the editor, of packs and by a dot** (`editor.md`): a function in a pack's script is gone to in a tab, but
  saving it does not change what the pack holds; and one called by a dot (`me.goes_to(…)`) is not offered, hinted or gone to.
- [S] **A fault in a used function that shares its name with one of the script's own** (`script.md`): where the two take different
  numbers of arguments, `went_wrong` names the wrong file.
- [S] **The profiler, further** (`profiling.md`): spans for the thread that decodes videos and for loops spread over
  threads, a step still running shown before it ends, and what solid shapes, scripts and the interface hold in memory; and the passes of other eyes in the card's lane.
- [S] **Large files, further** (`git.md`): objects in `.git/lfs` that no recent commit needs freed; a half-fetched one gone on with; git's
  `http.*` proxy and certificate settings and `lfs.fetchexclude` heeded; thousands committed at once sooner than 15 s for
  5000, which are likely synced one by one; and *Stop* heard at once while commits are fetched from a host that hangs.
- [M] **Files locked while one works on them** (`git.md`), by Git LFS's locks, since models and pictures cannot be merged.
- [S] **An id that changes, followed further** (`editor.md`): into other scenes that place this one as a prefab, and into
  saved games.
- [S] **Several views, further** (`editor.md`): a plane that cuts away what stands before a view seen straight on, where the front of a
  closed room shows its outer wall; lines between views dragged; true outlines and hidden marks in views not worked in, and navigation
  drawn there; and one that stays on a cutscene's camera while another is worked in.
- [S] **F on what holds models without being one** (`editor.md`) comes too close, for it is framed as a point even where models hang from it.
- [S] **A panel dropped onto another keeps its `rank`** (`editor.md`): only one put before, after or last takes the rank of what is there.
- [S] **A state of a motion without a name, renamed** (`motion.md`): ways from any state have an empty `from` too, so they may be taken
  for its own. Seen in the code and not tried.
- [S] **An agent adds and places at a spot** (`mcp.md`): `add` and `place` say only what a thing is put under, so standing beside a
  sibling takes a `hang` after them.
- [S] **The redesigned editor used by hand** (`editor.md`): its workspaces, palette, foldable groups and motion have been seen in
  pictures and driven by tests, and no one has worked in it.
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
- [S] **What stops a sound, further** (`sound.md`): a video on a sheet has no walls, room or echoes; a model without a `solid`
  always sounds of stone, whatever it is made of; and one moved by a `motion` without a `solid`, as a large gate, stops nothing.
- [S] **Echoes and doors, listened to** (`sound.md`): held to numbers and heard by no one. A door opening slowly on a steady sound, a
  clap beside a lone wall, walking along a wall, headphones, a scene of many models without a `solid`, and the output changed while a panel
  of volumes is open.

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

- [M] **The parkour game at full rate** (`scenes/parkour`): about 30 ms of the device a frame at 2560x1440 native on an RX 9070 XT,
  measured beside other work, a third of it bounced light and a fifth fog.
- [S] **The parkour game played by hand**: its feel, sounds and music judged by a person, with keys and with a pad. It has been
  finished by tapes alone.

## 2D

- [M] **Platforms and tiles, further** (`2d.md`): platforms one leaps up through, ladders climbed in front of, solidity said
  tile by tile, sloped tiles, kinds of tile that join one another, and tiles that move by themselves.
- [M] **What moves in a plane, further** (`2d.md`): vehicles, boats and navigation in a flat scene; and a sprite that turns the
  way it heads by mirroring.
- [S] **Tilesets in DDS and KTX2 bleed from afar** (`2d.md`): their smaller levels are made elsewhere, so they have no room around
  each tile as a set cooked here has.
- [S] **Very large maps painted every frame** (`2d.md`): `paint_tiles` reads and writes the text of the whole map each call. It has not
  been measured.
