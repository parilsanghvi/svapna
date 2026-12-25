//! The golden night: MEM-D and NIGHT-D, with the tree worked out by hand (T-D3-24).

use svapna_dream::Change;

use crate::build::*;
use crate::lab::*;
use crate::mem::NONE;
use crate::night_d::*;

#[test]
fn t24_the_golden_night() {
    let night = night_d();
    let out = night.run();
    assert_eq!((out.waits(), out.faults()), (vec![], vec![]));
    assert_eq!(out.told(), NONE);

    let want = after_d();
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("utf-8");
    for (path, bytes) in &want.0 {
        let got = out.mem.files.0.get(path).map(|bytes| text(bytes));
        assert_eq!(got, Some(text(bytes)), "{path}");
    }
    let paths = |files: &Files| files.0.keys().cloned().collect::<Vec<_>>();
    assert_eq!(paths(&out.mem.files), paths(&want));
    assert_eq!(out.built.files.len(), 17);
}

#[test]
fn t24_its_ledger_lines() {
    let night = night_d();
    let out = night.run();
    let mut want: Vec<Change> = night.list.iter().flat_map(|d| d.own.clone()).collect();
    assert_eq!(out.built.changes.len(), want.len());
    for change in &out.built.changes {
        let at = want.iter().position(|other| other == change);
        want.remove(at.expect("one of the operations' own"));
    }
    assert_eq!(want, []);
    let mut keys = out.keys();
    keys.retain(|key| !key.starts_with("source") && !key.starts_with("approved"));
    keys.sort_unstable();
    let bench = |id: &str, state: &str| format!("bench:{id}:{state}:{TONIGHT}");
    let want = [
        bench("pc000004", "None"),
        bench("pc000005", "Probation"),
        bench("ph000001", "Stale"),
        bench("ph000003", "None"),
        bench("vb000002", "None"),
        "scoreSet:pc000004:promoted".to_owned(),
        "scoreSet:vb000002:promoted".to_owned(),
    ];
    assert_eq!(keys, want);
    let set = out.mem.state.ledger.nodes[&crate::nodes::id("pc000004")].score;
    assert_eq!(set, Some(FIFTY));
}
