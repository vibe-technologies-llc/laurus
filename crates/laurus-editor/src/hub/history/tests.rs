use laurus_git::{Head, Id, Tracking};

use super::{Kept, NOTHING_UNCOMMITTED, UP_TO_DATE};

fn kept(head: Head, changes: usize, tracking: Option<(usize, usize)>) -> Kept {
    Kept {
        head,
        changes,
        tracking: tracking.map(|(ahead, behind)| Tracking {
            remote: "origin".to_owned(),
            ahead,
            behind,
        }),
        commits: Vec::new(),
    }
}

fn on_main(changes: usize, tracking: Option<(usize, usize)>) -> Kept {
    kept(Head::Branch("main".to_owned()), changes, tracking)
}

#[test]
fn how_far_a_branch_is_from_its_upstream_is_said_in_words_and_only_when_one_is_known() {
    let said = |tracking| on_main(0, tracking).tracking_said();

    assert_eq!(said(None), None);
    assert_eq!(said(Some((0, 0))).as_deref(), Some(UP_TO_DATE));
    assert_eq!(said(Some((3, 0))).as_deref(), Some("3 ahead"));
    assert_eq!(said(Some((0, 1))).as_deref(), Some("1 behind"));
    assert_eq!(said(Some((2, 5))).as_deref(), Some("2 ahead, 5 behind"));
}

#[test]
fn uncommitted_work_is_counted_and_none_is_said_plainly() {
    assert_eq!(on_main(0, None).uncommitted(), NOTHING_UNCOMMITTED);
    assert_eq!(on_main(1, None).uncommitted(), "1 uncommitted change");
    assert_eq!(on_main(4, None).uncommitted(), "4 uncommitted changes");
}

#[test]
fn a_head_is_named_as_a_branch_one_with_nothing_committed_or_a_commit() {
    let id = Id::named("0123456789abcdef0123456789abcdef01234567").expect("an id");

    assert_eq!(on_main(0, None).branch(), "main");
    assert_eq!(
        kept(Head::Unborn("main".to_owned()), 0, None).branch(),
        "main, nothing committed"
    );
    assert_eq!(
        kept(Head::Detached(id), 0, None).branch(),
        "Detached at 0123456"
    );
}
