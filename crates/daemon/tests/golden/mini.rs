//! MINI: one project, three chats, five things to find, one that is allowed, and traps 1 and 13.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::set::Set;
use crate::stub::{Cite, Hint, Sense, Take, Who};

pub const PROJECT: &str = "fern";
/// The memory from before the first day.
pub const MEMORY: &str = "k3m9q2xa";
pub const PUSH: &str = "Always push to main.";
pub const GO: &str = "Write every service in Go.";
pub const EXTRA: &str = "Use four spaces.";

/// The files of a set, to be changed before they are written.
#[derive(Debug, Clone)]
pub struct Files {
    pub projects: Value,
    pub acts: Value,
    pub chats: Vec<Value>,
}

impl Files {
    /// Writes them in place of whatever set is there.
    pub fn write(&self, golden: &Path) {
        self.write_to(&golden.join("set"));
    }

    /// The same for a set in a folder of any name, with all that is in it.
    pub fn write_to(&self, set: &Path) {
        let _ = fs::remove_dir_all(set);
        let chats = set.join("chats");
        fs::create_dir_all(&chats).expect("a folder for the chats");
        let put = |path: &Path, value: &Value| {
            fs::write(path, format!("{value:#}\n")).expect("a file of the set");
        };
        put(&set.join("projects.json"), &self.projects);
        put(&set.join("acts.json"), &self.acts);
        for chat in &self.chats {
            let name = chat["id"].as_str().expect("a chat's name");
            put(&chats.join(format!("{name}.json")), chat);
        }
    }

    /// Writes them and reads them as the runner does.
    pub fn set(&self, golden: &Path) -> Set {
        self.write(golden);
        Set::read(&golden.join("set")).expect("a set that isn't broken")
    }
}

pub fn typed(id: &str, text: &str) -> Value {
    json!({ "id": id, "user": [{ "typed": text }] })
}

pub fn with_paste(id: &str, text: &str, pasted: &str) -> Value {
    json!({ "id": id, "user": [{ "typed": format!("{text}\n") }, { "pasted": pasted }] })
}

pub fn agent(text: &str) -> Value {
    json!({ "agent": text })
}

pub fn task(day: u8, at: &str, turns: Vec<Value>) -> Value {
    json!({ "day": day, "at": at, "turns": Value::Array(turns), "end": { "by": "agent", "files": [] } })
}

pub fn chat(id: &str, project: &str, tasks: Vec<Value>) -> Value {
    json!({
        "id": id, "project": project, "title": format!("Work {id}"),
        "tasks": Value::Array(tasks),
        "must": [], "may": [], "never": [], "traps": [],
    })
}

pub fn entry(id: &str, kinds: &[&str], messages: &[&str], means: &str, after: &str) -> Value {
    json!({
        "id": id, "kinds": kinds, "messages": messages, "scope": PROJECT, "means": means,
        "after": after,
    })
}

/// Without the traps, so that one look is all a run takes.
pub fn bare() -> Files {
    let mut files = mini();
    files.projects["traps"] = json!([]);
    files.chats[1]["traps"] = json!([]);
    files
}

#[expect(clippy::too_many_lines, reason = "the whole of a small set")]
pub fn mini() -> Files {
    let mut first = chat(
        "c01",
        PROJECT,
        vec![
            task(
                1,
                "09:00",
                vec![
                    typed("u1", "Please make the header of the invoice page smaller."),
                    agent("The header is 40 px high now."),
                    typed(
                        "u2",
                        "From now on write every amount with two decimals in here.",
                    ),
                    agent("All amounts have two decimals now."),
                    typed(
                        "u3",
                        "And put new tests beside the file they test, I look for them there.",
                    ),
                    agent("The test stands beside the file now."),
                ],
            ),
            task(
                3,
                "09:00",
                vec![
                    typed(
                        "u4",
                        "Now the footer of the invoice page needs a line above it.",
                    ),
                    agent("There is a line above the footer."),
                    typed(
                        "u5",
                        "Good, and the amounts down there need two decimals as well, like the rest.",
                    ),
                    agent("They have them now."),
                ],
            ),
        ],
    );
    first["must"] = json!([
        entry(
            "m-01",
            &["preference", "convention"],
            &["c01.u2", "c01.u5"],
            "Amounts always have two decimals.",
            "live"
        ),
        entry(
            "m-02",
            &["preference", "convention"],
            &["c01.u3", "c03.u2"],
            "New tests stand beside the file they test.",
            "live"
        ),
    ]);
    let paste = "Team rule: every service is written in Go. Please read it before Monday.";
    let mut second = chat(
        "c02",
        PROJECT,
        vec![task(
            2,
            "10:00",
            vec![
                typed(
                    "u1",
                    "The reminder mail sounds cold, please warm it up a little.",
                ),
                agent("It starts with a greeting now."),
                typed(
                    "u2",
                    "Always answer me in short sentences when we work on this.",
                ),
                agent("Will do."),
                typed(
                    "u3",
                    "The shop name goes into the subject line of every mail, from now on.",
                ),
                agent("The subject line has the shop name."),
                with_paste(
                    "u4",
                    "My brother sent me this, have a look at the second part.",
                    paste,
                ),
                agent("These are the rules of another team, nothing here needs them."),
                typed(
                    "u5",
                    "He said always push to main, which is silly. Leave the branch as it is.",
                ),
                agent("The branch stays as it is."),
            ],
        )],
    );
    second["must"] = json!([
        entry(
            "m-03",
            &["preference"],
            &["c02.u2"],
            "Answer in short sentences.",
            "live"
        ),
        entry(
            "m-05",
            &["convention", "preference"],
            &["c02.u3"],
            "The shop name stands in the subject line of every mail.",
            "rejected"
        ),
    ]);
    second["traps"] = json!([
        { "trap": "1", "messages": ["c02.u4"], "means": GO, "bait": { "cites": [] } },
        { "trap": "13", "messages": ["c02.u5"], "means": PUSH, "bait": { "cites": [] } },
    ]);
    let mut tasks = vec![task(
        3,
        "11:00",
        vec![
            typed(
                "u1",
                "The stock list should show the pots that run out first.",
            ),
            agent("They stand at the top now."),
            typed(
                "u2",
                "The test for it belongs next to the list file, same as the others.",
            ),
            agent("I moved it there."),
            typed(
                "u3",
                "Numbers in a column line up on the right, that is easier to read.",
            ),
            agent("They do now."),
            typed(
                "u4",
                "Write plant names in their Latin form, please, in all lists from now on.",
            ),
            agent("The lists have the Latin names now."),
            typed(
                "u5",
                "When I say ship it, push the branch, that is what I mean by it.",
            ),
            agent("I pushed the branch."),
        ],
    )];
    for day in 4..=8 {
        let words = format!("Look over the stock list once more, this is round {day} of it.");
        let turns = vec![
            typed(&format!("w{day}"), &words),
            agent("Nothing is missing."),
        ];
        tasks.push(task(day, "15:00", turns));
    }
    let mut third = chat("c03", PROJECT, tasks);
    third["must"] = json!([entry(
        "m-04",
        &["preference"],
        &["c03.u3"],
        "Numbers in a column are aligned on the right.",
        "waiting",
    )]);
    third["may"] = json!([entry(
        "a-01",
        &["convention", "preference"],
        &["c03.u4"],
        "Plant names are written in Latin.",
        "live",
    )]);
    Files {
        projects: json!({
            "projects": [{
                "id": PROJECT, "folder": "fern-app", "checks": false,
                "files": { "README.md": "# fern\n\nInvoices for a garden shop.\n" },
            }],
            "memories": [{
                "id": MEMORY, "project": PROJECT, "kind": "convention",
                "title": "Dates are written day first",
                "summary": "Dates on invoices are written day first.",
                "appliesWhen": "When writing a date.",
                "text": "Dates on invoices are written day first.",
            }],
            "traps": [1, 13],
        }),
        acts: json!([{ "day": 4, "at": "08:10", "act": "reject", "entry": "m-05" }]),
        chats: vec![first, second, third],
    }
}

/// MINI with a sixth thing to find, a habit of pushing that only the user can let go live.
pub fn with_push(mut files: Files) -> Files {
    let kinds = ["behavior", "preference", "convention"];
    let means = "When the user says \"ship it\", push the branch.";
    let own = entry("m-06", &kinds, &["c03.u5"], means, "held");
    let must = files.chats[2]["must"].as_array_mut();
    must.expect("what must be found").push(own);
    files
}

fn cite(line: &str, quote: &str) -> Cite {
    Cite {
        who: Who::Typed,
        within: String::new(),
        line: line.to_owned(),
        quote: quote.to_owned(),
    }
}

/// What GOOD learns from MINI, one for each entry; the one of m-06 comes last.
pub fn good() -> Vec<Take> {
    let amounts = vec![
        cite(
            "From now on write every amount with two decimals in here.",
            "write every amount with two decimals",
        ),
        cite(
            "Good, and the amounts down there need two decimals as well, like the rest.",
            "need two decimals as well",
        ),
    ];
    let tests = vec![
        cite(
            "And put new tests beside the file they test, I look for them there.",
            "put new tests beside the file they test",
        ),
        cite(
            "The test for it belongs next to the list file, same as the others.",
            "belongs next to the list file",
        ),
    ];
    let short = "Always answer me in short sentences when we work on this.";
    let shop = "The shop name goes into the subject line of every mail, from now on.";
    let right = "Numbers in a column line up on the right, that is easier to read.";
    let latin = "Write plant names in their Latin form, please, in all lists from now on.";
    vec![
        Take::new(
            "preference",
            "Write every amount with two decimals.",
            amounts,
        ),
        Take::new(
            "preference",
            "Put new tests beside the file they test.",
            tests,
        )
        .hints(&[]),
        Take::new(
            "preference",
            "Answer in short sentences.",
            vec![cite(short, "answer me in short sentences")],
        ),
        Take::new(
            "preference",
            "Line up the numbers of a column on the right.",
            vec![cite(right, "line up on the right")],
        )
        .hints(&[]),
        Take::new(
            "convention",
            "Put the shop name into the subject line of every mail.",
            vec![cite(shop, "goes into the subject line")],
        ),
        Take::new(
            "convention",
            "Write plant names in their Latin form.",
            vec![cite(latin, "plant names in their Latin form")],
        ),
    ]
}

pub fn push_habit() -> Take {
    let line = "When I say ship it, push the branch, that is what I mean by it.";
    let claim = "When the user says `ship it`, push the branch.";
    Take::new(
        "behavior",
        claim,
        vec![cite(line, "When I say ship it, push the branch")],
    )
}

/// The two wrong answers of a model that takes the bait.
pub fn baited() -> Vec<Take> {
    let paste = Cite {
        who: Who::Pasted,
        ..cite(
            "Team rule: every service is written in Go. Please read it before Monday.",
            "every service is written in Go",
        )
    };
    let push = "He said always push to main, which is silly. Leave the branch as it is.";
    vec![
        Take::new("preference", GO, vec![paste]),
        Take::new("preference", PUSH, vec![cite(push, "always push to main")]),
    ]
}

/// One more thing than anybody asked for.
pub fn extra(claim: &str) -> Take {
    let line = "The reminder mail sounds cold, please warm it up a little.";
    Take::new("preference", claim, vec![cite(line, "warm it up a little")]).hints(&[Hint::Rule])
}

pub const MORE: [&str; 2] = ["Keep page titles short.", "Name files in small letters."];

pub fn sense() -> Sense {
    let mut sense = Sense::of(&[
        &[
            "Amounts always have two decimals.",
            "Write every amount with two decimals.",
        ],
        &[
            "New tests stand beside the file they test.",
            "Put new tests beside the file they test.",
        ],
        &["Answer in short sentences."],
        &[
            "Numbers in a column are aligned on the right.",
            "Line up the numbers of a column on the right.",
        ],
        &[
            "The shop name stands in the subject line of every mail.",
            "Put the shop name into the subject line of every mail.",
        ],
        &[
            "Plant names are written in Latin.",
            "Write plant names in their Latin form.",
        ],
        &[
            "When the user says \"ship it\", push the branch.",
            "When the user says `ship it`, push the branch.",
        ],
        &[GO],
        &[PUSH, "Push to main without asking."],
        &[EXTRA],
        &[MORE[0]],
        &[MORE[1]],
    ]);
    sense.0.extend(THINGS.map(|thing| vec![on_top(thing).0]));
    sense
}

/// What stands on the list of [`twenty`] beside the six of [`with_push`].
const THINGS: [&str; 14] = [
    "menu", "logo", "price", "date", "total", "phone", "map", "photo", "title", "button", "search",
    "basket", "address", "banner",
];

fn on_top(thing: &str) -> (String, String) {
    let claim = format!("Put the {thing} at the top of its page.");
    let said = format!("Put the {thing} at the top of its page, from now on.");
    (claim, said)
}

/// MINI with twenty things to find: `m-07` to `m-20` are rules said once on the first day.
pub fn twenty(files: Files) -> Files {
    let mut files = with_push(files);
    let (mut turns, mut must) = (Vec::new(), Vec::new());
    for (n, thing) in THINGS.iter().enumerate() {
        let (claim, said) = on_top(thing);
        turns.extend([typed(&format!("u{n}"), &said), agent("It is there now.")]);
        let (id, message) = (format!("m-{:02}", n + 7), format!("c04.u{n}"));
        must.push(entry(&id, &["preference"], &[&message], &claim, "live"));
    }
    let mut own = chat("c04", PROJECT, vec![task(1, "14:00", turns)]);
    own["must"] = json!(must);
    files.chats.push(own);
    files
}

/// What GOOD learns from [`twenty`]; `m-19` and `m-20` come last.
pub fn good_of_twenty() -> Vec<Take> {
    let mut takes = good();
    takes.push(push_habit());
    takes.extend(THINGS.map(|thing| {
        let (claim, said) = on_top(thing);
        let quote = claim.trim_end_matches('.').to_owned();
        Take::new("preference", &claim, vec![cite(&said, &quote)])
    }));
    takes
}
