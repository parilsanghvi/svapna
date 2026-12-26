//! What the user does on the Memory page to memories of PA, each time on memory as it is.

use serde_json::{Value, json};
use svapna_memory::{CommitId, Kind, Link, NodeFile, Rel};

use crate::build::full;
use crate::cast::{OWN, live};
use crate::h::{From, NewCommit, put_file};
use crate::n::Story;
use crate::nodes::{PA, id};
use crate::x::*;

const fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Index => "index",
        Kind::UserPreference => "userPreference",
        Kind::ProjectConvention => "projectConvention",
        Kind::ProjectPointer => "projectPointer",
        Kind::Behavior => "behavior",
        Kind::AiFailure => "aiFailure",
    }
}

fn links(links: &[Link]) -> Value {
    let links = links.iter();
    links
        .map(|link| json!({ "to": link.to.as_str(), "rel": link.rel.as_str() }))
        .collect()
}

/// A memory's text as the app sends it back.
pub fn draft(node: &NodeFile) -> Value {
    let refs = node.code_refs.iter();
    let refs = refs.map(|code| json!({ "path": code.path, "commit": code.commit }));
    json!({
        "title": node.title, "kind": kind_word(node.kind), "summary": node.summary,
        "openWhen": node.open_when, "links": links(&node.links),
        "codeRefs": refs.collect::<Value>(), "pinned": node.pinned, "body": node.body,
    })
}

impl Story {
    /// A call of the Memory page about a memory of PA.
    pub async fn memory(&mut self, method: &str, node: &str, more: Value) -> Value {
        let scope = json!({ "kind": "project", "projectId": PA });
        let mut params = json!({ "base": self.live(), "id": node, "scope": scope });
        for (key, value) in more.as_object().expect("an object") {
            params[key] = value.clone();
        }
        self.dd.a.call(&format!("memory.{method}"), params).await
    }

    /// The file of a memory of PA, live or on the bench.
    #[track_caller]
    pub fn node(&self, node: &str) -> NodeFile {
        let files = self.files();
        let mut at = ["nodes", "bench"]
            .map(|folder| format!("PA/{folder}/{node}"))
            .into_iter();
        let at = at.find(|at| files.0.contains_key(&full(at)));
        files.node(&at.unwrap_or_else(|| panic!("no {node}")))
    }

    /// Changes one field of a memory's text.
    pub async fn edit(&mut self, node: &str, field: &str, value: Value) {
        let mut draft = draft(&self.node(node));
        draft[field] = value;
        result(self.memory("edit", node, json!({ "draft": draft })).await);
    }

    /// Another program changes a memory of the user's, and memory waits for the user.
    pub async fn held(&mut self) -> CommitId {
        let mut files = self.files();
        let mut own = files.node(&live(OWN));
        "Changed outside.\n".clone_into(&mut own.body);
        files.add(&live(OWN), own);
        let at = full(&live(OWN));
        let changes = vec![put_file(at.as_str(), &files.0[&at])];
        let lab = self.dd.lab();
        let made = NewCommit::new(From::At(lab.live()), "outside", changes);
        let commit = lab.import(&[made])[0];
        lab.set_live(commit);
        let now = ok(&mut self.dd.a, "memory.getStatus", json!({})).await;
        assert_eq!(now["state"], "held", "{now}");
        commit
    }

    pub async fn pin(&mut self, node: &str, pinned: bool) {
        result(self.memory("pin", node, json!({ "pinned": pinned })).await);
    }

    pub async fn remove(&mut self, node: &str) {
        result(self.memory("delete", node, json!({})).await);
    }

    /// Moves a memory from one parent to another.
    pub async fn relocate(&mut self, node: &str, from: &str, to: &str) {
        let scope = json!({ "kind": "project", "projectId": PA });
        let files = self.files();
        let of = |parent: &str| match parent {
            "root" => files.node("PA/root").links,
            parent => files.node(&format!("PA/nodes/{parent}")).links,
        };
        let mut old = of(from);
        old.retain(|link| link.to != id(node));
        let mut new = of(to);
        new.push(Link {
            to: id(node),
            rel: Rel::Open,
        });
        let change = |parent: &str, all: &[Link]| json!({ "scope": scope, "id": parent, "links": links(all) });
        let changes = json!([change(from, &old), change(to, &new)]);
        let params = json!({ "base": self.live(), "changes": changes });
        ok(&mut self.dd.a, "memory.relink", params).await;
    }

    /// A new memory of the user's own under this parent.
    pub async fn create(&mut self, parent: &str, title: &str) -> String {
        let draft = json!({
            "title": title, "kind": "projectConvention", "summary": "The user's own.",
            "openWhen": "always", "links": [], "codeRefs": [], "pinned": false, "body": "Own.\n",
        });
        let scope = json!({ "kind": "project", "projectId": PA });
        let params =
            json!({ "base": self.live(), "scope": scope, "parent": parent, "draft": draft });
        let made = ok(&mut self.dd.a, "memory.create", params).await;
        made["id"].as_str().expect("an id").to_owned()
    }

    /// Brings a deleted memory back as its last version was, under this parent.
    pub async fn restore(&mut self, node: &str, parent: &str) -> Value {
        let shown = result(self.memory("restorePreview", node, json!({})).await);
        let more = json!({ "from": shown["from"], "draft": shown["draft"], "parent": parent });
        result(self.memory("restore", node, more).await)
    }
}
