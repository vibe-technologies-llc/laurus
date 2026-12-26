use std::{
    ops::RangeInclusive,
    path::{self, Path, PathBuf},
};

use laurus_platform::{Key, Modifiers};
use laurus_runtime::{
    Language, OnShow,
    settings::{understood, understood_while_made},
};

use crate::{
    dock::{Pane, workspaces::Workspace},
    error::{Error, Result},
    shaping::Wielded,
    views::{MOST_WHO_JOIN, Split},
};

const SCENES: &str = "scenes";
const HERE: &str = ".";
const HELD_WITH: char = '+';
const AT: char = '@';
const MCP: &str = "--mcp";
const OVER: &str = "--over";
const SIZE_OF_A_PICTURE: [u32; 2] = [1920, 1080];
const MOST_ACROSS: u32 = 16_384;
const SCALES: RangeInclusive<f32> = 0.5..=4.0;

pub const HELP: &str = "laurus-editor [scene]
laurus-editor <scene> --picture file.png [--size WxH] [--scale times]
              [--selects entity] [--shows aspect] [--shapes brush] [--pane name]
              [--workspace name] [--views count] [--finds text] [--script file.rhai] [--peeks pass.picture] [--picks part.colour] [--recording file.json]
              [--plays] [--joined count] [--project] [--language code] [--voices code]
              [--hub] [--crashed] [--pad name] [--clicks X,Y] [--holds X,Y] [--points X,Y]
              [--menus X,Y] [--presses key] [--types text] [--carries file@X,Y] [--drops file@X,Y]
laurus-editor --mcp [project] [--over game]

A scene is a path to its file, the name of one in the scenes folder, or the folder of a
project, which says what it opens. With none, the project one stands in is opened.
Open Settings from Edit or with Ctrl+, to adjust the editor and game.

With --picture no window is opened: the editor is drawn once, as it would show the
scene, and written into the file. With --selects an entity of it is selected first, and with
several of them each beside those before it,
with --shows the view shows one aspect of the picture: colour, normals and so on, or
with navigation where walkers sent somewhere can stand, and
with --shapes a brush is held over the middle of it: raise, lower, smooth, flatten,
set, terrace, roughen, wear, ramp, stamp, paint, unpaint, pierce or mend over a terrain, pencil, erase, rectangle, fill or pick over a tilemap.
With --pane a pane is brought to the front: entities, view, scripts, parts, files, findings, tests, git,
messages, costs, graph, profiler, packs, free, motion, mind, nodes, timeline or clips, with --script a script beside the
scene, in the project or among the sources is open in the scripts pane, and with --plays
the scene has played for a second, with --joined by as many who join it as well, one to three.
With --workspace the panes are laid out for one kind of
work: build, animate, script or measure, with --views the viewport is parted into one, two or
four views of the scene, and with --finds everything the editor does and holds
is searched for a text.
With --peeks the graph pane is in front and the view shows one picture of the frame as it
was right after the pass that wrote it, named as that pane names it: surface.diffuse.
With --picks the picker of one of the colours the selected entity has is open: panel.colour.
With --recording the frames the profiler pane holds are also saved into a trace file, which
Perfetto reads.
With --language the view speaks that language, by its code: en, pl, ar, or a made-up one, en-XA with
accents and longer and ar-XB from right to left, and with --voices its voices are heard in one of
their own.
With --project the settings of its project are open. With --hub the scene is not opened
and the start is shown instead, with the projects opened before, as the editor started with
nothing shows it. With --crashed it is asked whether to recover the scene, as after a crash, and
with --pad a pad of that name is plugged in that the system does not know. With --scale a point of the
interface is that many pixels, as on a display that asks for it: 1.25, 1.5, 2.

What comes after is done in the order it is written, as often as it is written, with
places in pixels of the picture: --clicks presses and lets go there, --holds presses and
keeps it down, --points leaves the pointer there until a hint has come, --menus opens the
menu of what is there, --carries holds a file from another program over it, --drops lets one
go there, which copies it into the project, --presses
presses a key by its place on the board, Tab or KeyA, with those held before it,
Control+KeyS or Control+Shift+KeyZ, and --types types a text.

With --mcp no window is opened either: a program that starts it, such as an AI agent, works on
the project as a person does here, over standard input and output in the Model Context Protocol.
The project is its folder, or the one it is started in. Its log goes to standard error.
The folder of a mod is worked on over its game, which --over says by the folder of an export or
of a project; without it, it is where the editor last opened this mod from.

LAURUS_LOG says what is logged: warn, laurus_runtime=debug, or several with commas.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Clicks([u32; 2]),
    Holds([u32; 2]),
    Points([u32; 2]),
    Menus([u32; 2]),
    Carries { file: PathBuf, at: [u32; 2] },
    Drops { file: PathBuf, at: [u32; 2] },
    Presses { held: Modifiers, key: Key },
    Types(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stands {
    pub selects: Vec<String>,
    pub shows: Option<OnShow>,
    pub shapes: Option<Wielded>,
    pub pane: Option<Pane>,
    pub workspace: Option<Workspace>,
    pub views: Option<Split>,
    pub finds: Option<String>,
    pub peeks: Option<String>,
    pub recording: Option<PathBuf>,
    pub picks: Option<String>,
    pub script: Option<String>,
    pub language: Option<Language>,
    pub voices: Option<Language>,
    pub plays: bool,
    pub joined: usize,
    pub project: bool,
    pub hub: bool,
    pub crashed: bool,
    pub pads: Vec<String>,
    pub does: Vec<Does>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Help,

    Mcp {
        project: PathBuf,
        over: Option<PathBuf>,
    },

    Window {
        scene: Option<PathBuf>,
    },

    Picture {
        scene: PathBuf,
        size: [u32; 2],
        scale: f32,
        stands: Box<Stands>,
        into: PathBuf,
    },
}

fn place(value: &str) -> Option<[u32; 2]> {
    let (across, down) = value.split_once(',')?;
    let within = |part: &str| part.parse::<u32>().ok().filter(|part| *part <= MOST_ACROSS);

    Some([within(across)?, within(down)?])
}

fn file_at(value: &str) -> Option<(PathBuf, [u32; 2])> {
    let (file, at) = value.rsplit_once(AT)?;

    if file.is_empty() {
        return None;
    }

    Some((path::absolute(file).ok()?, place(at)?))
}

fn scale(value: &str) -> Option<f32> {
    value.parse().ok().filter(|scale| SCALES.contains(scale))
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

fn pressed(value: &str) -> Option<(Modifiers, Key)> {
    let (held, key) = value
        .rsplit_once(HELD_WITH)
        .map_or((None, value), |(held, key)| (Some(held), key));

    let mut modifiers = Modifiers::default();

    for name in held.into_iter().flat_map(|held| held.split(HELD_WITH)) {
        *match name {
            "Control" => &mut modifiers.control,
            "Shift" => &mut modifiers.shift,
            "Alt" => &mut modifiers.alt,
            _ => return None,
        } = true;
    }

    Some((modifiers, Key::named(key)?))
}

fn scene(word: &str) -> PathBuf {
    let path = Path::new(word);

    if path.extension().is_some() || path.exists() {
        path.to_owned()
    } else {
        Path::new(SCENES).join(word).with_extension("toml")
    }
}

impl Asked {
    fn spoken_to(mut words: impl Iterator<Item = String>) -> Result<Self> {
        let mut project = None;
        let mut over = None;

        while let Some(word) = words.next() {
            if word == OVER {
                let game = words
                    .next()
                    .ok_or(Error::WithoutItsValue { option: word })?;

                over = Some(PathBuf::from(game));
            } else if project.is_some() {
                return Err(Error::OneWordTooMany { word });
            } else if word.starts_with('-') {
                return Err(Error::UnknownOption { option: word });
            } else {
                project = Some(PathBuf::from(word));
            }
        }

        Ok(Self::Mcp {
            project: project.unwrap_or_else(|| PathBuf::from(HERE)),
            over,
        })
    }

    pub fn by(words: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut words = words.into_iter().peekable();

        if words.next_if(|word| word == MCP).is_some() {
            return Self::spoken_to(words);
        }

        let mut named = None;
        let mut picture = None;
        let mut stands = Stands::default();
        let mut across = SIZE_OF_A_PICTURE;
        let mut times = 1.0;

        while let Some(word) = words.next() {
            let mut value = || {
                words.next().ok_or_else(|| Error::WithoutItsValue {
                    option: word.clone(),
                })
            };

            match word.as_str() {
                "help" | "--help" => return Ok(Self::Help),
                "--picture" => picture = Some(PathBuf::from(value()?)),
                "--plays" => stands.plays = true,

                "--joined" => {
                    let asked = value()?;

                    stands.plays = true;
                    stands.joined = asked
                        .parse()
                        .ok()
                        .filter(|many| (1..=MOST_WHO_JOIN).contains(many))
                        .ok_or(Error::NotAsManyAsMayJoin { word: asked })?;
                }

                "--project" => stands.project = true,
                "--hub" => stands.hub = true,
                "--selects" => stands.selects.push(value()?),
                "--crashed" => stands.crashed = true,
                "--pad" => stands.pads.push(value()?),
                "--picks" => stands.picks = Some(value()?),

                "--recording" => {
                    stands.recording = Some(PathBuf::from(value()?));
                    stands.pane = Some(Pane::Profiler);
                }

                "--finds" => stands.finds = Some(value()?),

                "--script" => {
                    stands.script = Some(value()?);
                    stands.pane = Some(Pane::Scripts);
                }

                "--language" => {
                    let asked = value()?;

                    stands.language = Some(
                        understood_while_made(&asked)
                            .ok_or(Error::NoSuchLanguage { word: asked })?,
                    );
                }

                "--voices" => {
                    let asked = value()?;

                    stands.voices =
                        Some(understood(&asked).ok_or(Error::NoSuchLanguage { word: asked })?);
                }

                "--peeks" => {
                    stands.peeks = Some(value()?);
                    stands.pane = Some(Pane::Graph);
                }

                "--shows" => {
                    let asked = value()?;

                    stands.shows =
                        Some(OnShow::named(&asked).ok_or(Error::NoSuchAspect { word: asked })?);
                }

                "--shapes" => {
                    let asked = value()?;

                    stands.shapes =
                        Some(Wielded::named(&asked).ok_or(Error::NoSuchBrush { word: asked })?);
                }

                "--pane" => {
                    let asked = value()?;

                    stands.pane =
                        Some(Pane::named(&asked).ok_or(Error::NoSuchPane { word: asked })?);
                }

                "--workspace" => {
                    let asked = value()?;

                    stands.workspace = Some(
                        Workspace::named(&asked).ok_or(Error::NoSuchWorkspace { word: asked })?,
                    );
                }

                "--views" => {
                    let asked = value()?;

                    stands.views =
                        Some(Split::named(&asked).ok_or(Error::NoSuchSplit { word: asked })?);
                }

                "--size" => {
                    let asked = value()?;

                    across = size(&asked).ok_or(Error::NotASize { word: asked })?;
                }

                "--scale" => {
                    let asked = value()?;

                    times = scale(&asked).ok_or(Error::NotAScale { word: asked })?;
                }

                "--clicks" | "--holds" | "--points" | "--menus" => {
                    let asked = value()?;
                    let at = place(&asked).ok_or(Error::NotAPlace { word: asked })?;

                    stands.does.push(match word.as_str() {
                        "--clicks" => Does::Clicks(at),
                        "--holds" => Does::Holds(at),
                        "--menus" => Does::Menus(at),
                        _ => Does::Points(at),
                    });
                }

                "--carries" | "--drops" => {
                    let asked = value()?;
                    let (file, at) =
                        file_at(&asked).ok_or(Error::NotAFileAtAPlace { word: asked })?;

                    stands.does.push(if word == "--carries" {
                        Does::Carries { file, at }
                    } else {
                        Does::Drops { file, at }
                    });
                }

                "--presses" => {
                    let asked = value()?;
                    let (held, key) = pressed(&asked).ok_or(Error::NoSuchKey { word: asked })?;

                    stands.does.push(Does::Presses { held, key });
                }

                "--types" => stands.does.push(Does::Types(value()?)),

                option if option.starts_with('-') => {
                    return Err(Error::UnknownOption { option: word });
                }

                _ if named.is_some() => return Err(Error::OneWordTooMany { word }),
                _ => named = Some(scene(&word)),
            }
        }

        match (picture, named) {
            (None, scene) => Ok(Self::Window { scene }),
            (Some(_), None) => Err(Error::NoScene),

            (Some(into), Some(scene)) => Ok(Self::Picture {
                scene,
                size: across,
                scale: times,
                stands: Box::new(stands),
                into,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use laurus_platform::{Key, Modifiers};
    use laurus_render::Aspect;
    use laurus_runtime::OnShow;

    use super::{Asked, Does, Stands};
    use crate::{
        dock::{Pane, workspaces::Workspace},
        error::{Error, Result},
        shaping::{Sculpt, Wielded},
        views::Split,
    };

    fn asked(line: &str) -> Result<Asked> {
        Asked::by(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_name_is_a_scene_in_the_folder_of_them() {
        assert_eq!(asked("").unwrap(), Asked::Window { scene: None });
        assert_eq!(
            asked("bistro").unwrap(),
            Asked::Window {
                scene: Some(PathBuf::from("scenes/bistro.toml"))
            }
        );
    }

    #[test]
    fn a_program_works_on_the_project_it_names_or_the_one_it_stands_in() {
        let mcp = |project: &str| Asked::Mcp {
            project: PathBuf::from(project),
            over: None,
        };
        let over = |project: &str, game: &str| Asked::Mcp {
            project: PathBuf::from(project),
            over: Some(PathBuf::from(game)),
        };

        assert_eq!(asked("--mcp").unwrap(), mcp("."));
        assert_eq!(asked("--mcp games/orchard").unwrap(), mcp("games/orchard"));
        assert_eq!(
            asked("--mcp camp --over games/walk").unwrap(),
            over("camp", "games/walk")
        );
        assert_eq!(
            asked("--mcp --over games/walk").unwrap(),
            over(".", "games/walk")
        );
        assert!(matches!(
            asked("--mcp camp --over"),
            Err(Error::WithoutItsValue { option }) if option == "--over"
        ));
        assert!(matches!(
            asked("--mcp orchard --plays"),
            Err(Error::OneWordTooMany { word }) if word == "--plays"
        ));
        assert!(matches!(
            asked("--mcp --plays"),
            Err(Error::UnknownOption { option }) if option == "--plays"
        ));
        assert!(matches!(
            asked("bistro --mcp"),
            Err(Error::UnknownOption { option }) if option == "--mcp"
        ));
    }

    #[test]
    fn a_picture_takes_its_options_in_any_order() {
        assert_eq!(
            asked("--size 64x32 a/b.toml --picture b.png --selects lamp --shows normals --shapes paint --pane costs --workspace measure --views four --finds lamp --script door.rhai --plays --joined 2 --project --hub --crashed --selects post --pad Stick --peeks surface.diffuse --picks panel.colour --recording frames.json --peeks surface.diffuse --scale 1.5 --language ar_EG --voices de").unwrap(),
            Asked::Picture {
                scene: PathBuf::from("a/b.toml"),
                size: [64, 32],
                scale: 1.5,
                stands: Box::new(Stands {
                    selects: vec!["lamp".to_owned(), "post".to_owned()],
                    shows: Some(OnShow::Aspect(Aspect::Normals)),
                    shapes: Some(Wielded::Ground(Sculpt::Paint)),
                    pane: Some(Pane::Graph),
                    workspace: Some(Workspace::Measure),
                    views: Some(Split::Four),
                    finds: Some("lamp".to_owned()),
                    peeks: Some("surface.diffuse".to_owned()),
                    recording: Some(PathBuf::from("frames.json")),
                    picks: Some("panel.colour".to_owned()),
                    script: Some("door.rhai".to_owned()),
                    language: Some("ar"),
                    voices: Some("de"),
                    plays: true,
                    joined: 2,
                    project: true,
                    hub: true,
                    crashed: true,
                    pads: vec!["Stick".to_owned()],
                    does: Vec::new(),
                }),
                into: PathBuf::from("b.png"),
            }
        );
    }

    #[test]
    fn what_is_done_before_a_picture_is_kept_in_the_order_it_is_written() {
        let Ok(Asked::Picture { stands, scale, .. }) = asked(
            "bistro --picture b.png --clicks 40,20 --points 8,300 --presses Tab --types lamp --presses Control+Shift+KeyZ --holds 0,0 --menus 9,8 --carries /from/a@b.glb@7,6 --drops /from/a.ogg@5,4 --clicks 40,20",
        ) else {
            panic!("a picture");
        };

        assert_eq!(scale, 1.0);
        assert_eq!(
            stands.does,
            [
                Does::Clicks([40, 20]),
                Does::Points([8, 300]),
                Does::Presses {
                    held: Modifiers::default(),
                    key: Key::Tab,
                },
                Does::Types("lamp".to_owned()),
                Does::Presses {
                    held: Modifiers {
                        control: true,
                        shift: true,
                        ..Modifiers::default()
                    },
                    key: Key::KeyZ,
                },
                Does::Holds([0, 0]),
                Does::Menus([9, 8]),
                Does::Carries {
                    file: PathBuf::from("/from/a@b.glb"),
                    at: [7, 6],
                },
                Does::Drops {
                    file: PathBuf::from("/from/a.ogg"),
                    at: [5, 4],
                },
                Does::Clicks([40, 20]),
            ]
        );
    }

    #[test]
    fn what_is_not_understood_is_refused_by_name() {
        assert!(matches!(asked("--picture a.png"), Err(Error::NoScene)));
        assert!(matches!(
            asked("bistro --sise 4x4"),
            Err(Error::UnknownOption { option }) if option == "--sise"
        ));
        assert!(matches!(
            asked("bistro --size 0x4"),
            Err(Error::NotASize { word }) if word == "0x4"
        ));
        assert!(matches!(
            asked("bistro --shows wonder"),
            Err(Error::NoSuchAspect { word }) if word == "wonder"
        ));
        assert!(matches!(
            asked("bistro --shapes dig"),
            Err(Error::NoSuchBrush { word }) if word == "dig"
        ));
        assert!(matches!(
            asked("bistro --language klingon"),
            Err(Error::NoSuchLanguage { word }) if word == "klingon"
        ));
        assert!(matches!(
            asked("bistro --pane doors"),
            Err(Error::NoSuchPane { word }) if word == "doors"
        ));
        assert!(matches!(
            asked("bistro --workspace garden"),
            Err(Error::NoSuchWorkspace { word }) if word == "garden"
        ));
        assert!(matches!(
            asked("bistro --views nine"),
            Err(Error::NoSuchSplit { word }) if word == "nine"
        ));
        assert!(matches!(
            asked("bistro --joined 4"),
            Err(Error::NotAsManyAsMayJoin { word }) if word == "4"
        ));
        assert!(matches!(
            asked("bistro --scale 0"),
            Err(Error::NotAScale { word }) if word == "0"
        ));
        assert!(matches!(
            asked("bistro --clicks 40"),
            Err(Error::NotAPlace { word }) if word == "40"
        ));
        assert!(matches!(
            asked("bistro --carries a.glb"),
            Err(Error::NotAFileAtAPlace { word }) if word == "a.glb"
        ));
        assert!(matches!(
            asked("bistro --drops @4,4"),
            Err(Error::NotAFileAtAPlace { word }) if word == "@4,4"
        ));
        assert!(matches!(
            asked("bistro --presses Any"),
            Err(Error::NoSuchKey { word }) if word == "Any"
        ));
        assert!(matches!(
            asked("bistro --presses Hyper+KeyS"),
            Err(Error::NoSuchKey { word }) if word == "Hyper+KeyS"
        ));
        assert!(matches!(
            asked("bistro --picture"),
            Err(Error::WithoutItsValue { option }) if option == "--picture"
        ));
        assert!(matches!(
            asked("bistro sponza"),
            Err(Error::OneWordTooMany { word }) if word == "sponza"
        ));
    }
}
