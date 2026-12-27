use std::{
    net::SocketAddr,
    num::{NonZeroU32, NonZeroUsize},
    path::{Path, PathBuf},
    time::Duration,
};

use laurus_runtime::{
    Block, Brand, GRAIN_TOO_FINE_TO_SEE, Language, Latency, Lighting, MOST_FRAMES_UNTIL_CLEAN,
    MadeUp, MeetingCode, NetworkConditions, OnShow, PORT, Plain, Plant, Rate, Role, SAMPLES,
    Sample, Shooting, Size, Subject, Template, UpscaledBy,
    settings::{understood, understood_while_made},
};

use crate::error::{Error, Result};

pub const SCENES: &str = "scenes";
const EXPORT: &str = "export";
const SIZE_OF_A_CAPTURE: [u32; 2] = [1920, 1080];
const MOST_ACROSS: u32 = 16_384;
const SAMPLES_OF_HILLS: u32 = 1025;
const FEWEST_SAMPLES: u32 = 65;
const MOST_SAMPLES: u32 = 8193;
const MOST_MEGABYTES: u64 = 1 << 20;
const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);
const DAYS_UNUSED: u32 = 30;
const MOST_DAYS: u32 = 36_500;
const LONGEST_PLAYED: Duration = Duration::from_secs(3600);
const THINNEST_BLOCK: f32 = 0.01;
const WIDEST_BLOCK: f32 = 10_000.0;
const KIND_OF_TOLD: &str = ".json";
const DIGITS_OF_A_COLOUR: usize = 6;
const MOST_TIMES_AS_BRIGHT: f32 = 1e6;
const COLOUR_OF_A_BLOCK: [u8; 3] = [0xd8, 0xd4, 0xcc];

pub const HELP: &str =
    "laurus [scene] [--frames n] [--view name] [--shows aspect] [--upscaler dlss|fsr|xess|laurus]
       [--language code] [--voices code] [--latency low|usual] [--unpaced] [--rendezvous address:port] [--hosts [--port n] | --join address:port|code]
       [--network none|good|poor|far|delay=ms,jitter=ms,lost=percent,twice=percent] [--tape file.tape]
       [--mod file.laurus]
laurus serve <scene> [--port n] [--network ...] [--mod file.laurus]
laurus rendezvous [--port n]
laurus new <folder> [--from empty|walk|flat|several|plugin]
laurus new <folder> --mod-of <game>
laurus export [project] [--out folder] [--program file] [--sizes file.json] [--from-scratch] [--anyway]
              [--one-file]
laurus --install-entry | --remove-entry
laurus cook [project] [--json [file.json]]
laurus check [project|scene] [--json [file.json]]
laurus check <mod>... --over <game> [--json [file.json]]
laurus pack <folder> [--name name] [--out file.laurus]
laurus sweep [--remove] [--days n]
laurus words [project] [--out folder] [--in file.po|folder] [--language code] [--json [file.json]]
laurus words [project] --gather <scene|folder>
laurus test [project] [name] [--reached [file.json]] [--threads n] [--json [file.json]]
laurus mcp [project] [--over game]
laurus capture <scene> [--view name] [--frames n] [--size WxH] [--hdr] [--out file.png]
               [--walking metres-a-second] [--traced percent] [--times] [--scored] [--after seconds]
               [--shows aspect] [--memory megabytes] [--upscaler dlss|fsr|xess|laurus]
               [--lighting traced|rasterized] [--language code] [--voices code] [--graph file.txt]
               [--costs [file.json]] [--for seconds]
laurus film <scene> [--cutscene name | --tape file.tape] [--fps 24|30|60] [--size WxH] [--out file.webm|folder]
            [--hdr] [--frames n] [--after seconds] [--for seconds] [--lighting traced|rasterized]
            [--language code] [--voices code]
laurus dlss <folder>
laurus fsr <folder>
laurus xess <folder>
laurus hills <file.png> [--samples n] [--number n]
laurus plant <what> <file.glb> [--number n]
laurus plain <what> <file.glb>
laurus block <WxHxD> <file.glb> [--colour rrggbb] [--top rrggbb] [--glows times] [--round]
laurus samples [name]...
laurus views <scene>
laurus aspects
laurus bindings [scene]
laurus scripting [--reference folder] [--definitions folder]
laurus --version

A scene is a path to its file, the name of one in the scenes folder, or the folder of a
project, which says what it opens. With none, the project one stands in is opened.
In a window --frames closes the game after that many presented frames of the scene.
With --unpaced it waits for no display and keeps to no limit, and what is drawn too soon to be seen is
thrown away: it is for measuring, and with --frames it says how long they took. Paced, --frames says
how long after a frame was begun its picture was seen.
A game keeps the queue of pictures before the display short, so what is done is seen sooner: each
frame waits for the one before the last to be shown, and AMD's Anti-Lag 2 or NVIDIA's Reflex holds
it back where the device has them. --latency usual lets the queue fill, and so do Low latency in
its settings and low_latency = false in preferences.toml.
A game shows every picture whole. With tears = true in preferences.toml, or Allow tearing in its
settings, one that fills the screen is shown as soon as it is drawn, over half of the one before.
New begins a project from the beginning --from names, walk unless said: empty, a sky and a view;
walk, a scene to walk about in with a few plain shapes to build with; flat, a level seen from the
side with a leap, coins and a flag; several, two people who play together, with menus to host and
join; plugin, a game with a part and a verb of its own in Rust. With --mod-of it begins a mod over
the game named instead, the folder of an export or of a project that takes mods.

Hills writes the heights of hills that rain has worn, for a terrain to be laid out by: as many
samples to a side as are asked for, 1025 unless said, and other hills for another number.

Plant grows a model to strew over a terrain: grass, bush, broadleaf, conifer or stone, and
another one of its kind for another number.

Plain makes one of the plain models a project begins with: ground, box, ball, cylinder, reed, figure,
runner, the figure dressed, rover, face, flag, cape,
cushion, crate or wall. The figure and the runner stand, walk, run, leap, slide, vault, climb and hang; the
rover walks and jogs, turns, sets off and halts, for a repertoire to choose from.
The face is a head on a neck whose shapes smile, frown, gape, blink and puff its cheeks, and speak: aa, ih, ou, ee and oh.
The flag and the cape are sheets to be made cloth, the cushion is to be made soft, and the crate and the wall things to break.

Block makes a painted box with eased edges, so many metres wide, high and deep, or with --round a drum:
in one colour, or with --top in another on top, which glows so many times as bright as white with --glows.

Samples takes the picture the editor shows of each sample scene, or of those named, from the
folder scenes one stands in, and writes it to scenes/pictures.

Export makes a folder of a project's game that runs by itself: the program, and one file with
everything the project holds, its models cooked, and licences.txt with the engine's own fonts and
what others made. It goes to export in the project's folder. Icons for the desktop lie beside them,
and SHA256SUMS, which sha256sum --check reads in that folder.
With --one-file the folder is also packed into one file beside it, named after the game, its release,
the system and the processor, as walk-1.2-linux-x86_64.tar.gz, with the sum of it beside as .sha256.
The same export twice gives the same bytes, and nothing of who made it or where is written in it.
An exported game is put into the menu by whoever has it: run in its folder, the game with
--install-entry writes a desktop entry and its icons under $XDG_DATA_HOME (~/.local/share), naming
the program where it lies now, and says what it wrote; run again after the folder is moved, it mends
it. --remove-entry takes both out again. Nothing is ever installed unasked.
Where the project says anything of the game for a shop (summary, description, made_by, homepage and
licence in project.toml), an AppStream metainfo file is written too; it needs a name, a summary and a
description, and the export says which of them is missing.
The program is this one unless --program names another, anywhere, or the project.toml names one of
its own as program, or a cargo package in its folder as program_package, which is then built in
release as it is exported, and only then, for x86-64-v3 processors unless RUSTFLAGS says otherwise.
The export says which processors its program runs on. Such a program is checked to be one this system can run
and not built against another version of laurus, by reading it and never by running it. At the end
it says how large the whole is, by kind, and which files are largest; --sizes writes every file of
it with its size and what it was made from.
Exporting into a folder that holds an export keeps what did not change where it lay in
game.laurus, so that an update sends little, and says how much of it is new; --from-scratch lays
it out anew instead.
Before anything is written the project is looked through as check does it, and one with something
broken is told of and not exported; nor is a program built by the dev or quick profile, which has
not release's optimisation. --anyway goes past both. A program that does not say its profile is
taken as it is, and that is said.

Pack makes a pack of a folder, one file of everything in it that a project can take in, its models
cooked, with what it holds and where each file came from: what pack.toml in the folder says of the
pack and of each file, its licence as SPDX and a file with the licence's words where it asks to be
carried, is kept, and every file it leaves out is listed as the pack's own. It goes to packs in the
laurus folder of $XDG_DATA_HOME (~/.local/share), where the editor finds it, named after the pack.
A pack whose pack.toml has a table mod, with game naming the game it is for, is a mod: whoever plays
puts it into the folder added beside a game that takes mods and turns it on there. A file of it lies over
the game's own of that name, and first.changes.toml changes first.toml where it says so alone.
With --mod a game that takes mods is played with that pack over it for this run alone, and with no other
but those it needs: which mods whoever plays has turned on is neither asked nor changed. One that would
not be let in is refused with the reason.

Cook makes ready everything a project needs, so that nothing is left to cook when it is opened:
the models in its folder, and the models and pictures of the ground its scenes ask for. What is
there already is not cooked again. One that fails is said and the rest goes on. What only a
script names is not seen unless it is in the project's folder.

Check says what is wrong in a project, one finding a line with its file and line: files, entities,
clips, words and packs that are named and are not there, and files that do not read. With any of
those it ends as a failure, for a machine to run. It also says, and does not fail for, files that nothing
names, files that hold the same, and sounds and pictures finer than anything plays or shows. A name
a script puts together as it runs is not known, so a file only reached so is said to be named by
nothing; nothing is ever removed. A scene's file checks that scene and what it reaches alone.
With --over each path is the folder or .laurus pack of a mod, laid in the order given over the game
named, the folder of an export or of a project: it says whether each fits that game and release, what
it needs or cannot be with, which changes find nothing, and where two set one field, where the later
wins and fails no check.

Sweep says what can go of the library everything cooked is kept in, and --remove frees it: what
an older laurus cooked otherwise, textures no model names, and what was not used for so many
days, 30 unless said. Files from before laurus wrote down how it cooked them go by their age alone.
Whatever of it is asked for again is cooked again.

Words looks through a project's tables of words and says what each language lacks beside the one the
game is made in, by its table and its key: keys, forms its counts take, values a phrase leaves out or
names alone, and what makes no sense. It fails where there is any, for a script to go by. With --out it
writes them for translators, a file of gettext a language, as pl.po, which their tools open, with
--language one language alone, which may be new. What changed since the same folder was written before
is marked fuzzy. With --in what was translated is written into the tables, their remarks, their order
and every line that says the same left as they are; what is still marked fuzzy is left out, and what no
table would take is said and fails. A file is of the language it is named after, or of --language.
With a scene in place of the project, the tables beside that scene are heeded as they are when it is played.
It also says which keys of the project's own tables nothing asks for: no part, story, cutscene or table
of the project names one and no text of a script spells it, a text that ends in a dot or is joined to
something asking for all the keys that begin with it. Keys under engine. and those of packs are not
said. And it says which letters of a language's table neither the project's fonts nor the built-in ones
draw. Neither of the two fails it. With --gather the words written straight into the parts of a scene,
or of the scenes in a folder, are moved into the table of the language the game is made in, with a key
written in their place, and it says what it moved; it takes no --in, --out, --language or --json.

Test plays the tests of a project with no window, no sound and no graphics device, and says which of what
they claim does not hold, by its file and its line, with what was found, what was wanted and how many
seconds of the game had passed. It fails where one does. A name is that of a file of tests or of one of
its cases. Tests are scripts in the project's folder tests, or in the one project.toml names as tests:
every function of one that takes nothing is a case, which leads the game by its actions, lets time pass
and claims what has to be so. A case that passes itself over, saying why, neither holds nor fails, and is
counted apart. What a test can call beside what any script can is in what scripting prints.
Time in them is the game's own, so they come to the same each time, however fast they run, and what the
game saves and records meanwhile goes to a folder that is gone afterwards.
A game played in a window with --tape is written down as what was asked of it, action by action,
from its first scene to where it leaves it, for a test to play again with plays.
With --reached it says, for each script of the project, how much of what may run a case ran, which lines
none did and which files none loaded, printed, or written as JSON into a file named after it that ends in
.json. A line may run where a statement of a function begins on it.
Cases are played beside one another, as many at once as the machine has threads and free memory for, or
as many as --threads says. They are listed in the order they are written whatever ends first.

With --json, check, cook, words and test say what they found as one JSON object for a program to go by:
its version, its totals and a list, each thing with its kind, the names it is about and said, the sentence
otherwise printed. Alone it is all that standard output holds, and what stops the command is still said on
standard error; followed by a file named .json it is written there and the prose is printed as ever. A
command ends as it would without it. Words does not take it beside --out or --in, nor test --reached
beside it unless one of them is written into a file.

Mcp lets a program that starts it, such as an AI agent, work on a project as a person does in the
editor, over standard input and output in the Model Context Protocol: read scenes and change them
in deeds that are undone, see a picture of one, play one and read its log, check a script. It is the
editor that answers, laurus-editor beside this program. The project is the folder said or the one it
is started in, and nothing outside of it is read or written by what is asked. The folder of a mod is
worked on over its game, which --over says by the folder of an export or of a project; without it, it
is where the editor last opened this mod from. What is the game's is read and never written.

A capture settles on a still view, or is the last frame of a walk to it as it is played.
A still one goes on until what is left of its grain is too fine to be seen: a step and a quarter of the 255
of a picture of eight bits, in all of it but the grainiest hundredth. It stops at 2048 frames
all the same, and says how many it took and how much is left. With --frames it is of so many and
no other number. A walk, and a picture of one aspect, is of 256 frames unless told otherwise.
With --traced each side of a walk's frame is traced at that share of what is shown.
With --scored the frames of a walk as played, a still one without --walking, are held to the truth:
four pairs of them spread over the walk, each against its own view settled over 4096 frames, traced
as deep and clamped as played. It says how far each strays from it (the mean of the square of the
difference over the square of the truth), how much brighter or darker it is, and how much it changed
from the frame before beyond what the truth did, as a share of the truth's mean. No picture is written.
With --after the game of the scene is played for so long before it is looked at.
With --lighting it is lit as asked and not as its project says: traced, or rasterized, where
the sun and the lamps cast shadows from maps of what they see and the sky lights what faces it.
With --times it is also told how many lamps were lit so and how many of them by maps.
With --costs it is told what the frames cost: how long a frame took (median, 95th, worst), the
milliseconds of each system by thread and of each pass of the card, what there is and what memory
holds, printed, or written as JSON into a file named after --costs that ends in .json. They are the
frames the capture draws, which are not a game's. With --for the scene is played for so many seconds
with no window instead, and the costs are of those frames; no picture is written. Either way the
first 30 frames are left out, while what is loaded comes in, so a --for of half a second or less
counts nothing. A quick or debug build says it is one, its numbers not being those of a shipped game.
With --language its words are said in that language, as ar or pl. A capture says them otherwise in
the one its project is made in, and a game in a window in the one of its settings or the system.
en-XA is no language but the one the game is made in with accents on its letters, a third longer and
between brackets: what is shown without accents is in no table, and what lacks its last bracket does not
fit. ar-XB is the same turned around, to see how it is laid out where one reads from the right. Neither is
among a player's settings, nor spoken by an export unless its project says making_aids = true.
With --voices its voices are heard in that language where they are there in it, and with neither in
that of its words.
With --shows one aspect of the picture is shown, as its normals or its roughness, or with
navigation where walkers sent somewhere can stand, or with sketches what its scripts draw and watch
while it is made; aspects lists them. In a window F3 goes through them, F2 puts them beside the
picture and F4 shows the picture again. F7 shows and hides the sketches and F8 opens a console that
runs a line of script on what is looked at, both only while a game is made. F11 fills the screen
with the window and takes it back.
A game is shown at full resolution, its edges smoothed by the upscaler of the device's maker where it
was taken in and the device can run it: NVIDIA's DLSS on NVIDIA, AMD's FSR 4 on AMD, Intel's XeSS on
Intel. Otherwise by whichever of FSR and XeSS runs, FSR first, and by laurus itself where neither
does; --upscaler says which, and so does upscaler = \"xess\" in preferences.toml. The model DLSS is
asked for goes by its mode unless dlss_model = \"K\", \"L\" or \"M\" says one. The settings and the
log say what runs.
F10 or the pad guide button opens settings. Escape returns to the game.
With --times it says how long the device took over each pass of a frame, and how much of its
memory is in use. With --memory no more of that is used than so many megabytes, as on a smaller
device.
With --graph the last frame is written down as it was planned and run: each pass with what it
reads and writes, what it waits for and how long it took, what was dropped and why, and how long
each picture and buffer lives, where, and what it weighs. It is for reading, and nothing reads it
back. With --walking it is of a frame as it is played.

Film draws a cutscene of a scene, or a game written down with --tape, as a film: the game goes on by
one picture of the film at a time, stands still until that picture is as clean as a captured one, and
what moved past while its shutter was open is smeared as its view says. How fast the machine is changes
nothing in it, and the same film comes out each time. The cutscene is the one of that name, the one
that plays as the scene opens, or the first there is. It is written into a .webm, AV1 in ten bits with
its sound in Opus, or into a folder that is new or empty, as pictures 000000.png and on with
sound.wav beside them; nothing is left of it where it is stopped by Ctrl+C or fails. Unless told
otherwise it has 30 pictures a second, 1920x1080 of them, and is named after the scene. With --hdr it
is HDR10. --frames settles each picture over so many frames and no other number, --after leaves out
its first seconds, and --for ends it after so many. A cutscene that leaves its scene ends the film.

Bindings are printed as they are written in bindings.toml. Those changed for a project's game are
in games/<its name>/bindings.toml, in the laurus folder of $XDG_CONFIG_HOME (~/.config); what
bindings.toml of that folder says counts beneath them, for every game. For a scene the listing includes its project and actions
its scripts ask for as it starts, before personal changes. A pad the system does not know has its buttons named from the
settings, which pads.toml beside it keeps.

Fsr takes AMD's signed libraries in from the folder they were downloaded to, whatever they are
named there: amd_fidelityfx_vk.dll and amd_fidelityfx_upscaler_vk.dll of FidelityFX SDK 2.4.0.
Xess takes Intel's in the same way: libxess.dll of the XeSS 3 SDK 3.0.2. Dlss takes NVIDIA's:
libnvidia-ngx-dlss.so.310.9.16 of the DLSS SDK 310.9.16, from its folder lib/Linux_x86_64/rel.

Serve plays a scene with no window for others to join, on port 7337 unless --port says another,
and says the address and the key it answers by. --hosts plays it in a window and lets others join
it too; --join plays the game of whoever serves or hosts at that address, or of whoever has the
code of six letters it is given. What the host's world becomes is what each who joined sees, and
what they hold is played there as one more player.
--network makes the network worse on purpose, to see a game being made as one plays it far off: what
is sent and what is heard is each held back, lost or doubled, so one side set so is enough. good is
a good line across a country (20 ms each way, 3 more or less, 0.1% lost), poor a poor one (60 ms, 25,
3%), far another continent over a line that loses much (150 ms, 20, 5%). Numbers say another, as
delay=80,jitter=15,lost=2.5,twice=1, or change one of a kind, as far,lost=0. outage=150,every=4000
lets nothing through for 150 ms every 4000 ms, the first time 4000 ms after it began. Without it a
game that is joined goes by the network chosen in the editor's settings, and none leaves it as it is for a
run. An export has none of it unless its project says making_aids = true.
Rendezvous gives hosts a code for others to find them by, and passes on what cannot go straight
between them, unread. No rendezvous is named for anyone: --rendezvous says the address of one for
a run, and rendezvous = \"address:port\" in preferences.toml for every run. With one set, --hosts
asks it for a code and says it, and --join takes a code; with none, --hosts has no code and --join
takes an address alone. Who a player is to the others is a key kept as identity.key among their
settings.

Scripting prints what a script can be called with, what it can call, what it holds and the
fields of every part an entity can have. --reference writes all of it with an example of each
into the folder as scripting.md and scripting.html, and --definitions writes laurus.d.rhai there,
which an editor with a rhai language server reads to complete and explain them. A project begun by
new has them in its definitions folder, written again when it is played or edited by a laurus whose
verbs are other, and never packed.

LAURUS_LOG says what is logged: warn, laurus_runtime=debug, or several with commas.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    Hosts { port: u16 },
    JoinsAt(SocketAddr),
    JoinsByCode(MeetingCode),
}

impl Wants {
    pub fn role(self, rendezvous: Option<SocketAddr>) -> Result<Role> {
        match (self, rendezvous) {
            (Self::Hosts { port }, None) => Ok(Role::Hosts { port }),
            (Self::Hosts { port }, Some(rendezvous)) => Ok(Role::HostsByCode { port, rendezvous }),
            (Self::JoinsAt(at), _) => Ok(Role::Joins { at, expects: None }),

            (Self::JoinsByCode(code), Some(rendezvous)) => {
                Ok(Role::JoinsByCode { code, rendezvous })
            }

            (Self::JoinsByCode(code), None) => Err(Error::NoRendezvous { code }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Printed,
    Written(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Film {
    pub scene: PathBuf,
    pub shooting: Shooting,
    pub language: Option<Language>,
    pub voices: Option<Language>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Help,
    Version,
    Aspects,

    Scripting {
        reference: Option<PathBuf>,
        definitions: Option<PathBuf>,
    },

    TakeIn {
        brand: Brand,
        from: PathBuf,
    },

    Bindings {
        scene: Option<PathBuf>,
    },

    New {
        folder: PathBuf,
        template: Template,
    },

    NewMod {
        folder: PathBuf,
        game: PathBuf,
    },

    Export {
        project: PathBuf,
        into: PathBuf,
        program: Option<PathBuf>,
        sizes: Option<PathBuf>,
        from_scratch: bool,
        anyway: bool,
        one_file: bool,
    },

    Entry {
        installs: bool,
    },

    Cook {
        project: PathBuf,
        json: Option<Told>,
    },

    Check {
        what: PathBuf,
        json: Option<Told>,
    },

    CheckOver {
        mods: Vec<PathBuf>,
        game: PathBuf,
        json: Option<Told>,
    },

    Mcp {
        project: PathBuf,
        over: Option<PathBuf>,
    },

    Test {
        words: Vec<String>,
        reached: Option<Told>,
        threads: Option<NonZeroUsize>,
        json: Option<Told>,
    },

    Words {
        at: PathBuf,
        language: Option<Language>,
        from: Option<PathBuf>,
        into: Option<PathBuf>,
        gathering: Option<PathBuf>,
        json: Option<Told>,
    },

    Pack {
        folder: PathBuf,
        name: Option<String>,
        into: Option<PathBuf>,
    },

    Sweep {
        unused_for: Duration,
        removes: bool,
    },

    Hills {
        into: PathBuf,
        samples: u32,
        number: u32,
    },

    Plant {
        plant: Plant,
        into: PathBuf,
        number: u32,
    },

    Plain {
        plain: Plain,
        into: PathBuf,
    },

    Block {
        block: Block,
        into: PathBuf,
    },

    Samples {
        named: Vec<&'static Sample>,
    },

    Views {
        scene: PathBuf,
    },

    Serve {
        scene: PathBuf,
        port: u16,
        conditions: Option<NetworkConditions>,
        tries: Option<PathBuf>,
    },

    Rendezvous {
        port: u16,
    },

    Window {
        frames: Option<u32>,
        is_unpaced: bool,
        network: Option<Wants>,
        conditions: Option<NetworkConditions>,
        rendezvous: Option<SocketAddr>,
        scene: Option<PathBuf>,
        view: Option<String>,
        shows: Option<OnShow>,
        upscaler: Option<UpscaledBy>,
        latency: Option<Latency>,
        language: Option<Language>,
        voices: Option<Language>,
        tape: Option<PathBuf>,
        tries: Option<PathBuf>,
    },

    Film(Film),

    Capture {
        scene: PathBuf,
        view: Option<String>,
        frames: Option<u32>,
        pace: Option<f32>,
        traced: Option<u32>,
        size: [u32; 2],
        hdr: bool,
        times: bool,
        scored: bool,
        after: Duration,
        shows: Option<OnShow>,
        memory: Option<u64>,
        upscaler: Option<UpscaledBy>,
        lighting: Option<Lighting>,
        language: Option<Language>,
        voices: Option<Language>,
        graph: Option<PathBuf>,
        costs: Option<Told>,
        lasts: Option<Duration>,
        into: PathBuf,
    },
}

#[derive(Default)]
struct Options {
    words: Vec<String>,
    view: Option<String>,
    frames: Option<u32>,
    is_unpaced: bool,
    pace: Option<f32>,
    traced: Option<u32>,
    size: Option<[u32; 2]>,
    hdr: bool,
    times: bool,
    scored: bool,
    after: Duration,
    lasts: Option<Duration>,
    rate: Option<Rate>,
    cutscene: Option<String>,
    shows: Option<OnShow>,
    memory: Option<u64>,
    upscaler: Option<UpscaledBy>,
    latency: Option<Latency>,
    lighting: Option<Lighting>,
    language: Option<Language>,
    voices: Option<Language>,
    graph: Option<PathBuf>,
    costs: Option<Told>,
    reference: Option<PathBuf>,
    definitions: Option<PathBuf>,
    out: Option<PathBuf>,
    from: Option<PathBuf>,
    gathering: Option<PathBuf>,
    tape: Option<PathBuf>,
    tries: Option<PathBuf>,
    name: Option<String>,
    program: Option<PathBuf>,
    sizes: Option<PathBuf>,
    from_scratch: bool,
    anyway: bool,
    one_file: bool,
    install_entry: bool,
    remove_entry: bool,
    over: Option<PathBuf>,
    mod_of: Option<PathBuf>,
    begun_from: Option<String>,
    samples: Option<u32>,
    number: Option<u32>,
    removes: bool,
    days: Option<u32>,
    port: Option<u16>,
    join: Option<Wants>,
    rendezvous: Option<SocketAddr>,
    hosts: bool,
    conditions: Option<NetworkConditions>,
    colour: Option<[u8; 3]>,
    top: Option<[u8; 3]>,
    glows: f32,
    is_round: bool,
    reached: Option<Told>,
    threads: Option<NonZeroUsize>,
    json: Option<Told>,
    version: bool,
}

impl Options {
    fn network(&self) -> Option<Wants> {
        self.join.or_else(|| {
            self.hosts.then(|| Wants::Hosts {
                port: self.port.unwrap_or(PORT),
            })
        })
    }

    fn conditions_played_over(&self) -> Result<Option<NetworkConditions>> {
        if self.conditions.is_some() && self.network().is_none() {
            return Err(Error::NetworkOfNobody);
        }

        Ok(self.conditions)
    }

    fn film(self, named: &str) -> Result<Film> {
        let subject = match (self.cutscene, self.tape) {
            (Some(_), Some(_)) => return Err(Error::FilmOfTwoThings),
            (None, Some(tape)) => Subject::Tape(tape),
            (cutscene, None) => Subject::Cutscene(cutscene),
        };
        let [width, height] = self.size.unwrap_or(SIZE_OF_A_CAPTURE);
        let (frames, grain) = self.frames.map_or(
            (MOST_FRAMES_UNTIL_CLEAN, Some(GRAIN_TOO_FINE_TO_SEE)),
            |frames| (frames, None),
        );

        Ok(Film {
            scene: scene(named),
            shooting: Shooting {
                subject,
                rate: self.rate.unwrap_or(Rate::Thirty),
                size: Size { width, height },
                frames,
                grain,
                hdr: self.hdr,
                after: self.after,
                lasts: self.lasts,
                lighting: self.lighting,
                into: self.out.unwrap_or_else(|| {
                    Path::new(Path::new(named).file_stem().unwrap_or_default())
                        .with_extension("webm")
                }),
            },
            language: self.language,
            voices: self.voices,
        })
    }
}

fn joined(word: &str) -> Result<Wants> {
    word.parse()
        .map(Wants::JoinsAt)
        .ok()
        .or_else(|| MeetingCode::read(word).map(Wants::JoinsByCode))
        .ok_or_else(|| Error::NotAnAddressOrACode {
            word: word.to_owned(),
        })
}

fn size(value: &str) -> Option<[u32; 2]> {
    let (width, height) = value.split_once('x')?;
    let across = |part: &str| {
        part.parse::<u32>()
            .ok()
            .filter(|part| (1..=MOST_ACROSS).contains(part))
    };

    Some([across(width)?, across(height)?])
}

fn plant(word: &str) -> Result<Plant> {
    Plant::ALL
        .into_iter()
        .find(|plant| plant.name() == word)
        .ok_or_else(|| Error::NoSuchPlant {
            word: word.to_owned(),
            known: Plant::ALL.map(Plant::name).to_vec(),
        })
}

fn beginning(word: &str) -> Result<Template> {
    Template::named(word).ok_or_else(|| Error::NoSuchBeginning {
        word: word.to_owned(),
        known: Template::ALL.map(Template::name).to_vec(),
    })
}

fn plain(word: &str) -> Result<Plain> {
    Plain::named(word).ok_or_else(|| Error::NoSuchPlain {
        word: word.to_owned(),
        known: Plain::ALL.map(Plain::name).to_vec(),
    })
}

fn samples_named(words: &[&str]) -> Result<Vec<&'static Sample>> {
    if words.is_empty() {
        return Ok(SAMPLES.iter().collect());
    }

    words
        .iter()
        .map(|word| {
            SAMPLES
                .iter()
                .find(|sample| sample.name == *word)
                .ok_or_else(|| Error::NoSuchSample {
                    word: (*word).to_owned(),
                })
        })
        .collect()
}

fn metres(value: &str) -> Option<[f32; 3]> {
    let mut parts = value.split('x').map(|part| {
        part.parse::<f32>()
            .ok()
            .filter(|part| (THINNEST_BLOCK..=WIDEST_BLOCK).contains(part))
    });

    let size = [parts.next()??, parts.next()??, parts.next()??];

    parts.next().is_none().then_some(size)
}

fn colour(value: &str) -> Option<[u8; 3]> {
    let is_one =
        value.len() == DIGITS_OF_A_COLOUR && value.bytes().all(|digit| digit.is_ascii_hexdigit());
    let whole = is_one.then(|| u32::from_str_radix(value, 16).ok())??;
    let [_, red, green, blue] = whole.to_be_bytes();

    Some([red, green, blue])
}

fn times(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|times| (0.0..=MOST_TIMES_AS_BRIGHT).contains(times))
}

fn pace(value: &str) -> Option<f32> {
    value.parse::<f32>().ok().filter(|pace| pace.is_finite())
}

fn seconds(value: &str) -> Option<Duration> {
    Duration::try_from_secs_f32(value.parse().ok()?)
        .ok()
        .filter(|seconds| *seconds <= LONGEST_PLAYED)
}

fn rate(value: &str) -> Option<Rate> {
    Rate::ALL
        .into_iter()
        .find(|rate| rate.a_second().to_string() == value)
}

fn days(value: &str) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|days| (1..=MOST_DAYS).contains(days))
}

fn percent(value: &str) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|part| (1..=100).contains(part))
}

fn megabytes(value: &str) -> Option<u64> {
    value
        .parse::<u64>()
        .ok()
        .filter(|megabytes| (1..=MOST_MEGABYTES).contains(megabytes))
}

fn samples(value: &str) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|samples| (FEWEST_SAMPLES..=MOST_SAMPLES).contains(samples))
}

fn one_there_is(language: Language) -> Result<Language> {
    if MadeUp::named(language).is_some() {
        return Err(Error::MadeUpLanguage { language });
    }

    Ok(language)
}

fn scene(word: &str) -> PathBuf {
    let path = Path::new(word);

    if path.extension().is_some() || path.exists() {
        path.to_owned()
    } else {
        Path::new(SCENES).join(word).with_extension("toml")
    }
}

impl Options {
    fn parsed(words: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut options = Self::default();
        let mut words = words.into_iter().peekable();

        while let Some(word) = words.next() {
            let told = match word.as_str() {
                "--reached" => Some(&mut options.reached),
                "--costs" => Some(&mut options.costs),
                "--json" => Some(&mut options.json),
                _ => None,
            };

            if let Some(told) = told {
                *told = Some(
                    words
                        .next_if(|next| next.ends_with(KIND_OF_TOLD))
                        .map_or(Told::Printed, |file| Told::Written(file.into())),
                );

                continue;
            }

            let mut value = || {
                words.next().ok_or_else(|| Error::WithoutItsValue {
                    option: word.clone(),
                })
            };

            match word.as_str() {
                "--view" => options.view = Some(value()?),
                "--hdr" => options.hdr = true,
                "--version" => options.version = true,
                "--unpaced" => options.is_unpaced = true,
                "--times" => options.times = true,
                "--scored" => options.scored = true,
                "--remove" => options.removes = true,
                "--hosts" => options.hosts = true,
                "--round" => options.is_round = true,

                "--colour" => {
                    let asked = value()?;

                    options.colour = Some(colour(&asked).ok_or(Error::NotAColour { word: asked })?);
                }

                "--top" => {
                    let asked = value()?;

                    options.top = Some(colour(&asked).ok_or(Error::NotAColour { word: asked })?);
                }

                "--glows" => {
                    let asked = value()?;

                    options.glows = times(&asked).ok_or(Error::NotTimes { word: asked })?;
                }

                "--port" => {
                    let asked = value()?;

                    options.port =
                        Some(asked.parse().map_err(|_| Error::NotAPort { word: asked })?);
                }

                "--join" => {
                    let asked = value()?;

                    options.join = Some(joined(&asked)?);
                }

                "--network" => options.conditions = Some(NetworkConditions::said(&value()?)?),

                "--rendezvous" => {
                    let asked = value()?;

                    options.rendezvous = Some(
                        asked
                            .parse()
                            .map_err(|_| Error::NotAnAddress { word: asked })?,
                    );
                }

                "--out" => options.out = Some(value()?.into()),
                "--in" => options.from = Some(value()?.into()),
                "--gather" => options.gathering = Some(value()?.into()),
                "--tape" => options.tape = Some(value()?.into()),
                "--mod" => options.tries = Some(value()?.into()),
                "--name" => options.name = Some(value()?),
                "--program" => options.program = Some(value()?.into()),
                "--sizes" => options.sizes = Some(value()?.into()),
                "--from-scratch" => options.from_scratch = true,
                "--anyway" => options.anyway = true,
                "--one-file" => options.one_file = true,
                "--install-entry" => options.install_entry = true,
                "--remove-entry" => options.remove_entry = true,
                "--over" => options.over = Some(value()?.into()),
                "--mod-of" => options.mod_of = Some(value()?.into()),
                "--from" => options.begun_from = Some(value()?),
                "--graph" => options.graph = Some(value()?.into()),
                "--reference" => options.reference = Some(value()?.into()),
                "--definitions" => options.definitions = Some(value()?.into()),

                "--threads" => {
                    let asked = value()?;

                    options.threads = Some(
                        asked
                            .parse()
                            .map_err(|_| Error::NotACount { word: asked })?,
                    );
                }

                "--frames" => {
                    let frames = value()?;

                    options.frames = Some(
                        frames
                            .parse::<NonZeroU32>()
                            .map_err(|_| Error::NotACount { word: frames })?
                            .get(),
                    );
                }

                "--samples" => {
                    let asked = value()?;

                    options.samples =
                        Some(samples(&asked).ok_or(Error::NotSamples { word: asked })?);
                }

                "--number" => {
                    let asked = value()?;

                    options.number = Some(
                        asked
                            .parse()
                            .map_err(|_| Error::NotANumber { word: asked })?,
                    );
                }

                "--days" => {
                    let asked = value()?;

                    options.days = Some(days(&asked).ok_or(Error::NotDays { word: asked })?);
                }

                "--walking" => {
                    let asked = value()?;

                    options.pace = Some(pace(&asked).ok_or(Error::NotAPace { word: asked })?);
                }

                "--after" => {
                    let asked = value()?;

                    options.after = seconds(&asked).ok_or(Error::NotSeconds { word: asked })?;
                }

                "--for" => {
                    let asked = value()?;

                    options.lasts = Some(seconds(&asked).ok_or(Error::NotSeconds { word: asked })?);
                }

                "--fps" => {
                    let asked = value()?;

                    options.rate = Some(rate(&asked).ok_or(Error::NotARate { word: asked })?);
                }

                "--cutscene" => options.cutscene = Some(value()?),

                "--shows" => {
                    let asked = value()?;

                    options.shows =
                        Some(OnShow::named(&asked).ok_or(Error::NoSuchAspect { word: asked })?);
                }

                "--upscaler" => {
                    let asked = value()?;

                    options.upscaler = Some(
                        UpscaledBy::named(&asked).ok_or(Error::NoSuchUpscaler { word: asked })?,
                    );
                }

                "--latency" => {
                    let asked = value()?;

                    options.latency =
                        Some(Latency::named(&asked).ok_or(Error::NoSuchLatency { word: asked })?);
                }

                "--lighting" => {
                    let asked = value()?;

                    options.lighting =
                        Some(Lighting::named(&asked).ok_or(Error::NoSuchLighting { word: asked })?);
                }

                "--language" => {
                    let asked = value()?;

                    options.language = Some(
                        understood_while_made(&asked)
                            .ok_or(Error::NoSuchLanguage { word: asked })?,
                    );
                }

                "--voices" => {
                    let asked = value()?;

                    options.voices =
                        Some(understood(&asked).ok_or(Error::NoSuchLanguage { word: asked })?);
                }

                "--traced" => {
                    let asked = value()?;

                    options.traced =
                        Some(percent(&asked).ok_or(Error::NotAPercent { word: asked })?);
                }

                "--memory" => {
                    let asked = value()?;

                    options.memory =
                        Some(megabytes(&asked).ok_or(Error::NotMegabytes { word: asked })?);
                }

                "--size" => {
                    let asked = value()?;

                    options.size = Some(size(&asked).ok_or(Error::NotASize { word: asked })?);
                }

                option if option.starts_with('-') => {
                    return Err(Error::UnknownOption { option: word });
                }

                _ => options.words.push(word),
            }
        }

        Ok(options)
    }
}

impl Asked {
    pub fn by(words: impl IntoIterator<Item = String>) -> Result<Self> {
        let options = Options::parsed(words)?;
        let words = options.words.iter().map(String::as_str).collect::<Vec<_>>();

        if options.version {
            return Ok(Self::Version);
        }

        if options.install_entry || options.remove_entry {
            if !words.is_empty() || options.install_entry && options.remove_entry {
                return Err(Error::EntryBesideMore);
            }

            return Ok(Self::Entry {
                installs: options.install_entry,
            });
        }

        match words.as_slice() {
            ["help"] => Ok(Self::Help),
            ["version"] => Ok(Self::Version),
            ["aspects"] => Ok(Self::Aspects),
            ["bindings"] => Ok(Self::Bindings { scene: None }),
            ["bindings", word] => Ok(Self::Bindings {
                scene: Some(scene(word)),
            }),
            ["scripting"] => Ok(Self::Scripting {
                reference: options.reference,
                definitions: options.definitions,
            }),
            ["serve"] => Err(Error::NoScene),

            ["serve", named] => Ok(Self::Serve {
                scene: scene(named),
                port: options.port.unwrap_or(PORT),
                conditions: options.conditions,
                tries: options.tries,
            }),

            ["rendezvous"] => Ok(Self::Rendezvous {
                port: options.port.unwrap_or(PORT),
            }),
            ["capture" | "film" | "views"] => Err(Error::NoScene),
            ["new"] => Err(Error::NoFolder),
            ["pack"] => Err(Error::NothingToPack),
            ["pack", folder] => Ok(Self::Pack {
                folder: PathBuf::from(folder),
                name: options.name,
                into: options.out,
            }),
            ["dlss"] => Err(Error::NothingToTakeIn { brand: Brand::Dlss }),
            ["fsr"] => Err(Error::NothingToTakeIn { brand: Brand::Fsr }),
            ["xess"] => Err(Error::NothingToTakeIn { brand: Brand::Xess }),
            ["hills"] => Err(Error::NoPicture),
            ["plant"] | ["plant", _] => Err(Error::NoPlant),

            ["plant", what, into] => Ok(Self::Plant {
                plant: plant(what)?,
                into: PathBuf::from(into),
                number: options.number.unwrap_or(0),
            }),

            ["plain"] | ["plain", _] => Err(Error::NoPlain),

            ["plain", what, into] => Ok(Self::Plain {
                plain: plain(what)?,
                into: PathBuf::from(into),
            }),

            ["block"] | ["block", _] => Err(Error::NoBlock),

            ["block", size, into] => Ok(Self::Block {
                block: Block {
                    size: metres(size).ok_or_else(|| Error::NotMetres {
                        word: (*size).to_owned(),
                    })?,
                    is_round: options.is_round,
                    colour: options.colour.unwrap_or(COLOUR_OF_A_BLOCK),
                    top: options.top,
                    glows: options.glows,
                },
                into: PathBuf::from(into),
            }),

            ["hills", into] => Ok(Self::Hills {
                into: PathBuf::from(into),
                samples: options.samples.unwrap_or(SAMPLES_OF_HILLS),
                number: options.number.unwrap_or(0),
            }),

            [] => Ok(Self::Window {
                frames: options.frames,
                is_unpaced: options.is_unpaced,
                network: options.network(),
                conditions: options.conditions_played_over()?,
                rendezvous: options.rendezvous,
                scene: None,
                view: options.view,
                shows: options.shows,
                upscaler: options.upscaler,
                latency: options.latency,
                language: options.language,
                voices: options.voices,
                tape: options.tape,
                tries: options.tries,
            }),

            ["dlss", from] => Ok(Self::TakeIn {
                brand: Brand::Dlss,
                from: PathBuf::from(from),
            }),

            ["fsr", from] => Ok(Self::TakeIn {
                brand: Brand::Fsr,
                from: PathBuf::from(from),
            }),

            ["xess", from] => Ok(Self::TakeIn {
                brand: Brand::Xess,
                from: PathBuf::from(from),
            }),

            ["new", _] if options.mod_of.is_some() && options.begun_from.is_some() => {
                Err(Error::ModBegunFrom)
            }

            ["new", folder] if options.mod_of.is_some() => Ok(Self::NewMod {
                folder: PathBuf::from(folder),
                game: options.mod_of.unwrap_or_default(),
            }),

            ["new", folder] => Ok(Self::New {
                folder: PathBuf::from(folder),
                template: options
                    .begun_from
                    .as_deref()
                    .map_or_else(|| Ok(Template::default()), beginning)?,
            }),

            ["export", project @ ..] if project.len() <= 1 => {
                let project = PathBuf::from(project.first().unwrap_or(&"."));

                Ok(Self::Export {
                    into: options.out.unwrap_or_else(|| project.join(EXPORT)),
                    program: options.program,
                    sizes: options.sizes,
                    from_scratch: options.from_scratch,
                    anyway: options.anyway,
                    one_file: options.one_file,
                    project,
                })
            }

            ["cook", project @ ..] if project.len() <= 1 => Ok(Self::Cook {
                project: PathBuf::from(project.first().unwrap_or(&".")),
                json: options.json,
            }),

            ["check"] if options.over.is_some() => Err(Error::NothingToCheckOver),

            ["check", mods @ ..] if options.over.is_some() => Ok(Self::CheckOver {
                mods: mods.iter().map(PathBuf::from).collect(),
                game: options.over.unwrap_or_default(),
                json: options.json,
            }),

            ["check", what @ ..] if what.len() <= 1 => Ok(Self::Check {
                what: PathBuf::from(what.first().unwrap_or(&".")),
                json: options.json,
            }),

            ["mcp", project @ ..] if project.len() <= 1 => Ok(Self::Mcp {
                project: PathBuf::from(project.first().unwrap_or(&".")),
                over: options.over,
            }),

            ["test", ..]
                if options.json == Some(Told::Printed)
                    && options.reached == Some(Told::Printed) =>
            {
                Err(Error::ReachedBesideJson)
            }

            ["test", words @ ..] if words.len() <= 2 => Ok(Self::Test {
                words: words.iter().copied().map(str::to_owned).collect(),
                reached: options.reached,
                threads: options.threads,
                json: options.json,
            }),

            ["words", ..]
                if options.gathering.is_some()
                    && (options.json.is_some()
                        || options.from.is_some()
                        || options.out.is_some()
                        || options.language.is_some()) =>
            {
                Err(Error::GatheredBesideMore)
            }

            ["words", ..]
                if options.json.is_some() && (options.from.is_some() || options.out.is_some()) =>
            {
                Err(Error::TranslatedAsJson)
            }

            ["words", at @ ..] if at.len() <= 1 => Ok(Self::Words {
                at: at
                    .first()
                    .map_or_else(|| PathBuf::from("."), |at| scene(at)),
                language: options.language.map(one_there_is).transpose()?,
                from: options.from,
                into: options.out,
                gathering: options.gathering,
                json: options.json,
            }),

            ["sweep"] => Ok(Self::Sweep {
                unused_for: A_DAY * options.days.unwrap_or(DAYS_UNUSED),
                removes: options.removes,
            }),

            ["samples", named @ ..] => Ok(Self::Samples {
                named: samples_named(named)?,
            }),

            ["views", named] => Ok(Self::Views {
                scene: scene(named),
            }),

            ["film", named] => {
                let named = (*named).to_owned();

                options.film(&named).map(Self::Film)
            }

            ["capture", named] if options.costs.is_some() && options.scored => {
                Err(Error::CostsOfAScoredWalk {
                    scene: scene(named),
                })
            }

            ["capture", named] if options.costs.is_none() && options.lasts.is_some() => {
                Err(Error::PlayedForNoCosts {
                    scene: scene(named),
                })
            }

            ["capture", named] => Ok(Self::Capture {
                scene: scene(named),
                view: options.view,
                frames: options.frames,
                pace: options.pace,
                traced: options.traced,
                size: options.size.unwrap_or(SIZE_OF_A_CAPTURE),
                hdr: options.hdr,
                times: options.times,
                scored: options.scored,
                after: options.after,
                shows: options.shows,
                memory: options.memory,
                upscaler: options.upscaler,
                lighting: options.lighting,
                language: options.language,
                voices: options.voices,
                graph: options.graph,
                costs: options.costs,
                lasts: options.lasts,
                into: options.out.unwrap_or_else(|| {
                    Path::new(Path::new(named).file_stem().unwrap_or_default())
                        .with_extension("png")
                }),
            }),

            [named] => Ok(Self::Window {
                frames: options.frames,
                is_unpaced: options.is_unpaced,
                network: options.network(),
                conditions: options.conditions_played_over()?,
                rendezvous: options.rendezvous,
                scene: Some(scene(named)),
                view: options.view,
                shows: options.shows,
                upscaler: options.upscaler,
                latency: options.latency,
                language: options.language,
                voices: options.voices,
                tape: options.tape,
                tries: options.tries,
            }),

            [_, extra, ..] => Err(Error::OneWordTooMany {
                word: (*extra).to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::{Path, PathBuf},
        time::Duration,
    };

    use laurus_runtime::{
        Aspect, Block, GRAIN_TOO_FINE_TO_SEE, Latency, Lighting, MeetingCode, NetworkConditions,
        NetworkUnsaid, OnShow, PORT, Plain, Plant, Rate, Role, SAMPLES, Shooting, Size, Subject,
        Template, UpscaledBy,
    };

    use super::{Asked, Film, Told, Wants};
    use crate::{
        error::{Error, Result},
        guide::{Does, PAGES, blocks},
    };

    fn asked(line: &str) -> Result<Asked> {
        Asked::by(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_name_is_a_scene_in_the_folder_of_them_and_a_file_is_itself() {
        let window = |path: &str| Asked::Window {
            frames: None,
            is_unpaced: false,
            network: None,
            conditions: None,
            rendezvous: None,
            scene: Some(PathBuf::from(path)),
            view: None,
            shows: None,
            upscaler: None,
            latency: None,
            language: None,
            voices: None,
            tape: None,
            tries: None,
        };

        assert_eq!(asked("bistro").unwrap(), window("scenes/bistro.toml"));
        assert_eq!(
            asked("elsewhere/my.toml").unwrap(),
            window("elsewhere/my.toml")
        );
    }

    #[test]
    fn pictures_are_taken_of_every_sample_or_of_those_named() {
        let named = |line: &str| match asked(line).expect("samples") {
            Asked::Samples { named } => named.iter().map(|sample| sample.name).collect(),
            _ => Vec::new(),
        };

        assert_eq!(named("samples").len(), SAMPLES.len());
        assert_eq!(named("samples yard cove"), ["yard", "cove"]);
        assert!(matches!(
            asked("samples yard moon"),
            Err(Error::NoSuchSample { word }) if word == "moon"
        ));
    }

    #[test]
    fn a_game_is_served_hosted_or_joined_on_the_port_said_or_the_engines_own() {
        let Ok(Asked::Window { network, .. }) = asked("bistro --join 192.0.2.4:9000") else {
            panic!("a window was asked for");
        };
        let Ok(Asked::Window { network: hosts, .. }) = asked("bistro --hosts --port 8000") else {
            panic!("a window was asked for");
        };

        assert_eq!(
            network,
            Some(Wants::JoinsAt(
                "192.0.2.4:9000".parse().expect("an address")
            ))
        );
        assert_eq!(hosts, Some(Wants::Hosts { port: 8000 }));
        assert_eq!(
            asked("serve bistro").expect("a server"),
            Asked::Serve {
                scene: PathBuf::from("scenes/bistro.toml"),
                port: PORT,
                conditions: None,
                tries: None,
            }
        );
        assert_eq!(
            asked("rendezvous --port 9").expect("a rendezvous"),
            Asked::Rendezvous { port: 9 }
        );
        assert!(matches!(asked("serve"), Err(Error::NoScene)));
        assert!(matches!(
            asked("rendezvous --port 70000"),
            Err(Error::NotAPort { .. })
        ));
        assert!(matches!(
            asked("bistro --join somewhere"),
            Err(Error::NotAnAddressOrACode { .. })
        ));
    }

    #[test]
    fn a_join_is_by_an_address_or_by_a_code_in_any_case_and_by_nothing_else() {
        let wants = |line: &str| match asked(line) {
            Ok(Asked::Window { network, .. }) => network,
            other => panic!("a window was asked for: {other:?}"),
        };
        let code = MeetingCode::read("K7QM2X").expect("a code");

        assert_eq!(
            wants("bistro --join K7QM2X"),
            Some(Wants::JoinsByCode(code))
        );
        assert_eq!(
            wants("bistro --join k7qm2x"),
            Some(Wants::JoinsByCode(code))
        );
        assert_eq!(
            wants("bistro --join [2001:db8::1]:9000"),
            Some(Wants::JoinsAt(
                "[2001:db8::1]:9000".parse().expect("an address")
            ))
        );

        for neither in [
            "K7QM2",
            "K7QM2XX",
            "K7QM2O",
            "somewhere",
            "192.0.2.4",
            "192.0.2.4:70000",
        ] {
            assert!(matches!(
                asked(&format!("bistro --join {neither}")),
                Err(Error::NotAnAddressOrACode { word }) if word == neither
            ));
        }
    }

    #[test]
    fn a_bad_network_is_for_who_hosts_joins_or_serves_and_for_nobody_alone() {
        for line in [
            "bistro --hosts --network poor",
            "--network poor --join 192.0.2.4:9000",
            "bistro --join K7QM2X --network poor",
        ] {
            assert!(matches!(
                asked(line),
                Ok(Asked::Window {
                    conditions: Some(NetworkConditions::POOR),
                    ..
                })
            ));
        }

        assert!(matches!(
            asked("serve bistro --network far"),
            Ok(Asked::Serve {
                conditions: Some(NetworkConditions::FAR),
                ..
            })
        ));
        assert!(matches!(
            asked("bistro --network poor"),
            Err(Error::NetworkOfNobody)
        ));
        assert!(matches!(
            asked("bistro --hosts --network splendid"),
            Err(Error::Network(NetworkUnsaid::NoSuchNetwork { word })) if word == "splendid"
        ));
    }

    #[test]
    fn a_rendezvous_is_asked_for_one_run_by_its_address_alone() {
        let Ok(Asked::Window { rendezvous, .. }) =
            asked("bistro --hosts --rendezvous 192.0.2.9:7000")
        else {
            panic!("a window was asked for");
        };

        assert_eq!(
            rendezvous,
            Some("192.0.2.9:7000".parse().expect("an address"))
        );
        assert!(matches!(
            asked("bistro --rendezvous nowhere"),
            Err(Error::NotAnAddress { word }) if word == "nowhere"
        ));
        assert!(matches!(
            asked("bistro --rendezvous"),
            Err(Error::WithoutItsValue { option }) if option == "--rendezvous"
        ));
    }

    #[test]
    fn what_is_wanted_becomes_a_role_by_the_rendezvous_that_is_set_and_a_code_without_one_is_refused()
     {
        let rendezvous = "192.0.2.9:7000".parse().expect("an address");
        let at = "192.0.2.4:9000".parse().expect("an address");
        let code = MeetingCode::read("K7QM2X").expect("a code");

        assert_eq!(
            Wants::Hosts { port: 8000 }.role(None).expect("a role"),
            Role::Hosts { port: 8000 }
        );
        assert_eq!(
            Wants::Hosts { port: 8000 }
                .role(Some(rendezvous))
                .expect("a role"),
            Role::HostsByCode {
                port: 8000,
                rendezvous
            }
        );
        assert_eq!(
            Wants::JoinsAt(at).role(None).expect("a role"),
            Role::Joins { at, expects: None }
        );
        assert_eq!(
            Wants::JoinsByCode(code)
                .role(Some(rendezvous))
                .expect("a role"),
            Role::JoinsByCode { code, rendezvous }
        );
        assert!(matches!(
            Wants::JoinsByCode(code).role(None),
            Err(Error::NoRendezvous { code: refused }) if refused == code
        ));
    }

    #[test]
    fn a_window_waits_for_its_display_unless_it_is_to_be_measured() {
        let Ok(Asked::Window {
            frames, is_unpaced, ..
        }) = asked("bistro --unpaced --frames 600")
        else {
            panic!("a window was asked for");
        };

        assert_eq!(frames, Some(600));
        assert!(is_unpaced);
    }

    #[test]
    fn a_window_keeps_latency_low_unless_asked_not_to_and_nothing_else_is_a_latency() {
        let latency = |line| match asked(line) {
            Ok(Asked::Window { latency, .. }) => latency,
            _ => panic!("a window was asked for"),
        };

        assert_eq!(latency("bistro"), None);
        assert_eq!(latency("bistro --latency usual"), Some(Latency::Usual));
        assert_eq!(latency("--latency low"), Some(Latency::Low));
        assert!(matches!(
            asked("bistro --latency high"),
            Err(Error::NoSuchLatency { word }) if word == "high"
        ));
    }

    #[test]
    fn a_language_is_said_by_its_code_and_one_that_is_not_known_is_refused() {
        assert!(matches!(
            asked("bistro --language iw"),
            Ok(Asked::Window {
                language: Some("he"),
                voices: None,
                tape: None,
                tries: None,
                ..
            })
        ));
        assert!(matches!(
            asked("bistro --language en-xa --voices ar-XB"),
            Ok(Asked::Window {
                language: Some("en-XA"),
                voices: Some("ar"),
                ..
            })
        ));
        assert!(matches!(
            asked("bistro --voices DE"),
            Ok(Asked::Window {
                language: None,
                voices: Some("de"),
                ..
            })
        ));
        assert!(matches!(
            asked("capture bistro --language klingon"),
            Err(Error::NoSuchLanguage { word }) if word == "klingon"
        ));
        assert!(matches!(
            asked("capture bistro --voices klingon"),
            Err(Error::NoSuchLanguage { word }) if word == "klingon"
        ));
    }

    #[test]
    fn a_projects_tests_are_asked_for_by_the_project_and_by_a_name_and_a_window_is_taped() {
        let test = |words: &[&str]| Asked::Test {
            words: words.iter().map(|word| (*word).to_owned()).collect(),
            reached: None,
            threads: None,
            json: None,
        };
        let reaching = |line: &str| match asked(line).expect("tests") {
            Asked::Test { reached, .. } => reached,
            _ => None,
        };

        assert_eq!(asked("test").expect("tests"), test(&[]));
        assert!(matches!(
            asked("test --threads 2"),
            Ok(Asked::Test { threads: Some(two), .. }) if two.get() == 2
        ));
        assert!(matches!(
            asked("test --threads 0"),
            Err(Error::NotACount { .. })
        ));
        assert_eq!(reaching("test --reached"), Some(Told::Printed));
        assert_eq!(
            reaching("test --reached lines.json"),
            Some(Told::Written(PathBuf::from("lines.json")))
        );
        assert_eq!(
            asked("test walk opens").expect("tests"),
            test(&["walk", "opens"])
        );
        assert!(matches!(
            asked("test walk opens closes"),
            Err(Error::OneWordTooMany { .. })
        ));
        assert!(matches!(
            asked("yard --tape run.tape").expect("a window"),
            Asked::Window { tape: Some(tape), .. } if tape == Path::new("run.tape")
        ));
    }

    #[test]
    fn a_mod_is_tried_over_a_game_in_a_window_and_over_one_that_is_served() {
        let pack = Path::new("camp.laurus");

        assert!(matches!(
            asked("--mod camp.laurus"),
            Ok(Asked::Window { tries: Some(tried), scene: None, .. }) if tried == pack
        ));
        assert!(matches!(
            asked("serve game/game.laurus --mod camp.laurus"),
            Ok(Asked::Serve { tries: Some(tried), .. }) if tried == pack
        ));
        assert!(matches!(
            asked("--mod"),
            Err(Error::WithoutItsValue { option }) if option == "--mod"
        ));
    }

    #[test]
    fn words_are_looked_through_taken_out_or_brought_in_for_a_language_there_is() {
        assert_eq!(
            asked("words").expect("words"),
            Asked::Words {
                at: PathBuf::from("."),
                language: None,
                from: None,
                into: None,
                gathering: None,
                json: None,
            }
        );
        assert_eq!(
            asked("words game.toml --gather scenes").expect("words"),
            Asked::Words {
                at: PathBuf::from("game.toml"),
                language: None,
                from: None,
                into: None,
                gathering: Some(PathBuf::from("scenes")),
                json: None,
            }
        );

        for line in [
            "words --gather a.toml --in told",
            "words --gather a.toml --out told",
            "words --gather a.toml --language pl",
            "words --gather a.toml --json",
        ] {
            assert!(
                matches!(asked(line), Err(Error::GatheredBesideMore)),
                "{line}"
            );
        }

        assert_eq!(
            asked("words my.toml --in a/pl.po --out b --language PL").expect("words"),
            Asked::Words {
                at: PathBuf::from("my.toml"),
                language: Some("pl"),
                from: Some(PathBuf::from("a/pl.po")),
                into: Some(PathBuf::from("b")),
                gathering: None,
                json: None,
            }
        );
        assert!(matches!(
            asked("words --out b --language en-XA"),
            Err(Error::MadeUpLanguage { language: "en-XA" })
        ));
        assert!(matches!(
            asked("words one two"),
            Err(Error::OneWordTooMany { .. })
        ));
    }

    #[test]
    fn a_capture_is_lit_as_its_project_says_unless_asked_and_nothing_else_is_a_lighting() {
        let lighting = |line| match asked(line) {
            Ok(Asked::Capture { lighting, .. }) => lighting,
            _ => panic!("a capture was asked for"),
        };

        assert_eq!(lighting("capture valley"), None);
        assert_eq!(
            lighting("capture valley --lighting traced"),
            Some(Lighting::Traced)
        );
        assert!(matches!(
            asked("capture valley --lighting baked"),
            Err(Error::NoSuchLighting { word }) if word == "baked"
        ));
    }

    #[test]
    fn a_capture_takes_its_options_in_any_order() {
        assert_eq!(
            asked("capture --size 64x32 bistro --hdr --frames 8 --view Camera --out a.png --walking 1.5 --times --scored --traced 50 --after 2.5 --shows mirrored-colour --memory 4096 --upscaler laurus --lighting rasterized --language AR --voices de --graph a.txt")
                .unwrap(),
            Asked::Capture {
                scene: PathBuf::from("scenes/bistro.toml"),
                view: Some("Camera".to_owned()),
                frames: Some(8),
                pace: Some(1.5),
                traced: Some(50),
                size: [64, 32],
                hdr: true,
                times: true,
                scored: true,
                after: Duration::from_millis(2500),
                shows: Some(OnShow::Aspect(Aspect::MirroredColour)),
                memory: Some(4096),
                upscaler: Some(UpscaledBy::Laurus),
                lighting: Some(Lighting::Rasterized),
                language: Some("ar"),
                voices: Some("de"),
                graph: Some(PathBuf::from("a.txt")),
                costs: None,
                lasts: None,
                into: PathBuf::from("a.png"),
            }
        );
    }

    #[test]
    fn costs_are_printed_unless_a_file_of_json_follows_and_are_of_a_game_played_for_some_seconds() {
        let costs = |line| match asked(line).expect("a capture") {
            Asked::Capture { costs, lasts, .. } => (costs, lasts),
            other => panic!("{other:?}"),
        };

        assert_eq!(costs("capture bistro --costs"), (Some(Told::Printed), None));
        assert_eq!(costs("capture --costs bistro"), (Some(Told::Printed), None));
        assert_eq!(
            costs("capture bistro --costs spent.json --for 5"),
            (
                Some(Told::Written(PathBuf::from("spent.json"))),
                Some(Duration::from_secs(5))
            )
        );
        assert!(matches!(
            asked("capture bistro --for 5"),
            Err(Error::PlayedForNoCosts { .. })
        ));
        assert!(matches!(
            asked("capture bistro --costs --scored"),
            Err(Error::CostsOfAScoredWalk { .. })
        ));
    }

    #[test]
    fn a_film_is_of_a_cutscene_or_of_a_tape_and_goes_by_the_scene_unless_told() {
        let film = |line| match asked(line) {
            Ok(Asked::Film(film)) => film,
            _ => panic!("a film was asked for"),
        };
        let unasked = film("film arrival").shooting;
        let taped = film("film arrival --tape a.tape --frames 8 --out pictures").shooting;

        assert_eq!(unasked.subject, Subject::Cutscene(None));
        assert_eq!((unasked.rate, unasked.lasts), (Rate::Thirty, None));
        assert_eq!(unasked.grain, Some(GRAIN_TOO_FINE_TO_SEE));
        assert_eq!(unasked.into, PathBuf::from("arrival.webm"));
        assert_eq!(taped.subject, Subject::Tape(PathBuf::from("a.tape")));
        assert_eq!((taped.frames, taped.grain), (8, None));
        assert_eq!(taped.into, PathBuf::from("pictures"));
        assert_eq!(
            film(
                "film arrival --cutscene Sweep --fps 24 --size 640x360 --hdr --after 1.5 --for 2 --lighting rasterized --language ar --voices de --out a.webm"
            ),
            Film {
                scene: PathBuf::from("scenes/arrival.toml"),
                shooting: Shooting {
                    subject: Subject::Cutscene(Some("Sweep".to_owned())),
                    rate: Rate::TwentyFour,
                    size: Size {
                        width: 640,
                        height: 360
                    },
                    hdr: true,
                    after: Duration::from_millis(1500),
                    lasts: Some(Duration::from_secs(2)),
                    lighting: Some(Lighting::Rasterized),
                    into: PathBuf::from("a.webm"),
                    ..unasked
                },
                language: Some("ar"),
                voices: Some("de"),
            }
        );
        assert!(matches!(
            asked("film arrival --cutscene Sweep --tape a.tape"),
            Err(Error::FilmOfTwoThings)
        ));
        assert!(matches!(
            asked("film arrival --fps 25"),
            Err(Error::NotARate { word }) if word == "25"
        ));
        assert!(matches!(asked("film"), Err(Error::NoScene)));
    }

    #[test]
    fn a_project_is_exported_inside_itself_unless_told_where() {
        let exported = |project: &str, into: &str| Asked::Export {
            project: project.into(),
            into: into.into(),
            program: None,
            sizes: None,
            from_scratch: false,
            anyway: false,
            one_file: false,
        };

        let here = asked("export").expect("the project here");
        let named = asked("export games/mine").expect("a project by its folder");
        let sent = asked("export games/mine --out /tmp/it").expect("a place of its own");

        assert_eq!(here, exported(".", "./export"));
        assert_eq!(named, exported("games/mine", "games/mine/export"));
        assert_eq!(sent, exported("games/mine", "/tmp/it"));
        assert!(matches!(
            asked("export --from-scratch"),
            Ok(Asked::Export {
                from_scratch: true,
                ..
            })
        ));
        assert!(matches!(
            asked("export --anyway"),
            Ok(Asked::Export { anyway: true, .. })
        ));
        assert!(matches!(
            asked("export --one-file"),
            Ok(Asked::Export { one_file: true, .. })
        ));
    }

    #[test]
    fn an_exported_game_is_put_into_the_menu_or_taken_out_by_that_flag_alone() {
        assert_eq!(
            asked("--install-entry").expect("installs"),
            Asked::Entry { installs: true }
        );
        assert_eq!(
            asked("--remove-entry").expect("removes"),
            Asked::Entry { installs: false }
        );

        for wrong in [
            "--install-entry --remove-entry",
            "--install-entry walk",
            "export --remove-entry",
        ] {
            assert!(
                matches!(asked(wrong), Err(Error::EntryBesideMore)),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_folder_is_packed_into_the_packs_of_the_person_unless_told_where() {
        assert_eq!(
            asked("pack trees").expect("a pack"),
            Asked::Pack {
                folder: "trees".into(),
                name: None,
                into: None,
            }
        );
        assert_eq!(
            asked("pack trees --name Forest --out forest.laurus").expect("a pack"),
            Asked::Pack {
                folder: "trees".into(),
                name: Some("Forest".to_owned()),
                into: Some("forest.laurus".into()),
            }
        );
        assert!(matches!(asked("pack"), Err(Error::NothingToPack)));
        assert!(matches!(
            asked("pack trees --name"),
            Err(Error::WithoutItsValue { .. })
        ));
    }

    #[test]
    fn a_project_is_cooked_where_one_stands_unless_it_is_named() {
        let cooked = |project: &str| Asked::Cook {
            project: project.into(),
            json: None,
        };

        assert_eq!(asked("cook").expect("the project here"), cooked("."));
        assert_eq!(
            asked("cook games/mine").expect("a project by its folder"),
            cooked("games/mine")
        );
        assert!(matches!(
            asked("cook games/mine games/yours"),
            Err(Error::OneWordTooMany { .. })
        ));
    }

    #[test]
    fn a_project_is_checked_where_one_stands_unless_it_or_a_scene_is_named() {
        let checked = |what: &str| Asked::Check {
            what: what.into(),
            json: None,
        };

        assert_eq!(asked("check").expect("the project here"), checked("."));
        assert_eq!(
            asked("check scenes/yard.toml").expect("a scene by its file"),
            checked("scenes/yard.toml")
        );
        assert_eq!(
            asked("check mods/camp --over games/walk").expect("a mod over its game"),
            Asked::CheckOver {
                mods: vec!["mods/camp".into()],
                game: "games/walk".into(),
                json: None,
            }
        );
        assert_eq!(
            asked("check mods/camp mods/dim.laurus --over games/walk").expect("several mods"),
            Asked::CheckOver {
                mods: vec!["mods/camp".into(), "mods/dim.laurus".into()],
                game: "games/walk".into(),
                json: None,
            }
        );
        assert!(matches!(
            asked("check --over games/walk"),
            Err(Error::NothingToCheckOver)
        ));
        assert_eq!(
            asked("new mods/camp --mod-of games/walk").expect("a new mod"),
            Asked::NewMod {
                folder: "mods/camp".into(),
                game: "games/walk".into(),
            }
        );
        assert!(matches!(
            asked("new --mod-of games/walk"),
            Err(Error::NoFolder)
        ));
        assert!(matches!(
            asked("new mods/camp --mod-of"),
            Err(Error::WithoutItsValue { option }) if option == "--mod-of"
        ));
        assert!(matches!(
            asked("check games/mine games/yours"),
            Err(Error::OneWordTooMany { .. })
        ));
    }

    #[test]
    fn what_is_found_is_said_as_json_printed_or_into_a_file_that_follows() {
        let said_as = |line: &str| match asked(line).expect("a command") {
            Asked::Check { json, .. }
            | Asked::CheckOver { json, .. }
            | Asked::Cook { json, .. }
            | Asked::Test { json, .. }
            | Asked::Words { json, .. } => json,
            _ => panic!("{line} says nothing as JSON"),
        };
        let written = Some(Told::Written(PathBuf::from("found.json")));

        for line in ["check", "check mod --over game", "cook", "test", "words"] {
            assert_eq!(said_as(line), None, "{line}");
            assert_eq!(said_as(&format!("{line} --json")), Some(Told::Printed));
            assert_eq!(said_as(&format!("{line} --json found.json")), written);
        }

        assert_eq!(said_as("check --json walk"), Some(Told::Printed));
        assert_eq!(
            said_as("test --json --reached lines.json"),
            Some(Told::Printed)
        );
        assert_eq!(said_as("test --json found.json --reached"), written);
    }

    #[test]
    fn json_is_refused_where_it_would_share_standard_output_or_beside_words_that_are_moved() {
        assert!(matches!(
            asked("test --json --reached"),
            Err(Error::ReachedBesideJson)
        ));

        for line in [
            "words --out told --json",
            "words --in told --json found.json",
        ] {
            assert!(
                matches!(asked(line), Err(Error::TranslatedAsJson)),
                "{line}"
            );
        }
    }

    #[test]
    fn the_version_is_asked_for_by_a_flag_or_a_word() {
        for line in ["--version", "version", "check --version"] {
            assert_eq!(asked(line).expect("a version"), Asked::Version, "{line}");
        }
    }

    #[test]
    fn a_program_works_on_the_project_it_names_or_the_one_it_is_started_in() {
        let mcp = |project: &str| Asked::Mcp {
            project: project.into(),
            over: None,
        };

        assert_eq!(asked("mcp").expect("the project here"), mcp("."));
        assert_eq!(
            asked("mcp games/mine").expect("a project by its folder"),
            mcp("games/mine")
        );
        assert_eq!(
            asked("mcp mods/camp --over games/walk").expect("a mod over its game"),
            Asked::Mcp {
                project: "mods/camp".into(),
                over: Some("games/walk".into()),
            }
        );
        assert!(matches!(
            asked("mcp games/mine games/yours"),
            Err(Error::OneWordTooMany { .. })
        ));
    }

    #[test]
    fn scripting_is_printed_unless_it_is_asked_to_be_written_into_a_folder() {
        let scripting = |reference: Option<&str>, definitions: Option<&str>| Asked::Scripting {
            reference: reference.map(PathBuf::from),
            definitions: definitions.map(PathBuf::from),
        };

        assert_eq!(asked("scripting").expect("a print"), scripting(None, None));
        assert_eq!(
            asked("scripting --definitions definitions --reference docs").expect("both written"),
            scripting(Some("docs"), Some("definitions"))
        );
        assert!(matches!(
            asked("scripting --reference"),
            Err(Error::WithoutItsValue { option }) if option == "--reference"
        ));
    }

    #[test]
    fn a_sweep_removes_only_where_that_is_said() {
        let swept = |days: u64, removes| Asked::Sweep {
            unused_for: Duration::from_secs(days * 24 * 60 * 60),
            removes,
        };

        assert_eq!(asked("sweep").expect("a look"), swept(30, false));
        assert_eq!(
            asked("sweep --days 3 --remove").expect("a sweep"),
            swept(3, true)
        );

        for none in ["0", "-1", "soon", "40000"] {
            assert!(matches!(
                asked(&format!("sweep --days {none}")),
                Err(Error::NotDays { word }) if word == none
            ));
        }
    }

    #[test]
    fn hills_are_as_many_samples_wide_as_is_said() {
        let hills = |samples, number| Asked::Hills {
            into: PathBuf::from("hills.png"),
            samples,
            number,
        };

        let plain = asked("hills hills.png").expect("hills");
        let others = asked("hills --number 7 hills.png --samples 257").expect("other hills");

        assert_eq!(plain, hills(1025, 0));
        assert_eq!(others, hills(257, 7));
        assert!(matches!(asked("hills"), Err(Error::NoPicture)));
        assert!(matches!(
            asked("hills a.png --samples 9000"),
            Err(Error::NotSamples { word }) if word == "9000"
        ));
        assert!(matches!(
            asked("hills a.png --number -1"),
            Err(Error::NotANumber { word }) if word == "-1"
        ));
    }

    #[test]
    fn a_plant_is_grown_by_its_name_and_its_number() {
        let grown = asked("plant conifer trees/pine.glb --number 3").expect("a plant");

        assert_eq!(
            grown,
            Asked::Plant {
                plant: Plant::Conifer,
                into: PathBuf::from("trees/pine.glb"),
                number: 3,
            }
        );
        assert!(matches!(asked("plant grass"), Err(Error::NoPlant)));
        assert!(matches!(
            asked("plant weed a.glb"),
            Err(Error::NoSuchPlant { word, .. }) if word == "weed"
        ));
    }

    #[test]
    fn a_block_is_asked_for_by_its_size_and_its_colours() {
        let made = asked("block 4x0.5x2 kit/step.glb --colour 204060 --top ff5a36 --glows 3")
            .expect("a block");
        let block = Block {
            size: [4.0, 0.5, 2.0],
            is_round: false,
            colour: [0x20, 0x40, 0x60],
            top: Some([0xff, 0x5a, 0x36]),
            glows: 3.0,
        };

        assert_eq!(
            made,
            Asked::Block {
                block,
                into: PathBuf::from("kit/step.glb"),
            }
        );
        assert_eq!(
            asked("plain runner runner.glb").expect("a runner"),
            Asked::Plain {
                plain: Plain::Runner,
                into: PathBuf::from("runner.glb"),
            }
        );
        assert!(matches!(asked("block 4x4x4"), Err(Error::NoBlock)));
        assert!(matches!(asked("plain figure"), Err(Error::NoPlain)));

        for wrong in ["4x4", "4x0x4", "4x4x4x4", "wide", "nanx1x1"] {
            assert!(matches!(
                asked(&format!("block {wrong} a.glb")),
                Err(Error::NotMetres { word }) if word == wrong
            ));
        }

        for wrong in ["red", "12345", "1234567", "+12345"] {
            assert!(matches!(
                asked(&format!("block 1x1x1 a.glb --colour {wrong}")),
                Err(Error::NotAColour { word }) if word == wrong
            ));
        }
    }

    #[test]
    fn a_project_is_begun_from_the_beginning_named_and_from_the_walk_unless_one_is() {
        let begun_from = |line: &str| match asked(line) {
            Ok(Asked::New { template, .. }) => Some(template),
            _ => None,
        };

        assert_eq!(begun_from("new game"), Some(Template::Walk));

        for template in Template::ALL {
            let line = format!("new game --from {}", template.name());

            assert_eq!(begun_from(&line), Some(template), "{line}");
        }

        assert!(matches!(
            asked("new game --from moon"),
            Err(Error::NoSuchBeginning { word, known }) if word == "moon" && known.contains(&"flat")
        ));
        assert!(matches!(
            asked("new game --from"),
            Err(Error::WithoutItsValue { option }) if option == "--from"
        ));
        assert!(matches!(
            asked("new mods/camp --mod-of games/walk --from flat"),
            Err(Error::ModBegunFrom)
        ));
    }

    fn is_taken(command: &str) -> bool {
        let mut words = command.split_whitespace();

        let Some(program) = words.next() else {
            return true;
        };
        let rest: Vec<String> = words.map(str::to_owned).collect();

        match program {
            "laurus" => Asked::by(rest).is_ok(),
            "laurus-editor" => rest.len() <= 1 && !rest.iter().any(|word| word.starts_with('-')),

            "cargo" => {
                rest.first()
                    .is_some_and(|word| word == "build" || word == "run")
                    || rest.join(" ") == "xtask ship"
            }

            "cd" | "cp" | "ln" => true,
            exported if exported.starts_with("./") => Asked::by(rest).is_ok(),
            _ => false,
        }
    }

    #[test]
    fn every_command_of_the_guide_is_one_that_is_taken() {
        let refused: Vec<String> = PAGES
            .iter()
            .flat_map(|page| blocks(page.text).expect("blocks that say what they are"))
            .filter(|block| block.does == Does::Commands)
            .flat_map(|block| {
                block
                    .text
                    .lines()
                    .filter(|line| !is_taken(line))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect();

        assert_eq!(refused, Vec::<String>::new());
        assert!(!is_taken("laurus new first --form walk"));
        assert!(!is_taken("lauru first"));
    }

    #[test]
    fn what_is_not_understood_is_refused_by_name() {
        assert!(matches!(asked("capture"), Err(Error::NoScene)));
        assert!(matches!(asked("new"), Err(Error::NoFolder)));
        assert!(matches!(
            asked("bistro --sise 4x4"),
            Err(Error::UnknownOption { option }) if option == "--sise"
        ));
        assert!(matches!(
            asked("capture bistro --size 0x4"),
            Err(Error::NotASize { word }) if word == "0x4"
        ));
        assert!(matches!(
            asked("capture bistro --frames 0"),
            Err(Error::NotACount { word }) if word == "0"
        ));
        assert!(matches!(
            asked("capture bistro --walking inf"),
            Err(Error::NotAPace { word }) if word == "inf"
        ));
        assert!(matches!(
            asked("capture bistro --traced 0"),
            Err(Error::NotAPercent { word }) if word == "0"
        ));
        assert!(matches!(
            asked("capture bistro --after -1"),
            Err(Error::NotSeconds { word }) if word == "-1"
        ));
        assert!(matches!(
            asked("bistro --shows wonder"),
            Err(Error::NoSuchAspect { word }) if word == "wonder"
        ));
        assert!(matches!(
            asked("bistro --view"),
            Err(Error::WithoutItsValue { option }) if option == "--view"
        ));
        assert!(matches!(
            asked("bistro sponza"),
            Err(Error::OneWordTooMany { word }) if word == "sponza"
        ));
    }
}
