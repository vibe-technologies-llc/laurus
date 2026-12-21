use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
    pub layout: vk::ImageLayout,
    pub writes: bool,
    pub needs_what_is_there: bool,
}

impl Use {
    pub const DRAWN_INTO: Self = Self {
        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        access: vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        writes: true,
        needs_what_is_there: false,
    };
    pub const DRAWN_UPON: Self = Self {
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE.as_raw()
                | vk::AccessFlags2::COLOR_ATTACHMENT_READ.as_raw(),
        ),
        needs_what_is_there: true,
        ..Self::DRAWN_INTO
    };
    pub const DEPTH_TESTED: Self = Self {
        stage: vk::PipelineStageFlags2::from_raw(
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS.as_raw()
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS.as_raw(),
        ),
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE.as_raw()
                | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ.as_raw(),
        ),
        layout: vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
        writes: true,
        needs_what_is_there: false,
    };
    pub const BUILT: Self = Self {
        stage: vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR,
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR.as_raw()
                | vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR.as_raw(),
        ),
        layout: vk::ImageLayout::GENERAL,
        writes: true,
        needs_what_is_there: false,
    };
    pub const BUILT_FROM: Self = Self {
        stage: vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR,
        access: vk::AccessFlags2::SHADER_READ,
        layout: vk::ImageLayout::GENERAL,
        writes: false,
        needs_what_is_there: true,
    };
    pub const DRAWN_AS_WRITTEN: Self = Self {
        stage: vk::PipelineStageFlags2::DRAW_INDIRECT,
        access: vk::AccessFlags2::INDIRECT_COMMAND_READ,
        layout: vk::ImageLayout::GENERAL,
        writes: false,
        needs_what_is_there: true,
    };
    pub const BENT: Self = Self {
        stage: vk::PipelineStageFlags2::from_raw(
            vk::PipelineStageFlags2::COMPUTE_SHADER.as_raw()
                | vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR.as_raw(),
        ),
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
                | vk::AccessFlags2::SHADER_STORAGE_READ.as_raw()
                | vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR.as_raw()
                | vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR.as_raw(),
        ),
        layout: vk::ImageLayout::GENERAL,
        writes: true,
        needs_what_is_there: false,
    };
    pub const HANDED_OVER: Self = Self {
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
                | vk::AccessFlags2::SHADER_STORAGE_READ.as_raw()
                | vk::AccessFlags2::SHADER_SAMPLED_READ.as_raw(),
        ),
        layout: vk::ImageLayout::GENERAL,
        writes: true,
        needs_what_is_there: true,
    };
    pub const HANDED_OVER_TO_COPY: Self = Self {
        stage: vk::PipelineStageFlags2::from_raw(
            vk::PipelineStageFlags2::COMPUTE_SHADER.as_raw()
                | vk::PipelineStageFlags2::COPY.as_raw(),
        ),
        access: vk::AccessFlags2::from_raw(
            Self::HANDED_OVER.access.as_raw()
                | vk::AccessFlags2::TRANSFER_READ.as_raw()
                | vk::AccessFlags2::TRANSFER_WRITE.as_raw(),
        ),
        ..Self::HANDED_OVER
    };
    pub const PRESENTED: Self = Self {
        stage: vk::PipelineStageFlags2::NONE,
        access: vk::AccessFlags2::NONE,
        layout: vk::ImageLayout::PRESENT_SRC_KHR,
        writes: true,
        needs_what_is_there: true,
    };
    pub const COPIED_FROM: Self = Self {
        stage: vk::PipelineStageFlags2::COPY,
        access: vk::AccessFlags2::TRANSFER_READ,
        layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        writes: false,
        needs_what_is_there: true,
    };

    pub const fn sampled_at(stage: vk::PipelineStageFlags2) -> Self {
        Self {
            stage,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            writes: false,
            needs_what_is_there: true,
        }
    }

    pub const fn and_what_is_there(self, is_needed: bool) -> Self {
        Self {
            needs_what_is_there: is_needed,
            ..self
        }
    }

    pub const fn traced_at(stage: vk::PipelineStageFlags2) -> Self {
        Self {
            stage,
            access: vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR,
            layout: vk::ImageLayout::GENERAL,
            writes: false,
            needs_what_is_there: true,
        }
    }

    pub const fn records_read_at(stage: vk::PipelineStageFlags2) -> Self {
        Self {
            stage,
            access: vk::AccessFlags2::SHADER_STORAGE_READ,
            layout: vk::ImageLayout::GENERAL,
            writes: false,
            needs_what_is_there: true,
        }
    }

    pub const fn bent_read_at(stage: vk::PipelineStageFlags2) -> Self {
        Self {
            stage,
            access: vk::AccessFlags2::from_raw(
                vk::AccessFlags2::SHADER_STORAGE_READ.as_raw()
                    | vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR.as_raw(),
            ),
            layout: vk::ImageLayout::GENERAL,
            writes: false,
            needs_what_is_there: true,
        }
    }

    pub const fn stored_into_at(stage: vk::PipelineStageFlags2, needs_what_is_there: bool) -> Self {
        Self {
            stage,
            access: vk::AccessFlags2::from_raw(
                vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
                    | vk::AccessFlags2::SHADER_STORAGE_READ.as_raw(),
            ),
            layout: vk::ImageLayout::GENERAL,
            writes: true,
            needs_what_is_there,
        }
    }
}

pub type Done = (vk::PipelineStageFlags2, vk::AccessFlags2);

pub const UNDONE: Done = (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub from: Done,
    pub to: Done,
    pub old: vk::ImageLayout,
    pub new: vk::ImageLayout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    layout: vk::ImageLayout,
    written: Done,
    seen: Done,
}

impl State {
    pub const UNWRITTEN: Self = Self {
        layout: vk::ImageLayout::UNDEFINED,
        written: UNDONE,
        seen: UNDONE,
    };
    pub const ACQUIRED: Self = Self {
        layout: vk::ImageLayout::UNDEFINED,
        written: (
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::NONE,
        ),
        seen: UNDONE,
    };

    pub const AFTER_ANYTHING: Self = Self {
        layout: vk::ImageLayout::GENERAL,
        written: (
            vk::PipelineStageFlags2::ALL_COMMANDS,
            vk::AccessFlags2::MEMORY_WRITE,
        ),
        seen: UNDONE,
    };

    pub const fn over(done: Done) -> Self {
        Self {
            written: done,
            ..Self::UNWRITTEN
        }
    }

    pub fn done(self) -> Done {
        (self.written.0 | self.seen.0, self.written.1)
    }

    pub fn moved_to(&mut self, next: Use) -> Option<Moved> {
        let already_seen = !next.writes
            && self.layout == next.layout
            && self.seen.0.contains(next.stage)
            && self.seen.1.contains(next.access);

        if already_seen {
            return None;
        }

        let moved = Moved {
            from: self.done(),
            to: (next.stage, next.access),
            old: if next.needs_what_is_there {
                self.layout
            } else {
                vk::ImageLayout::UNDEFINED
            },
            new: next.layout,
        };
        let stays = self.layout == next.layout;

        if next.writes {
            self.written = (next.stage, next.access);
            self.seen = Self::UNWRITTEN.seen;
        } else if stays {
            self.seen = (self.seen.0 | next.stage, self.seen.1 | next.access);
        } else {
            self.seen = (next.stage, next.access);
        }

        self.layout = next.layout;

        Some(moved)
    }
}

#[cfg(test)]
mod tests {
    use ash::vk;

    use super::{State, UNDONE, Use};

    const FRAGMENT: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::FRAGMENT_SHADER;
    const COMPUTE: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::COMPUTE_SHADER;

    #[test]
    fn a_reader_waits_for_the_writer_and_sees_what_it_wrote() {
        let mut state = State::UNWRITTEN;

        state.moved_to(Use::DRAWN_INTO);

        let moved = state.moved_to(Use::sampled_at(COMPUTE)).expect("a barrier");

        assert_eq!(moved.from, (Use::DRAWN_INTO.stage, Use::DRAWN_INTO.access));
        assert_eq!(moved.to, (COMPUTE, vk::AccessFlags2::SHADER_SAMPLED_READ));
        assert_eq!(moved.old, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        assert_eq!(moved.new, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
    }

    #[test]
    fn a_second_reader_at_the_same_stage_waits_for_nothing() {
        let mut state = State::UNWRITTEN;

        state.moved_to(Use::DRAWN_INTO);

        assert!(state.moved_to(Use::sampled_at(COMPUTE)).is_some());
        assert!(state.moved_to(Use::sampled_at(COMPUTE)).is_none());
        assert!(state.moved_to(Use::sampled_at(FRAGMENT)).is_some());
        assert!(state.moved_to(Use::sampled_at(COMPUTE)).is_none());
    }

    #[test]
    fn a_writer_waits_for_every_reader_of_what_it_replaces() {
        let mut state = State::UNWRITTEN;

        state.moved_to(Use::DRAWN_INTO);
        state.moved_to(Use::sampled_at(COMPUTE));
        state.moved_to(Use::sampled_at(FRAGMENT));

        let moved = state.moved_to(Use::DRAWN_INTO).expect("a barrier");

        assert!(moved.from.0.contains(COMPUTE | FRAGMENT));
    }

    #[test]
    fn two_writers_one_after_the_other_are_kept_apart() {
        let mut state = State::UNWRITTEN;

        state.moved_to(Use::stored_into_at(COMPUTE, false));

        let moved = state
            .moved_to(Use::stored_into_at(COMPUTE, true))
            .expect("a barrier");

        assert!(
            moved
                .from
                .1
                .contains(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        );
        assert_eq!(moved.old, vk::ImageLayout::GENERAL);
    }

    #[test]
    fn what_is_replaced_whole_is_not_carried_over() {
        let mut state = State::UNWRITTEN;

        state.moved_to(Use::sampled_at(COMPUTE));

        let moved = state.moved_to(Use::DRAWN_INTO).expect("a barrier");

        assert_eq!(moved.old, vk::ImageLayout::UNDEFINED);
    }

    #[test]
    fn what_is_laid_over_others_waits_for_all_they_did_and_carries_none_of_it_over() {
        let mut first = State::UNWRITTEN;

        first.moved_to(Use::DRAWN_INTO);
        first.moved_to(Use::sampled_at(FRAGMENT));
        first.moved_to(Use::sampled_at(COMPUTE));

        let moved = State::over(first.done())
            .moved_to(Use::stored_into_at(COMPUTE, false))
            .expect("a barrier");

        assert_eq!(
            moved.from,
            (
                Use::DRAWN_INTO.stage | FRAGMENT | COMPUTE,
                Use::DRAWN_INTO.access
            )
        );
        assert_eq!(moved.old, vk::ImageLayout::UNDEFINED);
        assert_eq!(State::UNWRITTEN.done(), UNDONE);
    }

    #[test]
    fn an_acquired_image_waits_at_the_stage_its_semaphore_is_waited_at() {
        let mut state = State::ACQUIRED;

        let moved = state.moved_to(Use::DRAWN_INTO).expect("a barrier");

        assert_eq!(
            moved.from.0,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT
        );
        assert_eq!(moved.old, vk::ImageLayout::UNDEFINED);
    }
}
