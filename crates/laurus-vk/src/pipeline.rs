use std::{ffi::CStr, sync::Arc};

use ash::vk;
use laurus_platform::Size;

use crate::{
    binding::Laid,
    device::{self, Device},
    error::{Error, Op, Result},
    format::Format,
    graph::{BYTES_OF_A_COUNT, BYTES_OF_A_WRITTEN_DRAW, Clip, Counted, Draw, Flat},
    heap::Heap,
    shader::{Entry, Program, Stage},
};

const CORNERS_OF_ONE_TRIANGLE_OVER_THE_PICTURE: u32 = 3;
const THICKNESS_OF_A_LINE: f32 = 1.0;

pub struct Canvas {
    format: vk::Format,
    device: Arc<device::Shared>,
}

impl Canvas {
    pub fn of_pictures(device: &Device, format: Format) -> Self {
        Self::of(format.in_vulkan(), device.shared())
    }

    pub(crate) fn of(format: vk::Format, device: &Arc<device::Shared>) -> Self {
        Self {
            format,
            device: Arc::clone(device),
        }
    }
}

pub struct Pipeline {
    laid: Laid,
    format: vk::Format,
}

pub struct Raster {
    laid: Laid,
    formats: Vec<vk::Format>,
    depth: vk::Format,
}

pub struct Compute {
    laid: Laid,
    group: [u32; 3],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Blending {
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

struct Module<'a> {
    raw: vk::ShaderModule,
    device: &'a device::Shared,
}

impl Drop for Module<'_> {
    fn drop(&mut self) {
        unsafe { self.device.raw().destroy_shader_module(self.raw, None) };
    }
}

impl<'a> Module<'a> {
    fn of(device: &'a device::Shared, program: &Program) -> Result<Self> {
        let coded = vk::ShaderModuleCreateInfo::default().code(program.spirv);

        Ok(Self {
            raw: unsafe { device.raw().create_shader_module(&coded, None) }
                .map_err(Op::CreatingAShaderModule.failed())?,
            device,
        })
    }
}

impl Module<'_> {
    fn both(
        &self,
        vertex: &'static CStr,
        fragment: &'static CStr,
    ) -> [vk::PipelineShaderStageCreateInfo<'static>; 2] {
        [(Stage::Vertex, vertex), (Stage::Fragment, fragment)].map(|(stage, name)| {
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage.in_vulkan())
                .module(self.raw)
                .name(name)
        })
    }
}

fn drawing_entries(
    program: &Program,
    vertex: &Entry,
    fragment: &Entry,
) -> Result<(&'static CStr, &'static CStr)> {
    let vertex = program
        .entry_of(vertex, Stage::Vertex)
        .ok_or_else(|| not_in_the_program(vertex))?;
    let fragment = program
        .entry_of(fragment, Stage::Fragment)
        .ok_or_else(|| not_in_the_program(fragment))?;

    Ok((vertex, fragment))
}

fn graphics(
    device: &device::Shared,
    stages: &[vk::PipelineShaderStageCreateInfo<'_>],
    layout: vk::PipelineLayout,
    formats: &[vk::Format],
    depth: vk::Format,
    blending: Blending,
) -> Result<vk::Pipeline> {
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
        .stages(stages)
        .vertex_input_state(&no_vertices_are_fed)
        .input_assembly_state(&assembled)
        .viewport_state(&viewed)
        .rasterization_state(&rasterized)
        .multisample_state(&sampled_once)
        .depth_stencil_state(&nearer_is_greater)
        .color_blend_state(&blended)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut drawn_into)];

    let created = unsafe {
        device
            .raw()
            .create_graphics_pipelines(vk::PipelineCache::null(), &asked, None)
    };

    Ok(created
        .map_err(|(_, source)| source)
        .map_err(Op::CreatingAPipeline.failed())?
        .into_iter()
        .next()
        .unwrap_or_default())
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

fn clipped(clip: Clip, extent: vk::Extent2D) -> vk::Rect2D {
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
        let (vertex_name, fragment_name) = drawing_entries(program, vertex, fragment)?;

        let device = &canvas.device;
        let module = Module::of(device, program)?;

        let mut pipeline = Self {
            laid: Laid::out(device, program, vk::PipelineBindPoint::GRAPHICS)?,
            format: canvas.format,
        };

        let stages = module.both(vertex_name, fragment_name);
        let raw = graphics(
            device,
            &stages,
            pipeline.laid.layout,
            &[canvas.format],
            vk::Format::UNDEFINED,
            Blending::Replaces,
        )?;

        pipeline.laid.raw = raw;

        Ok(pipeline)
    }

    pub fn fits(&self, canvas: &Canvas) -> bool {
        self.draws_into(canvas.format) && self.laid.is_of(&canvas.device)
    }

    pub(crate) fn draws_into(&self, format: vk::Format) -> bool {
        self.format == format
    }

    pub(crate) const fn laid(&self) -> &Laid {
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
            program,
            [vertex, fragment],
            onto,
            depth,
            Blending::Replaces,
        )
    }

    pub fn laying_over(
        device: &Device,
        program: &Program,
        entries: [&Entry; 2],
        onto: Format,
    ) -> Result<Self> {
        Self::blending(device, program, entries, &[onto], None, Blending::LaysOver)
    }

    fn blending(
        device: &Device,
        program: &Program,
        [vertex, fragment]: [&Entry; 2],
        onto: &[Format],
        depth: Option<Format>,
        blending: Blending,
    ) -> Result<Self> {
        let (vertex_name, fragment_name) = drawing_entries(program, vertex, fragment)?;
        let device = device.shared();
        let module = Module::of(device, program)?;

        let mut raster = Self {
            laid: Laid::out(device, program, vk::PipelineBindPoint::GRAPHICS)?,
            formats: onto.iter().map(|format| format.in_vulkan()).collect(),
            depth: depth.map_or(vk::Format::UNDEFINED, Format::in_vulkan),
        };

        raster.laid.raw = graphics(
            device,
            &module.both(vertex_name, fragment_name),
            raster.laid.layout,
            &raster.formats,
            raster.depth,
            blending,
        )?;

        Ok(raster)
    }

    pub(crate) const fn laid(&self) -> &Laid {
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
        counted: Option<([vk::Buffer; 2], Counted)>,
    ) {
        let raw = self.laid.device.raw();

        look_at_the_whole(raw, commands, extent);
        self.laid
            .device
            .calls()
            .binds_indices(commands, indices.buffer().raw(), indices.bytes());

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

            if let Some(([draws, counts], counted)) = counted {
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
    pub fn new(device: &Device, program: &Program, entry: &Entry) -> Result<Self> {
        let Stage::Compute { group } = entry.stage else {
            return Err(not_in_the_program(entry));
        };
        let name = program
            .entry_of(entry, entry.stage)
            .ok_or_else(|| not_in_the_program(entry))?;

        let device = device.shared();
        let module = Module::of(device, program)?;

        let mut compute = Self {
            laid: Laid::out(device, program, vk::PipelineBindPoint::COMPUTE)?,
            group,
        };

        let asked = [vk::ComputePipelineCreateInfo::default()
            .stage(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(entry.stage.in_vulkan())
                    .module(module.raw)
                    .name(name),
            )
            .layout(compute.laid.layout)];
        let created = unsafe {
            device
                .raw()
                .create_compute_pipelines(vk::PipelineCache::null(), &asked, None)
        };

        compute.laid.raw = created
            .map_err(|(_, source)| source)
            .map_err(Op::CreatingAPipeline.failed())?
            .into_iter()
            .next()
            .unwrap_or_default();

        Ok(compute)
    }

    pub(crate) const fn laid(&self) -> &Laid {
        &self.laid
    }

    pub(crate) fn groups_over(&self, over: Size) -> [u32; 2] {
        [
            over.width.div_ceil(self.group[0].max(1)),
            over.height.div_ceil(self.group[1].max(1)),
        ]
    }
}
