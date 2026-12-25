use std::{
    io::{BufRead, BufReader},
    process::{Child, Stdio},
};

use crate::scratch::{PROGRAM, Scratch};

struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

pub fn first_said_as_it_serves(scratch: &Scratch, what: &str) -> String {
    first_said_as_it_serves_with(scratch, &[what])
}

pub fn first_said_as_it_serves_with(scratch: &Scratch, words: &[&str]) -> String {
    let mut served = Served(
        scratch
            .program(PROGRAM)
            .arg("serve")
            .args(words)
            .args(["--port", "0"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("laurus"),
    );

    let said = served.0.stdout.take().expect("what it says");
    let mut first = String::new();

    BufReader::new(said).read_line(&mut first).expect("a line");

    first
}

#[test]
fn a_projects_folder_is_served_by_the_scene_the_project_opens_with() {
    let scratch = Scratch::made();

    let begun = scratch
        .program(PROGRAM)
        .args(["new", "orchard"])
        .status()
        .expect("laurus");

    assert!(begun.success());

    for named in [
        "orchard",
        "orchard/project.toml",
        "orchard/scenes/start.toml",
    ] {
        let said = first_said_as_it_serves(&scratch, named);

        assert!(
            said.starts_with("serving orchard/scenes/start.toml at "),
            "{named}: {said}"
        );
    }
}
