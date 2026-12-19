use std::{sync::Arc, time::Duration};

use ash::vk;

use crate::{
    device,
    error::{Op, Result},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed {
    pub pass: &'static str,
    pub took: Duration,
}

pub struct Clock {
    marks: vk::QueryPool,
    room: u32,
    passes: Vec<&'static str>,
    device: Arc<device::Shared>,
}

fn between(marks: &[u64], passes: &[&'static str], nanos_a_tick: f64) -> Vec<Timed> {
    marks
        .windows(2)
        .zip(passes)
        .map(|(marks, pass)| Timed {
            pass,
            took: Duration::from_nanos(
                (marks[1].saturating_sub(marks[0]) as f64 * nanos_a_tick) as u64,
            ),
        })
        .collect()
}

impl Clock {
    pub fn new(device: &Arc<device::Shared>) -> Self {
        Self {
            marks: vk::QueryPool::null(),
            room: 0,
            passes: Vec::new(),
            device: Arc::clone(device),
        }
    }

    pub fn starts(&mut self, commands: vk::CommandBuffer, passes: usize) -> Result<()> {
        self.passes.clear();

        if self.device.limits().timestamp_compute_and_graphics == vk::FALSE {
            return Ok(());
        }

        let wanted = u32::try_from(passes + 1).unwrap_or(u32::MAX);
        let raw = self.device.raw();

        if wanted > self.room {
            let asked = vk::QueryPoolCreateInfo::default()
                .query_type(vk::QueryType::TIMESTAMP)
                .query_count(wanted);

            unsafe { raw.destroy_query_pool(self.marks, None) };

            self.marks = vk::QueryPool::null();
            self.room = 0;
            self.marks = unsafe { raw.create_query_pool(&asked, None) }
                .map_err(Op::CreatingAQueryPool.failed())?;
            self.room = wanted;
        }

        unsafe { raw.cmd_reset_query_pool(commands, self.marks, 0, self.room) };

        self.marked(commands, 0);

        Ok(())
    }

    fn marked(&self, commands: vk::CommandBuffer, at: u32) {
        unsafe {
            self.device.raw().cmd_write_timestamp2(
                commands,
                vk::PipelineStageFlags2::ALL_COMMANDS,
                self.marks,
                at,
            );
        }
    }

    pub fn passed(&mut self, commands: vk::CommandBuffer, pass: &'static str) {
        let at = self.passes.len() as u32 + 1;

        if at >= self.room {
            return;
        }

        self.marked(commands, at);
        self.passes.push(pass);
    }

    pub fn read(&self) -> Result<Vec<Timed>> {
        if self.passes.is_empty() {
            return Ok(Vec::new());
        }

        let mut marks = vec![0_u64; self.passes.len() + 1];

        let read = unsafe {
            self.device.raw().get_query_pool_results(
                self.marks,
                0,
                &mut marks,
                vk::QueryResultFlags::TYPE_64,
            )
        };

        match read {
            Ok(()) => Ok(between(
                &marks,
                &self.passes,
                f64::from(self.device.limits().timestamp_period),
            )),
            Err(vk::Result::NOT_READY) => Ok(Vec::new()),
            Err(why) => Err(Op::ReadingAQueryPool.failed()(why)),
        }
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        unsafe { self.device.raw().destroy_query_pool(self.marks, None) };
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Timed, between};

    #[test]
    fn a_pass_takes_the_ticks_between_its_mark_and_the_one_before() {
        assert_eq!(
            between(&[100, 150, 140], &["first", "second"], 10.0),
            [
                Timed {
                    pass: "first",
                    took: Duration::from_nanos(500),
                },
                Timed {
                    pass: "second",
                    took: Duration::ZERO,
                },
            ]
        );
    }
}
