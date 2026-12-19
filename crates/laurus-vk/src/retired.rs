use std::sync::Arc;

use ash::{khr, vk};

use crate::{memory::Held, surface};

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
    Presenting(Box<Presenting>),
}

impl Retired {
    fn destroy(self, device: &ash::Device) {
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

struct Waiting {
    until: u64,
    retired: Retired,
    held: Option<Held>,
}

#[derive(Default)]
pub struct Graveyard {
    waiting: Vec<Waiting>,
}

impl Graveyard {
    pub fn bury(&mut self, until: u64, retired: Retired, held: Option<Held>) {
        self.waiting.push(Waiting {
            until,
            retired,
            held,
        });
    }

    pub fn destroy_what_landed(
        &mut self,
        device: &ash::Device,
        landed: u64,
        mut give_back: impl FnMut(Held),
    ) {
        for waiting in self
            .waiting
            .extract_if(.., |waiting| waiting.until <= landed)
        {
            waiting.retired.destroy(device);

            if let Some(held) = waiting.held {
                give_back(held);
            }
        }
    }
}
