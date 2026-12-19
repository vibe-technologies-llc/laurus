use std::sync::Arc;

use ash::vk;

use crate::{
    device,
    error::{Error, Op, Result},
    shader::{Entry, Program, Stage},
};

const CORNERS_OF_ONE_TRIANGLE_OVER_THE_PICTURE: u32 = 3;
const THICKNESS_OF_A_LINE: f32 = 1.0;

pub struct Canvas {
    format: vk::Format,
    device: Arc<device::Shared>,
}

impl Canvas {
    pub(crate) fn of(format: vk::Format, device: &Arc<device::Shared>) -> Self {
        Self {
            format,
            device: Arc::clone(device),
        }
    }
}

pub struct Pipeline {
    raw: vk::Pipeline,
    layout: vk::PipelineLayout,
    pushed_to: vk::ShaderStageFlags,
    pushed_bytes: u32,
    format: vk::Format,
    device: Arc<device::Shared>,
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

impl Pipeline {
    pub fn filling(
        canvas: &Canvas,
        program: &Program,
        vertex: &Entry,
        fragment: &Entry,
    ) -> Result<Self> {
        let not_in_the_program = |entry: &Entry| Error::EntryNotInTheProgram {
            name: entry.name,
            stage: entry.stage,
        };
        let vertex_name = program
            .entry_of(vertex, Stage::Vertex)
            .ok_or_else(|| not_in_the_program(vertex))?;
        let fragment_name = program
            .entry_of(fragment, Stage::Fragment)
            .ok_or_else(|| not_in_the_program(fragment))?;

        if !program.bindings.is_empty() {
            return Err(Error::ProgramBindsResources {
                bindings: program.bindings.len(),
            });
        }

        let device = &canvas.device;
        let raw = device.raw();
        let pushed_to = Stage::Vertex.in_vulkan() | Stage::Fragment.in_vulkan();

        let coded = vk::ShaderModuleCreateInfo::default().code(program.spirv);
        let module = Module {
            raw: unsafe { raw.create_shader_module(&coded, None) }
                .map_err(Op::CreatingAShaderModule.failed())?,
            device,
        };

        let pushed = [vk::PushConstantRange::default()
            .stage_flags(pushed_to)
            .size(program.push_constant_bytes)];
        let laid = if program.push_constant_bytes == 0 {
            vk::PipelineLayoutCreateInfo::default()
        } else {
            vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&pushed)
        };
        let layout = unsafe { raw.create_pipeline_layout(&laid, None) }
            .map_err(Op::CreatingAPipelineLayout.failed())?;

        let mut pipeline = Self {
            raw: vk::Pipeline::null(),
            layout,
            pushed_to,
            pushed_bytes: program.push_constant_bytes,
            format: canvas.format,
            device: Arc::clone(device),
        };

        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(Stage::Vertex.in_vulkan())
                .module(module.raw)
                .name(vertex_name),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(Stage::Fragment.in_vulkan())
                .module(module.raw)
                .name(fragment_name),
        ];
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
        let written_whole = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blended = vk::PipelineColorBlendStateCreateInfo::default().attachments(&written_whole);
        let set_each_frame = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&set_each_frame);
        let formats = [pipeline.format];
        let mut drawn_into =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);

        let asked = [vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&no_vertices_are_fed)
            .input_assembly_state(&assembled)
            .viewport_state(&viewed)
            .rasterization_state(&rasterized)
            .multisample_state(&sampled_once)
            .color_blend_state(&blended)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut drawn_into)];

        let created =
            unsafe { raw.create_graphics_pipelines(vk::PipelineCache::null(), &asked, None) };

        pipeline.raw = created
            .map_err(|(_, source)| source)
            .map_err(Op::CreatingAPipeline.failed())?
            .into_iter()
            .next()
            .unwrap_or_default();

        Ok(pipeline)
    }

    pub fn fits(&self, canvas: &Canvas) -> bool {
        self.format == canvas.format && Arc::ptr_eq(&self.device, &canvas.device)
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    pub(crate) fn drawn_through(&self, format: vk::Format, pushed: &[u8]) -> Result<()> {
        if format != self.format {
            return Err(Error::PipelineOfAnotherFormat);
        }

        if pushed.len() != self.pushed_bytes as usize {
            return Err(Error::PushedBytesDiffer {
                given: pushed.len(),
                wanted: self.pushed_bytes,
            });
        }

        Ok(())
    }

    pub(crate) fn fill(&self, commands: vk::CommandBuffer, extent: vk::Extent2D, pushed: &[u8]) {
        let raw = self.device.raw();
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
            raw.cmd_bind_pipeline(commands, vk::PipelineBindPoint::GRAPHICS, self.raw);
            raw.cmd_set_viewport(commands, 0, &[viewport]);
            raw.cmd_set_scissor(commands, 0, &[whole]);

            if !pushed.is_empty() {
                raw.cmd_push_constants(commands, self.layout, self.pushed_to, 0, pushed);
            }

            raw.cmd_draw(commands, CORNERS_OF_ONE_TRIANGLE_OVER_THE_PICTURE, 1, 0, 0);
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.device.wait_until_idle().ok();

        unsafe {
            self.device.raw().destroy_pipeline(self.raw, None);
            self.device.raw().destroy_pipeline_layout(self.layout, None);
        }
    }
}
