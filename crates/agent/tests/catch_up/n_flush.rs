//! A take whose start can't be stored: T-i340-12, and the flush T-CU-42 asks for.

use crate::c::*;
use crate::flog::*;

const TAKE: &str = "catchUpStarted";

/// T-CU-42: the start of a take is on the disk before the copy moves (R1).
#[test]
fn n12_the_start_is_flushed_first() {
    let (w, tip) = done1("n12o");
    w.user_edits();
    let log = Flog::on(&w.lab.home, &[]);
    let up = w.catch();
    let want = ["append catchUpStarted", "flush catchUpStarted", "branch"];
    assert_eq!(log.entries()[..3], want);
    w.taken(&up, Some(&tip), &user_want());
}

/// T-i340-12: the start of a take that can't be stored is taken back, or closed by the skip, and no later start or task acts on it (FS4).
fn t12_row(row: &str, fails: &[Fail]) {
    let (w, tip) = done1(&format!("n12{row}"));
    w.user_edits();
    let copy = w.copy();
    let left = row == "c";
    let kinds = w.kinds();
    for n in 1..=2 {
        let log = Flog::on(&w.lab.home, fails);
        let up = w.catch();
        drop(log);
        if left || n == 1 {
            w.is_skip(&up, "failed", None, &[]);
        } else {
            assert_eq!(up.events, Vec::new(), "{row}: one line for one cause");
        }
        assert_eq!(w.copy(), copy, "{row}: the copy");
    }
    let mut want = kinds;
    let new: &[&str] = if left {
        &[TAKE, "catchUpSkipped", TAKE, "catchUpSkipped"]
    } else {
        &["catchUpSkipped"]
    };
    want.extend(s(new));
    assert_eq!(w.kinds(), want, "{row}");
    let messages = w.messages();
    assert_eq!(
        w.repair_take(),
        Vec::new(),
        "{row}: a start repairs nothing"
    );
    assert_eq!(w.messages(), messages, "{row}: no note");
    assert_eq!((w.copy(), w.kinds()), (copy, want), "{row}");
    w.taken(&w.catch(), Some(&tip), &user_want());
}

rows! { t12_row:
    n12_a_half_written("a", &[Fail::Write(TAKE, Cut::Half)]);
    n12_b_not_flushed("b", &[Fail::Flush(TAKE)]);
    n12_c_not_taken_back("c", &[Fail::Flush(TAKE), Fail::Back]);
}
