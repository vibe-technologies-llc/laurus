use std::{
    io::{self, ErrorKind},
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::Duration,
};

const MOST_TRIES: u32 = 10;
const BETWEEN_TWO: Duration = Duration::from_millis(100);

const fn may_yet_be_let_in(error: ErrorKind) -> bool {
    matches!(error, ErrorKind::PermissionDenied | ErrorKind::NotFound)
}

pub fn tried_for_a_while<T>(
    is_let_go: &AtomicBool,
    mut tries: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let mut tried = 1;

    loop {
        match tries() {
            Err(error)
                if may_yet_be_let_in(error.kind())
                    && tried < MOST_TRIES
                    && !is_let_go.load(Ordering::Relaxed) =>
            {
                tried += 1;
                sleep(BETWEEN_TWO);
            }

            done => return done,
        }
    }
}
