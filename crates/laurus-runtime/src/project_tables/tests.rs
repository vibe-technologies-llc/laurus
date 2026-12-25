use std::{
    collections::BTreeMap,
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use laurus_script::{DEEPEST_VALUE, LONGEST_TEXT, MOST_IN_A_LIST, MOST_IN_A_TABLE, Said};

use super::{MOST_BYTES_OF_A_TABLE_FILE, ProjectTables, TableFault, table_at, table_in};
use crate::{
    net::files::{Compared, Differs, FilesPlayed, Holds, files_read},
    roots::Roots,
    watch::Watcher,
};

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-tables-{}-{}",
            process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn roots(&self) -> Roots {
        Roots::of(&self.0.join("scene.toml"), None, &self.0.join("sources"))
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).expect("a file");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn entries(of: Said) -> BTreeMap<String, Said> {
    match of {
        Said::Table(entries) => entries,
        other => panic!("{other:?}"),
    }
}

fn refused(text: &str) -> String {
    table_in(text).expect_err("refused").to_string()
}

#[test]
fn every_kind_of_toml_value_is_given_as_what_a_script_holds() {
    let read = entries(
        table_in(
            "count = 3\nnumber = 1.5\nflag = true\ntext = \"ab\"\nlist = [1, \"x\", []]\n\n[table]\nin = { deeper = false }\n",
        )
        .expect("read"),
    );

    let text = |text: &str| Said::Text(text.to_owned());
    let table = |name: &str, said: Said| Said::Table(BTreeMap::from([(name.to_owned(), said)]));

    assert_eq!(read["count"], Said::Count(3));
    assert_eq!(read["number"], Said::Number(1.5));
    assert_eq!(read["flag"], Said::Flag(true));
    assert_eq!(read["text"], text("ab"));
    assert_eq!(
        read["list"],
        Said::List(vec![Said::Count(1), text("x"), Said::List(Vec::new())])
    );
    assert_eq!(
        read["table"],
        table("in", table("deeper", Said::Flag(false)))
    );
}

#[test]
fn a_header_that_says_it_is_a_table_is_not_shown_and_any_other_key_is() {
    let headed = entries(table_in("laurus = \"table\"\nversion = 1\na = 1\n").expect("read"));
    let bare = entries(table_in("a = 1\n").expect("read"));
    let other = entries(table_in("laurus = \"leaf\"\nversion = 2\n").expect("read"));

    assert_eq!(headed, bare);
    assert_eq!(other.keys().collect::<Vec<_>>(), ["laurus", "version"]);
}

#[test]
fn a_date_and_a_number_that_is_none_are_refused_by_name_and_what_is_no_toml_as_such() {
    assert_eq!(
        refused("[levels]\nwhen = [2025-01-02T03:04:05]\n"),
        "levels.when.0 is a date, which a script cannot hold"
    );
    assert_eq!(refused("odds = nan\n"), "odds is no number");
    assert_eq!(refused("odds = -inf\n"), "odds is no number");
    assert!(matches!(
        table_in("a = = 1\n"),
        Err(TableFault::NotToml { .. })
    ));
}

#[test]
fn as_many_values_and_texts_as_a_script_may_hold_are_taken_and_one_more_is_not() {
    let listed = |one: usize, other: usize| {
        let zeros = |many: usize| vec!["0"; many].join(",");

        format!("a = [{}]\nb = [{}]\n", zeros(one), zeros(other))
    };
    let entered = |many: usize| {
        (0..many)
            .map(|at| format!("k{at} = 0\n"))
            .collect::<String>()
    };
    let texts = |bytes: usize| {
        let half = "x".repeat(bytes / 2);
        let rest = "x".repeat(bytes - bytes / 2);

        format!("a = \"{half}\"\nb = \"{rest}\"\n")
    };
    let nested = |lists: usize| format!("a = {}1{}\n", "[".repeat(lists), "]".repeat(lists));

    assert!(table_in(&listed(MOST_IN_A_LIST - 1, 1)).is_ok());
    assert!(table_in(&listed(MOST_IN_A_LIST, 1)).is_err());
    assert!(table_in(&entered(MOST_IN_A_TABLE)).is_ok());
    assert!(table_in(&entered(MOST_IN_A_TABLE + 1)).is_err());
    assert!(table_in(&texts(LONGEST_TEXT)).is_ok());
    assert!(table_in(&texts(LONGEST_TEXT + 1)).is_err());
    assert!(table_in(&nested(DEEPEST_VALUE - 2)).is_ok());
    assert!(table_in(&nested(DEEPEST_VALUE - 1)).is_err());
}

#[test]
fn a_file_of_as_many_bytes_as_a_table_may_be_is_read_and_a_longer_one_is_not() {
    let scratch = Scratch::new();
    let most = MOST_BYTES_OF_A_TABLE_FILE as usize;
    let of = |bytes: usize| format!("a = 1\n#{}", "x".repeat(bytes - 7));

    scratch.write("fits.toml", &of(most));
    scratch.write("long.toml", &of(most + 1));

    assert!(table_at(&scratch.0.join("fits.toml")).is_ok());
    assert!(matches!(
        table_at(&scratch.0.join("long.toml")),
        Err(TableFault::TooLarge { bytes, .. }) if bytes == MOST_BYTES_OF_A_TABLE_FILE + 1
    ));
}

#[test]
fn a_missing_file_and_one_outside_the_folders_are_refused_apart() {
    let scratch = Scratch::new();
    let mut tables = ProjectTables::within(scratch.roots(), &Watcher::default());

    let absolute = scratch.0.join("there.toml");

    scratch.write("there.toml", "a = 1\n");

    assert!(matches!(
        tables.table("gone.toml", None),
        Err(TableFault::Missing)
    ));
    assert!(matches!(
        tables.table("../there.toml", None),
        Err(TableFault::Outside)
    ));
    assert!(matches!(
        tables.table(absolute.to_str().expect("a path"), None),
        Err(TableFault::Outside)
    ));
    assert!(tables.table("there.toml", None).is_ok());
}

fn comes_to(tables: &mut ProjectTables, wanted: i64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);

    while Instant::now() < deadline {
        let now = tables.table("t.toml", None).ok();

        if now.is_some_and(|now| entries(Said::clone(&now))["a"] == Said::Count(wanted)) {
            return true;
        }

        thread::sleep(Duration::from_millis(20));
    }

    false
}

#[test]
fn a_rewritten_table_is_what_the_next_call_gives_and_a_broken_rewrite_leaves_the_old_one() {
    const POLLS_EVERY: Duration = Duration::from_millis(20);

    let scratch = Scratch::new();
    let watcher = Watcher::within_every(scratch.roots(), POLLS_EVERY);

    let mut tables = ProjectTables::within(scratch.roots(), &watcher);

    assert!(tables.table("t.toml", None).is_err());

    scratch.write("t.toml", "a = 1\n");

    assert!(comes_to(&mut tables, 1));

    scratch.write("t.toml", "a = 2\n");

    assert!(comes_to(&mut tables, 2));

    scratch.write("t.toml", "a = = 3\n");
    thread::sleep(POLLS_EVERY * 5);

    assert!(comes_to(&mut tables, 2));

    scratch.write("t.toml", "a = 40\n");

    assert!(comes_to(&mut tables, 40));
}

#[test]
fn a_table_read_is_told_to_the_others_of_a_network_game_as_one_of_its_files() {
    let ours = Scratch::new();
    let theirs = Scratch::new();

    ours.write("t.toml", "a = 1\n");
    theirs.write("t.toml", "a = 2\n");

    let [ours_read, theirs_read] = [&ours, &theirs].map(|scratch| {
        let played = FilesPlayed::default();
        let mut tables = ProjectTables::within(scratch.roots(), &Watcher::default());

        tables.table("t.toml", Some(&played)).expect("read");

        played
    });
    let (mut at_the_host, mut at_the_guest) = (Compared::default(), Compared::default());

    for message in at_the_host.tells(&ours_read) {
        at_the_guest.hears(files_read(&message).expect("read"));
    }

    at_the_guest.tells(&theirs_read);

    assert!(at_the_guest.differs.iter().eq([&Differs::Written {
        holds: Holds::ATable,
        file: "t.toml".to_owned(),
    }]));
}
