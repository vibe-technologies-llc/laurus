use std::sync::Arc;

use ash::vk;

use crate::{
    device::{self, Device},
    error::{Error, Memory, Result},
    load::Commands,
    memory::{Buffer, HeldFor},
    queue::Lane,
};

const MOST_WRITTEN_AT_ONCE: usize = 1 << 16;
const AT_A_WORD: u64 = 4;

pub struct Ledger {
    buffer: Buffer,
}

impl Ledger {
    pub fn of(device: &Device, bytes: &[u8]) -> Result<Self> {
        if bytes.is_empty() {
            return Err(Error::NoRecords);
        }

        let mut ledger = Self {
            buffer: Buffer::new(
                device.shared(),
                bytes.len() as u64,
                vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
                (Memory::OnTheDevice, HeldFor::Tables),
            )?,
        };

        ledger.write(&[(0, bytes)])?;

        Ok(ledger)
    }

    pub const fn bytes(&self) -> u64 {
        self.buffer.bytes()
    }

    pub(crate) const fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        self.buffer.is_of(device)
    }

    fn takes(&self, at: u64, written: &[u8]) -> Result<()> {
        let bytes = written.len();
        let is_whole = at.is_multiple_of(AT_A_WORD) && (bytes as u64).is_multiple_of(AT_A_WORD);
        let fits = at
            .checked_add(bytes as u64)
            .is_some_and(|end| end <= self.bytes());

        if !is_whole {
            return Err(Error::WrittenApartFromAWord { at, bytes });
        }

        if !fits {
            return Err(Error::WrittenPastTheEnd { at, bytes });
        }

        Ok(())
    }

    pub fn write(&mut self, all: &[(u64, &[u8])]) -> Result<()> {
        for (at, written) in all {
            self.takes(*at, written)?;
        }

        let device = self.buffer.device();
        let raw = device.raw();
        let commands = Commands::begun_on(device, Lane::Frames)?;
        let once_every_frame_before_has_read = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
        let before_any_frame_after_reads = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)];

        unsafe {
            raw.cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default().memory_barriers(&once_every_frame_before_has_read),
            );

            for (at, written) in all {
                let pieces = (*at..).step_by(MOST_WRITTEN_AT_ONCE);

                for (at, piece) in pieces.zip(written.chunks(MOST_WRITTEN_AT_ONCE)) {
                    raw.cmd_update_buffer(commands.buffer, self.buffer.raw(), at, piece);
                }
            }

            raw.cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default().memory_barriers(&before_any_frame_after_reads),
            );
        }

        commands.submitted()?;

        Ok(())
    }
}
