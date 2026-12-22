//! Kept and rejected refs: their numbers, their reuse, and that they stay (T-M1-139).

use svapna_memory::{CommitId, Seams};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

/// Names under svapna's namespaces that svapna doesn't write.
const ODD: [&str; 4] = [
    "kept/007",
    "kept/2147483648",
    "kept/x",
    "rejected/99999999999",
];

fn accept(lab: &Lab, mem: &Repo, outside: CommitId) -> CommitId {
    let last = mem.at();
    lab.set_live(outside);
    mem.sees("held", outside, last);
    mem.accept().expect("an acknowledge")
}

fn put_back(lab: &Lab, mem: &Repo, outside: CommitId) {
    let last = mem.at();
    lab.set_live(outside);
    mem.sees("held", outside, last);
    mem.put_back().expect("a revert");
    mem.assert_ok("put back", last);
}

#[test]
fn t139_numbers_and_reuse() {
    let lab = Lab::trusted("numbers");
    let last = lab.mem.commit;
    let odd = good_on(&lab, last, "odd");
    let kept = |n: &str| format!("refs/svapna/kept/{n}");
    plant_ref(&lab, &kept("1"), odd);
    plant_ref(&lab, &kept("3"), odd);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let first = accept(&lab, &mem, rewritten(&lab, "one"));
    let mut want = these(&[("kept/1", odd), ("kept/3", odd), ("kept/4", last)]);
    assert_eq!(numbered(&lab), want);

    let bad = good_on(&lab, last, "rejected");
    put_back(&lab, &mem, bad);
    want.insert("rejected/1".to_owned(), bad.to_string());
    assert_eq!(numbered(&lab), want);

    for name in ODD {
        plant_ref(&lab, &format!("refs/svapna/{name}"), odd);
        want.insert(name.to_owned(), odd.to_string());
    }
    let second = accept(&lab, &mem, rewritten(&lab, "two"));
    want.insert("kept/5".to_owned(), first.to_string());
    let worse = good_on(&lab, last, "another");
    put_back(&lab, &mem, worse);
    want.insert("rejected/2".to_owned(), worse.to_string());
    assert_eq!(numbered(&lab), want);

    // Both commits already have a ref of their own.
    plant_ref(&lab, &kept("3"), second);
    want.insert("kept/3".to_owned(), second.to_string());
    let third = accept(&lab, &mem, rewritten(&lab, "three"));
    put_back(&lab, &mem, bad);
    assert_eq!(numbered(&lab), want);

    drop_fixture_refs(&lab);
    mem.repo.gc().expect("gc");
    assert_eq!(numbered(&lab), want, "packed, none gone");
    accept(&lab, &mem, rewritten(&lab, "four"));
    want.insert("kept/6".to_owned(), third.to_string());
    assert_eq!(numbered(&lab), want, "numbered on from packed refs");
    assert_all_guarded(&lab, &spy, t0());
    lab.assert_sound("numbers");
}

#[test]
fn t139_names_svapna_does_not_write() {
    let lab = Lab::trusted("odd-name");
    let last = lab.mem.commit;
    plant_ref(&lab, "refs/svapna/kept/007", last);
    let mem = lab.begin();
    accept(&lab, &mem, rewritten(&lab, "one"));
    let want = these(&[("kept/007", last), ("kept/1", last)]);
    assert_eq!(numbered(&lab), want, "an odd name doesn't count as kept");

    // A file that is no ref already has the next name.
    let lab = Lab::trusted("odd-file");
    let last = lab.mem.commit;
    let odd = lab.repo().join("refs/svapna/kept/1");
    put(&odd, "junk text");
    let mem = lab.begin();
    accept(&lab, &mem, rewritten(&lab, "one"));
    let kept = std::fs::read_to_string(lab.repo().join("refs/svapna/kept/2"));
    assert_eq!(kept.expect("the next name"), format!("{last}\n"));
    assert_eq!(std::fs::read(&odd).expect("odd"), b"junk text");
}
