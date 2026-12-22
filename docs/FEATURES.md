# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Rendering

- [M] **Daylight kept out of closed rooms, lit by raster** (`render.md`): by day, probes outside a house of walls 0.2 m thick light its inside,
  grey all over where the tracer has it black. A stored distance cannot tell inside from outside; a ray can. It is to be held by a closed
  house of real walls at noon against the tracer. What was tried halved it and did not close it.
- [M] **Penumbrae of lamps, lit by raster**: a lamp is a point to its shadow map.
- [M] **Sharp light from what glows, lit by raster**: it is smeared within about a metre and casts no shadow of its own.
- [S] **Light tinted by the glass it passes, lit by raster**: shadow maps leave glass clear, so the ground behind it takes no colour.
- [S] **Particles lit by the probes**: lit by raster they still take the unshaded sky, even indoors.
- [S] **Cheaper shafts of light, lit by raster**: `shafted` takes 2.5 ms with 92 lamps in fog.
- [S] **Light going round in dense murk, lit by raster**: about a tenth too dark.
- [L] **Probes filled without ray tracing** (`render.md` has the design): what a device without hardware ray tracing runs, which means
  opening one and building no structures there.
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
- [M · 0.1.0] **What is seen through glass as sharp as the glass** (`render.md`), still and walked: with our own reconstruction the writing
  on the bakery's panes in `bistro` is soft while one stands and hard to read while one walks.
- [M · 0.1.0] **Soft blotches of light on cloth and in half-lit halls**, most of all while walking: the curtains of `intel-sponza`'s aisle, and
  the walked error is above what it was before in the arcade, the aisle and the meadow, by a tenth to a quarter.
- [M · 0.1.0] **The cost of reuse won back** without losing light: 17.6 ms of the bakery where it was 14.6, and about one more of the
  arcade, the gallery, the aisle and the meadow, at 1280x720 on an RX 9070 XT.
- [S · 0.1.0] **Wires a pixel wide beside a bulb** keep their brightness, and no dark pixels beside bulbs while walking.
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
- [M] **Light of lamps that is lost live**: flames and what comes through the cracks of doors in `intel-sponza`, whose aisle is 20 % short of the
  reference; what comes back off the pool of a lamp or the spot of a tight beam; and a floor seen straight down through a very narrow view.
- [S] **The sky by night, further**: single stars in still water and in mirrors, which show their mean; seas on the
  moon's face, and the light of the earth on its dark side; and a fog that follows the curve of the ground, since a
  flat one covers the horizon seen from the edge of the air.
- [M] **Leaves lit by the sky alone** are still darker live than in the reference: `valley`'s meadow by 8 %, and noisier walked than still.
- [M] **Refraction, further.** Solids bend and absorb (`render.md`). Left: light gathered into
  bright patches by glass and water, which shadow rays pass straight through; a solid inside
  another, a drink in a glass, bent by what they share; textures of transmission and
  thickness; and the colours of a prism.
- [M] **Rivers, further** (`water.md`). Left: rivers that part and meet; rings in them and foam against banks and rocks; bends sharper than
  half the width, whose inner side folds; and water over water, where a wave that runs up over a mouth shows a patch a little darker
  with a straight edge.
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

- [L] **A top structure over what is near enough to matter**, with coarse stand-ins beyond it, for worlds of far more placings than Bistro's
  2 909, whose top structure is built in 0.2 ms. What is left out needs a stand-in: leaving out all that is under half a pixel would take the
  shade from under distant trees.
- [M] **Structures traced as fast in the order of clusters as in the mesh's own**: they were 2 to 4 % slower in a trial, for no reason found.
  Once it is known, the cook lays clusters out accordingly.
- [M] **Textures as they are wanted, further** (`streaming.md`). Left: the pictures of sprites, decals, particles and portraits, which
  are whole; large textures packed closer in memory, where two of 4096 texels a side leave a third of a block of 64 MB over; and a
  ray that asks by the coordinates each texture is laid by, where it asks by the first set.
- [M] **Thick growth that costs fewer rays** (`plants.md` says what was measured and does not help): a meadow's grass makes its light three
  times as dear. Left: fewer overlapping tufts near the eye without it standing in clumps, such as sowing more evenly.
- [M] **Relief of covers** (`terrain.md`): stones and ledges that stand out of a terrain. It needs a picture of heights for a cover,
  imported and cooked; marching it costs under 0.1 ms, but outlines and shadows need finer tiles near the eye.
- [S] **A brush over the border of two terrains shapes both** (`terrain.md`): today the neighbour follows by half until it is shaped too.

## Level of detail

Detail is chosen every frame from what the view can resolve, never authored as a switch at a
distance. One system decides it for everything the frame pays for, by the error it shows and never by the
clock: nothing is made coarser to keep a frame on time (`render.md`).

- [M] **Foliage lighter within its hierarchy.** Leaves, blades and twigs are pieces of a few triangles, and no piece is dropped, so
  280 000 of Bistro's 1.7 million triangles are left at the top (`asset.md`). Dropping pieces and widening the rest, as
  `Mesh::lighter` does, takes corners of their own, which no level has today.
- [S] **Glowing meshes by their hierarchies.** What glows is drawn at its finest, since its triangles are lights by number
  (`render.md`, *Drawn by clusters*).
- [L] **Detail the rays agree with.** A cut of its own for the traced world, coarser and picked with hysteresis, for the memory of its
  structures and not for speed: on an RX 9070 XT coarser triangles made no ray cheaper, and a trial cost 2 to 4 % of a frame while the
  structures of Intel's Sponza went from 231 to 203 MB at two pixels of error and to 118 at eight. It pays once structures keep the triangle
  order of the mesh, or where memory is short. Such a cut is to be shared by mesh and level, parted clump by clump and triangle by triangle,
  and picked alike by all clumps of a mesh. How far the surface a pixel shows lies from the one its rays leave is bounded by the two errors
  and carried into the ray's offset, so no shadow or reflection betrays it.
- [M] **Detail that streams, further** (`streaming.md`). Left: pages laid out by place within a mesh, so a large one seen from
  a corner asks for that corner alone; streaming what glows and what bends; cooking a page again
  that is found damaged; and what finer textures cost once geometry is coarser, 128 MB more in
  Intel's Sponza.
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
- [S] **Seeing the detail.** `--shows levels` colours clusters by level. Left: views that colour them by projected error
  and show where the traced cut and the rasterized one differ.

## Assets

- [S] **Free assets, further** (`fetch.md`). Left: skies from both libraries, which wait on a sky set from a picture; and
  ambientCG's models, which come as OBJ and USD alone.
- [M] **A sky from a picture**: a panorama in high range, read from EXR or HDR, shown and lit from. A sky is worked out from its
  sun and air today.
- [M] **Stored formats, further.** Cooked files have one header and a chain of steps
  (`asset.md`). Left: the authored text formats beyond the first. Hans's header had no type and
  one global version, and a changed component vanished from every scene.
- [M] **Import, further** (`asset.md`). Left: transmission and the colour of diffuse transmission by texture, which want two more words in
  the material the GPU reads and a second diffuse colour in the G-buffer; and fonts. Pure-Rust readers throughout.
- [M] **Indices of 16 bits where a mesh allows** (`asset.md`): the passes read them as 32-bit words from the heap, so the shaders and
  the acceleration structures change together.
- [M] **Automatic optimization across a scene.** Meshes that are the same by content are
  stored once and placed as instances, however many files they came from; small static
  pieces that share a material are gathered by cell; a mesh larger than a cell is split so
  it streams; faces nothing can ever see are found and dropped. Each is derived data that
  names its sources, so an edit rebuilds only what it touched.
- [M] **Texture compression, further** (`asset.md`). Left: high dynamic range in BC6H, once something yields such texels;
  and roughness widened where a coarse normal level has lost its spread.

## Scene and runtime

- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · blocked: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **A walk that does more, further** (`physics.md`): something loose, as a raft, climbed onto out of the water; and a
  `fluid` in the lake of `valley`, which is walked through on its bed.
- [S] **Wind that knows a shelter** (`physics.md`): it blows on limbs and cloth indoors as it does outside.
- [M] **Cloth met thread by thread** (`cloth.md`): cloth crosses cloth by its corners alone, thin bars within a `mesh` are met so
  too, and what is once tangled is not undone.
- [S] **What a guest shoves on foot** (`net.md`): what is tied to it by a joint does not move with it at once.
- [S] **What a guest's own script does to whole entities** (`net.md`): one taken away, hung elsewhere or changed by a verb stays so,
  where what it writes into a part goes back to what the host has.
- [S] **Figures that walk backwards** (`motion.md`): in `scenes/crowd.toml` and `scenes/watch.toml` a figure faces away from where its
  walker goes, and stands as it does.

## Animation

- [L] **A graph of how a body moves, seen whole.** States and the ways between them are drawn in the Motion pane (`editor.md`, *Graphs of
  motion*), while layers, gazes, reaches, feet and grips (`motion.md`) are parts on children that no picture shows together. Left: one clean graph
  a pose flows through from left to right, as from the body's states to the layers over them, to where the feet stand, to what is shown.
  - Nodes for states (opened into the graph of them there is), a clip, a space, a repertoire, a layer with its joints and its weight, a gaze,
    a reach, feet and a ragdoll, each with what matters written on it and all of it beside it once chosen. While it plays, the wires and
    nodes a pose comes through are lit by how much of it they give.
  - In a tab of its own: on the left the values, with a *Fire* for a trigger, and every clip there is, with how long it lasts and how fast it
    goes, searched, played by a click and dragged in as a node; on the right the model moving by the graph over a plain floor, its
    joints shown on asking; a bar of time below to pause and drag; Space to add a node, a small map, and undo.
  - A graph is a **file of its own** that many figures take, each with its own model and values, one based on another and saying only what
    differs, and beginnings to choose from, as a walker of two feet or of four. It is text and is migrated; graphs written as children in a scene
    keep working and can be made into a file.
  - What is drawn stays what is played: the graph says the order poses are worked out in, which is fixed today, with the same budget of time a figure.
  - The canvas is to serve this and the materials made of nodes (*Editor*) alike: it draws states and ways alone today, with no pins and
    no typed wires.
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
- [S] **Who has asked to skip, shown** (`cutscenes.md`): while a skip waits for the others nothing is shown by itself; a game asks
  `asked_to_skip` and shows it as it likes.

## Interface

- [S] **Another eye in a world one joined** (`net.md`): far from who plays it sees only what the host tells of around them.
- [S · 0.1.0] **Languages, further** (`interface.md`, *Words in every language*): the engine's menus in further languages, a
  table each once somebody can vouch for it.
- [S] **A game played in the editor told to a reader** (`editor-aloud.md`): its own panels are not told yet.
- [S] **A colour by its meaning on things of the world** (`accessibility.md`): a sprite or a decal takes one only from a script.

## Editor

- [L] **Materials made of nodes.** A material of a project's own is a graph laid out in the editor, on a canvas shared with
  the graph of how a body moves (*Animation*): nodes joined by typed wires, which end in a surface that takes its colour, metal, roughness, normal, occlusion,
  glow, reflectance and displacement, or a whole surface at once.
  - In a tab of its own beside the scene, with undo, a search for the node to add, groups, a grid that is snapped to and a small
    map; beside it a ball or a model of one's choosing wearing the material as it is changed, lit as the scene is, and below how
    long it took to compile, how many nodes it has and what is wrong, shown at the node it is wrong in.
  - Its **properties** (a colour, a number with its range, a picture, a switch) are named, have a default and a hint, and are what a
    model that wears it sets anew in the inspector, a lane of a cutscene and a script; one graph serves many materials that way.
    Its settings say how it is lit, whether light passes through it, whether it is seen from both sides.
  - A node may be written as **code** in Slang, and a graph may be used as a node of another.
  - It is text a diff can read and is migrated as every stored format is, with a tile of its own in the Files pane.
  - To be settled first: `slangc` runs only while the engine is built and is never linked (`render.md`), so a graph is
    either compiled by it beside the editor and cooked into the project, or told to the card as data and worked out there. Whichever it
    is, the G-buffer, what a ray meets and lighting by raster must read the same surface from it, and an exported game compiles nothing.
- [M] **Values every material can read.** A file of a project's own holds named values, as how hard it rains: numbers with or without a
  range, colours, switches, each with a hint and whether it changes the light. Any graph and any code of a node reads them, the
  inspector and scripts change them in one place, and a change costs no compiling. After the materials made of nodes.
- [S] **The engine's own verbs called by a dot** (`editor.md`): `me.fade(…)` is not offered, hinted or gone to, as a script's own functions are.
- [S] **Other eyes in the profiler** (`profiling.md`): their passes are not in the card's lane.
- [S] **Done by the pointer alone** (`editor-aloud.md`): strokes of a brush, painting tiles, resizing panes and dragging tabs.
- [S] **Files read-only until they are locked** (`git.md`): git's `lockable` attribute is not heeded.
- [S] **Players' saves after an id changed** (`editor.md`, `scene.md`): saves of a released game are out of the editor's reach; the scene
  would have to remember what its entities were once called.
- [S] **A copy given up leaves its folder** (`editor.md`): an empty `sounds/` stays in the project after a copy was stopped.
- [S] **Several views, further** (`editor.md`): a plane that cuts away what stands before a view seen straight on, where the front of a
  closed room shows its outer wall; lines between views dragged; true outlines and hidden marks in views not worked in, and navigation
  drawn there; and one that stays on a cutscene's camera while another is worked in.
- [S] **F on what holds models without being one** (`editor.md`) comes too close, for it is framed as a point even where models hang from it.
- [S] **The redesigned editor used by hand** (`editor.md`): its workspaces, palette, foldable groups and motion have been seen in
  pictures and driven by tests, and no one has worked in it.

## Input

- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [M] **Several at one screen, seen and met as one is** (`platform.md`, *Players*): regions follow the first player alone, minds take only
  the first for the player, and all share one picture.
- [S] **Seats, pens, input methods and the frame tried for real** (`platform.md`): a GNOME session, a tablet, two seats and an input method
  that takes letters back, which the tests have only from a compositor of their own.
- [S] **Rings, strips and dials of a tablet** (`platform.md`), which are not heard.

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
- [L] **More than one window.** A second window is a connection of its own, which already works. As one process with several, the seam's
  events must say which window they are of, the backend's state must part into the connection with its seats and each window's own, the
  renderer must part into the card with its pipelines and each window's swapchain and history, and the editor needs a face for each.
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

- [M] **Very large solid maps painted while played** (`2d.md`, `physics.md`): a solid tilemap's outline is made whole at each change, 470 ms at
  4096 tiles a side. It wants colliders by block, made anew only where cells changed. Runs of ground must not be cut at the seams, or loose
  bodies catch on them, and navigation tells inside from outside by counting an outline's sides, so it must be given the solid cells instead.
- [S] **Walkers seen from the side make room for one another** (`navigation.md`): they pass through each other in a flat scene.
- [S] **Feels marked by a click in the palette** (`editor.md`): how a tile feels is written as text today.
- [S] **A flat scene over the network, measured** (`net.md`): a painted map is probably told to guests as whole text at each change, and a
  vehicle a guest drives is probably not predicted ahead in a plane.
