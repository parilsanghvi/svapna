//! The test's own reading of memory's files: a small parser and a plain walk, which share no code with svapna.

use std::collections::{BTreeMap, BTreeSet};

use crate::build::{Files, full};

/// A memory's file, taken apart line by line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raw {
    pub fields: BTreeMap<String, String>,
    /// Each link's target and `rel`.
    pub links: Vec<(String, String)>,
    pub evidence: Vec<String>,
    pub body: String,
}

/// What stands between `start` and the next quote.
fn quoted<'a>(text: &'a str, start: &str) -> &'a str {
    let from = text.split_once(start).expect("a quoted value").1;
    from.split_once('"').expect("its end").0
}

impl Raw {
    pub fn read(bytes: &[u8]) -> Self {
        let text = std::str::from_utf8(bytes).expect("utf-8");
        let text = text.strip_prefix("+++\n").expect("a header");
        let (header, body) = text.split_once("\n+++\n").expect("its end");
        let mut parts = header.split("[[evidence]]\n");
        let rows = parts.next().expect("the fields").lines();
        let own = |line: &str| {
            let (key, value) = line.split_once(" = ").expect("a field");
            (key.to_owned(), value.to_owned())
        };
        let mut fields: BTreeMap<_, _> = rows.map(own).collect();
        let all = fields.remove("links").expect("links");
        let links = all.split("{ to = ").skip(1).map(|link| {
            let link = format!("to = {link}");
            let of = |start| quoted(&link, start).to_owned();
            (of("to = \""), of("rel = \""))
        });
        Self {
            links: links.collect(),
            evidence: parts.map(|item| item.trim_end().to_owned()).collect(),
            body: body.to_owned(),
            fields,
        }
    }

    /// Every field a dream may never change (CK5).
    pub fn text(&self) -> (BTreeMap<String, String>, &str) {
        let mut fields = self.fields.clone();
        fields.remove("v");
        fields.remove("updated");
        (fields, &self.body)
    }

    pub fn has(&self, key: &str, value: &str) -> bool {
        self.fields.get(key).is_some_and(|known| known == value)
    }

    pub fn is_users(&self) -> bool {
        self.has("author", "\"user\"") || self.has("protected", "true")
    }

    pub fn to(&self, rel: &str) -> Vec<&str> {
        let links = self.links.iter().filter(|(_, of)| of == rel);
        links.map(|(to, _)| to.as_str()).collect()
    }
}

/// A file's scope and id.
pub type Name = (String, String);

/// The name of `PA/pc000004`.
pub fn raw_name(at: &str) -> Name {
    let (scope, id) = at.split_once('/').expect("a scope");
    let folder = full(&format!("{scope}/root")).to_string();
    let (folder, _) = folder.rsplit_once('/').expect("a folder");
    (folder.to_owned(), id.to_owned())
}

/// A tree, by what each file is.
#[derive(Debug, Default)]
pub struct Look {
    /// Every memory in `nodes/`, and each scope's root.
    pub live: BTreeMap<Name, Raw>,
    pub bench: BTreeMap<Name, Raw>,
    pub stones: BTreeMap<Name, Vec<u8>>,
}

impl Look {
    pub fn at(files: &Files) -> Self {
        let mut look = Self::default();
        for (path, bytes) in &files.0 {
            let path = path.as_str();
            let (rest, file) = path.rsplit_once('/').expect("a folder");
            let (id, _) = file.split_once('.').expect("an ending");
            if id == "root" {
                let name = (rest.to_owned(), id.to_owned());
                look.live.insert(name, Raw::read(bytes));
                continue;
            }
            let (scope, folder) = rest.rsplit_once('/').expect("a scope");
            let name = (scope.to_owned(), id.to_owned());
            match folder {
                "nodes" => drop(look.live.insert(name, Raw::read(bytes))),
                "bench" => drop(look.bench.insert(name, Raw::read(bytes))),
                "tombstones" => drop(look.stones.insert(name, bytes.clone())),
                other => panic!("a folder {other}"),
            }
        }
        look
    }

    /// The live files of the scope that open `id`.
    pub fn parents(&self, (scope, id): &Name) -> BTreeSet<&str> {
        let own = self.live.iter().filter(|((of, _), _)| of == scope);
        let opens = own.filter(|(_, raw)| raw.to("open").contains(&id.as_str()));
        opens.map(|((_, from), _)| from.as_str()).collect()
    }

    /// The live memories no root reaches.
    pub fn orphans(&self) -> Vec<&Name> {
        let mut reached: BTreeSet<Name> = BTreeSet::new();
        let roots = self.live.keys().filter(|(_, id)| id == "root").cloned();
        let mut from: Vec<Name> = roots.collect();
        while let Some(name) = from.pop() {
            if !reached.insert(name.clone()) {
                continue;
            }
            for to in self.live[&name].to("open") {
                let to = (name.0.clone(), to.to_owned());
                if self.live.contains_key(&to) {
                    from.push(to);
                }
            }
        }
        let all = self.live.keys();
        all.filter(|name| !reached.contains(name)).collect()
    }
}
