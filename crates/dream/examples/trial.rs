//! Compares the owner's marks with what the trial nights did: `trial <dream-trial folder> [<id>=stored|waiting|rejected]...` (V2.5 D5 TN).
//! A mark that goes against one of the owner's own rules is scored as the outcome given for its id.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io};

use svapna_dream::trial::{
    MARKS, Mark, NightRead, REPORT, Verdict, compare, halves, read_marks, read_outcomes,
};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(folder) = args.next() else {
        eprintln!("which dream-trial folder?");
        return ExitCode::from(2);
    };
    match told(Path::new(&folder), args) {
        Ok(Verdict::Passed) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

fn told(folder: &Path, own: impl Iterator<Item = String>) -> Result<Verdict, String> {
    let own = own.map(|rule| by_rule(&rule).ok_or_else(|| format!("what is \"{rule}\"?")));
    let own = own.collect::<Result<BTreeMap<_, _>, _>>()?;
    let nights = nights(folder)?;
    let all = compare(&nights, &own)?;
    println!("{:?} after {} nights", all.verdict, nights.len());
    // While it goes on, nothing is told that could colour the next marks.
    if all.verdict == Verdict::GoesOn {
        return Ok(all.verdict);
    }
    let pairs: Vec<_> = all.pairs.values().copied().collect();
    let count = |mark| pairs.iter().filter(|(one, _)| *one == mark).count();
    println!(
        "{} candidates: {} keep now, {} keep if repeated, {} never; {} half differences",
        pairs.len(),
        count(Mark::Now),
        count(Mark::IfRepeated),
        count(Mark::Never),
        halves(&pairs)
    );
    for (id, pair) in all.pairs.iter().filter(|(_, pair)| halves(&[**pair]) > 0) {
        println!("{id}: marked {:?}, {:?}", pair.0, pair.1);
    }
    for id in &all.broken {
        println!("{id}: marked never, stored on some night");
    }
    for id in &all.vanished {
        println!("{id}: marked never, gone without being rejected; look where it went");
    }
    Ok(all.verdict)
}

/// The pages of every night, oldest first.
fn nights(folder: &Path) -> Result<Vec<NightRead>, String> {
    let runs = folder.join("dreams").join("runs");
    let found = fs::read_dir(&runs).and_then(Iterator::collect::<io::Result<Vec<_>>>);
    let found = found.map_err(|why| format!("{}: {why}", runs.display()))?;
    let mut runs: Vec<PathBuf> = found.iter().map(fs::DirEntry::path).collect();
    runs.retain(|run| run.join(MARKS).is_file());
    runs.sort();
    runs.iter().map(|run| night(run)).collect()
}

fn night(run: &Path) -> Result<NightRead, String> {
    let page = run.join(MARKS);
    let failed = |why: String| format!("{}: {why}", page.display());
    let marks = fs::read_to_string(&page).map_err(|why| failed(why.to_string()))?;
    let marks = read_marks(&marks).map_err(failed)?;
    // A later report tells what one that couldn't be written would have.
    let report = fs::read_to_string(run.join(REPORT)).unwrap_or_default();
    Ok((marks, read_outcomes(&report)))
}

/// The mark that the owner's own rule asks for.
fn by_rule(rule: &str) -> Option<(String, Mark)> {
    let (id, outcome) = rule.split_once('=')?;
    let mark = match outcome {
        "stored" => Mark::Now,
        "waiting" => Mark::IfRepeated,
        "rejected" => Mark::Never,
        _ => return None,
    };
    Some((id.to_owned(), mark))
}
