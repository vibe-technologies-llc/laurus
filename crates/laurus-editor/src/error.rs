use std::{io, path::PathBuf};

use tracing_subscriber::filter::ParseError;

use crate::{bringing::NotTaken, fetching::NotFetched, versions::Deed};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{option} is not an option")]
    UnknownOption { option: String },
    #[error("{option} needs a value after it")]
    WithoutItsValue { option: String },
    #[error("{word} is not a size, such as 1920x1080")]
    NotASize { word: String },
    #[error("{word} is not a scale, such as 1.5")]
    NotAScale { word: String },
    #[error("{word} is not a place in the picture, such as 640,360")]
    NotAPlace { word: String },
    #[error("{word} is not a file at a place in the picture, such as chair.glb@640,360")]
    NotAFileAtAPlace { word: String },
    #[error("{word} is not a key by its place on the board, such as Tab or KeyA")]
    NoSuchKey { word: String },
    #[error("{word} is not an aspect of the picture; laurus aspects lists them")]
    NoSuchAspect { word: String },
    #[error(
        "{word} is not a brush: raise, lower, smooth, flatten, paint, unpaint, pencil, erase, rectangle, fill or pick"
    )]
    NoSuchBrush { word: String },
    #[error("no pass of a frame of it writes {word}, or it is no picture")]
    NoSuchPicture { word: String },
    #[error(
        "{word} is not a pane: entities, view, scripts, parts, files, findings, tests, git, messages, costs, graph, profiler, packs, free, motion, mind, nodes, timeline or clips"
    )]
    NoSuchPane { word: String },
    #[error("{word} is no workspace of the editor; it has build, animate, script and measure")]
    NoSuchWorkspace { word: String },
    #[error("one, two or three may join a game played in the editor, and not {word}")]
    NotAsManyAsMayJoin { word: String },
    #[error("the viewport is parted into one, two or four views, and not into {word}")]
    NoSuchSplit { word: String },
    #[error("{word} is no language laurus knows; one is said by its code, as en or ar")]
    NoSuchLanguage { word: String },
    #[error("{word} is one word too many")]
    OneWordTooMany { word: String },
    #[error("a picture of the editor is of a scene, and none was named")]
    NoScene,
    #[error("what LAURUS_LOG says makes no sense")]
    Logging {
        #[source]
        source: ParseError,
    },
    #[error(
        "{} is read-only until it is locked: lock it in the Files or Git pane, then save again",
        path.display()
    )]
    WantsALock { path: PathBuf },
    #[error("the scene could not be saved as {}", path.display())]
    Saving {
        path: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("the picture could not be saved as {}", path.display())]
    SavingAPicture {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the model could not be saved as {}", path.display())]
    SavingAModel {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the clip could not be saved as {}", path.display())]
    SavingAClip {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error(
        "a mod brings no code for the card, and the game was cooked with no such surface of \
         nodes, so it would be drawn as one whose code is missing; make a material of plain values \
         and pictures, or one made after a material of the game, which keeps its surface and takes \
         values of its own"
    )]
    SurfaceOfAModsOwn,
    #[error(
        "the folder of a mod does not say where its game is, and the editor has not opened this \
         mod over one on this machine: say it with --over <game>"
    )]
    WhereTheGameOfTheModIs,
    #[error("--over lays the folder of a mod over its game, and this is no mod's folder")]
    NoModToLayOverAGame,
    #[error("the mod is made for {game}, and the game there is another")]
    ModOfAnotherGame { game: String },
    #[error("{} could not be saved into the mod", path.display())]
    SavingIntoAMod {
        path: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("the clip could not be taken away from {}", path.display())]
    RemovingAClip {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the pictures could not be saved on a thread of their own")]
    PicturesNotStartedWriting {
        #[source]
        source: io::Error,
    },
    #[error("the thread that saves the pictures stopped before it was done")]
    PictureWriterStopped,
    #[error("the picture could not be read from {}", path.display())]
    ReadingAPicture {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the picture of {} could not be made", project.display())]
    PicturingAProject {
        project: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("the picture of a project could not be written on a thread of its own")]
    PictureOfAProjectNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the thread that writes the picture of a project stopped before it was done")]
    PictureOfAProjectStopped,
    #[error("the picture of a project could not be read from {}", path.display())]
    ReadingThePictureOfAProject {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the picture of a project could not be taken away from {}", path.display())]
    TakingThePictureOfAProjectAway {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("somebody else wrote {}, so it was not written over", path.display())]
    PictureOfSomebodyElse { path: PathBuf },
    #[error("there is no home folder to put a copy of a sample in")]
    NowhereForACopy,
    #[error("no copy of {sample} was opened")]
    CopyingASample {
        sample: &'static str,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("there is no material {file}, beside the scene, in the project or among the sources")]
    NoSuchMaterial { file: String },
    #[error("the material could not be read from {}", path.display())]
    ReadingAMaterial {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what was pasted is no part")]
    PastingAPart {
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("this editor has no part called {name}")]
    NoSuchPart { name: String },
    #[error("{part} is a part of an entity, and none is chosen")]
    PartOfAnEntity { part: &'static str },
    #[error("{} is no material that makes sense", path.display())]
    NoMaterial {
        path: PathBuf,
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("the material could not be saved as {}", path.display())]
    SavingAMaterial {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    MaterialOfSomebodyElse { path: PathBuf },
    #[error("there is no effect {file}, beside the scene, in the project or among the sources")]
    NoSuchEffect { file: String },
    #[error("the effect could not be read from {}", path.display())]
    ReadingAnEffect {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no effect that makes sense", path.display())]
    NoEffect {
        path: PathBuf,
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("the effect could not be saved as {}", path.display())]
    SavingAnEffect {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    EffectOfSomebodyElse { path: PathBuf },
    #[error("there is no story {file}, beside the scene, in the project or among the sources")]
    NoSuchStory { file: String },
    #[error("the story could not be read from {}", path.display())]
    ReadingAStory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no story that makes sense", path.display())]
    NoStory {
        path: PathBuf,
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("the story could not be saved as {}", path.display())]
    SavingAStory {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    StoryOfSomebodyElse { path: PathBuf },
    #[error("there is no cast {file}, beside the scene, in the project or among the sources")]
    NoSuchCast { file: String },
    #[error("the cast could not be read from {}", path.display())]
    ReadingACast {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no cast that makes sense", path.display())]
    NoCast {
        path: PathBuf,
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("the cast could not be saved as {}", path.display())]
    SavingACast {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    CastOfSomebodyElse { path: PathBuf },
    #[error("what is asked of files could not be read from {}", path.display())]
    ReadingRules {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} says nothing that makes sense of files", path.display())]
    NoRules {
        path: PathBuf,
        #[source]
        source: Box<laurus_asset::Error>,
    },
    #[error("what is asked of files could not be saved as {}", path.display())]
    SavingRules {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    RulesOfSomebodyElse { path: PathBuf },
    #[error("the figure could not be read from {}", path.display())]
    ReadingAFigure {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the figure could not be saved as {}", path.display())]
    SavingAFigure {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    FigureOfSomebodyElse { path: PathBuf },
    #[error("there is no figure {file}")]
    NoSuchFigure { file: String },
    #[error("no figure can be made of {}", picture.display())]
    NoFigureOf {
        picture: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the clip {clip} already keys something called {part}")]
    AlreadyKeyed { clip: String, part: String },
    #[error("{file} is shown as it last held together")]
    FigureNotShown {
        file: String,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("the figure would not hold together")]
    WouldNotHoldTogether {
        #[source]
        why: laurus_asset::Misdrawn,
    },
    #[error("the values a project shares could not be read from {}", path.display())]
    ReadingSharedValues {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} holds no values that make sense", path.display())]
    NoSharedValues {
        path: PathBuf,
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("the values a project shares could not be saved as {}", path.display())]
    SavingSharedValues {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {}, and what it says makes no sense, so it was not written over", path.display())]
    SharedValuesOfSomebodyElse { path: PathBuf },
    #[error("{file} cannot be placed here")]
    Placing {
        file: String,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("{} cannot be brought in", file.display())]
    Bringing {
        file: PathBuf,
        #[source]
        source: Box<NotTaken>,
    },
    #[error("the editor could not be drawn")]
    Drawing {
        #[source]
        source: laurus_render::Error,
    },
    #[error("what the editor remembers could not be read from {}", path.display())]
    Remembering {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what the editor remembers in {} makes no sense", path.display())]
    Remembered {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("what the editor remembers could not be written to {}", path.display())]
    Keeping {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the scene has no entity named {word}")]
    NoSuchEntity { word: String },
    #[error("nothing that is selected has a colour named {word}, such as panel.colour")]
    NoSuchColour { word: String },
    #[error("the game to export is not at {}, beside the editor", path.display())]
    NoGameToExport { path: PathBuf },
    #[error("an export into {} is still going", into.display())]
    ExportGoes { into: PathBuf },
    #[error("the game's program is not at {}", path.display())]
    NoProgramOfTheGame { path: PathBuf },
    #[error("the game could not be started from {}", path.display())]
    GameNotStarted {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the mod could not be packed into {}", into.display())]
    PackingAMod {
        into: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("nobody has said where the game of this mod is")]
    NoGameSaid,
    #[error("what the project names could not be worked out on a thread of its own")]
    CheckerNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the thread that works out what {} names stopped before it was done", place.display())]
    CheckerStopped { place: PathBuf },
    #[error("what {} names could not be worked out", place.display())]
    Checking {
        place: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("the project's tests could not be played on a thread of their own")]
    TesterNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the thread that plays the tests of {} stopped before it was done", place.display())]
    TesterStopped { place: PathBuf },
    #[error("the tests of {} could not be played", place.display())]
    Testing {
        place: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("{} could not be put into the trash, and stays", path.display())]
    Trashing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no longer in the trash, so it could not be put back", path.display())]
    NoLongerInTheTrash { path: PathBuf },
    #[error("something else is at {} now, so what was deleted from there stays in the trash", path.display())]
    SomethingStands { path: PathBuf },
    #[error("{} could not be taken out of the trash, and stays there", path.display())]
    GivingBack {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no frame was recorded, so there is nothing to save")]
    NothingRecorded,
    #[error("a recording is still being saved into {}", into.display())]
    RecordingGoes { into: PathBuf },
    #[error("the recording could not be saved on a thread of its own")]
    RecorderNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the thread that saves into {} stopped before it was done", into.display())]
    RecorderStopped { into: PathBuf },
    #[error("the recording could not be saved into {}", into.display())]
    SavingARecording {
        into: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the export could not be started on a thread of its own")]
    ExporterNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the thread that exports into {} stopped before it was done", into.display())]
    ExporterStopped { into: PathBuf },
    #[error("the project could not be exported into {}", into.display())]
    Exporting {
        into: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("a film into {} is still being made", into.display())]
    FilmGoes { into: PathBuf },
    #[error("the film could not be begun on a thread of its own")]
    FilmerNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the thread that films into {} stopped before it was done", into.display())]
    FilmerStopped { into: PathBuf },
    #[error("the cutscene could not be filmed into {}", into.display())]
    Filming {
        into: PathBuf,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("{named} could not be fetched")]
    Fetching {
        named: String,
        #[source]
        source: Box<NotFetched>,
    },
    #[error("{deed}")]
    Versioning {
        deed: Deed,
        #[source]
        source: Box<laurus_git::Error>,
    },
    #[error("{file} would be no scene settled so")]
    Settling {
        file: String,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("git could not be run on a thread of its own")]
    GitNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("the samples could not be read on a thread of their own")]
    SamplesNotRead {
        #[source]
        source: io::Error,
    },
    #[error("the thread that runs git stopped")]
    GitStopped,
    #[error("{} could not be moved to {}", from.display(), to.display())]
    Moving {
        from: PathBuf,
        to: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be made", path.display())]
    MakingAFile {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("{} could not be doubled", path.display())]
    Doubling {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no thread could be started")]
    StartingAThread {
        #[source]
        source: io::Error,
    },
    #[error("nothing opens a folder here")]
    StartingTheOpener {
        #[source]
        source: io::Error,
    },
    #[error("{} was not opened, and what was to open it ended with {status}", path.display())]
    NotOpened {
        path: PathBuf,
        status: std::process::ExitStatus,
    },
    #[error("the folder {} could not be made", path.display())]
    MakingAFolder {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no hole can be opened or closed by {}", path.display())]
    NoHolesToDraw {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("a prefab could not be written to {}", path.display())]
    Prefab {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("somebody else wrote {} just now, so it was not written over", path.display())]
    PrefabOfSomebodyElse { path: PathBuf },
    #[error("every name for another region is taken in {}", folder.display())]
    NoNameIsFree { folder: PathBuf },
    #[error("the script could not be read from {}", path.display())]
    ReadingAScript {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is {bytes} bytes, more than a script may be", path.display())]
    ScriptTooLarge { path: PathBuf, bytes: u64 },
    #[error("the new name could not be written into {}", path.display())]
    SavingAScene {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the script could not be saved as {}", path.display())]
    SavingAScript {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("{} could not be taken away", path.display())]
    RemovingAFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is of the pack {pack}, which is read and never written; copy it into the project to change it", path.display())]
    ScriptOfAPack { path: PathBuf, pack: String },
    #[error("the scene is in no project to copy {} into", path.display())]
    NoProjectForTheScript { path: PathBuf },
    #[error("no name is left for a copy of {}", path.display())]
    NoNameForTheScript { path: PathBuf },
    #[error("{} could not be written with the ids that changed", path.display())]
    FollowingIds {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("{} was written by something else meanwhile, and keeps the ids it had", path.display())]
    WrittenMeanwhile { path: PathBuf },
    #[error("there is no script {file} beside the scene, in the project or among the sources")]
    NoSuchScript { file: String },
    #[error("the folder of the project, {}, could not be looked into", path.display())]
    ReadingTheProjectsFolder {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("standard output could not be kept for what is answered alone")]
    KeepingTheOutput {
        #[source]
        source: io::Error,
    },
    #[error("standard input could not be read on a thread of its own")]
    ReaderNotStarted {
        #[source]
        source: io::Error,
    },
    #[error("whoever asked is gone: an answer could not be written")]
    Answering {
        #[source]
        source: io::Error,
    },
    #[error("what {key} says could not be written into its table of words")]
    WritingWords {
        key: String,
        #[source]
        source: Box<laurus_runtime::Error>,
    },
    #[error("words are kept in tables beside a scene, and none is open")]
    NoProjectForWords,
    #[error("the engine failed")]
    Runtime {
        #[source]
        source: Box<laurus_runtime::Error>,
    },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
