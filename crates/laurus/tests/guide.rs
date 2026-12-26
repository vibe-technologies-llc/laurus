use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use crate::{
    pages::{Block, Does, PAGES, Page, blocks},
    scratch::{PROGRAM, Scratch},
};

const NOTHING_IS_BROKEN: &str = "nothing is broken";
const MAY_BE_TOLD: &str = "nothing names it";

fn of_the_repository(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn blocks_of(page: &Page) -> Vec<Block<'_>> {
    blocks(page.text).unwrap_or_else(|info| {
        panic!(
            "a block of {} says nothing about what it is: {info:?}",
            page.file
        )
    })
}

fn ran(scratch: &Scratch, args: &[&str]) -> Output {
    scratch
        .program(PROGRAM)
        .args(args)
        .env("WAYLAND_DISPLAY", "no-window")
        .env("VK_DRIVER_FILES", "/dev/null")
        .output()
        .expect("laurus")
}

fn begun(project: &str, from: &str) -> Scratch {
    let scratch = Scratch::made();
    let new = ran(&scratch, &["new", project, "--from", from]);

    assert!(new.status.success(), "{new:?}");
    scratch
}

fn applied(folder: &Path, block: &Block<'_>) {
    match block.does {
        Does::Commands => {}

        Does::Adds(file) => {
            let path = folder.join(file);
            let mut text = fs::read_to_string(&path).expect("a file the page adds to");

            text.push('\n');
            text.push_str(&block.text);
            fs::write(path, text).expect("the file is written");
        }

        Does::Makes(file) => {
            let path = folder.join(file);

            assert!(!path.exists(), "{file} is there already");

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, &block.text).expect("the file is written");
        }

        Does::Quotes(file) => {
            let text = fs::read_to_string(folder.join(file)).expect("a file the page quotes");

            assert!(
                text.contains(&block.text),
                "{file} does not hold:\n{}",
                block.text
            );
        }
    }
}

fn is_checked_as_sound(scratch: &Scratch, project: &str) -> bool {
    let check = ran(scratch, &["check", project]);
    let said = String::from_utf8_lossy(&check.stdout);
    let mut lines = said.lines();

    let last = lines.next_back().unwrap_or_default();

    check.status.success()
        && last.starts_with(NOTHING_IS_BROKEN)
        && lines.all(|line| line.ends_with(MAY_BE_TOLD))
}

fn changed(file: &Path, was: &str, becomes: &str) {
    let text = fs::read_to_string(file).expect("a file");

    assert!(text.contains(was), "{} has no {was:?}", file.display());

    fs::write(file, text.replace(was, becomes)).expect("the file is written");
}

#[test]
fn what_the_pages_of_the_guide_say_of_their_projects_is_read_and_holds() {
    for page in &PAGES {
        let Some((project, from)) = page.project else {
            continue;
        };

        let scratch = begun(project, from);
        let folder = scratch.0.join(project);

        for block in blocks_of(page) {
            applied(&folder, &block);
        }

        assert!(is_checked_as_sound(&scratch, project), "{}", page.file);

        if folder.join("tests").exists() {
            let tested = ran(&scratch, &["test", project]);

            assert!(tested.status.success(), "{}: {tested:?}", page.file);
        }
    }
}

#[test]
fn a_block_that_no_longer_reads_is_told_by_the_check_of_its_project() {
    let scratch = begun("first", "walk");
    let folder = scratch.0.join("first");
    let broken = Block {
        does: Does::Adds("scenes/start.toml"),
        text: "[entities.tower]\nplace.at = [0.0]\n".to_owned(),
    };

    applied(&folder, &broken);

    assert!(!is_checked_as_sound(&scratch, "first"));
}

#[test]
fn the_tests_of_the_page_in_2d_fail_as_it_says_until_the_count_they_claim_is_changed() {
    let page = PAGES
        .iter()
        .find(|page| page.file == "first-scene-2d.md")
        .expect("the page");
    let scratch = begun("coins", "flat");
    let folder = scratch.0.join("coins");

    for block in blocks_of(page) {
        applied(&folder, &block);
    }

    changed(
        &folder.join("scripts/score.rhai"),
        "let coins_there_are = 3;",
        "let coins_there_are = 4;",
    );

    let as_it_was = ran(&scratch, &["test", "coins"]);

    changed(&folder.join("tests/level.rhai"), "of 3", "of 4");

    let as_it_is = ran(&scratch, &["test", "coins"]);

    assert!(!as_it_was.status.success(), "{as_it_was:?}");
    assert!(as_it_is.status.success(), "{as_it_is:?}");
}

#[test]
fn every_page_of_the_guide_is_read_and_every_link_in_it_leads_somewhere() {
    let written: BTreeSet<String> = fs::read_dir(of_the_repository("docs/guide"))
        .expect("the guide")
        .map(|entry| entry.expect("a page").file_name().display().to_string())
        .collect();
    let read: BTreeSet<String> = PAGES.iter().map(|page| page.file.to_owned()).collect();

    assert_eq!(written, read);

    let pages = PAGES.iter().map(|page| ("docs/guide", page.text));
    let readme = fs::read_to_string(of_the_repository("README.md")).expect("the readme");

    for (folder, text) in pages.chain([(".", readme.as_str())]) {
        for link in text.split("](").skip(1) {
            let target = link.split([')', '#']).next().unwrap_or_default();

            if target.is_empty() || target.contains("://") {
                continue;
            }

            let path = of_the_repository(folder).join(target);

            assert!(
                path.exists(),
                "{target} is linked from {folder} and is not there"
            );
        }
    }
}
