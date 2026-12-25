use std::{ffi::CStr, sync::Arc};

use ash::vk;
use laurus_platform::Size;

use crate::{
    binding::Laid,
    compiling::Compiling,
    device::{self, Device},
    error::{Error, Op, Result},
    format::Format,
    graph::{BYTES_OF_A_COUNT, BYTES_OF_A_WRITTEN_DRAW, Clip, Counted, Draw, Flat, IndicesIn},
    heap::Heap,
    launch::{self, Regions, Table},
    shader::{Entry, Program, Stage, Words},
};

const CORNERS_OF_ONE_TRIANGLE_OVER_THE_PICTURE: u32 = 3;
const THICKNESS_OF_A_LINE: f32 = 1.0;

pub struct Canvas {
    format: vk::Format,
    compiling: Compiling,
    device: Arc<device::Shared>,
}

impl Canvas {
    pub fn of_pictures(device: &Device, format: Format) -> Self {
        Self::of(format.in_vulkan(), device.shared()).compiling_as_on(device)
    }

    pub(crate) fn of(format: vk::Format, device: &Arc<device::Shared>) -> Self {
        Self {
            format,
            compiling: Compiling::AtOnce,
            device: Arc::clone(device),
        }
    }

    #[must_use]
    pub fn compiling_as_on(self, device: &Device) -> Self {
        Self {
            compiling: device.compiles().clone(),
            ..self
        }
    }

    #[must_use]
    pub fn compiling_once_used(&self) -> Self {
        Self {
            format: self.format,
            compiling: Compiling::OnceUsed,
            device: Arc::clone(&self.device),
        }
    }
}

pub struct Pipeline {
    laid: Arc<Laid>,
    format: vk::Format,
}

pub struct Raster {
    laid: Arc<Laid>,
    formats: Vec<vk::Format>,
    depth: vk::Format,
}

pub struct Compute {
    laid: Arc<Laid>,
    group: [u32; 3],
}

pub struct Made {
    pub raw: vk::Pipeline,
    pub table: Option<Table>,
}

impl Made {
    const fn alone(raw: vk::Pipeline) -> Self {
        Self { raw, table: None }
    }
}

pub enum Recipe {
    Drawn {
        names: [&'static CStr; 2],
        formats: Vec<vk::Format>,
        depth: vk::Format,
        blending: Blending,
    },
    Computed {
        name: &'static CStr,
        stage: Stage,
        switches: Switches,
    },
    Launched {
        name: &'static CStr,
        switches: Switches,
    },
    Called {
        name: &'static CStr,
    },
    Linked {
        launched: Arc<Laid>,
        called: Vec<(u32, Arc<Laid>)>,
    },
}

const ON: [u8; size_of::<vk::Bool32>()] = vk::TRUE.to_ne_bytes();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switches(u32);

impl Switches {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn on(constant: u32) -> Self {
        assert!(constant < u32::BITS);

        Self(1 << constant)
    }

    #[must_use]
    pub const fn and(self, others: Self) -> Self {
        Self(self.0 | others.0)
    }

    fn constants(self) -> impl Iterator<Item = u32> {
        (0..u32::BITS).filter(move |constant| self.0 & 1 << constant != 0)
    }

    pub fn entries(self) -> Vec<vk::SpecializationMapEntry> {
        self.constants()
            .map(|constant| {
                vk::SpecializationMapEntry::default()
                    .constant_id(constant)
                    .offset(0)
                    .size(ON.len())
            })
            .collect()
    }
}

pub fn specializing(switched: &[vk::SpecializationMapEntry]) -> vk::SpecializationInfo<'_> {
    vk::SpecializationInfo::default()
        .map_entries(switched)
        .data(&ON)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Blending {
    Replaces,
    LaysOver,
}

impl Blending {
    fn of_one_picture(self) -> vk::PipelineColorBlendAttachmentState {
        let written = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA);

        match self {
            Self::Replaces => written,

            Self::LaysOver => written
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::ONE)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD),
        }
    }
}

fn drawing_entries(
    program: &Program,
    vertex: &Entry,
    fragment: &Entry,
) -> Result<[&'static CStr; 2]> {
    let vertex = program
        .entry_of(vertex, Stage::Vertex)
        .ok_or_else(|| not_in_the_program(vertex))?;
    let fragment = program
        .entry_of(fragment, Stage::Fragment)
        .ok_or_else(|| not_in_the_program(fragment))?;

    Ok([vertex, fragment])
}

impl Recipe {
    pub const fn bound_at(&self) -> vk::PipelineBindPoint {
        match self {
            Self::Drawn { .. } => vk::PipelineBindPoint::GRAPHICS,
            Self::Computed { .. } => vk::PipelineBindPoint::COMPUTE,

            Self::Launched { .. } | Self::Called { .. } | Self::Linked { .. } => {
                vk::PipelineBindPoint::RAY_TRACING_KHR
            }
        }
    }

    pub fn compiled(&self, laid: &Laid) -> Result<Made> {
        let raw = match self {
            Self::Drawn {
                names,
                formats,
                depth,
                blending,
            } => graphics(laid, *names, (formats, *depth), *blending)?,

            Self::Computed {
                name,
                stage,
                switches,
            } => computing(laid, name, *stage, *switches)?,

            Self::Launched { name, switches } => {
                launch::library(laid, vk::ShaderStageFlags::RAYGEN_KHR, name, *switches)?
            }

            Self::Called { name } => launch::library(
                laid,
                vk::ShaderStageFlags::CALLABLE_KHR,
                name,
                Switches::NONE,
            )?,

            Self::Linked { launched, called } => return launch::linked(laid, launched, called),
        };

        Ok(Made::alone(raw))
    }
}

fn computing(laid: &Laid, name: &CStr, stage: Stage, switches: Switches) -> Result<vk::Pipeline> {
    let device = &laid.device;

    let words = laid.spirv.as_words();
    let mut coded = vk::ShaderModuleCreateInfo::default().code(&words);
    let switched = switches.entries();

    let specialized = specializing(&switched);

    let mut staged = vk::PipelineShaderStageCreateInfo::default()
        .stage(stage.in_vulkan())
        .name(name);

    if switches != Switches::NONE {
        staged = staged.specialization_info(&specialized);
    }

    let asked = [vk::ComputePipelineCreateInfo::default()
        .stage(staged.push_next(&mut coded))
        .layout(laid.layout)];
    let created = unsafe {
        device
            .raw()
            .create_compute_pipelines(device.pipeline_cache(), &asked, None)
    };

    the_one_of(created)
}

pub fn the_one_of(
    created: std::result::Result<Vec<vk::Pipeline>, (Vec<vk::Pipeline>, vk::Result)>,
) -> Result<vk::Pipeline> {
    Ok(created
        .map_err(|(_, source)| source)
        .map_err(Op::CreatingAPipeline.failed())?
        .into_iter()
        .next()
        .unwrap_or_default())
}

fn graphics(
    laid: &Laid,
    names: [&CStr; 2],
    (formats, depth): (&[vk::Format], vk::Format),
    blending: Blending,
) -> Result<vk::Pipeline> {
    let device = &laid.device;

    let words = laid.spirv.as_words();
    let mut coded = [(); 2].map(|()| vk::ShaderModuleCreateInfo::default().code(&words));

    let [vertex, fragment] = &mut coded;

    let stages = [
        (vk::ShaderStageFlags::VERTEX, names[0], vertex),
        (vk::ShaderStageFlags::FRAGMENT, names[1], fragment),
    ]
    .map(|(stage, name, coded)| {
        vk::PipelineShaderStageCreateInfo::default()
            .stage(stage)
            .name(name)
            .push_next(coded)
    });
    let is_depth_tested = depth != vk::Format::UNDEFINED;
    let no_vertices_are_fed = vk::PipelineVertexInputStateCreateInfo::default();
    let assembled = vk::PipelineInputAssemblyStateCreateInfo::default()
        .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewed = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let rasterized = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(THICKNESS_OF_A_LINE);
    let sampled_once = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let nearer_is_greater = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(is_depth_tested)
        .depth_write_enable(is_depth_tested)
        .depth_compare_op(vk::CompareOp::GREATER);
    let written_whole = vec![blending.of_one_picture(); formats.len()];
    let blended = vk::PipelineColorBlendStateCreateInfo::default().attachments(&written_whole);
    let set_each_frame = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&set_each_frame);
    let mut drawn_into = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(formats)
        .depth_attachment_format(depth);

    let asked = [vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&no_vertices_are_fed)
        .input_assembly_state(&assembled)
        .viewport_state(&viewed)
        .rasterization_state(&rasterized)
        .multisample_state(&sampled_once)
        .depth_stencil_state(&nearer_is_greater)
        .color_blend_state(&blended)
        .dynamic_state(&dynamic)
        .layout(laid.layout)
        .push_next(&mut drawn_into)];

    let created = unsafe {
        device
            .raw()
            .create_graphics_pipelines(device.pipeline_cache(), &asked, None)
    };

    the_one_of(created)
}

fn look_at_the_whole(raw: &ash::Device, commands: vk::CommandBuffer, extent: vk::Extent2D) {
    let whole = vk::Rect2D {
        offset: vk::Offset2D::default(),
        extent,
    };
    let viewport = vk::Viewport {
        x: 0.0,
        y: 0.0,
        width: extent.width as f32,
        height: extent.height as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    };

    unsafe {
        raw.cmd_set_viewport(commands, 0, &[viewport]);
        raw.cmd_set_scissor(commands, 0, &[whole]);
    }
}

pub fn clipped(clip: Clip, extent: vk::Extent2D) -> vk::Rect2D {
    let (x, y) = (clip.at[0].min(extent.width), clip.at[1].min(extent.height));

    vk::Rect2D {
        offset: vk::Offset2D {
            x: x.cast_signed(),
            y: y.cast_signed(),
        },
        extent: vk::Extent2D {
            width: clip.size.width.min(extent.width - x),
            height: clip.size.height.min(extent.height - y),
        },
    }
}

pub fn computed_entry(program: &Program, entry: &Entry) -> Result<(&'static CStr, [u32; 3])> {
    let Stage::Compute { group } = entry.stage else {
        return Err(not_in_the_program(entry));
    };
    let name = program
        .entry_of(entry, entry.stage)
        .ok_or_else(|| not_in_the_program(entry))?;

    Ok((name, group))
}

const fn not_in_the_program(entry: &Entry) -> Error {
    Error::EntryNotInTheProgram {
        name: entry.name,
        stage: entry.stage,
    }
}

impl Pipeline {
    pub fn filling(
        canvas: &Canvas,
        program: &Program,
        vertex: &Entry,
        fragment: &Entry,
    ) -> Result<Self> {
        let names = drawing_entries(program, vertex, fragment)?;

        let recipe = Recipe::Drawn {
            names,
            formats: vec![canvas.format],
            depth: vk::Format::UNDEFINED,
            blending: Blending::Replaces,
        };
        let laid = Laid::out(
            &canvas.device,
            program,
            Words::Shipped(program.spirv),
            recipe,
        )?;

        Ok(Self {
            laid: canvas.compiling.takes(laid)?,
            format: canvas.format,
        })
    }

    pub fn fits(&self, canvas: &Canvas) -> bool {
        self.draws_into(canvas.format) && self.laid.is_of(&canvas.device)
    }

    pub(crate) fn draws_into(&self, format: vk::Format) -> bool {
        self.format == format
    }

    pub(crate) fn laid(&self) -> &Laid {
        &self.laid
    }

    pub(crate) fn fill(&self, commands: vk::CommandBuffer, extent: vk::Extent2D) {
        let raw = self.laid.device.raw();

        look_at_the_whole(raw, commands, extent);

        unsafe {
            raw.cmd_draw(commands, CORNERS_OF_ONE_TRIANGLE_OVER_THE_PICTURE, 1, 0, 0);
        }
    }
}

impl Raster {
    pub fn new(
        device: &Device,
        program: &Program,
        [vertex, fragment]: [&Entry; 2],
        onto: &[Format],
        depth: Option<Format>,
    ) -> Result<Self> {
        Self::blending(
            device,
            (program, Words::Shipped(program.spirv)),
            [vertex, fragment],
            onto,
            depth,
            Blending::Replaces,
        )
    }

    pub fn joined(
        device: &Device,
        (program, words): (&Program, &Arc<[u32]>),
        entries: [&Entry; 2],
        onto: &[Format],
        depth: Option<Format>,
    ) -> Result<Self> {
        Self::blending(
            device,
            (program, Words::Joined(Arc::clone(words))),
            entries,
            onto,
            depth,
            Blending::Replaces,
        )
    }

    pub fn laying_over(
        device: &Device,
        program: &Program,
        entries: [&Entry; 2],
        onto: &[Format],
    ) -> Result<Self> {
        Self::blending(
            device,
            (program, Words::Shipped(program.spirv)),
            entries,
            onto,
            None,
            Blending::LaysOver,
        )
    }

    fn blending(
        device: &Device,
        (program, words): (&Program, Words),
        [vertex, fragment]: [&Entry; 2],
        onto: &[Format],
        depth: Option<Format>,
        blending: Blending,
    ) -> Result<Self> {
        let names = drawing_entries(program, vertex, fragment)?;
        let formats: Vec<_> = onto.iter().map(|format| format.in_vulkan()).collect();
        let depth = depth.map_or(vk::Format::UNDEFINED, Format::in_vulkan);

        let recipe = Recipe::Drawn {
            names,
            formats: formats.clone(),
            depth,
            blending,
        };
        let laid = Laid::out(device.shared(), program, words, recipe)?;

        Ok(Self {
            laid: device.compiles().takes(laid)?,
            formats,
            depth,
        })
    }

    pub(crate) fn laid(&self) -> &Laid {
        &self.laid
    }

    pub(crate) fn draws_into(&self, formats: &[vk::Format], depth: vk::Format) -> bool {
        self.formats == formats && self.depth == depth
    }

    pub(crate) fn draw(
        &self,
        commands: vk::CommandBuffer,
        extent: vk::Extent2D,
        (indices, draws): (&Heap, &[Draw]),
        counted: Option<([vk::Buffer; 2], &[Counted])>,
    ) {
        let raw = self.laid.device.raw();

        let binds = |each| {
            self.laid.device.calls().binds_indices(
                commands,
                indices.buffer().raw(),
                indices.bytes(),
                each,
            );
        };

        look_at_the_whole(raw, commands, extent);

        if !draws.is_empty() {
            binds(vk::IndexType::UINT32);
        }

        unsafe {
            for draw in draws {
                raw.cmd_draw_indexed(
                    commands,
                    draw.indices,
                    draw.times,
                    draw.first_index,
                    0,
                    draw.number,
                );
            }
        }

        let counted = counted
            .iter()
            .flat_map(|(buffers, each)| each.iter().map(move |counted| (*buffers, counted)));

        for ([draws, counts], counted) in counted {
            binds(match counted.indices {
                IndicesIn::Words => vk::IndexType::UINT32,
                IndicesIn::HalfWords => vk::IndexType::UINT16,
            });

            unsafe {
                raw.cmd_draw_indexed_indirect_count(
                    commands,
                    draws,
                    u64::from(counted.first) * BYTES_OF_A_WRITTEN_DRAW,
                    counts,
                    u64::from(counted.count_at) * BYTES_OF_A_COUNT,
                    counted.most,
                    BYTES_OF_A_WRITTEN_DRAW as u32,
                );
            }
        }
    }
}

impl Raster {
    pub(crate) fn draw_flat(
        &self,
        commands: vk::CommandBuffer,
        extent: vk::Extent2D,
        draws: &[Flat],
    ) {
        let raw = self.laid.device.raw();

        look_at_the_whole(raw, commands, extent);

        for draw in draws {
            let within = clipped(draw.within, extent);

            if within.extent.width == 0 || within.extent.height == 0 {
                continue;
            }

            unsafe {
                raw.cmd_set_scissor(commands, 0, &[within]);
                raw.cmd_draw(commands, draw.corners, 1, 0, draw.number);
            }
        }
    }
}

impl Compute {
    pub(crate) const fn laid_out(&self) -> &Arc<Laid> {
        &self.laid
    }

    pub fn new(device: &Device, program: &Program, entry: &Entry) -> Result<Self> {
        Self::switched(device, program, entry, Switches::NONE)
    }

    pub fn switched(
        device: &Device,
        program: &Program,
        entry: &Entry,
        switches: Switches,
    ) -> Result<Self> {
        Self::of_words(
            device,
            (program, Words::Shipped(program.spirv)),
            entry,
            switches,
        )
    }

    pub fn joined(
        device: &Device,
        (program, words): (&Program, &Arc<[u32]>),
        entry: &Entry,
        switches: Switches,
    ) -> Result<Self> {
        Self::of_words(
            device,
            (program, Words::Joined(Arc::clone(words))),
            entry,
            switches,
        )
    }

    fn of_words(
        device: &Device,
        (program, words): (&Program, Words),
        entry: &Entry,
        switches: Switches,
    ) -> Result<Self> {
        let (name, group) = computed_entry(program, entry)?;

        let recipe = Recipe::Computed {
            name,
            stage: entry.stage,
            switches,
        };
        let laid = Laid::out(device.shared(), program, words, recipe)?;

        Ok(Self {
            laid: device.compiles().takes(laid)?,
            group,
        })
    }

    pub(crate) const fn launching(laid: Arc<Laid>, group: [u32; 3]) -> Self {
        Self { laid, group }
    }

    pub(crate) fn runs_at(&self) -> vk::PipelineStageFlags2 {
        self.laid.runs_at()
    }

    pub(crate) fn launches(&self) -> bool {
        self.runs_at() == vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR
    }

    pub(crate) fn regions(&self) -> Option<Regions> {
        self.laid.regions()
    }

    pub(crate) fn threads_of(&self, groups: [u32; 2]) -> [u32; 2] {
        [
            groups[0].saturating_mul(self.group[0].max(1)),
            groups[1].saturating_mul(self.group[1].max(1)),
        ]
    }

    pub(crate) fn laid(&self) -> &Laid {
        &self.laid
    }

    pub(crate) fn groups_over(&self, over: Size) -> [u32; 2] {
        [
            over.width.div_ceil(self.group[0].max(1)),
            over.height.div_ceil(self.group[1].max(1)),
        ]
    }
}
