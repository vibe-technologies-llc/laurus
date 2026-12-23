use std::{ffi::CStr, iter::repeat_n, sync::Arc};

use ash::{khr, vk};

use crate::{
    binding::Laid,
    device::Device,
    error::{Error, Memory, Op, Result},
    memory::{Buffer, HeldFor},
    pipeline::{Compute, Counts, Made, Recipe, computed_entry, specializing, the_one_of},
    shader::{Entry, Program, Words},
};

const BYTES_OF_A_PAYLOAD: u32 = 4;
const BYTES_OF_WHAT_IS_HIT: u32 = 8;
const DEEPEST_LAUNCH: u32 = 1;
const MOST_CALLED: u32 = 1 << 20;

pub struct Launches {
    calls: khr::ray_tracing_pipeline::Device,
    bytes_of_a_shader: usize,
    stride: u64,
    alignment: u64,
    most_threads: u64,
}

#[derive(Clone, Copy)]
pub struct Regions {
    launched: vk::StridedDeviceAddressRegionKHR,
    called: vk::StridedDeviceAddressRegionKHR,
}

pub struct Table {
    regions: Regions,
    _shaders: Buffer,
}

impl Table {
    pub const fn regions(&self) -> Regions {
        self.regions
    }
}

impl Launches {
    pub fn of(
        instance: &ash::Instance,
        device: &ash::Device,
        offered: &vk::PhysicalDeviceRayTracingPipelinePropertiesKHR<'_>,
    ) -> Self {
        let aligned = offered.shader_group_handle_alignment.max(1);

        Self {
            calls: khr::ray_tracing_pipeline::Device::new(instance, device),
            bytes_of_a_shader: offered.shader_group_handle_size as usize,
            stride: u64::from(offered.shader_group_handle_size.next_multiple_of(aligned)),
            alignment: u64::from(offered.shader_group_base_alignment.max(1)),
            most_threads: u64::from(offered.max_ray_dispatch_invocation_count),
        }
    }

    pub fn takes(&self, [across, down]: [u32; 2]) -> bool {
        u64::from(across) * u64::from(down) <= self.most_threads
    }

    pub fn launch(&self, commands: vk::CommandBuffer, regions: &Regions, threads: [u32; 2]) {
        let nothing = vk::StridedDeviceAddressRegionKHR::default();

        unsafe {
            self.calls.cmd_trace_rays(
                commands,
                &regions.launched,
                &nothing,
                &nothing,
                &regions.called,
                threads[0],
                threads[1],
                1,
            );
        }
    }

    fn created(
        &self,
        laid: &Laid,
        asked: vk::RayTracingPipelineCreateInfoKHR<'_>,
    ) -> Result<vk::Pipeline> {
        let interface = vk::RayTracingPipelineInterfaceCreateInfoKHR::default()
            .max_pipeline_ray_payload_size(BYTES_OF_A_PAYLOAD)
            .max_pipeline_ray_hit_attribute_size(BYTES_OF_WHAT_IS_HIT);
        let asked = [asked
            .max_pipeline_ray_recursion_depth(DEEPEST_LAUNCH)
            .library_interface(&interface)
            .layout(laid.layout)];

        the_one_of(unsafe {
            self.calls.create_ray_tracing_pipelines(
                vk::DeferredOperationKHR::null(),
                laid.device.pipeline_cache(),
                &asked,
                None,
            )
        })
    }

    fn shaders_of(&self, pipeline: vk::Pipeline, count: u32) -> Result<Vec<Vec<u8>>> {
        let handles = unsafe {
            self.calls.get_ray_tracing_shader_group_handles(
                pipeline,
                0,
                count,
                self.bytes_of_a_shader * count as usize,
            )
        }
        .map_err(Op::AskingForAShader.failed())?;

        Ok(handles
            .chunks(self.bytes_of_a_shader.max(1))
            .map(<[u8]>::to_vec)
            .collect())
    }

    fn region(
        &self,
        address: vk::DeviceAddress,
        shaders: u64,
    ) -> vk::StridedDeviceAddressRegionKHR {
        vk::StridedDeviceAddressRegionKHR::default()
            .device_address(address)
            .stride(self.stride)
            .size(self.stride * shaders)
    }
}

pub fn library(
    laid: &Laid,
    stage: vk::ShaderStageFlags,
    name: &CStr,
    counts: Counts,
) -> Result<vk::Pipeline> {
    let mut coded = vk::ShaderModuleCreateInfo::default().code(&laid.spirv);
    let asked_data = counts.asked();
    let asked_entries = [Counts::ENTRY];

    let specialized = specializing(&asked_entries, &asked_data);

    let mut staged = vk::PipelineShaderStageCreateInfo::default()
        .stage(stage)
        .name(name);

    if counts == Counts::Rays {
        staged = staged.specialization_info(&specialized);
    }

    let stages = [staged.push_next(&mut coded)];
    let groups = [vk::RayTracingShaderGroupCreateInfoKHR::default()
        .ty(vk::RayTracingShaderGroupTypeKHR::GENERAL)
        .general_shader(0)
        .closest_hit_shader(vk::SHADER_UNUSED_KHR)
        .any_hit_shader(vk::SHADER_UNUSED_KHR)
        .intersection_shader(vk::SHADER_UNUSED_KHR)];

    laid.device.launches().created(
        laid,
        vk::RayTracingPipelineCreateInfoKHR::default()
            .flags(vk::PipelineCreateFlags::LIBRARY_KHR)
            .stages(&stages)
            .groups(&groups),
    )
}

pub fn linked(laid: &Laid, launched: &Laid, called: &[(u32, Arc<Laid>)]) -> Result<Made> {
    let mut libraries = vec![launched.compiled()?];

    for (_, answers) in called {
        libraries.push(answers.compiled()?);
    }

    let held = vk::PipelineLibraryCreateInfoKHR::default().libraries(&libraries);
    let launches = laid.device.launches();

    let raw = launches.created(
        laid,
        vk::RayTracingPipelineCreateInfoKHR::default().library_info(&held),
    )?;
    let table = tabled(laid, raw, called).inspect_err(|_| unsafe {
        laid.device.raw().destroy_pipeline(raw, None);
    })?;

    Ok(Made {
        raw,
        table: Some(table),
    })
}

fn tabled(laid: &Laid, raw: vk::Pipeline, called: &[(u32, Arc<Laid>)]) -> Result<Table> {
    let launches = laid.device.launches();
    let shaders = launches.shaders_of(raw, called.len() as u32 + 1)?;
    let rows = called
        .iter()
        .map(|(number, _)| u64::from(*number) + 1)
        .max();
    let rows = rows.unwrap_or(0);
    let called_from = launches.stride.next_multiple_of(launches.alignment);

    let bytes = called_from + rows * launches.stride;

    let mut buffer = Buffer::new(
        &laid.device,
        bytes + launches.alignment,
        vk::BufferUsageFlags::SHADER_BINDING_TABLE_KHR
            | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS,
        (Memory::OnTheDeviceWrittenByTheHost, HeldFor::Tables),
    )?;

    let address = buffer.address();
    let first = address.next_multiple_of(launches.alignment);

    let at = first - address;
    let mut written: Vec<u8> = repeat_n(0, bytes as usize).collect();

    let places = std::iter::once(0).chain(
        called
            .iter()
            .map(|(number, _)| called_from + u64::from(*number) * launches.stride),
    );

    for (place, shader) in places.zip(&shaders) {
        let place = place as usize;

        written[place..place + shader.len()].copy_from_slice(shader);
    }

    buffer.write(at, &written)?;

    Ok(Table {
        regions: Regions {
            launched: launches.region(first, 1),
            called: launches.region(first + called_from, rows),
        },
        _shaders: buffer,
    })
}

pub struct Launch {
    laid: Arc<Laid>,
    program: &'static Program,
    group: [u32; 3],
}

#[derive(Clone)]
pub struct Answer {
    laid: Arc<Laid>,
}

impl Launch {
    pub fn new(
        device: &Device,
        program: &'static Program,
        words: &Arc<[u32]>,
        entry: &Entry,
        counts: Counts,
    ) -> Result<Self> {
        let (name, group) = computed_entry(program, entry)?;
        let laid = Laid::out(
            device.shared(),
            program,
            Words::Joined(Arc::clone(words)),
            Recipe::Launched { name, counts },
        )?;

        Ok(Self {
            laid: device.compiles().takes(laid)?,
            program,
            group,
        })
    }

    pub fn answered_by(
        &self,
        device: &Device,
        words: &Arc<[u32]>,
        name: &'static CStr,
    ) -> Result<Answer> {
        let laid = Laid::out(
            &self.laid.device,
            self.program,
            Words::Joined(Arc::clone(words)),
            Recipe::Called { name },
        )?;

        Ok(Answer {
            laid: device.compiles().takes(laid)?,
        })
    }

    pub fn linked(&self, device: &Device, answers: &[(u32, Answer)]) -> Result<Compute> {
        if let Some((number, _)) = answers.iter().find(|(number, _)| *number >= MOST_CALLED) {
            return Err(Error::CalledByTooGreatANumber { number: *number });
        }

        let laid = Laid::out(
            &self.laid.device,
            self.program,
            Words::Shipped(&[]),
            Recipe::Linked {
                launched: Arc::clone(&self.laid),
                called: answers
                    .iter()
                    .map(|(number, answer)| (*number, Arc::clone(&answer.laid)))
                    .collect(),
            },
        )?;

        Ok(Compute::launching(
            device.compiles().takes(laid)?,
            self.group,
        ))
    }
}
