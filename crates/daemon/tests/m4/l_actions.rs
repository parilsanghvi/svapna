//! What each action writes and what it refuses (WR4 to WR9, OP1 to OP5, OP7), each row twice: by the rules alone, and by a daemon over the pipe. T-M4-91 to 114.

use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_daemon_lib::memory_actions::{
    Heading, NoPlan, Orphans, Plan, create, delete, edit, group, pin, relink,
};
use svapna_daemon_lib::memory_graph::Graph;
use svapna_daemon_lib::memory_typed::{Draft, clean_line};
use svapna_memory::{
    Author, Change, CheckHook as _, Kind, Link, MemoryChecker, MemoryError, MemoryPath, NodeFile,
    NodeId, PathKind, RedactionValues, Rel, Scope, Timestamp, Tombstone, TreeView as _, new_root,
    render_entry,
};

use crate::build::{Files, conflicts, fields, full, nth, opens, scope_of, short};
use crate::client::{C, assert_bad, refusal};
use crate::fixtures::*;
use crate::h::far;
use crate::nodes::t0;
use crate::w::W;

/// An id no memory of these trees has.
pub const NEW: &str = "g1g2g3g4";
/// A benched memory of PA.
pub const BENCHED: &str = "c5c6c7c8";
pub const UNKNOWN: &str = "x1x2x3x4";
/// A memory of PB with 20 `open` links.
const FULL: &str = "f1f2f3f4";
/// A memory of PB that only B1 leads to.
const CHILD: &str = "b1b2b3b4";

pub const H: &str = "h1h2h3h4";
pub const O1: &str = "h5h6h7h8";
pub const O2: &str = "j5j6j7j8";
pub const O3: &str = "j1j2j3j4";
pub const K: &str = "j9k0k1k2";
pub const K2: &str = "k4k5k6k7";

/// The tree an action should leave, built by hand.
pub struct After {
    pub t: Files,
    pub new: String,
    pub now: Timestamp,
}

impl After {
    /// Changes a file of the tree, which then carries the action's time.
    pub fn set(&mut self, at: &str, change: impl FnOnce(&mut NodeFile)) {
        let now = self.now.clone();
        self.t.edit(at, |node| {
            change(node);
            node.updated = now;
        });
    }

    /// The new memory, as the user wrote it.
    pub fn made(&mut self, scope: &str, node: NodeFile) {
        let node = NodeFile {
            author: Author::User,
            protected: true,
            created: self.now.clone(),
            updated: self.now.clone(),
            evidence: Vec::new(),
            ..node
        };
        self.t.add(&format!("{scope}/nodes/{}", self.new), node);
    }

    pub fn first_root(&mut self, scope: &str) {
        let path = MemoryPath::root(scope_of(scope));
        let root = NodeFile::parse(&path, &new_root(path.scope().kind(), t0())).expect("a root");
        let now = self.now.clone();
        self.t.add(
            &format!("{scope}/root"),
            NodeFile {
                created: now.clone(),
                updated: now,
                links: opens([self.new.as_str()]),
                ..root
            },
        );
    }

    /// Deletes a memory, every link to it and nothing else.
    pub fn delete(&mut self, at: &str) {
        let node = self.t.node(at);
        self.t.gone(at);
        let tombstone = Tombstone::for_node(&node, self.now.clone());
        self.t
            .tomb(&at.replace("/nodes/", "/tombstones/"), tombstone);
        for path in self.t.0.keys().cloned().collect::<Vec<_>>() {
            let from = short(path.as_str());
            if matches!(path.kind(), PathKind::Root | PathKind::Node)
                && self
                    .t
                    .node(&from)
                    .links
                    .iter()
                    .any(|link| link.to == node.id)
            {
                self.set(&from, |from| from.links.retain(|link| link.to != node.id));
            }
        }
    }
}

type Then = Box<dyn Fn(&mut After)>;
type Params = Box<dyn Fn(&Files) -> Value>;

/// What a row expects.
enum Want {
    /// One commit with this action word and this tree.
    Done(&'static str, Then),
    /// Nothing is written.
    Same,
    /// A refusal with this data.
    No(Value),
    /// `checkFailed`, with each problem's code and file.
    Fails(Vec<(&'static str, String)>),
    /// A plain -32602.
    Bad,
}

struct Row {
    name: String,
    method: &'static str,
    params: Params,
    want: Want,
}

fn row(
    name: impl Into<String>,
    method: &'static str,
    params: impl Fn(&Files) -> Value + 'static,
    want: Want,
) -> Row {
    Row {
        name: name.into(),
        method,
        params: Box::new(params),
        want,
    }
}

fn done(word: &'static str, then: impl Fn(&mut After) + 'static) -> Want {
    Want::Done(word, Box::new(then))
}

fn no(reason: &str) -> Want {
    Want::No(json!({ "reason": reason }))
}

fn fails(problems: &[(&'static str, &str)]) -> Want {
    let problems = problems.iter().map(|(code, at)| (*code, (*at).to_owned()));
    Want::Fails(problems.collect())
}

/// What an action came to.
enum Got {
    Done {
        tree: Files,
        word: String,
        /// The new memory, or all that were deleted.
        ids: Option<Vec<String>>,
        /// The commit's whole message, when there is a commit.
        message: Option<String>,
    },
    Same,
    No(Value),
    Bad,
}

pub fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Index => "index",
        Kind::UserPreference => "userPreference",
        Kind::ProjectConvention => "projectConvention",
        Kind::ProjectPointer => "projectPointer",
        Kind::Behavior => "behavior",
        Kind::AiFailure => "aiFailure",
    }
}

fn kind_of(value: &Value) -> Kind {
    let kinds = [
        Kind::Index,
        Kind::UserPreference,
        Kind::ProjectConvention,
        Kind::ProjectPointer,
        Kind::Behavior,
        Kind::AiFailure,
    ];
    let mut kinds = kinds.into_iter();
    kinds
        .find(|kind| kind_word(*kind) == value)
        .expect("a kind")
}

pub fn links_json(links: &[Link]) -> Value {
    links
        .iter()
        .map(|link| json!({ "to": link.to.as_str(), "rel": link.rel.as_str() }))
        .collect()
}

/// A memory's text as the app sends it back.
pub fn draft_json(node: &NodeFile) -> Value {
    let code_refs = node.code_refs.iter().map(|code_ref| {
        let mut out = json!({ "path": code_ref.path, "commit": code_ref.commit });
        for (key, value) in [("symbol", &code_ref.symbol), ("branch", &code_ref.branch)] {
            if let Some(value) = value {
                out[key] = json!(value);
            }
        }
        out
    });
    json!({
        "title": node.title, "kind": kind_word(node.kind), "summary": node.summary,
        "openWhen": node.open_when, "links": links_json(&node.links),
        "codeRefs": code_refs.collect::<Value>(), "pinned": node.pinned, "body": node.body,
    })
}

fn scope_json(name: &str) -> Value {
    match scope_of(name) {
        Scope::User => json!({ "kind": "user" }),
        Scope::Project(id) => json!({ "kind": "project", "projectId": id.to_string() }),
    }
}

fn node_id(value: &Value) -> NodeId {
    let id = value.as_str().expect("an id");
    if id == "root" {
        NodeId::root()
    } else {
        crate::nodes::id(id)
    }
}

fn scope_in(value: &Value) -> Scope {
    value["projectId"].as_str().map_or(Scope::User, scope_of)
}

fn links_in(value: &Value) -> Vec<Link> {
    let links = value.as_array().expect("links").iter();
    links
        .map(|link| Link {
            to: node_id(&link["to"]),
            rel: Rel::parse(link["rel"].as_str().expect("rel")).expect("rel"),
        })
        .collect()
}

fn draft_in(value: &Value) -> Draft {
    let text = |key: &str| value[key].as_str().expect(key).to_owned();
    let code_refs = value["codeRefs"].as_array().expect("codeRefs").iter();
    let part = |value: &Value| value.as_str().map(str::to_owned);
    Draft {
        title: text("title"),
        kind: kind_of(&value["kind"]),
        summary: text("summary"),
        open_when: text("openWhen"),
        links: links_in(&value["links"]),
        code_refs: code_refs
            .map(|code_ref| svapna_memory::CodeRef {
                path: part(&code_ref["path"]).expect("path"),
                symbol: part(&code_ref["symbol"]),
                branch: part(&code_ref["branch"]),
                commit: part(&code_ref["commit"]).expect("commit"),
            })
            .collect(),
        pinned: value["pinned"].as_bool().expect("pinned"),
        body: text("body"),
    }
}

/// Half a second past a whole one, which no file keeps.
pub fn later() -> SystemTime {
    t0() + Duration::from_millis(3_600_500)
}

/// The tree with these changes made.
pub fn applied(files: &Files, changes: &[Change]) -> Files {
    let mut files = files.clone();
    let mut last = None;
    for change in changes {
        let path = match change {
            Change::Put { path, bytes } => {
                files.0.insert(path.clone(), bytes.clone());
                path
            }
            Change::Remove { path } => {
                files.0.remove(path).expect("a file to remove");
                path
            }
        };
        assert!(
            last.is_none_or(|last| last < path),
            "{path} is out of order"
        );
        last = Some(path);
    }
    files
}

/// The action by its rules alone, with the checker after it as in a write.
fn by_the_rules(files: &Files, method: &str, params: &Value) -> Got {
    let tree = files.view();
    let kept = |_| None;
    let graph = Graph::new(&tree, &kept);
    let scope = scope_in(&params["scope"]);
    let id = || node_id(&params["id"]);
    let is_free = |id: &String| !files.0.keys().any(|path| path.id().as_str() == id);
    let new = (0..10_000)
        .map(|k| nth('g', k))
        .find(is_free)
        .expect("an id");
    let new = crate::nodes::id(&new);
    let at = later();
    let draft = || draft_in(&params["draft"]).clean();
    let plan: Result<Plan, NoPlan> = match method {
        "create" => match draft() {
            None => return Got::No(json!({ "reason": "badBody" })),
            Some(draft) => create(&graph, &scope, &node_id(&params["parent"]), new, draft, at),
        },
        "edit" => match draft() {
            None => return Got::No(json!({ "reason": "badBody" })),
            Some(draft) => edit(&graph, &scope, &id(), draft, at),
        },
        "pin" => pin(&graph, &scope, &id(), params["pinned"] == true, at),
        "relink" => {
            let items = params["changes"].as_array().expect("changes").iter();
            let lists = items.map(|item| {
                (
                    scope_in(&item["scope"]),
                    node_id(&item["id"]),
                    links_in(&item["links"]),
                )
            });
            relink(&graph, lists.collect(), at)
        }
        "group" => {
            let text = |key: &str| clean_line(params[key].as_str().expect(key));
            let heading = Heading {
                title: text("title"),
                summary: text("summary"),
                open_when: text("openWhen"),
            };
            let entries = params["entries"].as_array().expect("entries").iter();
            let entries: Vec<_> = entries.map(node_id).collect();
            group(
                &graph,
                &scope,
                &node_id(&params["from"]),
                new,
                heading,
                &entries,
                at,
            )
        }
        "delete" => {
            let orphans = &params["orphans"];
            let choice = match orphans["kind"].as_str() {
                None => None,
                Some("keep") => Some(Orphans::Keep(node_id(&orphans["under"]))),
                Some(_) => {
                    let count = orphans["count"].as_u64().expect("count");
                    Some(Orphans::Delete(usize::try_from(count).expect("small")))
                }
            };
            delete(&graph, &scope, &id(), choice, at)
        }
        other => panic!("{other}"),
    };
    match plan {
        Err(NoPlan::InvalidParams) => Got::Bad,
        Err(NoPlan::Refused(reason)) => Got::No(json!({ "reason": reason })),
        Err(NoPlan::WouldOrphan(count)) => {
            Got::No(json!({ "reason": "wouldOrphan", "count": count }))
        }
        Err(NoPlan::Memory(MemoryError::TooLarge { .. })) => {
            Got::No(json!({ "reason": "tooLarge" }))
        }
        Err(NoPlan::Memory(error)) => panic!("{method}: {error:?}"),
        Ok(plan) if plan.changes.is_empty() => Got::Same,
        Ok(plan) => {
            let after = applied(files, &plan.changes);
            let found = problems(files, &after);
            if !found.is_empty() {
                let found: Value = found
                    .iter()
                    .map(|(code, path)| json!({ "code": code, "path": path }))
                    .collect();
                return Got::No(json!({ "reason": "checkFailed", "problems": found, "more": 0 }));
            }
            let ids = plan.ids.iter().map(ToString::to_string).collect();
            Got::Done {
                tree: after,
                word: plan.action.as_str().to_owned(),
                ids: ["create", "group", "delete"]
                    .contains(&method)
                    .then_some(ids),
                message: None,
            }
        }
    }
}

/// What memory's checker finds in a change, by code and path.
pub fn problems(before: &Files, after: &Files) -> Vec<(&'static str, String)> {
    let values = RedactionValues::default();
    let found =
        MemoryChecker::new().check(&after.view(), Some(&before.view()), &values, None, None);
    found.into_iter().map(|p| (p.code, p.path)).collect()
}

/// Every file at a commit.
pub fn tree_at(w: &W, commit: &str) -> Files {
    let reader = w.repo().reader();
    let view = reader
        .tree_view(crate::h::commit_id(commit), far())
        .expect("a tree");
    let paths = view.files().keys();
    Files(
        paths
            .map(|path| (path.clone(), view.bytes(path).expect("a file")))
            .collect(),
    )
}

/// The same action over the pipe.
async fn by_the_daemon(w: &W, a: &mut C, files: &Files, method: &str, params: &Value) -> Got {
    let base = w.live();
    let mut params = params.clone();
    params["base"] = json!(base);
    let r = a.call(&format!("memory.{method}"), params).await;
    let now = w.live();
    let Some(result) = r.get("result") else {
        assert_eq!(now, base, "{r}");
        if r["error"]["code"] == -32602 {
            assert_bad(method, &r);
            return Got::Bad;
        }
        return Got::No(refusal(&r));
    };
    assert_eq!(result["commit"], json!(now), "{r}");
    if now == base {
        return Got::Same;
    }
    let parent = w.lab().hg(&["rev-parse", &format!("{now}^@")]);
    assert_eq!(parent.trim(), base, "one commit on the base");
    let message = w.lab().hg(&["log", "-1", "--format=%B", &now]);
    let word = message.lines().next().expect("a subject");
    let word = word.strip_prefix("svapna memory: ").expect("svapna's own");
    let ids = match (&result["id"], &result["ids"]) {
        (Value::String(id), Value::Null) => Some(vec![id.clone()]),
        (Value::Null, Value::Array(ids)) => Some(
            ids.iter()
                .map(|id| id.as_str().expect("id").to_owned())
                .collect(),
        ),
        (Value::Null, Value::Null) => None,
        _ => panic!("{r}"),
    };
    let fields = 1 + usize::from(ids.is_some());
    assert_eq!(
        result.as_object().map(serde_json::Map::len),
        Some(fields),
        "{r}"
    );
    let tree = tree_at(w, &now);
    assert!(tree != *files, "{method}");
    Got::Done {
        tree,
        word: word.to_owned(),
        ids,
        message: Some(message.trim_end().to_owned() + "\n"),
    }
}

/// The time the action gave its files.
fn time_of(before: &Files, after: &Files) -> Timestamp {
    let mut changed = after
        .0
        .iter()
        .filter(|(path, bytes)| before.0.get(*path) != Some(*bytes));
    let (path, bytes) = changed.next().expect("a changed file");
    if path.kind() == PathKind::Tombstone {
        Tombstone::parse(path, bytes).expect("a tombstone").deleted
    } else {
        NodeFile::parse(path, bytes).expect("a memory").updated
    }
}

/// M1 C1's message for what changed between two trees.
pub fn message(before: &Files, after: &Files, word: &str) -> String {
    let changed: Vec<_> = before
        .0
        .keys()
        .chain(after.0.keys())
        .filter(|path| before.0.get(*path) != after.0.get(*path))
        .collect();
    let scopes: BTreeSet<_> = changed
        .iter()
        .map(|path| match path.scope() {
            Scope::User => "user".to_owned(),
            Scope::Project(id) => id.to_string(),
        })
        .collect();
    let nodes = changed.iter().filter(|path| path.kind() == PathKind::Node);
    let nodes: BTreeSet<_> = nodes.map(|path| path.id().to_string()).collect();
    let mut out = format!("svapna memory: {word}\n\nSvapna-Actor: user\nSvapna-Action: {word}\n");
    for scope in scopes {
        out += &format!("Svapna-Project: {scope}\n");
    }
    for node in nodes {
        out += &format!("Svapna-Node: {node}\n");
    }
    out
}

/// Which files differ, and how the first of them does.
fn difference(want: &Files, got: &Files) -> String {
    let paths: BTreeSet<_> = want.0.keys().chain(got.0.keys()).collect();
    let mut out = String::new();
    for path in paths {
        let text = |files: &Files| {
            let bytes = files.0.get(path);
            bytes.map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        };
        if text(want) != text(got) {
            out += &format!("{path}\nwanted {:?}\ngot {:?}\n", text(want), text(got));
        }
    }
    out
}

/// Holds one answer against its row, and gives the tree that is there now.
fn settle(what: &str, row: &Row, files: Files, got: Got) -> Files {
    match (&row.want, got) {
        (
            Want::Done(word, then),
            Got::Done {
                tree,
                word: said,
                ids,
                message: written,
            },
        ) => {
            assert_eq!(said, *word, "{what}");
            let mut after = After {
                t: files.clone(),
                new: ids
                    .as_ref()
                    .and_then(|ids| ids.first().cloned())
                    .unwrap_or_default(),
                now: time_of(&files, &tree),
            };
            then(&mut after);
            assert!(tree == after.t, "{what}:\n{}", difference(&after.t, &tree));
            if row.method == "delete" {
                let gone = files.0.keys().filter(|path| !tree.0.contains_key(*path));
                let gone: Vec<_> = gone.map(|path| path.id().to_string()).collect();
                assert_eq!(ids.expect("ids"), gone, "{what}");
            }
            if let Some(written) = written {
                assert_eq!(written, message(&files, &tree, word), "{what}");
            }
            tree
        }
        (Want::Same, Got::Same) | (Want::Bad, Got::Bad) => files,
        (Want::No(want), Got::No(data)) => {
            assert_eq!(data, *want, "{what}");
            files
        }
        (Want::Fails(want), Got::No(data)) => {
            assert_eq!(data["reason"], "checkFailed", "{what}: {data}");
            let mut found: Vec<_> = data["problems"]
                .as_array()
                .expect("problems")
                .iter()
                .map(|p| {
                    let text = |key: &str| p[key].as_str().expect(key).to_owned();
                    (text("code"), short(&text("path")))
                })
                .collect();
            found.sort();
            let mut want: Vec<_> = want
                .iter()
                .map(|(c, at)| ((*c).to_owned(), at.clone()))
                .collect();
            want.sort();
            assert_eq!(found, want, "{what}");
            files
        }
        (_, Got::Done { tree, word, .. }) => {
            panic!("{what}: wrote {word}\n{}", difference(&files, &tree))
        }
        (_, Got::Same) => panic!("{what}: nothing changed"),
        (_, Got::No(data)) => panic!("{what}: refused with {data}"),
        (_, Got::Bad) => panic!("{what}: -32602"),
    }
}

/// Runs the rows one after another, each on the tree the one before left, by the rules and then by a daemon.
async fn run(label: &str, tree: Files, rows: Vec<Row>) {
    let mut files = tree.clone();
    for row in &rows {
        let got = by_the_rules(&files, row.method, &(row.params)(&files));
        files = settle(
            &format!("{label}, {}, by the rules", row.name),
            row,
            files,
            got,
        );
    }
    let w = W::holding(label, &tree).await;
    let mut a = w.client().await;
    let mut files = tree;
    let started = SystemTime::now() - Duration::from_secs(1);
    for row in &rows {
        let params = (row.params)(&files);
        let got = by_the_daemon(&w, &mut a, &files, row.method, &params).await;
        let what = format!("{label}, {}, by the daemon", row.name);
        let next = settle(&what, row, files.clone(), got);
        if next != files {
            let at = time_of(&files, &next).as_str().to_owned();
            let (from, to) = (Timestamp::at(started), Timestamp::at(SystemTime::now()));
            assert!(
                from.as_str() <= at.as_str() && at.as_str() <= to.as_str(),
                "{what}: {at}"
            );
        }
        files = next;
    }
    assert!(tree_at(&w, &w.live()) == files, "{label}");
    w.stop().await;
}

/// A memory's params with no `base`.
pub fn of(scope: &str, id: &str) -> Value {
    json!({ "scope": scope_json(scope), "id": id })
}

fn edit_row(
    name: &str,
    at: &'static str,
    change: impl Fn(&mut NodeFile) + Clone + 'static,
    word: &'static str,
    protects: bool,
) -> Row {
    let typed = change.clone();
    row(
        name,
        "edit",
        move |t| edited(t, at, &typed),
        done(word, move |after| {
            after.set(at, |node| {
                change(node);
                node.protected |= protects;
            });
        }),
    )
}

/// An edit's params, with the draft the user made of the memory as it is.
pub fn edited(t: &Files, at: &str, change: &dyn Fn(&mut NodeFile)) -> Value {
    let mut node = t.node(at);
    change(&mut node);
    let (scope, id) = at.split_once("/nodes/").expect("a memory");
    let mut params = of(scope, id);
    params["draft"] = draft_json(&node);
    params
}

fn a1() -> String {
    format!("PA/nodes/{A1}")
}

/// A memory none of the standard ones is like, pinned and with a `conflicts` link.
fn fresh_node() -> NodeFile {
    let mut node = m("Fresh", Kind::ProjectPointer, conflicts([U2]));
    node.links.extend(opens([A4]));
    node.pinned = true;
    node
}

pub fn create_params(scope: &str, parent: &str, node: &NodeFile) -> Value {
    json!({ "scope": scope_json(scope), "parent": parent, "draft": draft_json(node) })
}

/// T-M4-93 to 97, 99, 101: creates, edits and pins, each word and each field.
#[tokio::test(flavor = "multi_thread")]
async fn t93_to_t101_text_and_pins() {
    let at = |id: &str| -> &'static str {
        match id {
            A2 => "PA/nodes/f8g9h0j1",
            A3 => "PA/nodes/m2n3p4q5",
            A4 => "PA/nodes/n5p6q7r8",
            _ => "user/nodes/p8d2r7wc",
        }
    };
    let mut rows = vec![
        row(
            "create under the root",
            "create",
            |_| create_params("PA", "root", &fresh_node()),
            done("create", |after| {
                after.made("PA", fresh_node());
                let link = opens([after.new.as_str()]);
                after.set("PA/root", |root| root.links.extend(link));
            }),
        ),
        row(
            "create under a memory",
            "create",
            |_| {
                let mut node = m("Fresh too", Kind::Index, Vec::new());
                node.title.insert(5, '\t');
                node.body = "one\r\ntwo\r\n\r\n".to_owned();
                create_params("PA", A1, &node)
            },
            done("create", |after| {
                let mut node = m("Fresh too", Kind::Index, Vec::new());
                node.title = "Fresh  too".to_owned();
                node.body = "one\ntwo\n".to_owned();
                after.made("PA", node);
                let link = opens([after.new.as_str()]);
                after.set(&a1(), |parent| parent.links.extend(link));
            }),
        ),
        row(
            "a project's first memory",
            "create",
            |_| {
                create_params(
                    PE,
                    "root",
                    &m("First", Kind::ProjectConvention, opens([U1])),
                )
            },
            done("create", |after| {
                after.made(PE, m("First", Kind::ProjectConvention, opens([U1])));
                after.first_root(PE);
            }),
        ),
        edit_row("pin alone", at(A2), |n| n.pinned = true, "pin", false),
        edit_row(
            "links in another order",
            at(A2),
            |n| n.links.reverse(),
            "relink",
            false,
        ),
        edit_row(
            "a link more",
            at(A2),
            |n| n.links.extend(opens([U3])),
            "relink",
            false,
        ),
        edit_row(
            "a conflict more",
            at(A2),
            |n| n.links.extend(conflicts([A4])),
            "relink",
            false,
        ),
        edit_row(
            "pin and links",
            at(A2),
            |n| {
                n.pinned = false;
                n.links.pop();
            },
            "edit",
            false,
        ),
        edit_row(
            "a code reference less",
            at(A2),
            |n| {
                n.code_refs.pop();
            },
            "edit",
            true,
        ),
        edit_row("title", at(A4), |n| n.title.push('!'), "edit", true),
        edit_row("summary", at(A3), |n| n.summary.push('!'), "edit", true),
        edit_row("body", at(U2), |n| n.body = String::new(), "edit", true),
    ];
    rows.extend([
        edit_row(
            "the hint",
            "PB/nodes/q7r8s9t0",
            |n| n.open_when.push('!'),
            "edit",
            true,
        ),
        edit_row(
            "title and pin",
            "PC/nodes/v3w4x5y6",
            |n| {
                n.title.push('!');
                n.pinned = true;
            },
            "edit",
            true,
        ),
        edit_row(
            "everything",
            "user/nodes/k3m9q2xa",
            |n| {
                *n = NodeFile {
                    kind: n.kind,
                    links: conflicts([U2]).into_iter().chain(opens([U3])).collect(),
                    pinned: true,
                    ..m("Another", Kind::Index, Vec::new())
                };
                n.author = Author::User;
            },
            "edit",
            true,
        ),
    ]);
    for (name, at, pinned) in [
        ("pin an unprotected one", "user/nodes/t5v6w7y8", true),
        ("unpin it", "user/nodes/t5v6w7y8", false),
        ("pin a protected one", "PA/nodes/n5p6q7r8", true),
    ] {
        rows.push(row(
            name,
            "pin",
            move |_| {
                let (scope, id) = at.split_once("/nodes/").expect("a memory");
                let mut params = of(scope, id);
                params["pinned"] = json!(pinned);
                params
            },
            done("pin", move |after| after.set(at, |n| n.pinned = pinned)),
        ));
    }
    rows.extend([
        edit_row(
            "links of a protected one",
            at(A4),
            |n| n.links = opens([U1]),
            "relink",
            false,
        ),
        row(
            "an edit of nothing",
            "edit",
            |t| edited(t, "PA/nodes/n5p6q7r8", &|n| n.title.push('\u{ad}')),
            Want::Same,
        ),
        row(
            "a pin that is there",
            "pin",
            |_| {
                let mut params = of("PA", A4);
                params["pinned"] = json!(true);
                params
            },
            Want::Same,
        ),
    ]);
    run("texts", mv(), rows).await;
}

pub fn relink_params(items: &[(&str, &str, Vec<Link>)]) -> Value {
    let changes = items.iter().map(|(scope, id, links)| {
        let mut item = of(scope, id);
        item["links"] = links_json(links);
        item
    });
    json!({ "changes": changes.collect::<Value>() })
}

pub fn group_params(scope: &str, from: &str, entries: &[&str]) -> Value {
    json!({
        "scope": scope_json(scope), "from": from, "title": format!("Head\ting {from}"), "summary": "Sum\u{ad}mary",
        "openWhen": "When\tever", "entries": entries,
    })
}

/// The heading [`group_params`] makes.
fn heading<'a>(from: &str, entries: impl IntoIterator<Item = &'a str>) -> NodeFile {
    NodeFile {
        summary: "Summary".to_owned(),
        open_when: "When ever".to_owned(),
        kind: Kind::Index,
        links: opens(entries),
        body: String::new(),
        ..m(&format!("Head ing {from}"), Kind::Index, Vec::new())
    }
}

const E1: &str = "e1e2e3e4";
const E2: &str = "e5e6e7e8";
const E3: &str = "e9f0f1f2";

/// PA's top level in the order of T-M4-104, with one entry under two parents.
fn to_group() -> Files {
    mv().with(|t| {
        for id in [E1, E2, E3] {
            let node = m(&format!("Entry {id}"), Kind::ProjectPointer, Vec::new());
            t.add(&format!("PA/nodes/{id}"), node);
        }
        t.root("PA", [E1, A1, E2, U1, E3, A2]);
        t.edit(&a1(), |n| {
            n.links = conflicts([E1, A4]);
            n.links.extend(opens([A3, E1, A4, E2]));
        });
    })
}

/// T-M4-92, 96, 102, 104: relinks and groups, with every list in its order.
#[tokio::test(flavor = "multi_thread")]
async fn t102_t104_links_and_groups() {
    let a2 = format!("PA/nodes/{A2}");
    let moved = || {
        [
            ("PA", A1, opens([A4, E1, E2])),
            ("PA", A2, opens([U3, A3])),
            ("PA", "root", opens([E1, A1, E2, U1, E3, A2, U3])),
            ("user", "root", opens([U2, U1])),
            ("PB", B1, opens([U1])),
        ]
    };
    let rows = vec![
        row(
            "relink across scopes",
            "relink",
            move |_| relink_params(&moved()),
            done("relink", move |after| {
                for (scope, id, links) in moved() {
                    let at = match (scope, id) {
                        // Equal to what is stored, so its file stays (WR5).
                        ("PB", _) => continue,
                        (_, "root") => format!("{scope}/root"),
                        _ => format!("{scope}/nodes/{id}"),
                    };
                    after.set(&at, |n| n.links = links);
                }
            }),
        ),
        row(
            "relink to what is there",
            "relink",
            move |t| relink_params(&[("PA", A2, t.node(&a2).links)]),
            Want::Same,
        ),
        row(
            "a conflict each way",
            "relink",
            |_| {
                let mut links = conflicts([E1, A4]);
                links.extend(opens([A4, E1, E2]));
                relink_params(&[("PA", A1, links), ("PA", E3, conflicts([A1]))])
            },
            done("relink", |after| {
                after.set(&a1(), |n| {
                    n.links = conflicts([E1, A4]);
                    n.links.extend(opens([A4, E1, E2]));
                });
                after.set(&format!("PA/nodes/{E3}"), |n| n.links = conflicts([A1]));
            }),
        ),
        row(
            "group from the root",
            "group",
            |_| group_params("PA", "root", &[E3, U1, E1]),
            done("create", |after| {
                after.made("PA", heading("root", [E1, U1, E3]));
                let links = opens([after.new.as_str(), A1, E2, A2, U3]);
                after.set("PA/root", |n| n.links = links);
            }),
        ),
        row(
            "group from a memory",
            "group",
            |_| group_params("PA", A1, &[E2, E1]),
            done("create", |after| {
                after.made("PA", heading(A1, [E1, E2]));
                let new = after.new.clone();
                after.set(&a1(), |n| {
                    n.links = conflicts([E1, A4]);
                    n.links.extend(opens([A4, &new]));
                });
            }),
        ),
        row(
            "group one of the user's",
            "group",
            |_| group_params("user", "root", &[U1]),
            done("create", |after| {
                after.made("user", heading("root", [U1]));
                let links = opens([U2, after.new.as_str()]);
                after.set("user/root", |n| n.links = links);
            }),
        ),
    ];
    run("links", to_group(), rows).await;
}

pub fn delete_params(scope: &str, id: &str, orphans: Value) -> Value {
    let mut params = of(scope, id);
    if !orphans.is_null() {
        params["orphans"] = orphans;
    }
    params
}

pub fn keep(under: &str) -> Value {
    json!({ "kind": "keep", "under": under })
}

pub fn also(count: usize) -> Value {
    json!({ "kind": "delete", "count": count })
}

fn would_orphan(count: usize) -> Want {
    Want::No(json!({ "reason": "wouldOrphan", "count": count }))
}

/// T-M4-96, 108: a memory goes from every scope that links to it, and an unneeded choice does nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t108_delete_everywhere() {
    let gone = |at: &'static str| done("delete", move |after: &mut After| after.delete(at));
    let rows = vec![
        row(
            "one with no orphans",
            "delete",
            |_| delete_params("PA", A4, Value::Null),
            gone("PA/nodes/n5p6q7r8"),
        ),
        row(
            "keep it doesn't need, under what isn't there",
            "delete",
            |_| delete_params("PA", A2, keep(UNKNOWN)),
            gone("PA/nodes/f8g9h0j1"),
        ),
        row(
            "a count it doesn't need",
            "delete",
            |_| delete_params("user", U2, also(7)),
            gone("user/nodes/p8d2r7wc"),
        ),
        row(
            "an orphan and no choice",
            "delete",
            |_| delete_params("user", U1, Value::Null),
            would_orphan(1),
        ),
        row(
            "a user memory, its orphan kept",
            "delete",
            |_| delete_params("user", U1, keep("root")),
            done("delete", |after| {
                after.delete("user/nodes/k3m9q2xa");
                after.set("user/root", |root| root.links = opens([U3]));
            }),
        ),
        row(
            "a project's last but one",
            "delete",
            |_| delete_params("PA", A1, also(1)),
            done("delete", |after| {
                after.delete("PA/nodes/b4c5d6e7");
                after.delete("PA/nodes/m2n3p4q5");
            }),
        ),
        row(
            "a project's last",
            "delete",
            |_| delete_params("PB", B1, Value::Null),
            gone("PB/nodes/q7r8s9t0"),
        ),
        row(
            "and it is gone",
            "delete",
            |_| delete_params("PB", B1, Value::Null),
            no("deletedMemory"),
        ),
    ];
    run("deletes", mv(), rows).await;
}

/// T-M4-109, 110, 112: orphans need a choice that is still right, and kept ones take the place they had.
#[tokio::test(flavor = "multi_thread")]
async fn t109_t110_t112_orphans() {
    let refused = || {
        let mut rows = vec![row(
            "no choice",
            "delete",
            |_| delete_params("PA", H, Value::Null),
            would_orphan(3),
        )];
        for count in [0, 2, 4] {
            rows.push(row(
                format!("{count} of 3"),
                "delete",
                move |_| delete_params("PA", H, also(count)),
                would_orphan(3),
            ));
        }
        for under in [H, O1, O3, B1, U1, UNKNOWN, TS, BENCHED] {
            rows.push(row(
                format!("kept under {under}"),
                "delete",
                move |_| delete_params("PA", H, keep(under)),
                no("badParent"),
            ));
        }
        rows
    };
    let at_h = |after: &mut After| after.delete(&format!("PA/nodes/{H}"));
    let mut under_root = refused();
    under_root.push(row(
        "kept under the root",
        "delete",
        |_| delete_params("PA", H, keep("root")),
        done("delete", move |after| {
            at_h(after);
            after.set("PA/root", |root| root.links = opens([O1, O2, K]));
        }),
    ));
    run("keep-root", mo_benched(), under_root).await;
    let under_k = vec![row(
        "kept under a memory",
        "delete",
        |_| delete_params("PA", H, keep(K)),
        done("delete", move |after| {
            at_h(after);
            after.set(&format!("PA/nodes/{K}"), |n| n.links = opens([K2, O1, O2]));
        }),
    )];
    run("keep-k", mo_benched(), under_k).await;
}

/// MO with a benched memory in PA.
fn mo_benched() -> Files {
    mo().with(|t| {
        let benched = m("Benched", Kind::ProjectConvention, Vec::new());
        t.add(&format!("PA/bench/{BENCHED}"), benched);
    })
}

/// T-M4-110: kept memories take the deleted one's place in the middle of a list too, and a second link to it goes.
#[tokio::test(flavor = "multi_thread")]
async fn t110_in_the_middle() {
    let tree = mo().with(|t| {
        let mut top = m("Above", Kind::Index, conflicts([H, K2]));
        top.links.extend(opens([K2, H, K]));
        t.add(&format!("PA/nodes/{UNKNOWN}"), top);
        t.root("PA", [UNKNOWN]);
        t.edit(&format!("PA/nodes/{K}"), |n| n.links = conflicts([O2]));
    });
    let rows = vec![row(
        "under the one above",
        "delete",
        |_| delete_params("PA", H, keep(UNKNOWN)),
        done("delete", |after| {
            after.delete(&format!("PA/nodes/{H}"));
            after.set(&format!("PA/nodes/{UNKNOWN}"), |n| {
                n.links = conflicts([K2]);
                n.links.extend(opens([K2, O1, O2, K]));
            });
        }),
    )];
    run("keep-middle", tree, rows).await;
}

/// T-M4-109, 111: the orphans go too, each with its own tombstone, and every link to them.
#[tokio::test(flavor = "multi_thread")]
async fn t111_delete_them_too() {
    let tree = mo().with(|t| t.join(&format!("PA/nodes/{K}"), conflicts([O2])));
    let rows = vec![row(
        "all four",
        "delete",
        |_| delete_params("PA", H, also(3)),
        done("delete", |after| {
            for id in [H, O1, O2, O3] {
                after.delete(&format!("PA/nodes/{id}"));
            }
        }),
    )];
    run("delete-all", tree, rows).await;
}

fn only_child(t: &mut Files) {
    let child = m(
        "Of a longer title than its parent has",
        Kind::ProjectPointer,
        Vec::new(),
    );
    t.add(&format!("PB/nodes/{CHILD}"), child);
    t.join(&format!("PB/nodes/{B1}"), opens([CHILD]));
}

/// MV with a benched memory in PA, and in PB one with 20 `open` links beside one more memory.
fn mv_full() -> Files {
    mv().with(|t| {
        let how = Kind::ProjectConvention;
        t.add(
            &format!("PA/bench/{BENCHED}"),
            m("Benched", how, Vec::new()),
        );
        let ids: Vec<_> = (0..21).map(|k| nth('e', k)).collect();
        for id in &ids {
            t.add(&format!("PB/nodes/{id}"), fields(id, "s", "w"));
        }
        let below = ids.iter().take(20).map(String::as_str);
        let full = m("Full", Kind::Index, opens(below));
        t.add(&format!("PB/nodes/{FULL}"), full);
        t.join("PB/root", opens([ids[20].as_str(), FULL]));
        only_child(t);
    })
}

/// T-M4-98, 100, 103, 106, 112: what every action refuses, with nothing written.
#[tokio::test(flavor = "multi_thread")]
async fn t98_t103_t106_refusals() {
    type Item = (&'static str, &'static str, Vec<Link>);

    let plain = || m("Fresh", Kind::ProjectConvention, Vec::new());
    let mut rows = Vec::new();
    for parent in [B1, U1, UNKNOWN, TS, BENCHED] {
        rows.push(row(
            format!("create under {parent}"),
            "create",
            move |_| create_params("PA", parent, &plain()),
            no("badParent"),
        ));
        rows.push(row(
            format!("group from {parent}"),
            "group",
            move |_| group_params("PA", parent, &[U3]),
            no("badParent"),
        ));
    }
    let full_path = "PB/nodes/f1f2f3f4";
    rows.extend([
        row(
            "create under a memory in an empty scope",
            "create",
            move |_| create_params(PE, U1, &plain()),
            no("badParent"),
        ),
        row(
            "create under a full memory",
            "create",
            move |_| create_params("PB", FULL, &plain()),
            fails(&[("tooMany", full_path)]),
        ),
        row(
            "keep under a full memory",
            "delete",
            |_| delete_params("PB", B1, keep(FULL)),
            fails(&[("tooMany", full_path)]),
        ),
    ]);
    rows.push(row(
        "another kind",
        "edit",
        |t| edited(t, "PA/nodes/n5p6q7r8", &|n| n.kind = Kind::Index),
        Want::Bad,
    ));
    for (scope, id, reason) in [
        ("PA", "root", "unknownMemory"),
        (PE, "root", "unknownMemory"),
        ("PA", UNKNOWN, "unknownMemory"),
        ("PA", BENCHED, "unknownMemory"),
        ("PB", A4, "unknownMemory"),
        ("PB", TS, "unknownMemory"),
        ("PA", TS, "deletedMemory"),
    ] {
        for method in ["edit", "pin", "delete", "relink"] {
            // The user may edit and delete a benched one (V2.5 D10a SM6).
            let works = id == BENCHED && ["edit", "delete"].contains(&method);
            if works || (method == "relink" && (scope, id) == ("PA", "root")) {
                continue;
            }
            let params = move |_: &Files| {
                let mut params = of(scope, id);
                match method {
                    "edit" => params["draft"] = draft_json(&plain()),
                    "pin" => params["pinned"] = json!(true),
                    "relink" => return relink_params(&[(scope, id, opens([U1]))]),
                    _ => {}
                }
                params
            };
            rows.push(row(
                format!("{method} {id} of {scope}"),
                method,
                params,
                no(reason),
            ));
        }
    }
    let twice = || opens([A3, A4, A3]);
    let relinks: Vec<(&str, Vec<Item>, Want)> = vec![
        (
            "no way to A4",
            vec![("PA", A1, opens([A3]))],
            fails(&[("orphan", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "to a root",
            vec![("PA", A4, opens(["root"]))],
            fails(&[("linkToRoot", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "to a deleted one",
            vec![("PA", A4, opens([TS]))],
            fails(&[("linkToTombstone", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "to a benched one",
            vec![("PA", A4, opens([BENCHED]))],
            fails(&[("linkToBench", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "to nothing",
            vec![("PA", A4, opens([UNKNOWN]))],
            fails(&[("linkTargetMissing", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "to itself",
            vec![("PA", A4, opens([A4]))],
            fails(&[("selfLink", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "to another project",
            vec![("PA", A4, opens([B1]))],
            fails(&[("linkToOtherProject", "PA/nodes/n5p6q7r8")]),
        ),
        (
            "from the user to a project",
            vec![("user", U2, opens([A1]))],
            fails(&[("userLinksToProject", "user/nodes/p8d2r7wc")]),
        ),
        (
            "a root's conflict",
            vec![(
                "PB",
                "root",
                opens([B1, FULL, nth('e', 20).as_str()])
                    .into_iter()
                    .chain(conflicts([U1]))
                    .collect(),
            )],
            fails(&[("rootLinkKind", "PB/root")]),
        ),
        (
            "one twice",
            vec![("PA", A1, twice())],
            fails(&[("duplicateLink", "PA/nodes/b4c5d6e7")]),
        ),
        (
            "a good item and an unknown one",
            vec![("PA", A4, opens([U1])), ("PA", UNKNOWN, Vec::new())],
            no("unknownMemory"),
        ),
    ];
    for (name, items, want) in relinks {
        let name = format!("relink {name}");
        rows.push(row(name, "relink", move |_| relink_params(&items), want));
    }
    rows.push(row(
        "move the link that made an orphan in one request",
        "relink",
        |_| relink_params(&[("PA", A1, opens([A3])), ("PA", A3, opens([A1, A4]))]),
        done("relink", |after| {
            after.set(&a1(), |n| n.links = opens([A3]));
            after.set("PA/nodes/m2n3p4q5", |n| n.links = opens([A1, A4]));
        }),
    ));
    run("refusals", mv_full(), rows).await;
}

/// T-M4-106: from 1 to 20 distinct memories that the parent opens can be grouped.
#[tokio::test(flavor = "multi_thread")]
async fn t106_entries() {
    let many = |n: usize| (0..n).map(|k| nth('e', k)).collect::<Vec<_>>();
    let mut rows = Vec::new();
    let bad: [(&str, Vec<String>); 6] = [
        ("none", Vec::new()),
        ("21", many(21)),
        ("one twice", vec![nth('e', 1), nth('e', 2), nth('e', 1)]),
        ("one of another parent", vec![nth('e', 1), B1.to_owned()]),
        ("an unknown one", vec![nth('e', 1), UNKNOWN.to_owned()]),
        ("a root", vec!["root".to_owned()]),
    ];
    for (name, entries) in bad {
        rows.push(row(
            name,
            "group",
            move |_| {
                let entries: Vec<_> = entries.iter().map(String::as_str).collect();
                group_params("PB", FULL, &entries)
            },
            no("badEntries"),
        ));
    }
    rows.push(row(
        "one linked with conflicts alone",
        "group",
        |_| group_params("PA", A2, &[U2]),
        no("badEntries"),
    ));
    rows.push(row(
        "20",
        "group",
        move |_| {
            let entries = many(20);
            let entries: Vec<_> = entries.iter().rev().map(String::as_str).collect();
            group_params("PB", FULL, &entries)
        },
        done("create", move |after| {
            let entries = many(20);
            after.made("PB", heading(FULL, entries.iter().map(String::as_str)));
            let links = opens([after.new.as_str()]);
            after.set(&format!("PB/nodes/{FULL}"), |n| n.links = links);
        }),
    ));
    run("entries", mv_full(), rows).await;

    let over =
        mv_full().with(|t| t.join(&format!("PB/nodes/{FULL}"), opens([nth('e', 20).as_str()])));
    let all = many(21);
    let all: Vec<_> = all.iter().map(String::as_str).collect();
    let got = by_the_rules(&over, "group", &group_params("PB", FULL, &all));
    assert!(
        matches!(got, Got::No(data) if data["reason"] == "badEntries"),
        "21 of a memory's own"
    );
}

/// Adds memories to PB until its root's entries have this many bytes.
fn fill_root(t: &mut Files, bytes: usize) -> Vec<String> {
    let entry = |t: &Files, to: &NodeId| {
        let own = full(&format!("PB/nodes/{to}"));
        let at = if t.0.contains_key(&own) { "PB" } else { "user" };
        render_entry(&t.node(&format!("{at}/nodes/{to}"))).len()
    };
    let links = t.node("PB/root").links;
    let mut left = bytes - links.iter().map(|link| entry(t, &link.to)).sum::<usize>();
    let mut made = Vec::new();
    for k in 0.. {
        let id = nth('e', k);
        let least = render_entry(&fields(&id, "s", "w")).len();
        let more = (left - least).min(300);
        let more = if left - least - more < least && left - least != more {
            more - least
        } else {
            more
        };
        t.add(
            &format!("PB/nodes/{id}"),
            fields(
                &id,
                &"s".repeat(1 + more.min(190)),
                &"w".repeat(1 + more.saturating_sub(190)),
            ),
        );
        t.join("PB/root", opens([id.as_str()]));
        left -= least + more;
        made.push(id);
        if left == 0 {
            return made;
        }
    }
    unreachable!("the root fills up")
}

/// T-M4-105, 112 (last row): a full top level takes no more, and can still be grouped.
#[tokio::test(flavor = "multi_thread")]
async fn t105_a_full_top_level() {
    let mut made = Vec::new();
    let tree = mv().with(|t| {
        only_child(t);
        made = fill_root(t, 3_600);
    });
    let five: Vec<_> = made.into_iter().take(5).collect();
    let plain = || m("Fresh", Kind::ProjectConvention, Vec::new());
    let w = W::holding("cap", &tree).await;
    let mut a = w.client().await;
    let mut params = create_params("PB", "root", &plain());
    params["base"] = json!(w.live());
    let refused = a.no("create", params).await;
    let problem = &refused["problems"][0];
    assert_eq!(
        refused["problems"].as_array().map(Vec::len),
        Some(1),
        "{refused}"
    );
    assert_eq!(problem["code"], "rootTooLarge", "{refused}");
    assert_eq!(problem["path"], json!(path("PB/root")), "{refused}");
    assert_eq!(problem["id"], "root", "{refused}");
    assert_eq!(problem["limit"], 3_600, "{refused}");
    let more = render_entry(&NodeFile {
        id: crate::nodes::id(NEW),
        ..plain()
    })
    .len();
    assert_eq!(problem["actual"], json!(3_600 + more), "{refused}");
    w.stop().await;
    let rows = vec![
        row(
            "one more",
            "create",
            move |_| create_params("PB", "root", &plain()),
            fails(&[("rootTooLarge", "PB/root")]),
        ),
        row(
            "kept under the full root",
            "delete",
            |_| delete_params("PB", B1, keep("root")),
            fails(&[("rootTooLarge", "PB/root")]),
        ),
        row(
            "five in a group",
            "group",
            {
                let five = five.clone();
                move |_| {
                    let entries: Vec<_> = five.iter().map(String::as_str).collect();
                    group_params("PB", "root", &entries)
                }
            },
            done("create", move |after| {
                after.made("PB", heading("root", five.iter().map(String::as_str)));
                let new = after.new.clone();
                let five = five.clone();
                after.set("PB/root", |n| {
                    let moved = |link: &Link| five.iter().any(|id| *id == link.to.as_str());
                    let at = n.links.iter().position(moved).expect("an entry");
                    n.links.retain(|link| !moved(link));
                    n.links.insert(at, opens([new.as_str()]).remove(0));
                });
            }),
        ),
    ];
    run("cap-group", tree, rows).await;
}

/// PA with a heading over this many orphans, and nothing else but perhaps a memory that names one of them with `conflicts`.
pub fn deep(orphans: usize, named: bool) -> Files {
    let ids: Vec<_> = (0..orphans).map(|k| nth('e', k)).collect();
    let below = |from: usize| ids.iter().skip(from).take(20).map(String::as_str);
    mv().with(|t| {
        t.add(
            &format!("PA/nodes/{H}"),
            m("Deep", Kind::Index, opens(below(0))),
        );
        for (k, id) in ids.iter().enumerate() {
            let links = opens(below(20 * (k + 1)));
            t.add(
                &format!("PA/nodes/{id}"),
                NodeFile {
                    links,
                    ..fields(id, "s", "w")
                },
            );
        }
        for id in [A1, A2, A3] {
            t.gone(&format!("PA/nodes/{id}"));
        }
        if named {
            t.root("PA", [H, A4]);
            t.edit(&format!("PA/nodes/{A4}"), |n| {
                n.links = conflicts([ids[7].as_str()]);
            });
        } else {
            t.gone(&format!("PA/nodes/{A4}"));
            t.root("PA", [H]);
        }
    })
}

/// T-M4-109, 114: 1,000 changes are one commit, one more is refused, and the whole number is asked for.
#[tokio::test(flavor = "multi_thread")]
async fn t114_a_delete_too_large() {
    let all = |orphans: usize| {
        done("delete", move |after: &mut After| {
            let now = after.now.clone();
            let ids: BTreeSet<_> = (0..orphans)
                .map(|k| nth('e', k))
                .chain([H.to_owned()])
                .collect();
            for id in &ids {
                let at = format!("PA/nodes/{id}");
                let node = after.t.node(&at);
                after.t.gone(&at);
                let tombstone = Tombstone::for_node(&node, now.clone());
                after.t.tomb(&format!("PA/tombstones/{id}"), tombstone);
            }
            after.set("PA/root", |n| n.links.retain(|link| link.to.as_str() != H));
            after.set(&format!("PA/nodes/{A4}"), |n| n.links.clear());
        })
    };
    let choose = |orphans: Value| move |_: &Files| delete_params("PA", H, orphans.clone());
    let fits = vec![
        row(
            "a cut number",
            "delete",
            choose(also(200)),
            would_orphan(498),
        ),
        row("1,000 changes", "delete", choose(also(498)), all(498)),
    ];
    run("thousand", deep(498, true), fits).await;
    let over = vec![
        row(
            "1,001 changes",
            "delete",
            choose(also(499)),
            no("tooManyChanges"),
        ),
        row(
            "and kept",
            "delete",
            choose(keep("root")),
            done("delete", |after| {
                after.delete(&format!("PA/nodes/{H}"));
                after.set("PA/root", |n| {
                    let first: Vec<_> = (0..20).map(|k| nth('e', k)).collect();
                    n.links = opens(first.iter().map(String::as_str));
                });
            }),
        ),
    ];
    run("thousand-one", deep(499, false), over).await;
}

/// T-M4-93, 94: a dream's memory keeps where it came from, and one reading of the clock is on every file.
#[test]
fn t93_what_an_edit_keeps() {
    let dreamt = mv().with(|t| {
        t.edit("PA/nodes/n5p6q7r8", |n| {
            n.author = crate::build::dream();
            n.evidence = vec![crate::build::evidence("PA", "NODE-TEXT e")];
        });
    });
    let tree = dreamt.view();
    let kept = |_| None;
    let graph = Graph::new(&tree, &kept);
    let mut node = dreamt.node("PA/nodes/n5p6q7r8");
    node.title = "Typed".to_owned();
    let draft = draft_in(&draft_json(&node));
    let plan = edit(&graph, &scope_of("PA"), &node.id, draft, later()).expect("a plan");
    let after = applied(&dreamt, &plan.changes);
    node.protected = true;
    node.updated = Timestamp::at(later());
    assert_eq!(after.node("PA/nodes/n5p6q7r8"), node);
    assert_eq!(node.updated.as_str(), "2026-12-18T11:00:00Z");
    assert!(node.created < node.updated, "{node:?}");
}
