use std::sync::Arc;

use ash::{khr, vk};
use parking_lot::Mutex;

use crate::{device, heap::Ground, memory::Held, queue::Reached, spans::Span, surface, upscaler};

pub struct Presenting {
    pub raw: vk::SwapchainKHR,
    pub views: Vec<vk::ImageView>,
    pub semaphores: Vec<vk::Semaphore>,
    pub pool: vk::CommandPool,
    pub calls: khr::swapchain::Device,
    pub surface: Arc<surface::Shared>,
}

pub struct Filming {
    pub session: vk::VideoSessionKHR,
    pub told: vk::VideoSessionParametersKHR,
}

pub enum Retired {
    Buffer {
        raw: vk::Buffer,
    },
    Image {
        raw: vk::Image,
        view: vk::ImageView,
    },
    View(vk::ImageView),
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
        ground: Arc<Mutex<Ground>>,
        span: Span,
    },
    Memory,
    Presenting(Box<Presenting>),
    Filming(Filming),
    Upscaling(upscaler::Context),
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

            Self::View(view) => unsafe { device.destroy_image_view(view, None) },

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

            Self::Placed { ground, span } => ground.lock().give_back(of, span),
            Self::Memory => {}

            Self::Filming(Filming { session, told }) => {
                if let Some(films) = of.films() {
                    films.destroy(device, session, told);
                }
            }

            Self::Upscaling(context) => context.destroy(),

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

    pub fn rebury(&mut self, waiting: Vec<Waiting>) {
        self.waiting.extend(waiting);
    }

    pub fn landed(&mut self, landed: Reached) -> Vec<Waiting> {
        self.waiting
            .extract_if(.., |waiting| landed.includes(waiting.until))
            .collect()
    }
}
