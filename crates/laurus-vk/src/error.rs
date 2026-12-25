use std::{
    ffi::{CStr, CString},
    fmt, io,
    path::PathBuf,
};

use ash::vk;
use laurus_platform::Size;

use crate::{
    brand::Brand,
    graph::Misdeclared,
    require::{Feature, Missing},
    shader::Stage,
    version::Version,
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the Vulkan loader could not be loaded")]
    LoaderMissing {
        #[source]
        source: Box<ash::LoadingError>,
    },
    #[error("the Vulkan loader offers {found}, and laurus needs {needed}")]
    LoaderTooOld { found: Version, needed: Version },
    #[error("the Vulkan validation layer is not installed")]
    ValidationMissing,
    #[error("Vulkan failed while {op}")]
    Vulkan {
        op: Op,
        #[source]
        source: vk::Result,
    },
    #[error("compiled pipelines could not be kept in {}", path.display())]
    KeepingPipelines {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no thread could be started to compile pipelines on")]
    NoThreadToCompileOn {
        #[source]
        source: io::Error,
    },
    #[error("the Vulkan loader does not offer {}", name.to_string_lossy())]
    InstanceExtensionMissing { name: &'static CStr },
    #[error("no Vulkan device here can run laurus{refused}")]
    NoAdequateDevice { refused: Refusals },
    #[error("the window is of no kind a Vulkan surface can be made from")]
    WindowNotKnown,
    #[error("the window was closed before a surface could be made from it")]
    WindowGone,
    #[error("the surface and what it was used with come from different Vulkan instances")]
    OfAnotherInstance,
    #[error("the device was not opened to present to this window, and cannot")]
    DeviceCannotPresentHere,
    #[error("the window offers no pixel format laurus can present in")]
    NoPresentableFormat,
    #[error("a swapchain of {width} by {height} pixels has nothing to present into")]
    EmptySwapchain { width: u32, height: u32 },
    #[error(
        "the program has no entry point {} for the {stage:?} stage",
        name.to_string_lossy()
    )]
    EntryNotInTheProgram { name: &'static CStr, stage: Stage },
    #[error("the program binds an array at {binding} of set {set}, which nothing here fills")]
    BindsMoreThanOne { set: u32, binding: u32 },
    #[error("a pass binds nothing to {binding} of set {set}, which {program} reads")]
    NothingBound {
        program: &'static str,
        set: u32,
        binding: u32,
    },
    #[error("a pass binds something twice, or where its program has no {binding} in set {set}")]
    NotBoundHere { set: u32, binding: u32 },
    #[error("a pass binds to {binding} of set {set} what its program does not declare there")]
    BoundAsAnotherKind { set: u32, binding: u32 },
    #[error(
        "a pass computes over {width} by {height}, which is nothing or more than the device takes"
    )]
    NotComputedOver { width: u32, height: u32 },
    #[error("a shader is called by the number {number}, past all a table has room for")]
    CalledByTooGreatANumber { number: u32 },
    #[error("a pass that launches rays is given how far to go by the device")]
    LaunchedAsWritten,
    #[error("a graph bends what is drawn in one pass, and this one was given another")]
    BentTwice,
    #[error("a mesh is bent into less room than its corners take")]
    BentIntoTooLittle,
    #[error("the pipeline was made for another pixel format than the swapchain now has")]
    PipelineOfAnotherFormat,
    #[error("the pipeline is pushed {wanted} bytes of constants, and {given} were given")]
    PushedBytesDiffer { given: usize, wanted: u32 },
    #[error("a picture of {width} by {height} pixels has nothing to draw into")]
    EmptyPicture { width: u32, height: u32 },
    #[error("a picture of {width} by {height} pixels is larger than the {most} the device draws")]
    PictureTooLarge { width: u32, height: u32, most: u32 },
    #[error("records of no bytes were asked for")]
    NoRecords,
    #[error("a pass of the graph {why}")]
    Misdeclared { why: Misdeclared },
    #[error("{passes} passes of the graph each wait for another of them to run first")]
    PassesWaitOnEachOther { passes: usize },
    #[error("the graph was lent a frame to present and draws nothing into it")]
    NothingDrawnIntoTheFrame,
    #[error("a frame lent to a graph is presented, and cannot be read back")]
    FrameNotRead,
    #[error("a frame lent to a graph is drawn into, and no shader can store into it")]
    FrameOnlyDrawnInto,
    #[error("two things are kept in one place for the next graph")]
    KeptTwice,
    #[error("a picture that stays is used in ways it was not made for")]
    StaysForOtherUses,
    #[error("a pass that rasterizes nothing was told to draw")]
    DrawsNothing,
    #[error("a pass draws into pictures of other sizes, formats or number than its pipeline does")]
    DrawsIntoOthers,
    #[error("a draw reads {indices} indices from {first_index}, past the end of its heap")]
    IndicesPastTheEnd { first_index: u32, indices: u32 },
    #[error("a pass draws up to {most} draws from {first} and the records hold {holds}")]
    MoreIsDrawnThanWasWritten { first: u32, most: u32, holds: u64 },
    #[error("a pass draws as many as number {at} of its counts says and the records hold {holds}")]
    CountedPastTheEnd { at: u32, holds: u64 },
    #[error("a pass runs as many groups as number {at} of its records says and they hold {holds}")]
    DispatchedPastTheEnd { at: u32, holds: u64 },
    #[error("a pass is told twice what it draws")]
    CountedTwice,
    #[error("a pass draws up to {most} draws at once and the device draws {limit}")]
    MoreIsCountedThanIsDrawnAtOnce { most: u32, limit: u32 },
    #[error("a structure is built of {count} instances and the records hold {holds}")]
    MoreStandThanWereWritten { count: u32, holds: u64 },
    #[error("a graph reads something that is still being loaded")]
    NotLoadedYet,
    #[error("a heap of {bytes} bytes is nothing or more than the {most} a shader reads at once")]
    HeapOfNoSize { bytes: u64, most: u64 },
    #[error("a heap has no stretch of {wanted} bytes left, of {free} free")]
    HeapFull { wanted: u64, free: u64 },
    #[error("{width} by {height} pixels in {levels} levels is no texture")]
    NotATexture {
        width: u32,
        height: u32,
        levels: u32,
    },
    #[error("level {level} of a texture is {wanted} bytes, and {given} were given")]
    LevelBytesDiffer { level: u32, given: u64, wanted: u64 },
    #[error("the device holds no more than {most} textures at once")]
    TooManyTextures { most: u32 },
    #[error("vertices and indices that make no whole triangle were given to be traced")]
    NoTriangles,
    #[error("an instance is numbered {number}, more than a ray reports")]
    InstanceNumberTooLarge { number: u32 },
    #[error("the graph names a pipeline or a frame of another device than the one it runs on")]
    OfAnotherDevice,
    #[error("the device has no memory {wanted} that fits")]
    NoMemoryOfTheKind { wanted: Memory },
    #[error("{bytes} bytes do not fit at {at} of the memory they share")]
    LaidWhereItDoesNotFit { at: u64, bytes: u64 },
    #[error("the buffer's memory is on the device, where the host cannot reach it")]
    NotSeenByTheHost,
    #[error("{bytes} bytes were written at {at}, past the end of the buffer")]
    WrittenPastTheEnd { at: u64, bytes: usize },
    #[error("{bytes} bytes were written at {at}, and a ledger is written in whole words")]
    WrittenApartFromAWord { at: u64, bytes: usize },
    #[error("the device does not do all that {brand} asks of it")]
    DeviceCannotUpscale { brand: Brand },
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[error("{brand} could not be loaded")]
    UpscalerNotLoaded {
        brand: Brand,
        #[source]
        source: Box<laurus_pe::Error>,
    },
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[error("the thread could not be made ready for an upscaler")]
    UpscalerNotEntered {
        #[source]
        source: laurus_pe::ThreadError,
    },
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[error("AMD's FSR could not be given the functions of the device")]
    UpscalerNotBridged {
        #[source]
        source: &'static laurus_pe::VulkanError,
    },
    #[error("{brand} has no function {function}")]
    UpscalerLacks {
        brand: Brand,
        function: &'static str,
    },
    #[error("{brand} asks for the extension {name:?}, which the device was not opened with")]
    UpscalerWantsAnExtension { brand: Brand, name: CString },
    #[error("{brand} asks for the feature {feature}, which the device was not opened with")]
    UpscalerWantsAFeature { brand: Brand, feature: Feature },
    #[error(
        "{brand} asks for features in a structure of type {structure} that laurus does not know"
    )]
    UpscalerWantsAStructure { brand: Brand, structure: i32 },
    #[error("{brand} asks for features in more structures than laurus reads")]
    UpscalerWantsEndlessly { brand: Brand },
    #[error("NVIDIA's NGX, which its driver brings, could not be loaded")]
    DriverWithoutNgx,
    #[error("NVIDIA's DLSS does not run here: {unfit}")]
    NotFitForDlss { unfit: Unfit },
    #[error("NVIDIA's DLSS needs a driver of {major}.{minor} or newer")]
    DriverTooOldForDlss { major: u32, minor: u32 },
    #[error("{brand} cannot be told of {}, whose name is not written in Unicode", folder.display())]
    FolderNotWrittenInUnicode { brand: Brand, folder: PathBuf },
    #[error("{} was loaded in the place of the {brand} that was taken in", path.display())]
    AnotherLibraryInItsPlace { brand: Brand, path: PathBuf },
    #[error("AMD's FSR offers this device no version that upscales by what it has learned")]
    NoUpscalerThatLearned,
    #[error("AMD's FSR offers this device no frame generation")]
    NoGenerator,
    #[error("AMD's FSR frame generation {version} is refused on this device: {crash}")]
    GenerationRefused { version: String, crash: Crash },
    #[error("{brand} answered {code} while {call}")]
    UpscalerFailed { brand: Brand, call: Call, code: i64 },
    #[error(
        "{brand} does not make {}x{} pixels of {}x{}",
        shown.width, shown.height, rendered.width, rendered.height
    )]
    UpscaledTooFar {
        brand: Brand,
        rendered: Size,
        shown: Size,
    },
    #[error("its pictures are not decoded by this card: {why}")]
    FilmNotDecodedHere { why: Undecoded },
    #[error("a picture of a film {why}")]
    FilmMisdescribed { why: Misdescribed },
    #[error("a graph upscales pictures of other formats or sizes than an upscaler takes")]
    NotUpscaledFrom,
    #[error("a graph generates a frame from pictures of other formats or sizes than it takes")]
    NotGeneratedFrom,
    #[error(
        "a frame of {}x{} is generated by what was made for {}x{}",
        shown.width, shown.height, made_for.width, made_for.height
    )]
    GeneratedAtAnotherSize { shown: Size, made_for: Size },
    #[error(
        "{}x{} pixels are upscaled to {}x{} by what was made for {}x{}",
        rendered.width, rendered.height, shown.width, shown.height, most.width, most.height
    )]
    UpscaledPastItsSize {
        rendered: Size,
        shown: Size,
        most: Size,
    },
}

impl Error {
    pub const fn lost_while(op: Op) -> Self {
        Self::Vulkan {
            op,
            source: vk::Result::ERROR_DEVICE_LOST,
        }
    }

    pub const fn is_device_lost(&self) -> bool {
        matches!(
            self,
            Self::Vulkan {
                source: vk::Result::ERROR_DEVICE_LOST,
                ..
            }
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    AskingForVersions,
    AskingWhatItNeeds,
    CreatingAContext,
    AskingForSizes,
    Initialising,
    Upscaling,
    ConfiguringAGeneration,
    PreparingAGeneration,
    Generating,
}

impl Call {
    pub(crate) fn failed(self, brand: Brand) -> impl FnOnce(i64) -> Error {
        move |code| Error::UpscalerFailed {
            brand,
            call: self,
            code,
        }
    }
}

impl fmt::Display for Call {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AskingForVersions => "asked for its versions",
            Self::AskingWhatItNeeds => "asked what it needs of the device",
            Self::CreatingAContext => "being made ready",
            Self::AskingForSizes => "asked what sizes it takes",
            Self::Initialising => "being made ready for a size",
            Self::Upscaling => "upscaling a frame",
            Self::ConfiguringAGeneration => "told of the frame to generate",
            Self::PreparingAGeneration => "handed the depth and motion of a frame",
            Self::Generating => "generating a frame",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Card,
    Driver,
    System,
    Vulkan,
}

impl Unfit {
    pub(crate) const fn told_by(bits: u32) -> Option<Self> {
        const DRIVER: u32 = 1 << 1;
        const CARD: u32 = 1 << 2;
        const SYSTEM: u32 = 1 << 3;
        const NOT_MADE: u32 = 1 << 4;

        if bits & CARD != 0 {
            Some(Self::Card)
        } else if bits & DRIVER != 0 {
            Some(Self::Driver)
        } else if bits & SYSTEM != 0 {
            Some(Self::System)
        } else if bits & NOT_MADE != 0 {
            Some(Self::Vulkan)
        } else {
            None
        }
    }
}

impl fmt::Display for Unfit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Card => "the card is not one it runs on",
            Self::Driver => "the driver is too old",
            Self::System => "the system is too old",
            Self::Vulkan => "it is not made for Vulkan here",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undecoded {
    Device,
    Depth { bits: u32 },
    Subsampling,
    Kind,
    Size { width: u32, height: u32 },
    Slots { offered: u32 },
    Together,
    Laid,
}

impl fmt::Display for Undecoded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device => formatter.write_str("it decodes no AV1 through Vulkan"),
            Self::Depth { bits } => write!(formatter, "it takes no samples of {bits} bits"),
            Self::Subsampling => formatter.write_str("their colour is not halved both ways"),
            Self::Kind => formatter.write_str("it does not take what they are coded with"),

            Self::Size { width, height } => {
                write!(formatter, "it takes none of {width} by {height}")
            }

            Self::Slots { offered } => {
                write!(
                    formatter,
                    "it keeps {offered} pictures to refer to, too few"
                )
            }

            Self::Together => {
                formatter.write_str("it writes what is shown over what is referred to")
            }

            Self::Laid => formatter.write_str("it writes them in no format that is read here"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misdescribed {
    Sized { width: u32, height: u32 },
    Tiled,
    Bytes,
    Referring { name: usize },
    Grained,
    Moded,
}

impl fmt::Display for Misdescribed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sized { width, height } => {
                write!(
                    formatter,
                    "is {width} by {height}, which its decoder does not take"
                )
            }

            Self::Tiled => formatter.write_str("is not covered by its tiles"),
            Self::Bytes => formatter.write_str("has tiles that lie outside its bytes"),

            Self::Referring { name } => {
                write!(
                    formatter,
                    "refers by its name {name} to what was not decoded"
                )
            }

            Self::Grained => formatter.write_str("has more points of film grain than there are"),
            Self::Moded => formatter.write_str("is in a mode there is none of"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crash {
    RadvOnHalfFloatImages,
}

impl fmt::Display for Crash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::RadvOnHalfFloatImages => {
                "Mesa's RADV crashes making its pipelines, which declare storage images of 16-bit floats"
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    OnTheDevice,
    OnTheDeviceWrittenByTheHost,
    WrittenByTheHost,
    ReadByTheHost,
}

impl Memory {
    pub(crate) fn in_order_of_preference(self) -> Vec<vk::MemoryPropertyFlags> {
        let seen = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;

        match self {
            Self::OnTheDevice => vec![vk::MemoryPropertyFlags::DEVICE_LOCAL],

            Self::OnTheDeviceWrittenByTheHost => {
                vec![seen | vk::MemoryPropertyFlags::DEVICE_LOCAL, seen]
            }

            Self::WrittenByTheHost => vec![seen],
            Self::ReadByTheHost => vec![seen | vk::MemoryPropertyFlags::HOST_CACHED, seen],
        }
    }

    pub(crate) const fn is_seen_by_the_host(self) -> bool {
        !matches!(self, Self::OnTheDevice)
    }
}

impl fmt::Display for Memory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OnTheDevice => "on the device",
            Self::OnTheDeviceWrittenByTheHost => "on the device the host can write",
            Self::WrittenByTheHost => "the host can write",
            Self::ReadByTheHost => "the host can read",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    ReadingTheLoaderVersion,
    ListingLayers,
    ListingInstanceExtensions,
    CreatingTheInstance,
    ListeningForValidation,
    ListingDevices,
    ListingDeviceExtensions,
    CreatingTheDevice,
    WaitingForTheDevice,
    CreatingTheSurface,
    AskingWhetherTheDevicePresents,
    ReadingWhatTheSurfaceOffers,
    CreatingTheSwapchain,
    ListingTheSwapchainImages,
    CreatingAnImageView,
    CreatingASemaphore,
    CreatingACommandPool,
    CreatingAQueryPool,
    ReadingAQueryPool,
    AllocatingCommandBuffers,
    AcquiringAnImage,
    WaitingForAFrame,
    RecordingCommands,
    Submitting,
    Presenting,
    WaitingForAPresent,
    SettingTheLatencyMode,
    SleepingBeforeInput,
    CreatingADescriptorSetLayout,
    CreatingADescriptorPool,
    AllocatingDescriptorSets,
    CreatingASampler,
    CreatingAPipelineLayout,
    CreatingAPipeline,
    AskingForAShader,
    CreatingAPipelineCache,
    ReadingAPipelineCache,
    CreatingAnImage,
    CreatingABuffer,
    AllocatingMemory,
    CreatingAStructure,
    ReadingCompactedSizes,
    BindingMemory,
    MappingMemory,
    AskingWhatIsDecoded,
    CreatingAVideoSession,
}

impl fmt::Display for Op {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ReadingTheLoaderVersion => "reading the loader's version",
            Self::ListingLayers => "listing the layers",
            Self::ListingInstanceExtensions => "listing the instance's extensions",
            Self::CreatingTheInstance => "creating the instance",
            Self::ListeningForValidation => "listening for validation messages",
            Self::ListingDevices => "listing the devices",
            Self::ListingDeviceExtensions => "listing a device's extensions",
            Self::CreatingTheDevice => "creating the device",
            Self::WaitingForTheDevice => "waiting for the device to finish",
            Self::CreatingTheSurface => "creating the surface",

            Self::AskingWhetherTheDevicePresents => {
                "asking whether the device presents to the surface"
            }

            Self::ReadingWhatTheSurfaceOffers => "reading what the surface offers",
            Self::CreatingTheSwapchain => "creating the swapchain",
            Self::ListingTheSwapchainImages => "listing the swapchain's images",
            Self::CreatingAnImageView => "creating an image view",
            Self::CreatingASemaphore => "creating a semaphore",
            Self::CreatingACommandPool => "creating a command pool",
            Self::CreatingAQueryPool => "creating a query pool",
            Self::ReadingAQueryPool => "reading a query pool",
            Self::AllocatingCommandBuffers => "allocating command buffers",
            Self::AcquiringAnImage => "acquiring a swapchain image",
            Self::WaitingForAFrame => "waiting for an earlier frame to finish",
            Self::RecordingCommands => "recording commands",
            Self::Submitting => "submitting commands",
            Self::Presenting => "presenting",
            Self::WaitingForAPresent => "waiting for a frame to be shown",
            Self::SettingTheLatencyMode => "telling the driver how to keep latency low",
            Self::SleepingBeforeInput => "waiting before input is read",
            Self::CreatingADescriptorSetLayout => "creating a descriptor set layout",
            Self::CreatingADescriptorPool => "creating a descriptor pool",
            Self::AllocatingDescriptorSets => "allocating descriptor sets",
            Self::CreatingASampler => "creating a sampler",
            Self::CreatingAPipelineLayout => "creating a pipeline layout",
            Self::CreatingAPipeline => "creating a pipeline",
            Self::AskingForAShader => "asking a pipeline for its shaders",
            Self::CreatingAPipelineCache => "taking in compiled pipelines",
            Self::ReadingAPipelineCache => "reading back compiled pipelines",
            Self::CreatingAnImage => "creating an image",
            Self::CreatingABuffer => "creating a buffer",
            Self::CreatingAStructure => "creating an acceleration structure",
            Self::ReadingCompactedSizes => "reading the sizes of compacted structures",
            Self::AllocatingMemory => "allocating memory",
            Self::BindingMemory => "binding memory",
            Self::MappingMemory => "mapping memory",
            Self::AskingWhatIsDecoded => "asking what videos are decoded",
            Self::CreatingAVideoSession => "creating a video session",
        })
    }
}

impl Op {
    pub(crate) fn failed(self) -> impl FnOnce(vk::Result) -> Error {
        move |source| Error::Vulkan { op: self, source }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub name: String,
    pub missing: Vec<Missing>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusals(pub Vec<Refused>);

impl fmt::Display for Refusals {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return formatter.write_str(": none was found");
        }

        for refused in &self.0 {
            write!(formatter, "\n  {} lacks ", refused.name)?;

            for (index, missing) in refused.missing.iter().enumerate() {
                let separator = if index == 0 { "" } else { ", " };

                write!(formatter, "{separator}{missing}")?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, Refusals, Refused};
    use crate::{
        require::{Feature, Missing},
        version::Version,
    };

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }

    #[test]
    fn a_machine_with_no_device_is_told_none_was_found() {
        let error = Error::NoAdequateDevice {
            refused: Refusals::default(),
        };

        assert_eq!(
            error.to_string(),
            "no Vulkan device here can run laurus: none was found"
        );
    }

    #[test]
    fn every_refused_device_is_listed_with_all_it_lacks() {
        let error = Error::NoAdequateDevice {
            refused: Refusals(vec![
                Refused {
                    name: "An older card".to_owned(),
                    missing: vec![
                        Missing::Version {
                            found: Version::new(1, 3, 0),
                        },
                        Missing::Feature(Feature::RayQuery),
                    ],
                },
                Refused {
                    name: "A software rasterizer".to_owned(),
                    missing: vec![Missing::Feature(Feature::AccelerationStructure)],
                },
            ]),
        };

        assert_eq!(
            error.to_string(),
            "no Vulkan device here can run laurus\n  An older card lacks Vulkan 1.4.0 (it offers 1.3.0), the feature \
             rayQuery\n  A software rasterizer lacks the feature accelerationStructure"
        );
    }
}
