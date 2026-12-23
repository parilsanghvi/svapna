//! What is left out when the section doesn't fit its budget (RS8, RS10): T-M3-27 to 30.

use crate::build::Files;
use crate::fix::*;
use crate::h::{From, NewCommit};
use crate::nodes::{PA, Rng};
use crate::w::U;

/// The section RS8 leaves of these entries: entries go from the end, the project's first, until the heading and the body fit.
fn cut_to(user: &[String], project: &[String], budget: u64) -> (String, usize, usize) {
    let (mut kept_user, mut kept_project) = (user.len(), project.len());
    loop {
        let cut = kept_user + kept_project < user.len() + project.len();
        if kept_user + kept_project == 0 {
            return (String::new(), 0, 0);
        }
        let text = body(&user[..kept_user], &project[..kept_project], cut);
        if est(&text) <= budget {
            return (text, kept_user, kept_project);
        }
        if kept_project > 0 {
            kept_project -= 1;
        } else {
            kept_user -= 1;
        }
    }
}

/// The body's bytes with every entry of these sizes in it.
fn whole(user: &[usize], project: &[usize]) -> usize {
    let line = |size: &usize| "x".repeat(size - 1) + "\n";
    let user: Vec<String> = user.iter().map(line).collect();
    let project: Vec<String> = project.iter().map(line).collect();
    HEADING.len() + body(&user, &project, false).len()
}

async fn kept(user: &[usize], project: &[usize], budget: u64) -> (usize, usize, bool, usize) {
    let opened = U::of("kept", &sized(user, project)).open(PA, budget).await;
    let shown = &opened.start.shown;
    assert_eq!(
        opened.section.lines().filter(|l| *l == CUT).count(),
        usize::from(opened.start.cut && !opened.section.is_empty())
    );
    let bytes = HEADING.len() + opened.section.len();
    (
        shown.user.len(),
        shown.project.len(),
        opened.start.cut,
        bytes,
    )
}

/// T-M3-27 (RS8): exactly three bytes a token fit whole, and one byte more is cut, at a small budget and at the default.
#[tokio::test(flavor = "multi_thread")]
async fn t27_the_edge() {
    for (user, project, budget) in [
        (vec![99, 88], vec![114, 115], 219),
        (vec![180; 10], vec![0; 0], 2_000),
    ] {
        let mut project = project;
        let limit = usize::try_from(budget).expect("small") * 3;
        if project.is_empty() {
            project = vec![190; 20];
            let over = whole(&user, &project).checked_sub(limit);
            let short = limit.checked_sub(whole(&user, &project));
            project[19] = project[19] + short.unwrap_or(0) - over.unwrap_or(0);
        }
        assert_eq!(whole(&user, &project), limit);
        let all = (user.len(), project.len(), false, limit);
        assert_eq!(kept(&user, &project, budget).await, all, "{budget}");
        *project.last_mut().expect("an entry") += 1;
        let one_more = kept(&user, &project, budget).await;
        assert!(one_more.2 && one_more.1 < project.len(), "{one_more:?}");
        assert!(one_more.3 <= limit);
    }
}

/// T-M3-28 (RS8, RS10): MEM at each budget one below what it needed, in PR1's sizes.
#[tokio::test(flavor = "multi_thread")]
async fn t28_step_by_step() {
    let u = U::of("steps", &mem());
    let tree = mem();
    let user = lines(&tree, &["user/nodes/7k2m9qxa", "user/nodes/p8d2r7wc"]);
    let project = lines(&tree, &["PA/nodes/0d4vh8tr", "PA/nodes/9c3t6fyz"]);
    for (budget, bytes, in_user, in_project) in [
        (219, 642, 2, 2),
        (218, 559, 2, 1),
        (190, 425, 2, 0),
        (145, 337, 1, 0),
        (116, 0, 0, 0),
    ] {
        let opened = u.open(PA, budget).await;
        let cut = in_user + in_project < 4;
        let want = if in_user == 0 {
            String::new()
        } else {
            body(&user[..in_user], &project[..in_project], cut)
        };
        assert_eq!(opened.section, want, "{budget}");
        assert_eq!(opened.section.len(), bytes, "{budget}");
        assert_eq!(opened.start.shown.user, [U1, U2][..in_user], "{budget}");
        assert_eq!(opened.start.shown.project, [A1, A3][..in_project]);
        assert_eq!(opened.start.cut, cut, "{budget}");
        assert!(opened.start.commit.is_some(), "{budget}");
        if cut && in_user > 0 {
            let end = format!("\n{CUT}\n</memory-root>");
            assert!(opened.section.ends_with(&end), "{budget}");
        }
    }
}

/// T-M3-29 (RS8): the cut line counts, the project's label goes with its last entry, and neither makes more go than must.
#[tokio::test(flavor = "multi_thread")]
async fn t29_the_cut_line_and_the_label() {
    let project = [33; 10];
    let user = [42];
    let all = whole(&user, &project);
    assert_eq!((all - 4) % 3, 0, "over by 4 bytes");
    let budget = u64::try_from((all - 4) / 3).expect("small");
    let got = kept(&user, &project, budget).await;
    assert_eq!((got.0, got.1, got.2), (1, 8, true), "33 freed and 30 added");

    let left = |entry: usize| whole(&[60, 60], &[entry]) - entry + CUT.len() + 1;
    for (over, users) in [(10, 2), (21, 1)] {
        let entry = 50;
        let pad = (0..3).find(|pad| (left(entry) + pad - over) % 3 == 0);
        let pad = pad.expect("one of three");
        let user = [60 + pad, 60];
        let bytes = whole(&user, &[entry]) - entry + CUT.len() + 1 - over;
        let budget = u64::try_from(bytes / 3).expect("small");
        let got = kept(&user, &[entry], budget).await;
        assert_eq!((got.0, got.1, got.2), (users, 0, true), "{over} over");
    }

    let all = whole(&[62, 60], &[50]);
    let pad = (3 - all % 3) % 3;
    let user = [62 + pad, 60];
    let budget = u64::try_from((all + pad) / 3).expect("small");
    let got = kept(&user, &[50], budget).await;
    assert_eq!(
        got,
        (2, 1, false, all + pad),
        "no room is made for the line"
    );
}

/// T-M3-30 (RS8, RS10, PN6): seed 30, 100 random memories at 20 budgets each: what is kept is what RS8 leaves, and one entry more wouldn't fit.
#[tokio::test(flavor = "multi_thread")]
async fn t30_random_roots_and_budgets() {
    let mut rng = Rng::new(30);
    println!("seed 30");
    let mut u = U::of("random-cut", &mem_0());
    for round in 0..100 {
        let user = rng.list(20, |rng| 30 + rng.below(160));
        let own = rng.list(20, |rng| 30 + rng.below(160));
        let mut tree = sized(&user, &own);
        let ids = |scope: &str| -> Vec<String> {
            let root = tree.node(&format!("{scope}/root"));
            root.links.iter().map(|link| link.to.to_string()).collect()
        };
        let (user, own) = (ids("user"), ids("PA"));
        let mut both = own.clone();
        for id in &user {
            if rng.below(4) == 0 {
                both.insert(rng.below(both.len() + 1), id.clone());
            }
        }
        tree.root("PA", both.iter().map(String::as_str));
        let all = NewCommit::new(From::Nothing, "random\n", between(&Files::default(), &tree));
        let commit = u.lab.import(&[all])[0];
        u = u.at(commit);
        let at = |scope: &str, ids: &[String]| -> Vec<String> {
            let at = ids.iter().map(|id| format!("{scope}/nodes/{id}"));
            let at: Vec<String> = at.collect();
            lines(&tree, &at.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let (user_lines, own_lines) = (at("user", &user), at("PA", &own));
        for _ in 0..20 {
            let budget = u64::try_from(rng.below(2_101)).expect("small");
            let opened = u.open(PA, budget).await;
            let (text, in_user, in_own) = cut_to(&user_lines, &own_lines, budget);
            let what = format!("round {round}, budget {budget}");
            assert_eq!(opened.section, text, "{what}");
            assert_eq!(opened.start.shown.user, user[..in_user], "{what}");
            assert_eq!(opened.start.shown.project, own[..in_own], "{what}");
            let cut = in_user + in_own < user.len() + own.len();
            assert_eq!(opened.start.cut, cut, "{what}");
            assert!(text.is_empty() || est(&text) <= budget, "{what}");
            assert!(in_own == 0 || in_user == user.len(), "{what}");
        }
    }
}
