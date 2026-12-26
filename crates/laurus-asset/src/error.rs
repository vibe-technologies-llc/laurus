use std::{io, path::PathBuf};

use draco_core::DracoError;

use crate::{
    aseprite::Amiss, breaking::Uncut, cube::Garbled, figure::Misdrawn, obj::Misspelt,
    photometry::Misprint, stored::Kind,
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Buffer,
    BufferView,
    Accessor,
    Image,
    Texture,
    Material,
    Mesh,
    Node,
    Scene,
    Light,
    Camera,
    Skin,
    Clip,
    Sampler,
    TextureSampler,
    Variant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coded {
    Png,
    Jpeg,
    Dds,
    Ktx2,
    Webp,
    Radiance,
    OpenExr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unsupported {
    #[error("a component type of {0}")]
    ComponentType(u32),
    #[error("a primitive mode of {0}")]
    PrimitiveMode(u32),
    #[error("a texture wrapped at its edge by {0}")]
    Wrap(u32),
    #[error("an image coded as none of PNG, JPEG, WebP, DDS, KTX2 and Aseprite")]
    ImageCoding,
    #[error("a DDS file in DXGI format {0}")]
    DdsFormat(u32),
    #[error("a DDS file that is not one flat picture")]
    DdsShape,
    #[error("a KTX2 file in Vulkan format {0}")]
    Ktx2Format(u32),
    #[error("a KTX2 file that is not one flat picture")]
    Ktx2Shape,
    #[error("a KTX2 file packed by scheme {0}")]
    Ktx2Packing(u32),
    #[error("a KTX2 file in a form of Basis Universal that is neither ETC1S nor UASTC")]
    Ktx2Basis,
    #[error("a KTX2 file that keeps two channels where its colours would be")]
    Ktx2Channels,
    #[error("a KTX2 file that asks to be turned over or to have its channels exchanged")]
    Ktx2Laying,
    #[error("a texture of two channels where a picture is wanted")]
    TwoChannelsAsAPicture,
    #[error("a WebP file of more than one frame")]
    MovingWebp,
    #[error("a file of Aseprite of {bits} bits a pixel")]
    AsepriteDepth { bits: u16 },
    #[error("a file of Aseprite whose pixels are {wide} by {high} and not square")]
    AsepritePixels { wide: u8, high: u8 },
    #[error(
        "a file of Aseprite whose {frames} frames of {wide} x {high} fit no sheet of 32 by 32 frames"
    )]
    AsepriteFrames { frames: u32, wide: u32, high: u32 },
    #[error("a file of Aseprite with a layer mixed by mode {mode}")]
    AsepriteBlend { mode: u16 },
    #[error("a file of Aseprite with a layer of kind {kind}")]
    AsepriteLayer { kind: u16 },
    #[error("a file of Aseprite with a cel of kind {kind}")]
    AsepriteCel { kind: u16 },
    #[error("a file of Aseprite with tiles of {bits} bits")]
    AsepriteTiles { bits: u16 },
    #[error("a file of Aseprite whose layer {layer} holds tiles and pixels where it may not")]
    AsepriteCelOfAnotherLayer { layer: usize },
    #[error("a file of Aseprite whose tileset {tileset} is in another file")]
    AsepriteTilesElsewhere { tileset: u32 },
    #[error("a file of Aseprite with a tag that goes way {way}")]
    AsepriteWay { way: u8 },
    #[error("a picture of the sky coded as neither Radiance HDR nor OpenEXR")]
    SkyCoding,
    #[error("a Radiance HDR file whose light is told in other parts than red, green and blue")]
    RadianceColours,
    #[error("a Radiance HDR file laid down in columns")]
    RadianceLaying,
    #[error("an OpenEXR file with no layer of red, green and blue or of grey, each at every pixel")]
    ExrChannels,
    #[error("an OpenEXR file of the six sides of a cube")]
    ExrCube,
    #[error("an OpenEXR file whose tiles hold too much of the sky to be read a few at a time")]
    ExrTiles,
    #[error("a link to somewhere else than a file or inline data")]
    Link,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} could not be read", path.display())]
    Reading {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be written", path.display())]
    Writing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be removed", path.display())]
    Removing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} does not look like a library of what laurus cooked", path.display())]
    NotALibrary { path: PathBuf },
    #[error("{} holds {bytes} bytes, more than the {most} read at once", path.display())]
    TooLarge {
        path: PathBuf,
        bytes: u64,
        most: u64,
    },
    #[error("the path {} leads out of the folder it is read from", path.display())]
    LeavesTheFolder { path: PathBuf },
    #[error("{} is not a glTF document", path.display())]
    NotGltf {
        path: PathBuf,
        #[source]
        source: Box<serde_json::Error>,
    },
    #[error("the binary glTF container is cut short or of another version")]
    NotAContainer,
    #[error("the document needs {0}, which is not supported")]
    Unsupported(Unsupported),
    #[error("the document cannot be read without the extension {name}, which is not supported")]
    NeedsExtension { name: String },
    #[error("the document names {part:?} {index}, which it does not hold")]
    Missing { part: Part, index: usize },
    #[error("{part:?} {index} reaches past the bytes it is cut from")]
    PastTheEnd { part: Part, index: usize },
    #[error("accessor {accessor} of {count} elements is told of element {element}")]
    NoSuchElement {
        accessor: usize,
        element: u32,
        count: usize,
    },
    #[error("buffer view {index} is compressed and does not unpack into what it says it holds")]
    DamagedView { index: usize },
    #[error("buffer view {view} holds a compressed mesh that cannot be unpacked")]
    DamagedMesh {
        view: usize,
        #[source]
        source: DracoError,
    },
    #[error("accessor {accessor} is unpacked out of compressed meshes in two ways")]
    UnfoldedTwice { accessor: usize },
    #[error("{part:?} {index} holds a number that is not finite")]
    NotFinite { part: Part, index: usize },
    #[error("mesh {mesh} has attributes of different lengths, or none for its positions")]
    UnevenMesh { mesh: usize },
    #[error("mesh {mesh} is held by {wanted} joints, and skin {skin} has {held}")]
    TooFewJoints {
        mesh: usize,
        skin: usize,
        wanted: usize,
        held: usize,
    },
    #[error("clip {clip} has keys out of order, or not one for every moment")]
    UnevenClip { clip: usize },
    #[error(
        "a channel of a clip, read by sampler {sampler}, is moved by a pointer it does not tell"
    )]
    PointsNowhere { sampler: usize },
    #[error("the instances of node {node} are told of by attributes of different lengths")]
    UnevenInstances { node: usize },
    #[error("the instances of node {node} bring the document past the {most} placings it may make")]
    TooManyInstances { node: usize, most: usize },
    #[error("a mesh index names corner {corner} of {corners}")]
    IndexPastTheEnd { corner: u32, corners: u32 },
    #[error("node {node} has more than one parent, or is its own")]
    TangledNodes { node: usize },
    #[error("line {line} of the OBJ file holds {why}")]
    MisspeltObj { line: u64, why: Misspelt },
    #[error("an FBX file of version {}.{} is not read; one of 5.8 to 6.1 or of 7.1 to 7.7 is", version / 1000, version % 1000 / 100)]
    FbxOfVersion { version: u32 },
    #[error("the FBX file is garbled: {why:?}")]
    GarbledFbx { why: fbx_rs::syntax::Error },
    #[error("the scene of the FBX file does not hold together")]
    BrokenFbx {
        #[source]
        source: fbx_rs::Error,
    },
    #[error("{} has no face that could be shown", path.display())]
    HoldsNoFace { path: PathBuf },
    #[error("everything in {} was left out by what was asked of it", path.display())]
    AllLeftOut { path: PathBuf },
    #[error("line {line} of the table holds {why}")]
    GarbledTable { line: u32, why: Garbled },
    #[error("line {line} of what a lamp was measured to give holds {why}")]
    MisprintedPhotometry { line: u32, why: Misprint },
    #[error("a picture coded as {coded:?} is damaged")]
    DamagedPicture { coded: Coded },
    #[error("a file of Aseprite {why}")]
    AmissInAseprite { why: Amiss },
    #[error("a loose sheet of more than {most} frames")]
    LooseSheetOfTooManyFrames { most: usize },
    #[error("a loose sheet of more than {most} parts that do not touch")]
    LooseSheetOfTooManyParts { most: usize },
    #[error("a loose sheet whose {frames} frames of {wide} x {high} fit no even sheet")]
    LooseSheetTooLarge { frames: usize, wide: u32, high: u32 },
    #[error(
        "a picture of {own:?} texels cannot be cut as the colour of a loose sheet, which is of {of_the_colour:?}"
    )]
    LooseSheetOfAnotherSize {
        of_the_colour: [u32; 2],
        own: [u32; 2],
    },
    #[error("a picture stored in blocks cannot be a loose sheet or follow one")]
    LooseSheetInBlocks,
    #[error("a picture of {width} x {height} is empty or too large")]
    PictureSize { width: u32, height: u32 },
    #[error("the picture of a sky is {width} texels across, and at most {most} are read")]
    SkyTooWide { width: u32, most: u32 },
    #[error(
        "a picture of {width} x {height} is no whole sky, which is twice as wide as it is high"
    )]
    NotAWholeSky { width: u32, height: u32 },
    #[error(
        "holes of {holes:?} samples cannot be cut into heights of {heights:?}; both are of as many"
    )]
    HolesOfAnotherSize { holes: [u32; 2], heights: [u32; 2] },
    #[error("a picture of {size:?} cannot be joined with one of {others:?}")]
    UnevenPictures { size: [u32; 2], others: [u32; 2] },
    #[error("{} is not something laurus stored", path.display())]
    NotStored { path: PathBuf },
    #[error("{} holds a {held:?}, not a {wanted:?}", path.display())]
    OfAnotherKind {
        path: PathBuf,
        held: Kind,
        wanted: Kind,
    },
    #[error("{} was stored by a newer laurus, as version {held} where {known} is known", path.display())]
    FromTheFuture {
        path: PathBuf,
        held: u32,
        known: u32,
    },
    #[error("{} is damaged", path.display())]
    Damaged { path: PathBuf },
    #[error("a stored thing of kind {kind:?} is cut short or says what it cannot hold")]
    Unreadable { kind: Kind },
    #[error("what is done to files as they are brought in is not the text it should be written in")]
    NotRules {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("this does not begin as what is done to files as they are brought in")]
    NotNamedAsRules,
    #[error(
        "what is done to files as they are brought in was written by a newer laurus, as version {held} where {known} is known"
    )]
    RulesFromTheFuture { held: u32, known: u32 },
    #[error("the figure is not the text it should be written in")]
    NotAFigure {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("the figure could not be written as text")]
    UnwrittenFigure {
        #[source]
        source: Box<toml::ser::Error>,
    },
    #[error("this does not begin as a figure")]
    NotNamedAsAFigure,
    #[error("the figure was written by a newer laurus, as version {held} where {known} is known")]
    FigureFromTheFuture { held: u32, known: u32 },
    #[error("a figure with {why}")]
    Misdrawn { why: Misdrawn },
    #[error("the model cannot be cut into pieces")]
    Uncut(#[source] Uncut),
    #[error("the work was given up before it was done")]
    GivenUp,
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
