use std::sync::Arc;

use ash::vk;
use laurus_core::Sampling;
use laurus_platform::Size;

use crate::{
    binding,
    device::{self, Device},
    error::{Error, Op, Result},
    format::Format,
    heap::Landing,
    memory::{HeldFor, Image},
    reading_back::{Part, read_back},
    retired::Retired,
};

pub const TEXTURES_AT: u32 = 0;
pub const SAMPLERS_AT: u32 = 1;

const MOST_TEXTURES: u32 = 1 << 16;

pub struct Sampled {
    slot: u32,
    image: Image,
    size: Size,
    levels: u32,
    format: Format,
    landing: Landing,
}

#[derive(Clone)]
pub struct Texture(Arc<Sampled>);

impl Sampled {
    pub const fn image(&self) -> &Image {
        &self.image
    }

    pub fn show(&self) {
        self.image
            .device()
            .with_the_textures(|table, raw| table.write(raw, self.slot, &[self.image.view()]));
    }
}

impl Texture {
    pub(crate) fn new(
        device: &Arc<device::Shared>,
        format: Format,
        size: Size,
        levels: u32,
        landing: &Landing,
    ) -> Result<Self> {
        Self::used_for(
            device,
            format,
            (size, levels),
            vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            landing,
        )
    }

    pub(crate) fn painted(
        device: &Arc<device::Shared>,
        format: Format,
        size: Size,
        landing: &Landing,
    ) -> Result<Self> {
        Self::used_for(
            device,
            format,
            (size, 1),
            vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            landing,
        )
    }

    fn used_for(
        device: &Arc<device::Shared>,
        format: Format,
        (size, levels): (Size, u32),
        usage: vk::ImageUsageFlags,
        landing: &Landing,
    ) -> Result<Self> {
        let image = Image::with_levels(
            device,
            format,
            (
                vk::Extent2D {
                    width: size.width,
                    height: size.height,
                },
                levels,
            ),
            usage,
            HeldFor::Textures,
        )?;
        let slot = device.with_the_textures(|table, _| table.hold())?;

        Ok(Self(Arc::new(Sampled {
            slot,
            image,
            size,
            levels,
            format,
            landing: landing.clone(),
        })))
    }

    pub fn slot(&self) -> u32 {
        self.0.slot
    }

    pub fn size(&self) -> Size {
        self.0.size
    }

    pub fn levels(&self) -> u32 {
        self.0.levels
    }

    pub fn format(&self) -> Format {
        self.0.format
    }

    pub fn bytes(&self) -> u64 {
        self.0.image.bytes()
    }

    pub fn texels(&self) -> Result<Vec<u8>> {
        if !self.has_landed() {
            return Err(Error::NotLoadedYet);
        }

        let Size { width, height } = self.size();

        let read = read_back(
            &self.0.image,
            &[Part {
                of: vk::ImageAspectFlags::COLOR,
                width,
                height,
                bytes: self.format().bytes_of(self.size()),
            }],
            &[],
        )?;

        Ok(read.concat())
    }

    pub fn is_of(&self, device: &Device) -> bool {
        self.0.image.is_of(device.shared())
    }

    pub fn has_landed(&self) -> bool {
        self.0.landing.has_landed()
    }

    pub(crate) fn is_waiting_for(&self, landing: &Landing) -> bool {
        self.0.landing.is(landing)
    }

    pub(crate) const fn sampled(&self) -> &Arc<Sampled> {
        &self.0
    }
}

impl Drop for Sampled {
    fn drop(&mut self) {
        self.image.device().retire(Retired::Slot(self.slot), None);
    }
}

pub struct Table {
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    nothing: vk::ImageView,
    samplers: Vec<vk::Sampler>,
    free: Vec<u32>,
    untouched: u32,
    most: u32,
}

impl Table {
    pub const fn unmade() -> Self {
        Self {
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            nothing: vk::ImageView::null(),
            samplers: Vec::new(),
            free: Vec::new(),
            untouched: 0,
            most: 0,
        }
    }

    pub fn make(
        &mut self,
        device: &ash::Device,
        offered: u32,
        nothing: vk::ImageView,
    ) -> Result<()> {
        self.most = MOST_TEXTURES.min(offered);
        self.nothing = nothing;

        for sampling in Sampling::all() {
            self.samplers.push(binding::of_a_texture(device, sampling)?);
        }

        self.layout = self.layout_alike(device)?;

        let sizes = [
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(self.most),
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::SAMPLER)
                .descriptor_count(u32::from(Sampling::COUNT)),
        ];
        let pooled = vk::DescriptorPoolCreateInfo::default()
            .flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND)
            .max_sets(1)
            .pool_sizes(&sizes);

        self.pool = unsafe { device.create_descriptor_pool(&pooled, None) }
            .map_err(Op::CreatingADescriptorPool.failed())?;

        let layouts = [self.layout];
        let asked = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.pool)
            .set_layouts(&layouts);

        self.set = unsafe { device.allocate_descriptor_sets(&asked) }
            .map_err(Op::AllocatingDescriptorSets.failed())?
            .first()
            .copied()
            .unwrap_or_default();
        self.write(device, 0, &vec![nothing; self.most as usize]);

        Ok(())
    }

    pub const fn set(&self) -> vk::DescriptorSet {
        self.set
    }

    pub const fn most(&self) -> u32 {
        self.most
    }

    pub const fn slots_ever_held(&self) -> u32 {
        self.untouched
    }

    pub fn layout_alike(&self, device: &ash::Device) -> Result<vk::DescriptorSetLayout> {
        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(TEXTURES_AT)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(self.most)
                .stage_flags(binding::SEEN_BY),
            vk::DescriptorSetLayoutBinding::default()
                .binding(SAMPLERS_AT)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .immutable_samplers(&self.samplers)
                .stage_flags(binding::SEEN_BY),
        ];
        let flags = [
            vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
                | vk::DescriptorBindingFlags::UPDATE_UNUSED_WHILE_PENDING,
            vk::DescriptorBindingFlags::empty(),
        ];
        let mut flagged =
            vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&flags);

        let asked = vk::DescriptorSetLayoutCreateInfo::default()
            .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
            .bindings(&bindings)
            .push_next(&mut flagged);

        unsafe { device.create_descriptor_set_layout(&asked, None) }
            .map_err(Op::CreatingADescriptorSetLayout.failed())
    }

    fn write(&self, device: &ash::Device, first: u32, views: &[vk::ImageView]) {
        let images: Vec<_> = views
            .iter()
            .map(|view| {
                vk::DescriptorImageInfo::default()
                    .image_view(*view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            })
            .collect();
        let written = [vk::WriteDescriptorSet::default()
            .dst_set(self.set)
            .dst_binding(TEXTURES_AT)
            .dst_array_element(first)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .image_info(&images)];

        unsafe { device.update_descriptor_sets(&written, &[]) };
    }

    fn hold(&mut self) -> Result<u32> {
        match self.free.pop() {
            Some(slot) => Ok(slot),

            None if self.untouched < self.most => {
                self.untouched += 1;

                Ok(self.untouched - 1)
            }

            None => Err(Error::TooManyTextures { most: self.most }),
        }
    }

    pub fn let_go(&mut self, device: &ash::Device, slot: u32) {
        self.write(device, slot, &[self.nothing]);
        self.free.push(slot);
    }

    pub fn destroy(&mut self, device: &ash::Device) {
        unsafe {
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_descriptor_set_layout(self.layout, None);

            for sampler in self.samplers.drain(..) {
                device.destroy_sampler(sampler, None);
            }
        }
    }
}

impl Device {
    pub fn most_textures(&self) -> u32 {
        self.shared().with_the_textures(|table, _| table.most())
    }

    pub fn longest_side_of_a_texture(&self) -> u32 {
        self.shared().largest_picture()
    }

    pub fn slots_of_textures(&self) -> u32 {
        self.shared()
            .with_the_textures(|table, _| table.slots_ever_held())
    }
}
