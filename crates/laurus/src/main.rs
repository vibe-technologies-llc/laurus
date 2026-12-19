use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod windowed {
    use std::{error::Error as _, num::NonZeroU32, process::ExitCode};

    use laurus_runtime::{Extent, Request, Session, Validation};

    const WIDTH: NonZeroU32 = NonZeroU32::new(1280).unwrap();
    const HEIGHT: NonZeroU32 = NonZeroU32::new(720).unwrap();

    pub fn run() -> ExitCode {
        let request = Request {
            title: "Laurus".to_owned(),
            application: "laurus".to_owned(),
            extent: Extent::new(WIDTH, HEIGHT),
        };

        let Err(error) =
            Session::open(&request, Validation::of_this_build()).and_then(Session::run)
        else {
            return ExitCode::SUCCESS;
        };

        eprintln!("laurus: {error}");

        let mut cause = error.source();

        while let Some(because) = cause {
            eprintln!("  because {because}");
            cause = because.source();
        }

        ExitCode::FAILURE
    }
}

#[cfg(not(target_os = "linux"))]
mod windowed {
    use std::process::ExitCode;

    pub fn run() -> ExitCode {
        eprintln!("laurus: no window can be opened on this system yet");

        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    windowed::run()
}
