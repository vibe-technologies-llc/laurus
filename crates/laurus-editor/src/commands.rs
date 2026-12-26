use egui::{Button, Context, Response, Ui};
use laurus_runtime::Template;
use laurus_script::Onward;

use crate::{
    bench::{Ask, Bench},
    dock::Pane,
    document::{Document, Toward},
    glyph::Icon,
    hub::MAKES_A_MOD,
    in_the_plane::{Flatness, flatness_of},
    looking_back::Whither,
    parts_copied::PASTES_A_PART,
    scripts::marks::Marks,
    setting_down::Leans,
    views::{Facing, Split},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    AScene,
    ASceneOfNoProject,
    AProject,
    NoOtherExport,
    AMod,
    SomethingChosen,
    SomethingToFrame,
    SomethingThatHangs,
    SomethingToUndo,
    SomethingToRedo,
    SomeDeed,
    ARemote,
    ARepository,
    AViewToTurn,
    AViewWithSurfaces,
    AnotherView,
    AScriptShown,
    AGameThatStands,
    AMark,
    AGameThatRuns,
    ARunKept,
    AnEarlierMoment,
    RoomForOneMore,
    SeveralWhoPlay,
    SomethingToSetDown,
    SomethingHidden,
    ParticlesOfOne,
    AFigure,
    AWall,
    ABlock,
    AKeyChosen,
    APrefabChosen,
    WhatDiffersChosen,
    OneToPart,
    SomewhereToGoBack,
    AMaterialInSlang,
}

#[derive(Clone, Copy)]
pub struct Command {
    pub said: &'static str,
    pub keys: &'static str,
    pub says: &'static str,
    pub icon: Icon,
    pub needs: Needs,
    pub does: fn(&mut Bench, &Context),
}

const fn asks(
    said: &'static str,
    keys: &'static str,
    icon: Icon,
    needs: Needs,
    does: fn(&mut Bench, &Context),
) -> Command {
    Command {
        said,
        keys,
        says: "",
        icon,
        needs,
        does,
    }
}

impl Command {
    const fn hinted(self, says: &'static str) -> Self {
        Self { says, ..self }
    }

    pub fn is_possible(&self, bench: &Bench) -> bool {
        let document = bench.document.as_ref();
        let tracking = || bench.versions.look.as_ref()?.tracking.as_ref();

        match self.needs {
            Needs::Nothing => true,
            Needs::AScene => document.is_some(),
            Needs::ASceneOfNoProject => document.is_some() && bench.project.is_none(),
            Needs::AProject => bench.project.is_some(),

            Needs::NoOtherExport => {
                bench.project.is_some() && bench.exporting.going_into().is_none()
            }

            Needs::AMod => {
                bench.is_of_a_mod()
                    && bench.exporting.going_into().is_none()
                    && !bench.exporting.is_tried()
            }

            Needs::SomethingChosen => !bench.chosen.is_empty(),
            Needs::SomethingToFrame => !bench.chosen.is_empty(),

            Needs::SomethingThatHangs => {
                let hangs = |document: &Document| {
                    let entities = &document.scene().entities;

                    bench
                        .chosen
                        .iter()
                        .filter_map(|id| entities.get(id))
                        .any(|written| written.parent.is_some())
                };

                document.is_some_and(hangs)
            }

            Needs::SomethingToUndo => document.and_then(Document::can_undo).is_some(),
            Needs::SomethingToRedo => document.and_then(Document::can_redo).is_some(),
            Needs::SomeDeed => document.is_some_and(Document::has_deeds),
            Needs::ARemote => tracking().is_some() && bench.versions.going.is_none(),

            Needs::SomethingToSetDown => !bench.chosen.is_empty() && !bench.clipping.poses(),

            Needs::AViewWithSurfaces => {
                document.is_some_and(|document| flatness_of(document) != Flatness::FromAbove)
            }

            Needs::SomethingHidden => !bench.kept_back.hidden.is_empty(),
            Needs::ParticlesOfOne => bench.particles_that_may_be_an_effect().is_some(),
            Needs::AFigure => bench.figure_of_the_chosen().is_some(),
            Needs::AWall => bench.has_a_wall_chosen(),
            Needs::AKeyChosen => bench.has_a_key_chosen(),
            Needs::ABlock => bench.blocks_that_may_be_a_model().is_some(),
            Needs::APrefabChosen => bench.prefab_chosen().is_some(),
            Needs::WhatDiffersChosen => bench.differences_chosen().is_some(),
            Needs::OneToPart => bench.one_to_part().is_some(),
            Needs::AMaterialInSlang => bench.material_written_in_slang().is_some(),
            Needs::SomewhereToGoBack => !bench.came_from.is_empty(),
            Needs::AViewToTurn => document.is_some() && !bench.plays && !bench.edits_a_flat_scene(),

            Needs::AnotherView => {
                document.is_some() && !bench.plays && bench.divided.split != Split::One
            }

            Needs::AScriptShown => bench.scripts.is_open && bench.scripts.front().is_some(),
            Needs::AGameThatStands => bench.scripts.stood.is_some(),
            Needs::AMark => bench.scripts.has_any_mark(),
            Needs::AGameThatRuns => bench.plays && bench.scripts.stood.is_none(),

            Needs::ARunKept => bench.looking_back.kept().is_some(),
            Needs::AnEarlierMoment => bench.looking_back.is_back_or_goes_there(),

            Needs::RoomForOneMore => {
                document.is_some() && bench.seats.has_room() && !bench.looking_back.is_back()
            }

            Needs::SeveralWhoPlay => bench.seats.is_anyone_there(),

            Needs::ARepository => {
                bench.versions.is_a_repository() && bench.versions.going.is_none()
            }
        }
    }

    pub fn offered(&self, ui: &mut Ui, bench: &mut Bench) -> Response {
        self.offered_as(ui, bench, self.said)
    }

    pub fn offered_as(&self, ui: &mut Ui, bench: &mut Bench, said: &str) -> Response {
        let button = Button::new((self.icon.atom(), said)).shortcut_text(self.keys);
        let response = ui.add_enabled(self.is_possible(bench), button);

        if response.clicked() {
            (self.does)(bench, ui.ctx());
        }

        if self.says.is_empty() {
            response
        } else {
            response.on_hover_text(self.says)
        }
    }
}

pub const NEW_PROJECT: Command = asks(
    "New project…",
    "",
    Icon::Add,
    Needs::Nothing,
    |bench, _| bench.asks.push(Ask::NewProject(Template::Walk)),
);
pub const NEW_MOD: Command = asks(MAKES_A_MOD, "", Icon::Pack, Needs::Nothing, |bench, _| {
    bench.asks.push(Ask::NewMod)
})
.hinted("Opens a finished game that takes mods, to change and add to it without writing into it");
pub const TRIES_THE_MOD: Command = asks(
    "Try it in the game",
    "",
    Icon::Play,
    Needs::AMod,
    |bench, _| bench.asks.push(Ask::TryTheMod),
)
.hinted("Starts the finished game with this mod over it for that run alone");
pub const NEW_SCENE: Command = asks(
    "New scene…",
    "Ctrl+N",
    Icon::Scene,
    Needs::Nothing,
    |bench, _| bench.asks.push(Ask::New),
);
pub const SHARED_VALUES: Command = asks(
    "Shared values",
    "",
    Icon::Adjust,
    Needs::AProject,
    |bench, _| bench.asks.push(Ask::OpenShared(None)),
)
.hinted("Opens the values every material of the project can read, making their file where there is none");
pub const NEW_MATERIAL: Command =
    asks("New material", "", Icon::Ball, Needs::AScene, |bench, _| {
        bench.makes_a_plain_material(None)
    })
    .hinted("Makes a material's file and opens it in the inspector");
pub const SHOW_AS_NODES: Command = asks(
    "Show it as nodes",
    "",
    Icon::Ball,
    Needs::AMaterialInSlang,
    |bench, _| {
        if let Some(file) = bench.material_written_in_slang() {
            bench.asks_to_show_it_as_nodes(&file);
        }
    },
)
.hinted("Reads the Slang of the chosen material and writes the same surface as nodes");
pub const OPEN: Command = asks(
    "Open…",
    "Ctrl+O",
    Icon::Folder,
    Needs::Nothing,
    |bench, _| bench.asks.push(Ask::Open),
);
pub const SAVE: Command = asks("Save", "Ctrl+S", Icon::Check, Needs::AScene, |bench, _| {
    bench.asks.push(Ask::Save)
});
pub const SAVE_AS: Command = asks(
    "Save as…",
    "Ctrl+Shift+S",
    Icon::Edit,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::SaveAs),
);
pub const CLOSE_PROJECT: Command = asks(
    "Close project",
    "",
    Icon::Close,
    Needs::AProject,
    |bench, _| bench.asks.push(Ask::Close),
)
.hinted("Go back to the start, asking first about what is not saved");
pub const CLOSE_SCENE: Command = asks(
    "Close scene",
    "",
    Icon::Close,
    Needs::ASceneOfNoProject,
    |bench, _| bench.asks.push(Ask::Close),
)
.hinted("Go back to the start, asking first about what is not saved");
pub const OPENS_FIRST: Command = asks(
    "Set as start scene",
    "",
    Icon::Place,
    Needs::AProject,
    |bench, _| bench.asks.push(Ask::OpenFirst),
)
.hinted("The scene a player starts in");
pub const PROJECT_SETTINGS: Command = asks(
    "Project settings…",
    "",
    Icon::Adjust,
    Needs::AProject,
    |bench, _| bench.asks.push(Ask::OfTheProject),
)
.hinted("The window, the frame rate and the keys of the game");
pub const CHECK: Command = asks(
    "Check project",
    "",
    Icon::Check,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::Check),
)
.hinted(
    "Look for what is named and missing, what nothing names and what is larger than it need be",
);
pub const RUN_TESTS: Command = asks("Run tests", "", Icon::Flag, Needs::AProject, |bench, _| {
    bench.asks.push(Ask::RunTests)
})
.hinted("Play the project's own tests and say which claims do not hold");
pub const NEW_TOOL: Command = asks("New tool", "", Icon::Hammer, Needs::AProject, |bench, _| {
    bench.makes_a_tool()
})
.hinted("Makes a script of the project that does things to the scene when asked, and opens it");
pub const EXPORT: Command = asks(
    "Export project…",
    "",
    Icon::Pack,
    Needs::NoOtherExport,
    |bench, _| bench.asks.push(Ask::Export),
)
.hinted("Make a folder that runs by itself");
pub const QUIT: Command = asks("Quit", "", Icon::Remove, Needs::Nothing, |bench, _| {
    bench.asks.push(Ask::Leave)
});
pub const UNDO: Command = asks(
    "Undo",
    "Ctrl+Z",
    Icon::Undo,
    Needs::SomethingToUndo,
    |bench, _| {
        if bench.refuses_at_an_earlier_moment() {
            return;
        }

        if let Some(document) = &mut bench.document {
            document.undo();
        }
    },
);
pub const REDO: Command = asks(
    "Redo",
    "Ctrl+Shift+Z",
    Icon::Redo,
    Needs::SomethingToRedo,
    |bench, _| {
        if bench.refuses_at_an_earlier_moment() {
            return;
        }

        if let Some(document) = &mut bench.document {
            document.redo();
        }
    },
);
pub const LISTS_DEEDS: Command = asks(
    "Go back to…",
    "",
    Icon::Undo,
    Needs::SomeDeed,
    |bench, _| bench.asks.push(Ask::Deeds),
)
.hinted("Lists the deeds, to take back or do again several at once");
pub const KEEPS_A_PLACE: Command = asks(
    "Keep this place of the eye…",
    "",
    Icon::Camera,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::KeepPlace),
)
.hinted("Names where the eye stands, to go back to it in this scene");
pub const GOES_TO_A_PLACE: Command = asks(
    "Go to a place of the eye…",
    "",
    Icon::Camera,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::Places),
)
.hinted("Lists the places kept for this scene, to go to, rename or remove");
pub const PASTE: Command = asks("Paste", "Ctrl+V", Icon::Paste, Needs::AScene, |bench, _| {
    bench.asks.push(Ask::Paste)
});
pub const PASTES_A_PART_ON_THE_CHOSEN: Command =
    asks(PASTES_A_PART, "", Icon::Paste, Needs::AScene, |bench, _| {
        bench.asks_to_paste_a_part()
    })
    .hinted("Puts the part that was copied on all that is selected, or on the scene itself");
pub const REPLACES_A_FILE: Command = asks(
    "Replace a file in the scene…",
    "",
    Icon::Folder,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::ReplaceFile(None)),
)
.hinted("Takes one model, material, prefab or other file for another wherever the scene names it");
pub const FRAME: Command = asks(
    "Frame",
    "F",
    Icon::Region,
    Needs::SomethingToFrame,
    |bench, _| bench.asks.push(Ask::Frame),
)
.hinted("Stand back to see all that is selected");
pub const SET_DOWN: Command = asks(
    "Set down",
    "G",
    Icon::Fetch,
    Needs::SomethingToSetDown,
    |bench, _| bench.asks.push(Ask::SetDown(Leans::AsItStands)),
)
.hinted("Let it down onto what lies under it, turned as it is");
pub const SET_DOWN_ON_THE_SLOPE: Command = asks(
    "Set down on the slope",
    "Shift+G",
    Icon::Fetch,
    Needs::SomethingToSetDown,
    |bench, _| bench.asks.push(Ask::SetDown(Leans::WithTheSlope)),
)
.hinted("Let it down and lean it as what lies under it does");
pub const FOLLOWS_SURFACES: Command = asks(
    "Move along surfaces or freely",
    "Ctrl+G",
    Icon::Place,
    Needs::AViewWithSurfaces,
    |bench, _| bench.follows_surfaces = !bench.follows_surfaces,
)
.hinted("What is moved lies on what is under the pointer and catches at the corners and edges of others");
pub const TURNS_TO_SURFACES: Command = asks(
    "Turn to what it lies on as it is moved",
    "",
    Icon::Turn,
    Needs::AViewWithSurfaces,
    |bench, _| bench.turns_to_surfaces = !bench.turns_to_surfaces,
)
.hinted("Along surfaces, the upmost side of what is moved is turned to what it lies on");
pub const COPY: Command = asks(
    "Copy",
    "Ctrl+C",
    Icon::Copy,
    Needs::SomethingChosen,
    |bench, context| {
        bench.copy_the_chosen(context);
    },
);
pub const CUT: Command = asks(
    "Cut",
    "Ctrl+X",
    Icon::Cut,
    Needs::SomethingChosen,
    Bench::cut_the_chosen,
);
pub const DUPLICATE: Command = asks(
    "Duplicate",
    "Ctrl+D",
    Icon::Duplicate,
    Needs::SomethingChosen,
    |bench, _| bench.duplicate_the_chosen(),
);
pub const MOVE_UP: Command = asks(
    "Move up",
    "Alt+Up",
    Icon::Raise,
    Needs::SomethingChosen,
    |bench, _| bench.moves_the_chosen(Toward::TheFirst),
)
.hinted("Put it before the one above it, under the same parent");
pub const MOVE_DOWN: Command = asks(
    "Move down",
    "Alt+Down",
    Icon::Lower,
    Needs::SomethingChosen,
    |bench, _| bench.moves_the_chosen(Toward::TheLast),
)
.hinted("Put it after the one below it, under the same parent");
pub const MAKES_AN_EFFECT_OF_IT: Command = asks(
    "Make an effect of its particles",
    "",
    Icon::Hierarchy,
    Needs::ParticlesOfOne,
    |bench, _| {
        if let Some(of) = bench.particles_that_may_be_an_effect().cloned() {
            bench.asks.push(Ask::MakeAnEffectOf(of));
        }
    },
)
.hinted("Writes a file of nodes that lets go the same particles, and plays it in their place");
pub const OPENS_ITS_FIGURE: Command = asks(
    "Joints and pieces of its figure",
    "",
    Icon::Person,
    Needs::AFigure,
    |bench, _| {
        let figure = bench.figure_of_the_chosen();

        bench.asks.extend(figure.map(Ask::OpenFigure));
    },
)
.hinted("Opens the figure that is selected, to change where its joints and pieces lie");
pub const CUTS_A_DOORWAY: Command = asks(
    "Cut a doorway",
    "",
    Icon::Doorway,
    Needs::AWall,
    |bench, _| bench.cuts_a_doorway(),
)
.hinted(
    "Opens the box that is selected in its middle, with a doorway below it to slide and stretch",
);
pub const MAKES_A_MODEL_OF_BLOCKS: Command = asks(
    "Make a model of its blocks",
    "",
    Icon::Model,
    Needs::ABlock,
    |bench, _| bench.makes_a_model_of_its_blocks(),
)
.hinted("Writes the boxes, ramps and stairs selected as one model of the project and puts it in their place");
pub const OPENS_ITS_PREFAB: Command = asks(
    "Open its prefab",
    "",
    Icon::Scene,
    Needs::APrefabChosen,
    |bench, _| bench.asks_to_go_into_its_prefab(),
)
.hinted("Opens the file it is from, to change it wherever it is placed");
pub const GOES_BACK: Command = asks(
    "Back to where its prefab was opened",
    "Alt+Left",
    Icon::Undo,
    Needs::SomewhereToGoBack,
    |bench, _| bench.asks.push(Ask::GoBack),
)
.hinted("Opens the scene again that placed this one, asking first about what is not saved");
pub const TAKES_BACK_WHAT_DIFFERS: Command = asks(
    "Take back what differs",
    "",
    Icon::Undo,
    Needs::WhatDiffersChosen,
    |bench, _| {
        if let Some((placed, pieces)) = bench.differences_chosen() {
            bench.takes_back_differences(&placed, &pieces);
        }
    },
)
.hinted("Leaves what is selected as its prefab says, with what stands inside it");
pub const WRITES_INTO_ITS_PREFAB: Command = asks(
    "Write what differs into its prefab",
    "",
    Icon::Paste,
    Needs::WhatDiffersChosen,
    |bench, _| {
        if let Some((placed, pieces)) = bench.differences_chosen() {
            bench
                .asks
                .push(Ask::WriteIntoItsPrefab { placed, pieces });
        }
    },
)
.hinted("The prefab says it from now on, wherever it is placed; its file is written once the scene is saved");
pub const PARTS_FROM_ITS_PREFAB: Command = asks(
    "Part from its prefab",
    "",
    Icon::Cut,
    Needs::OneToPart,
    |bench, _| {
        if let Some(placed) = bench.one_to_part().cloned() {
            bench.asks.push(Ask::PartFromItsPrefab(placed));
        }
    },
)
.hinted("All of it becomes the scene's own, and follows the prefab no more");
pub const CLEAR_PARENT: Command = asks(
    "Clear parent",
    "",
    Icon::Hierarchy,
    Needs::SomethingThatHangs,
    |bench, _| {
        let chosen = bench.chosen.clone();

        if let Some(document) = &mut bench.document {
            document.hang(&chosen, None);
            bench.scrolls_to_the_foremost = true;
        }
    },
)
.hinted("Hang it from nothing, standing where it stands");
pub const CUT_INTO_REGIONS: Command = asks(
    "Cut into regions…",
    "",
    Icon::Region,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::CutIntoRegions),
)
.hinted("Keep parts of the scene in files of their own, loaded only while one is near");
pub const DELETE: Command = asks(
    "Delete",
    "Del",
    Icon::Delete,
    Needs::SomethingChosen,
    |bench, _| bench.delete_the_chosen(),
);
pub const SETTINGS: Command = asks(
    "Settings…",
    "Ctrl+,",
    Icon::Adjust,
    Needs::Nothing,
    |bench, _| bench.asks.push(Ask::Settings),
);
pub const PLAY: Command = asks(
    "Play or stop",
    "F5",
    Icon::Play,
    Needs::AScene,
    |bench, _| bench.asks.push(bench.what_playing_asks()),
)
.hinted("While playing, Esc releases the pointer, then stops");
pub const HOLD_STILL: Command = asks(
    "Hold the game still or let it go on",
    "Ctrl+F5",
    Icon::Pause,
    Needs::AGameThatRuns,
    |bench, _| bench.asks.push(Ask::HoldOrLetGo),
)
.hinted("Nothing of the game goes on, nor hears of it, while it is held");
pub const LEADS_ON_BY_A_STEP: Command = asks(
    "Lead the game on by one step",
    "Ctrl+Shift+F5",
    Icon::NextLine,
    Needs::AGameThatRuns,
    |bench, _| bench.asks.push(Ask::LeadOnByAStep),
)
.hinted("One fixed step of the game, which is then held");
pub const STEP_BACK: Command = asks(
    "Go back a step in the run",
    "F7",
    Icon::StepBack,
    Needs::ARunKept,
    |bench, _| bench.asks.push(Ask::LookBack(Whither::AStepBack)),
)
.hinted("Shows the game that stands still as it was a step before");
pub const STEP_ON: Command = asks(
    "Go on a step in the run",
    "F8",
    Icon::StepOn,
    Needs::AnEarlierMoment,
    |bench, _| bench.asks.push(Ask::LookBack(Whither::AStepOn)),
)
.hinted("Shows the game a step after the earlier moment that is shown");
pub const FRAME_BACK: Command = asks(
    "Go back a frame in the run",
    "Shift+F7",
    Icon::StepBack,
    Needs::ARunKept,
    |bench, _| bench.asks.push(Ask::LookBack(Whither::AFrameBack)),
)
.hinted("Shows the game that stands still as it was a frame before");
pub const FRAME_ON: Command = asks(
    "Go on a frame in the run",
    "Shift+F8",
    Icon::StepOn,
    Needs::AnEarlierMoment,
    |bench, _| bench.asks.push(Ask::LookBack(Whither::AFrameOn)),
)
.hinted("Shows the game a frame after the earlier moment that is shown");
pub const LAST_THAT_HAPPENED: Command = asks(
    "Go back to the last thing that happened",
    "Ctrl+F7",
    Icon::LastThatHappened,
    Needs::ARunKept,
    |bench, _| {
        bench
            .asks
            .push(Ask::LookBack(Whither::ToTheLastThatHappened))
    },
)
.hinted("A script that failed, a scene gone to or a mark stopped at");
pub const NEXT_THAT_HAPPENED: Command = asks(
    "Go on to the next thing that happened",
    "Ctrl+F8",
    Icon::NextThatHappened,
    Needs::AnEarlierMoment,
    |bench, _| {
        bench
            .asks
            .push(Ask::LookBack(Whither::ToTheNextThatHappened))
    },
)
.hinted("A script that failed, a scene gone to or a mark stopped at");
pub const BACK_TO_THE_RUN: Command = asks(
    "Go back to where the game stands",
    "Ctrl+Shift+F8",
    Icon::Return,
    Needs::AnEarlierMoment,
    |bench, _| bench.asks.push(Ask::LookBack(Whither::ToTheRun)),
)
.hinted("Leaves the earlier moment; the game goes on from where it was held");
pub const THROUGH_THE_GAMES_EYE: Command = asks(
    "Look through the game's own eye",
    "",
    Icon::Camera,
    Needs::ARunKept,
    |bench, _| bench.asks.push(Ask::LookThroughTheGame),
)
.hinted("Until the view is moved again");
pub const ONE_MORE_JOINS: Command = asks(
    "One more joins the game",
    "Shift+F5",
    Icon::Person,
    Needs::RoomForOneMore,
    |bench, _| bench.asks.push(Ask::OneMoreJoins),
)
.hinted("Plays the scene as who hosts it and as one who joins, over the network of the settings");
pub const KEYS_TO_THE_NEXT: Command = asks(
    "Give the keys to the next player",
    "F4",
    Icon::Key,
    Needs::SeveralWhoPlay,
    |bench, _| {
        let next = bench.seats.after_the_one_with_the_keys();

        bench.asks.push(Ask::KeysGoTo(next));
    },
)
.hinted("The keys, the pointer, the pads and the sound go with them");
pub const STOPS_HERE: Command = asks(
    "Stop at this line or not",
    "F9",
    Icon::Spot,
    Needs::AScriptShown,
    |bench, _| bench.scripts.marks_here = Some(Marks::OrNot),
)
.hinted("The game stands still where the line of a script is marked");
pub const STOPS_HERE_ONLY_IF: Command = asks(
    "Stop at this line only if…",
    "Shift+F9",
    Icon::Edit,
    Needs::AScriptShown,
    |bench, _| bench.scripts.marks_here = Some(Marks::AndAsks),
)
.hinted("The game stands still at the line only when something holds");
pub const LETS_ALL_MARKS_GO: Command = asks(
    "Let all marks go",
    "",
    Icon::Close,
    Needs::AMark,
    |bench, _| bench.asks.push(Ask::LetsAllMarksGo),
)
.hinted("The game stops at no line of any script");
pub const SEARCHES_IN_SCRIPTS: Command = asks(
    "Search in scripts",
    "Ctrl+Shift+F",
    Icon::Search,
    Needs::AScene,
    |bench, _| {
        bench.scripts.is_to_search_all = true;
        bench.asks.push(Ask::Show(Pane::Scripts));
    },
)
.hinted("Matches over every script and Slang file of the project, and words replaced in them");
pub const RUNS_ON: Command = asks(
    "Run on",
    "",
    Icon::Play,
    Needs::AGameThatStands,
    |bench, _| bench.asks.push(Ask::GoOn(Onward::RunsOn)),
)
.hinted("F5 does so too, while the game stands still");
pub const TO_THE_NEXT_LINE: Command = asks(
    "Go to the next line",
    "F10",
    Icon::NextLine,
    Needs::AGameThatStands,
    |bench, _| bench.asks.push(Ask::GoOn(Onward::ToTheNextLine)),
);
pub const INTO_THE_CALL: Command = asks(
    "Go into the call",
    "F11",
    Icon::IntoTheCall,
    Needs::AGameThatStands,
    |bench, _| bench.asks.push(Ask::GoOn(Onward::IntoACall)),
);
pub const OUT_OF_THE_CALL: Command = asks(
    "Go out of the call",
    "Shift+F11",
    Icon::OutOfTheCall,
    Needs::AGameThatStands,
    |bench, _| bench.asks.push(Ask::GoOn(Onward::OutOfTheCall)),
);
pub const RESET_LAYOUT: Command = asks(
    "Reset layout",
    "",
    Icon::Panel,
    Needs::Nothing,
    |bench, _| bench.asks.push(Ask::PanesPutBack),
)
.hinted("Put the panes of this workspace back where they began");
pub const ADDS_A_VIEW: Command = asks(
    "Add view from here",
    "",
    Icon::Camera,
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::ViewFromHere),
)
.hinted("A view that stands and looks as you do now");
pub const SEEN_FREELY: Command = asks(
    Facing::Freely.title(),
    "",
    Icon::Camera,
    Needs::AViewToTurn,
    |bench, _| bench.asks.push(Ask::SeesFrom(Facing::Freely)),
)
.hinted("See the scene as an eye in it does, flown and turned");
pub const SEEN_FROM_ABOVE: Command = asks(
    Facing::FromAbove.title(),
    "",
    Icon::Lower,
    Needs::AViewToTurn,
    |bench, _| bench.asks.push(Ask::SeesFrom(Facing::FromAbove)),
)
.hinted("See the scene from straight above, panned and zoomed");
pub const SEEN_FROM_THE_FRONT: Command = asks(
    Facing::FromTheFront.title(),
    "",
    Icon::Picture,
    Needs::AViewToTurn,
    |bench, _| bench.asks.push(Ask::SeesFrom(Facing::FromTheFront)),
)
.hinted("See the scene straight on, along Z");
pub const SEEN_FROM_THE_RIGHT: Command = asks(
    Facing::FromTheRight.title(),
    "",
    Icon::Picture,
    Needs::AViewToTurn,
    |bench, _| bench.asks.push(Ask::SeesFrom(Facing::FromTheRight)),
)
.hinted("See the scene from its right, along X");
pub const ONE_VIEW: Command = asks(
    Split::One.title(),
    "",
    Split::One.icon(),
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::Splits(Split::One)),
)
.hinted("The view you work in fills the viewport");
pub const TWO_VIEWS: Command = asks(
    Split::Two.title(),
    "",
    Split::Two.icon(),
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::Splits(Split::Two)),
)
.hinted("Two views of the scene beside each other");
pub const FOUR_VIEWS: Command = asks(
    Split::Four.title(),
    "",
    Split::Four.icon(),
    Needs::AScene,
    |bench, _| bench.asks.push(Ask::Splits(Split::Four)),
)
.hinted("Four views of the scene, from above, the front and the right too");
pub const NEXT_VIEW: Command = asks(
    "Work in the next view",
    "",
    Icon::Maximize,
    Needs::AnotherView,
    |bench, _| bench.asks.push(Ask::WorksInTheNext),
)
.hinted("A press in a view does the same");
pub const PULL: Command = asks("Pull", "", Icon::Fetch, Needs::ARemote, |bench, _| {
    bench.asks.push(Ask::Pull)
})
.hinted("Take the commits the remote has for this branch");
pub const PUSH: Command = asks("Push", "", Icon::Raise, Needs::ARemote, |bench, _| {
    bench.asks.push(Ask::Push)
})
.hinted("Send the commits of this branch to the remote");
pub const NEW_BRANCH: Command = asks(
    "New branch…",
    "",
    Icon::Branch,
    Needs::ARepository,
    |bench, _| bench.asks.push(Ask::NewBranch),
);

pub const PUTS_CHANGES_ASIDE: Command = asks(
    "Put the ticked changes aside",
    "",
    Icon::Folder,
    Needs::ARepository,
    |bench, _| bench.asks.push(Ask::PutAside(None)),
)
.hinted("Keep them for later, and leave each file as the last commit has it");
pub const THROWS_CHANGES_AWAY: Command = asks(
    "Throw the ticked changes away…",
    "",
    Icon::Delete,
    Needs::ARepository,
    |bench, _| bench.asks.push(Ask::ThrowAway(None)),
)
.hinted("Put each file back as the last commit has it, asking first");
pub const MENDS_THE_COMMIT: Command = asks(
    "Mend the last commit…",
    "",
    Icon::Branch,
    Needs::ARepository,
    |bench, _| bench.asks.push(Ask::Mend),
);
pub const MANAGES_BRANCHES: Command = asks(
    "Rename or remove a branch…",
    "",
    Icon::Branch,
    Needs::ARepository,
    |bench, _| bench.asks.push(Ask::ManageBranches),
);

const LOCAL_AXES: Command = asks(
    "Handles follow the world or the entity",
    "X",
    Icon::Place,
    Needs::AScene,
    |bench, _| bench.in_its_own_axes = !bench.in_its_own_axes,
);
const MARKS: Command = asks(
    "Show or hide marks",
    "",
    Icon::Marks,
    Needs::AScene,
    |bench, _| bench.shows.what_is_not_seen = !bench.shows.what_is_not_seen,
)
.hinted("Marks of lamps, views, sounds and people");
const SOLIDS: Command = asks(
    "Show or hide solids and joints",
    "",
    Icon::Solid,
    Needs::AScene,
    |bench, _| bench.shows.what_is_felt = !bench.shows.what_is_felt,
);
const NAVIGATION: Command = asks(
    "Show or hide navigation",
    "",
    Icon::Person,
    Needs::AScene,
    |bench, _| bench.shows.where_one_walks = !bench.shows.where_one_walks,
)
.hinted("Where walkers can stand, and the ways they are led over");
const SKETCHES: Command = asks(
    "Show or hide what scripts draw",
    "",
    Icon::Edit,
    Needs::AScene,
    |bench, _| bench.shows.what_scripts_draw = !bench.shows.what_scripts_draw,
)
.hinted("Lines, words and values scripts show while the game plays");
const CONSOLE: Command = asks(
    "Open the console of the game",
    "",
    Icon::Edit,
    Needs::AGameThatRuns,
    |bench, _| bench.asks.push(Ask::OpenTheConsole),
)
.hinted("Runs a line of script on what is chosen, or on what is looked at");
const INTERFACE: Command = asks(
    "Show or hide the game's interface",
    "",
    Icon::Panel,
    Needs::AScene,
    |bench, _| bench.hides_the_interface = !bench.hides_the_interface,
);

pub const HIDES_IN_THE_EDITOR: Command = asks(
    "Hide in the editor",
    "",
    Icon::Unseen,
    Needs::SomethingChosen,
    |bench, _| bench.kept_back.turns_hidden(&bench.chosen),
)
.hinted("Not drawn or picked here; play shows it. Again brings it back");
pub const HOLDS_IN_PLACE: Command = asks(
    "Hold in place",
    "",
    Icon::Locked,
    Needs::SomethingChosen,
    |bench, _| bench.kept_back.turns_held(&bench.chosen),
)
.hinted("The view picks past it and does not move it. Again lets it go");
pub const SHOWS_ALL_HIDDEN: Command = asks(
    "Show everything hidden",
    "",
    Icon::Marks,
    Needs::SomethingHidden,
    |bench, _| bench.kept_back.hidden.clear(),
);
pub const LARGER_SNAP_STEP: Command = asks(
    "Larger snap step",
    "",
    Icon::Grid,
    Needs::AScene,
    |bench, _| bench.steps = bench.steps.larger_metres(),
)
.hinted("The next larger step in metres that moving snaps to");
pub const SMALLER_SNAP_STEP: Command = asks(
    "Smaller snap step",
    "",
    Icon::Grid,
    Needs::AScene,
    |bench, _| bench.steps = bench.steps.smaller_metres(),
)
.hinted("The next smaller step in metres that moving snaps to");

pub const OF_ITS_PREFAB: [Command; 4] = [
    OPENS_ITS_PREFAB,
    TAKES_BACK_WHAT_DIFFERS,
    WRITES_INTO_ITS_PREFAB,
    PARTS_FROM_ITS_PREFAB,
];

pub const SMOOTHS_THE_KEY: Command = asks(
    "Smooth the value through the chosen key",
    "",
    Icon::Smooth,
    Needs::AKeyChosen,
    |bench, _| {
        bench.smooths_the_chosen_key();
    },
);

pub const ALL: [Command; 101] = [
    SMOOTHS_THE_KEY,
    PLAY,
    HOLD_STILL,
    LEADS_ON_BY_A_STEP,
    STEP_BACK,
    STEP_ON,
    FRAME_BACK,
    FRAME_ON,
    LAST_THAT_HAPPENED,
    NEXT_THAT_HAPPENED,
    BACK_TO_THE_RUN,
    THROUGH_THE_GAMES_EYE,
    ONE_MORE_JOINS,
    KEYS_TO_THE_NEXT,
    RUNS_ON,
    TO_THE_NEXT_LINE,
    INTO_THE_CALL,
    OUT_OF_THE_CALL,
    STOPS_HERE,
    STOPS_HERE_ONLY_IF,
    LETS_ALL_MARKS_GO,
    SEARCHES_IN_SCRIPTS,
    SAVE,
    SAVE_AS,
    OPEN,
    NEW_SCENE,
    NEW_MATERIAL,
    SHOW_AS_NODES,
    SHARED_VALUES,
    NEW_PROJECT,
    NEW_MOD,
    UNDO,
    REDO,
    LISTS_DEEDS,
    KEEPS_A_PLACE,
    GOES_TO_A_PLACE,
    CUT,
    COPY,
    PASTE,
    PASTES_A_PART_ON_THE_CHOSEN,
    REPLACES_A_FILE,
    DUPLICATE,
    DELETE,
    FRAME,
    SET_DOWN,
    SET_DOWN_ON_THE_SLOPE,
    FOLLOWS_SURFACES,
    TURNS_TO_SURFACES,
    HIDES_IN_THE_EDITOR,
    HOLDS_IN_PLACE,
    SHOWS_ALL_HIDDEN,
    LARGER_SNAP_STEP,
    SMALLER_SNAP_STEP,
    MOVE_UP,
    MOVE_DOWN,
    CLEAR_PARENT,
    CUT_INTO_REGIONS,
    OPENS_ITS_PREFAB,
    GOES_BACK,
    TAKES_BACK_WHAT_DIFFERS,
    WRITES_INTO_ITS_PREFAB,
    PARTS_FROM_ITS_PREFAB,
    MAKES_AN_EFFECT_OF_IT,
    OPENS_ITS_FIGURE,
    CUTS_A_DOORWAY,
    MAKES_A_MODEL_OF_BLOCKS,
    ADDS_A_VIEW,
    ONE_VIEW,
    TWO_VIEWS,
    FOUR_VIEWS,
    NEXT_VIEW,
    SEEN_FREELY,
    SEEN_FROM_ABOVE,
    SEEN_FROM_THE_FRONT,
    SEEN_FROM_THE_RIGHT,
    LOCAL_AXES,
    MARKS,
    SOLIDS,
    NAVIGATION,
    SKETCHES,
    CONSOLE,
    INTERFACE,
    PROJECT_SETTINGS,
    OPENS_FIRST,
    CHECK,
    RUN_TESTS,
    NEW_TOOL,
    EXPORT,
    TRIES_THE_MOD,
    PULL,
    PUSH,
    NEW_BRANCH,
    MANAGES_BRANCHES,
    PUTS_CHANGES_ASIDE,
    THROWS_CHANGES_AWAY,
    MENDS_THE_COMMIT,
    SETTINGS,
    RESET_LAYOUT,
    CLOSE_PROJECT,
    CLOSE_SCENE,
    QUIT,
];

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, env, fs, process};

    use laurus_runtime::{Folders, PrefabFiles};
    use laurus_scene::{Registry, Scene};

    use super::{ALL, FOLLOWS_SURFACES, HOLD_STILL, LEADS_ON_BY_A_STEP, TURNS_TO_SURFACES};
    use crate::{bench::Bench, document::Document, log::Messages};

    #[test]
    fn a_flat_scene_seen_from_above_has_no_surfaces_to_move_along() {
        let folder = env::temp_dir().join(format!("laurus-editor-surfaces-{}", process::id()));
        let folders = Folders {
            sources: folder.clone(),
            library: folder.clone(),
            settings: folder.clone(),
            saves: folder.clone(),
            upscalers: folder.clone(),
            packs: folder.join("packs"),
        };
        let path = folder.join("scene.toml");

        fs::create_dir_all(&folder).expect("a folder");

        for (plane, is_offered) in [
            ("", true),
            ("[flat]\n", true),
            ("[flat]\nfalls = false\n", false),
        ] {
            fs::write(&path, format!("laurus = \"scene\"\nversion = 1\n\n{plane}"))
                .expect("a scene");

            let mut prefabs = PrefabFiles::beside(&path, &folders);

            let scene: Scene = prefabs
                .opened(&path, &Registry::default())
                .expect("a scene");
            let mut bench = Bench::new(Messages::default(), folders.clone());

            bench.document = Some(Document::of(&path, scene, prefabs, Registry::default()));

            for command in [FOLLOWS_SURFACES, TURNS_TO_SURFACES] {
                assert_eq!(command.is_possible(&bench), is_offered, "{plane}");
            }
        }

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_game_is_held_and_led_on_only_while_one_plays() {
        let folder = env::temp_dir().join(format!("laurus-editor-held-{}", process::id()));
        let folders = Folders {
            sources: folder.clone(),
            library: folder.clone(),
            settings: folder.clone(),
            saves: folder.clone(),
            upscalers: folder.clone(),
            packs: folder.join("packs"),
        };
        let mut bench = Bench::new(Messages::default(), folders);

        for command in [HOLD_STILL, LEADS_ON_BY_A_STEP] {
            assert!(!command.is_possible(&bench), "{}", command.said);
        }

        bench.begins_to_play();

        for command in [HOLD_STILL, LEADS_ON_BY_A_STEP] {
            assert!(command.is_possible(&bench), "{}", command.said);
        }
    }

    #[test]
    fn no_two_commands_are_called_alike_or_asked_for_by_the_same_keys() {
        let names: BTreeSet<&str> = ALL.iter().map(|command| command.said).collect();
        let keys: Vec<&str> = ALL
            .iter()
            .map(|command| command.keys)
            .filter(|keys| !keys.is_empty())
            .collect();

        assert_eq!(names.len(), ALL.len());
        assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len());
    }
}
