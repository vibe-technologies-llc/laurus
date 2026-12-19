use std::sync::Arc;

use ash::{khr, vk};
use parking_lot::Mutex;

use crate::{
    device,
    memory::Held,
    queue::Reached,
    spans::{Span, Spans},
    surface,
};

pub struct Presenting {
    pub raw: vk::SwapchainKHR,
    pub views: Vec<vk::ImageView>,
    pub semaphores: Vec<vk::Semaphore>,
    pub pool: vk::CommandPool,
    pub calls: khr::swapchain::Device,
    pub surface: Arc<surface::Shared>,
}

pub enum Retired {
    Buffer {
        raw: vk::Buffer,
    },
    Image {
        raw: vk::Image,
        view: vk::ImageView,
    },
    Pipeline {
        raw: vk::Pipeline,
        layout: vk::PipelineLayout,
        sets: Vec<vk::DescriptorSetLayout>,
    },
    DescriptorPool(vk::DescriptorPool),
    CommandPool(vk::CommandPool),
    QueryPool(vk::QueryPool),
    Structure(vk::AccelerationStructureKHR),
    Slot(u32),
    Placed {
        spans: Arc<Mutex<Spans>>,
        span: Span,
    },
    Presenting(Box<Presenting>),
}

impl Retired {
    pub fn destroy(self, of: &device::Shared) {
        let device = of.raw();

        match self {
            Self::Buffer { raw } => unsafe { device.destroy_buffer(raw, None) },

            Self::Image { raw, view } => unsafe {
                device.destroy_image_view(view, None);
                device.destroy_image(raw, None);
            },

            Self::Pipeline { raw, layout, sets } => unsafe {
                device.destroy_pipeline(raw, None);
                device.destroy_pipeline_layout(layout, None);

                for set in sets {
                    device.destroy_descriptor_set_layout(set, None);
                }
            },

            Self::DescriptorPool(pool) => unsafe { device.destroy_descriptor_pool(pool, None) },

            Self::CommandPool(pool) => unsafe { device.destroy_command_pool(pool, None) },
            Self::QueryPool(pool) => unsafe { device.destroy_query_pool(pool, None) },

            Self::Structure(structure) => unsafe {
                of.structures()
                    .destroy_acceleration_structure(structure, None);
            },

            Self::Slot(slot) => {
                of.with_the_textures(|table, device| table.let_go(device, slot));
            }

            Self::Placed { spans, span } => spans.lock().give_back(span),

            Self::Presenting(presenting) => {
                let Presenting {
                    raw,
                    views,
                    semaphores,
                    pool,
                    calls,
                    surface,
                } = *presenting;

                unsafe {
                    for view in views {
                        device.destroy_image_view(view, None);
                    }

                    for semaphore in semaphores {
                        device.destroy_semaphore(semaphore, None);
                    }

                    device.destroy_command_pool(pool, None);
                    calls.destroy_swapchain(raw, None);
                }

                drop(surface);
            }
        }
    }
}

pub struct Waiting {
    until: Reached,
    pub retired: Retired,
    pub held: Option<Held>,
}

#[derive(Default)]
pub struct Graveyard {
    waiting: Vec<Waiting>,
}

impl Graveyard {
    pub fn bury(&mut self, until: Reached, retired: Retired, held: Option<Held>) {
        self.waiting.push(Waiting {
            until,
            retired,
            held,
        });
    }

    pub fn landed(&mut self, landed: Reached) -> Vec<Waiting> {
        self.waiting
            .extract_if(.., |waiting| landed.includes(waiting.until))
            .collect()
    }
}
