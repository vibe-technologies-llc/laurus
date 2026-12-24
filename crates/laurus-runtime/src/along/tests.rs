use std::{
    env,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use bevy_ecs::entity::Entity;
use laurus_asset::Wanted;

use super::{Along, Coming, Waited};
use crate::Error;

const LONGER_THAN_A_DROP_TAKES: Duration = Duration::from_millis(100);

#[test]
fn nothing_is_still_brought_once_what_is_laid_is_let_go_of() {
    let is_done = Arc::new(AtomicBool::new(false));
    let mut along = Along::kept_in(env::temp_dir(), Wanted::default());

    along.coming = Some(Coming {
        entity: Entity::PLACEHOLDER,
        thread: thread::spawn({
            let is_done = Arc::clone(&is_done);

            move || {
                thread::sleep(LONGER_THAN_A_DROP_TAKES);
                is_done.store(true, Ordering::Release);

                Err(Error::NoDataFolder)
            }
        }),
        waited: Waited::Parts(Vec::new()),
    });

    drop(along);

    assert!(is_done.load(Ordering::Acquire));
}
