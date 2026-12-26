use std::{io, iter, path::PathBuf, time::Duration};

use bevy_ecs::schedule::ScheduleBuildError;
use laurus_render::RefusedCode;
use laurus_scene::nodes::Fault;
use laurus_shader::{Error as Uncompiled, Message, Severity};

use crate::{
    backend,
    mods::{LeftOut, Named as NamedMod, Note as ModNote},
    program::NotShipped,
    rehearsal::tape::Unplayable,
    uses::Found,
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no thread could be begun to play the tests on")]
    NoThreadForTheTests {
        #[source]
        source: std::io::Error,
    },
    #[error("the window failed")]
    Window {
        #[source]
        source: backend::Error,
    },
    #[error("nothing can be told to a screen reader")]
    ScreenReader {
        #[source]
        source: backend::NoReader,
    },
    #[error("the renderer failed")]
    Render {
        #[source]
        source: laurus_render::Error,
    },
    #[error("what was found could not be written as JSON")]
    DocumentNotSaid {
        #[source]
        source: serde_json::Error,
    },
    #[error("an asset could not be brought in")]
    Asset {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the model {file} cannot be bent along a curve")]
    Unmoulded {
        file: String,
        #[source]
        source: laurus_asset::Unmoulded,
    },
    #[error("the library could not be gone through")]
    Library {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the scene {} could not be read", path.display())]
    ReadingAScene {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the scene {} is {bytes} bytes long, which no scene is", path.display())]
    SceneTooLarge { path: PathBuf, bytes: u64 },
    #[error("the scene {} makes no sense", path.display())]
    Scene {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the material {} could not be read", path.display())]
    ReadingAMaterial {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the material {} is {bytes} bytes long, which no material is", path.display())]
    MaterialTooLarge { path: PathBuf, bytes: u64 },
    #[error("the effect {} could not be read", path.display())]
    ReadingAnEffect {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the effect {} is {bytes} bytes long, which no effect is", path.display())]
    EffectTooLarge { path: PathBuf, bytes: u64 },
    #[error("the effect {} makes no sense", path.display())]
    Effect {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the story {} could not be read", path.display())]
    ReadingAStory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the story {} is {bytes} bytes long, which no story is", path.display())]
    StoryTooLarge { path: PathBuf, bytes: u64 },
    #[error("the story {} makes no sense", path.display())]
    Story {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("a material makes no sense")]
    Material {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the values a project shares could not be read from {}", path.display())]
    ReadingSharedValues {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the values a project shares make no sense in {}", path.display())]
    SharedValues {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the code of a material does not work out a surface")]
    Code {
        #[source]
        source: Box<Uncompiled>,
    },
    #[error("the code {file} is not taken into the engine's programs")]
    CodeNotTaken {
        file: String,
        #[source]
        source: RefusedCode,
    },
    #[error("the nodes of the material {file} do not work, for {fault}")]
    NodesDoNotWork { file: String, fault: Box<Fault> },
    #[error(
        "the material {file} says {field} beside its code, which says itself where it is cut and what it lets \
         through and is never glass: leave {field} out, or the code"
    )]
    NotByCode { file: String, field: &'static str },
    #[error("the table of words {} could not be read", path.display())]
    ReadingWords {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the table of words {} is {bytes} bytes long, which no table of words is", path.display())]
    WordsTooLarge { path: PathBuf, bytes: u64 },
    #[error("the table of words {} makes no sense", path.display())]
    Words {
        path: PathBuf,
        #[source]
        source: laurus_interface::Error,
    },
    #[error("there is no table of words in {}, as words/en.toml", path.display())]
    NoTablesOfWords { path: PathBuf },
    #[error("{} is no scene whose words could be gathered", path.display())]
    NotASceneToGather { path: PathBuf },
    #[error("keys could not be written into the scene {}", path.display())]
    WordsNotKeyed {
        path: PathBuf,
        #[source]
        source: laurus_interface::Error,
    },
    #[error("the scene {} would not read the same with keys in the place of its words, and nothing was written", path.display())]
    KeyedSceneDiffers { path: PathBuf },
    #[error("words could not be written into the table of words {}", path.display())]
    WordsNotWritten {
        path: PathBuf,
        #[source]
        source: laurus_interface::Error,
    },
    #[error("the translations {} could not be read", path.display())]
    ReadingTranslations {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the translations {} are {bytes} bytes long, which none of a table of words are", path.display())]
    TranslationsTooLarge { path: PathBuf, bytes: u64 },
    #[error("the translations {} make no sense", path.display())]
    Translations {
        path: PathBuf,
        #[source]
        source: laurus_interface::Error,
    },
    #[error("{} is named after no language laurus knows, as pl.po is; --language says which it is", path.display())]
    OfNoLanguage { path: PathBuf },
    #[error("there are no translations in {}, as pl.po", path.display())]
    NoTranslations { path: PathBuf },
    #[error("{} holds {keys} translations the tables do not say, which would be lost: bring them in with --in, settle those marked fuzzy, or take the tables out to another folder", path.display())]
    TranslationsNotBroughtIn { path: PathBuf, keys: usize },
    #[error("the network could not be begun")]
    Network {
        #[source]
        source: laurus_net::Error,
    },
    #[error("what was pasted is no part of a scene")]
    Pasting {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("what the scene places cannot be placed")]
    Placing {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the bindings in {} could not be read", path.display())]
    ReadingBindings {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the bindings in {} make no sense", path.display())]
    Bindings {
        path: PathBuf,
        #[source]
        source: laurus_input::Error,
    },
    #[error("which mods are played could not be read from {}", path.display())]
    ReadingTheModsChosen {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("which mods are played makes no sense in {}", path.display())]
    ModsChosen {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the changes a mod makes could not be read from {}", path.display())]
    ReadingTheChangesOfAMod {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the changes a mod makes make no sense in {}", path.display())]
    ChangesOfAMod {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the changes in {} are written for another version of what they change, and would be lost if it were saved", path.display())]
    ChangesOfAnotherVersion { path: PathBuf },
    #[error("the changes in {} could not be taken back", path.display())]
    TakingChangesBack {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("there is no finished game in {}: choose the folder it was exported into", path.display())]
    NoExportedGame { path: PathBuf },
    #[error("{game} takes no mods")]
    TakesNoMods { game: String },
    #[error("{} lies in the game's own folder, which nothing is written into", path.display())]
    WithinTheGame { path: PathBuf },
    #[error("{} does not say which game it is a mod of", path.display())]
    ModifiesNoGame { path: PathBuf },
    #[error("{named} cannot be tried: {why}")]
    ModNotTried { named: NamedMod, why: LeftOut },
    #[error("{file} cannot be of a mod: {note}")]
    NotLetIntoAMod { file: String, note: ModNote },
    #[error("{} could not be copied out of the game", path.display())]
    CopyingOutOfTheGame {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is the game's, and a mod does not change it", path.display())]
    ProjectOfTheGame { path: PathBuf },
    #[error("what was typed into the console could not be read from {}", path.display())]
    ReadingTypedLines {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what was typed into the console makes no sense in {}", path.display())]
    TypedLines {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the pads in {} could not be read", path.display())]
    ReadingPads {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the pads in {} make no sense", path.display())]
    Pads {
        path: PathBuf,
        #[source]
        source: laurus_input::Error,
    },
    #[error("what is preferred could not be read from {}", path.display())]
    ReadingPreferences {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what is preferred in {} makes no sense", path.display())]
    Preferences {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the scene could not be brought to life")]
    Spawning {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("a plugin brings a part there already is")]
    Registering {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("systems that touch the same thing are left to run in either order")]
    OrderLeftOpen {
        #[source]
        source: Box<ScheduleBuildError>,
    },
    #[error("the save {} could not be read", path.display())]
    ReadingASave {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the save {} makes no sense", path.display())]
    Save {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the save {} could not be put in place, with the one before it kept beside it", path.display())]
    KeepingTheSaveBefore {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the save {} would be {bytes} bytes long, which could not be loaded again", path.display())]
    SaveTooLarge { path: PathBuf, bytes: u64 },
    #[error("what the game recorded could not be read from {}", path.display())]
    ReadingARecord {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what the game recorded in {} makes no sense", path.display())]
    Record {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("more is recorded in {} than a game may record", path.display())]
    RecordTooLarge { path: PathBuf },
    #[error("the picture {} of a save that is no more could not be taken away", path.display())]
    TakingAPictureAway {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("two plugins hold something under the name {name}")]
    HeldTwice { name: &'static str },
    #[error("what is held as {name} is written as nothing that could be taken back")]
    HeldAsNothingKnown { name: &'static str },
    #[error("what is held as {name} has a number that is none, or goes too deep")]
    HeldUnsoundly { name: &'static str },
    #[error(
        "what is held as {name} was written by something newer, as version {held} where {known} is known"
    )]
    HeldFromTheFuture {
        name: &'static str,
        held: u32,
        known: u32,
    },
    #[error("what is held as {name} is refused by who holds it")]
    NotTakenBack {
        name: &'static str,
        #[source]
        source: laurus_scene::Wrong,
    },
    #[error(
        "the scene is neither beside the one first opened nor in its project, so no save can name it"
    )]
    NotToBeNamed,
    #[error("the folder {} could not be gone through", path.display())]
    ReadingAFolder {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the path {} is not text, so no desktop entry can name it", path.display())]
    NotText { path: PathBuf },
    #[error("an icon could not be encoded")]
    EncodingAnIcon {
        #[source]
        source: Box<png::EncodingError>,
    },
    #[error("no icon of {} has a size worth writing", folder.display())]
    NoIconToWrite { folder: PathBuf },
    #[error(transparent)]
    Program(Box<NotShipped>),
    #[error("how large {} is could not be read", path.display())]
    MeasuringTheExport {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the program could not be copied to {}", path.display())]
    CopyingTheProgram {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("no exported game lies beside this program, in {}: run it from a folder laurus export made", folder.display())]
    NoGameBesideTheProgram { folder: PathBuf },
    #[error("a desktop entry cannot name {}, which holds an equals sign or a control character: move the folder", path.display())]
    PathNoEntryCanName { path: PathBuf },
    #[error("{} could not be taken out of the menu", path.display())]
    RemovingTheEntry {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{}, left by an earlier export, could not be removed", path.display())]
    RemovingWhatIsStale {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be read to sum it", path.display())]
    Summing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("there is no folder beside {} to write one file of it into", folder.display())]
    NoFolderBesideTheExport { folder: PathBuf },
    #[error("one file of the export could not be written to {}", path.display())]
    WritingOneFile {
        path: PathBuf,
        #[source]
        source: laurus_asset::Error,
    },
    #[error("what is broken in the project is {}, and it is not exported unless that is gone past (--anyway)", found.len())]
    ExportOfTheBroken { found: Vec<Found> },
    #[error("{} was built by the {profile} profile, without release's optimisation: build it with --release, or export it all the same (--anyway)", path.display())]
    ProgramNotReleased { path: PathBuf, profile: Box<str> },
    #[error("the project {} could not be read", path.display())]
    ReadingAProject {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the project {} makes no sense", path.display())]
    Project {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the project in {} says no scene to open", path.display())]
    OpensNoScene { path: PathBuf },
    #[error("there already is a file {}", path.display())]
    AlreadyThere { path: PathBuf },
    #[error("{sample} needs {}, looked for in {}", missing.join(", "), sources.display())]
    SampleWithoutItsFiles {
        sample: &'static str,
        missing: Vec<String>,
        sources: PathBuf,
    },
    #[error("no folder is free for a copy of the sample {sample} in {}", within.display())]
    NoFolderForASample {
        sample: &'static str,
        within: PathBuf,
    },
    #[error("the folder {} could not be made for a copy of a sample", path.display())]
    MakingAFolderForASample {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} of a sample could not be read", path.display())]
    ReadingASample {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what a pack holds, {}, could not be read", path.display())]
    ReadingAManifest {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what a pack holds, {}, makes no sense", path.display())]
    Manifest {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the pack names {file} for its picture or a licence, and does not hold it")]
    NotInThePack { file: String },
    #[error("a pack of {} would have no name: give it one with letters or digits", folder.display())]
    NoNameForAPack { folder: PathBuf },
    #[error("{} is played here and not made, so its network is left as it is; making_aids = true in its project says an export has what a game is made with", scene.display())]
    NotBeingMade { scene: PathBuf },
    #[error("{} is no pack a project can name: letters, digits and dashes before .laurus make one", path.display())]
    NotAPackName { path: PathBuf },
    #[error("the project already keeps another pack as {}", path.display())]
    AnotherPackOfThatName { path: PathBuf },
    #[error("the file {} is neither beside its scene, in its project nor among the sources", path.display())]
    NoSuchFile { path: PathBuf },
    #[error("the path {} leads out of the folders a scene's files are read from", path.display())]
    OutsideItsFolders { path: PathBuf },
    #[error("the font {} could not be read", path.display())]
    ReadingAFont {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the font {} is {bytes} bytes long, which no font is", path.display())]
    FontTooLarge { path: PathBuf, bytes: u64 },
    #[error("the file {} is not a font", path.display())]
    NotAFont { path: PathBuf },
    #[error("the picture {} could not be read", path.display())]
    ReadingAPicture {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the picture {} is too large for what it is shown as", path.display())]
    PictureTooLarge { path: PathBuf },
    #[error("the file {} is not a picture that is understood", path.display())]
    NotAPicture {
        path: PathBuf,
        #[source]
        source: Box<laurus_asset::Error>,
    },
    #[error("the script {} could not be read", path.display())]
    ReadingAScript {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the script {} is {bytes} bytes long, which no script is", path.display())]
    ScriptTooLarge { path: PathBuf, bytes: u64 },
    #[error("the clip {} could not be read", path.display())]
    ReadingAMadeClip {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the clip {} is {bytes} bytes long, which no clip is", path.display())]
    MadeClipTooLarge { path: PathBuf, bytes: u64 },
    #[error("the clip {} makes no sense", path.display())]
    MadeClip {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("{model} came with no clip named {clip} to make another from")]
    NoClipToMakeItFrom { model: String, clip: String },
    #[error(
        "no joint of {model} is one of {wearer}, so none of its clips can be made into one of it"
    )]
    NoJointInCommon { model: String, wearer: String },
    #[error("the clip {clip} comes out as numbers no joint could stand at")]
    ClipOutOfBounds { clip: String },
    #[error("the sound {} cannot be played", path.display())]
    Sound {
        path: PathBuf,
        #[source]
        source: laurus_audio::Error,
    },
    #[error("the video {} cannot be played", path.display())]
    Film {
        path: PathBuf,
        #[source]
        source: laurus_video::Error,
    },
    #[error("the subtitles {} could not be read", path.display())]
    ReadingSubtitles {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the subtitles {} are {bytes} bytes long, which no subtitles are", path.display())]
    SubtitlesTooLarge { path: PathBuf, bytes: u64 },
    #[error("the subtitles {} make no sense", path.display())]
    Subtitles {
        path: PathBuf,
        #[source]
        source: laurus_video::Error,
    },
    #[error("a script cannot be run")]
    Script {
        #[source]
        source: laurus_script::Error,
    },
    #[error(
        "{id} is a sprite that breaks, and its picture is cut into pieces by a graphics device, which a test plays without"
    )]
    CutOnADevice { id: laurus_scene::Id },
    #[error("the tape {} could not be read", path.display())]
    ReadingATape {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no tape", path.display())]
    Tape {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the tape {} cannot be played: {why}", path.display())]
    NotToBePlayed { path: PathBuf, why: Unplayable },
    #[error("the folder {} for what is written only in passing could not be made", folder.display())]
    NoScratch {
        folder: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no test and no case of one is called {name}")]
    NoSuchTest { name: String },
    #[error("there are no tests in {}", folder.display())]
    NoTests { folder: PathBuf },
    #[error("the scene has no view named {name}")]
    NoSuchView { name: String },
    #[error("the scene has no cutscene")]
    NoCutscene,
    #[error("the scene has no cutscene named {name}")]
    NoSuchCutscene { name: String },
    #[error("nothing is left to film after {:.2} s of {:.2} s", after.as_secs_f64(), lasts.as_secs_f64())]
    NothingLeftToFilm { after: Duration, lasts: Duration },
    #[error("{} is made neither into a folder of pictures nor into a .webm", path.display())]
    NoFilmByItsName { path: PathBuf },
    #[error("a film was asked to stop before it was over")]
    FilmStopped,
    #[error("the sound of a film could not be written into {}", path.display())]
    WritingTheSoundOfAFilm {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no thread could be started to write a film on")]
    NoThreadToFilmOn {
        #[source]
        source: io::Error,
    },
    #[error("the film could not be written")]
    WritingAFilm {
        #[source]
        source: laurus_video::Error,
    },
    #[error("a capture could not be encoded")]
    EncodingACapture {
        #[source]
        source: Box<png::EncodingError>,
    },
    #[error("{} holds nothing that can be seen", file.display())]
    NothingToPortray { file: PathBuf },
    #[error("the portrait of {} could not be encoded", model.display())]
    EncodingAPortrait {
        model: PathBuf,
        #[source]
        source: Box<png::EncodingError>,
    },
    #[error("{brand} was not taken in: {} does not hold its libraries", folder.display())]
    NoUpscalerTakenIn {
        brand: laurus_render::Brand,
        folder: PathBuf,
    },
    #[error("{} could not be read", path.display())]
    ReadingTheUpscaler {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "{} does not hold {} of {brand} as laurus pins them",
        from.display(),
        missing.join(" and ")
    )]
    PartsOfTheUpscalerMissing {
        brand: laurus_render::Brand,
        from: PathBuf,
        missing: Vec<&'static str>,
    },
    #[error("the card has no room for another scene beside the one that is played")]
    NoRoomToMakeReady,
    #[error("no thread could be started to read on")]
    NoThreadToReadOn {
        #[source]
        source: io::Error,
    },
    #[error("no thread could be started to look back on the run on")]
    NoThreadToLookBackOn {
        #[source]
        source: io::Error,
    },
    #[error("that moment of the run was not kept whole and cannot be gone back to")]
    NothingToLookBackFrom,
    #[error("the run broke off while it was gone through again")]
    LookingBackBrokeOff,
    #[error("no thread could be started for a game whose scripts may stand still")]
    NoThreadToStepOn {
        #[source]
        source: io::Error,
    },
    #[error("a scene opened to be played is asked to be edited")]
    NotEdited,
    #[error("neither HOME nor the XDG folders say where models and settings are kept")]
    NoDataFolder,
    #[error("a condition is at most {most} bytes")]
    ConditionTooLong { most: usize },
    #[error("a condition is at most {most} clauses")]
    TooManyClauses { most: usize },
    #[error("the name of a value is at most {most} bytes")]
    NameTooLong { most: usize },
    #[error("{clause} is no value, not and a value, nor a value, a comparison and a number")]
    ClauseUnread { clause: String },
    #[error("{said} is no number a value can be compared with")]
    NotANumber { said: String },
    #[error("the folder {} kept for crashes could not be made or gone through", path.display())]
    CrashesFolder {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the mark {} that the game is running could not be made or told", path.display())]
    MarkingARun {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what the game was doing as it crashed could not be written")]
    WritingACrashReport {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the folder {} for the logs of runs could not be made", path.display())]
    LogsFolder {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the log {} could not be begun", path.display())]
    LogFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no thread could be started to write a log on")]
    NoThreadToLogOn {
        #[source]
        source: io::Error,
    },
    #[error("an old report of a crash, {}, could not be taken away", path.display())]
    DroppingAnOldCrashReport {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

fn holds_a_lost_device(error: &(dyn std::error::Error + 'static)) -> bool {
    iter::successors(Some(error), |&cause| cause.source()).any(|cause| {
        cause
            .downcast_ref::<laurus_render::Error>()
            .is_some_and(laurus_render::Error::is_device_lost)
    })
}

impl Error {
    pub fn is_device_lost(&self) -> bool {
        holds_a_lost_device(self)
    }

    pub fn ends_a_run(&self) -> bool {
        matches!(
            self,
            Self::Window { .. }
                | Self::Render { .. }
                | Self::NoThreadToReadOn { .. }
                | Self::NoThreadToStepOn { .. }
        ) || self.is_device_lost()
    }

    pub fn is_for_want_of_a_compiler(&self) -> bool {
        matches!(self, Self::Code { source } if matches!(**source, Uncompiled::CompilerMissing))
    }

    pub fn messages_of_code(&self) -> Vec<Message> {
        let alone = |says: String| {
            vec![Message {
                severity: Severity::Error,
                at: None,
                says,
            }]
        };

        match self {
            Self::Code { source } => source.messages(),
            Self::CodeNotTaken { source, .. } => alone(format!("{self}: {source}")),
            _ => alone(self.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt;

    use super::{Error, holds_a_lost_device};

    #[derive(Debug)]
    struct Around(Box<dyn std::error::Error + 'static>);

    impl fmt::Display for Around {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("around")
        }
    }

    impl std::error::Error for Around {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(self.0.as_ref())
        }
    }

    fn a_lost_card() -> laurus_render::Error {
        laurus_render::Error::Vulkan(laurus_vk::Error::lost_while(laurus_vk::Op::Presenting))
    }

    #[test]
    fn a_lost_card_is_found_however_deep_among_the_causes() {
        let mut error: Box<dyn std::error::Error> = Box::new(a_lost_card());
        let mut other: Box<dyn std::error::Error> = Box::new(laurus_render::Error::NoDisplay);

        for _ in 0..4 {
            assert!(holds_a_lost_device(error.as_ref()));
            assert!(!holds_a_lost_device(other.as_ref()));

            error = Box::new(Around(error));
            other = Box::new(Around(other));
        }

        let render = Error::Render {
            source: a_lost_card(),
        };

        assert!(render.is_device_lost() && render.ends_a_run());
    }

    #[test]
    fn only_the_window_the_renderer_and_a_thread_end_a_run_of_themselves() {
        let drawing = Error::Render {
            source: laurus_render::Error::NoDisplay,
        };

        assert!(drawing.ends_a_run() && !drawing.is_device_lost());
        assert!(!Error::NoCutscene.ends_a_run());
    }

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
