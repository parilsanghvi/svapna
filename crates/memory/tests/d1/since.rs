//! `commits_since` on lines of every shape: the commits after the one a night was decided on (V2.5 D3 WR6, WR13).

use svapna_memory::{Action, Actor, CommitId, MemoryError, RepoState, Unclear};

use crate::find_run::*;
use crate::h::*;
use crate::runs::*;

fn since(l: &Line, base: CommitId, head: CommitId) -> svapna_memory::Line {
    let line = l.trusting(head).reader.commits_since(base, head, far());
    line.expect("the line")
}

#[track_caller]
fn assert_ids(what: &str, line: &svapna_memory::Line, want: &[CommitId]) {
    let ids: Vec<_> = line.commits.iter().map(|commit| commit.id).collect();
    assert_eq!(ids, want, "{what}");
}

#[test]
fn since_on_a_straight_line() {
    let l = Line::new("since-straight");
    let line = since(&l, l.b0, l.u2);
    assert!(line.odd.is_none(), "{:?}", line.odd);
    assert_ids("newest first, without the base", &line, &[l.u2, l.u1, l.c]);
    let before: Vec<_> = line.commits.iter().map(|commit| commit.before).collect();
    assert_eq!(before, [Some(l.u1), Some(l.c), Some(l.b0)]);
    let [u2, _, c] = &line.commits[..] else {
        panic!("three commits");
    };
    let said = (u2.trailers.actor, u2.trailers.action);
    assert_eq!(
        (said, &u2.trailers.dream_run),
        ((Actor::User, Action::Edit), &None)
    );
    assert_eq!(c.trailers.actor, Actor::Dream);
    assert_eq!(c.trailers.dream_run, Some(run_id(R)));
    let time = l.lab.header(l.u2);
    let time = time
        .iter()
        .find(|line| line.starts_with("committer"))
        .expect("a time");
    let seconds: u64 = time
        .rsplit(' ')
        .nth(1)
        .expect("seconds")
        .parse()
        .expect("a number");
    let made = u2
        .time
        .expect("a time")
        .duration_since(std::time::SystemTime::UNIX_EPOCH);
    assert_eq!(made.expect("after 1970").as_secs(), seconds);
}

#[test]
fn since_the_head_itself_and_since_a_commit_that_is_nowhere() {
    let l = Line::new("since-nowhere");
    let line = since(&l, l.u2, l.u2);
    assert!(line.commits.is_empty() && line.odd.is_none());
    let all = [l.u2, l.u1, l.c, l.b0, l.f];
    let line = since(&l, commit_id(crate::nodes::H2), l.u2);
    assert_ids("to the first one", &line, &all);
    assert!(line.odd.is_none(), "{:?}", line.odd);
    let line = since(&l, l.u2, l.c);
    assert_ids("a base above the head", &line, &all[2..]);
}

#[test]
fn since_past_an_accepted_outside_change() {
    let l = Line::new("since-accepted");
    let odd = l.next("not svapna's message", &[l.c]);
    let merge = l.next("a merge", &[odd, l.b0]);
    let ack = l.ack(merge, Some(l.c));
    let top = l.next(&message("edit"), &[ack]);
    let line = since(&l, l.b0, top);
    assert_ids("the range is passed", &line, &[top, ack, l.c]);
    assert!(line.odd.is_none(), "{:?}", line.odd);
    assert_eq!(
        line.commits[1].before,
        Some(l.c),
        "where the outside change began"
    );
    assert_eq!(line.commits[1].trailers.action, Action::Acknowledge);
    let line = since(&l, odd, top);
    assert_ids(
        "a base inside the range",
        &line,
        &[top, ack, l.c, l.b0, l.f],
    );
    let alone = l.ack(merge, None);
    let line = since(&l, l.b0, alone);
    assert_ids("a range from nowhere", &line, &[alone]);
    assert_eq!(line.commits[0].before, None);
}

#[test]
fn since_stops_at_what_nobody_can_judge() {
    let l = Line::new("since-odd");
    let hello = l.next("hello\n", &[l.c]);
    let top = l.next(&message("edit"), &[hello]);
    let line = since(&l, l.b0, top);
    assert_ids("above another program's", &line, &[top]);
    assert!(
        matches!(line.odd, Some(Unclear::Unparsed(id)) if id == hello),
        "{:?}",
        line.odd
    );

    let merge = l.next(&message("edit"), &[l.c, l.b0]);
    let line = since(&l, l.b0, merge);
    assert_ids("a merge on top", &line, &[]);
    assert!(
        matches!(line.odd, Some(Unclear::Merge(id)) if id == merge),
        "{:?}",
        line.odd
    );

    let line = since(&l, hello, top);
    assert_ids("the base itself isn't judged", &line, &[top]);
    assert!(line.odd.is_none(), "{:?}", line.odd);

    std::fs::remove_file(l.lab.loose(l.u1.0)).expect("delete");
    let line = since(&l, l.b0, l.u2);
    assert_ids("above a lost one", &line, &[l.u2]);
    assert!(
        matches!(line.odd, Some(Unclear::Broken(id)) if id == l.u1),
        "{:?}",
        line.odd
    );
}

#[test]
fn since_says_when_it_is_not_now() {
    let l = Line::new("since-later");
    let reason = l.lab.refused();
    let state = RepoState::Unavailable {
        reason: reason.clone(),
    };
    let mem = l.lab.memory_on(state, real_git());
    let got = mem.reader.commits_since(l.b0, l.u2, far());
    assert_unavailable_error("unavailable", got, &reason);
    let past = std::time::Instant::now();
    let got = l.trusting(l.u2).reader.commits_since(l.b0, l.u2, past);
    assert!(matches!(got, Err(MemoryError::NotNow { .. })), "{got:?}");
}
