//! The harness: a home with a rules book and a list of two servers, rules written by hand, and the records of approvals.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_agent::rules::{OutsideRules, OutsideTool, Remembered, RulesBook, RulesError};
use svapna_mcp::{Tool, ToolServerBook};
use svapna_policy::Decision;
use svapna_protocol::{NewToolServer, NewToolServerSetup, RulesState, Secret};
use svapna_store::{ProjectId, layout};

use crate::fixture::Root;
use crate::ks::Ks;

pub struct W {
    pub root: Root,
    pub rules: RulesBook,
    pub servers: Arc<ToolServerBook>,
    pub pa: ProjectId,
    pub pb: ProjectId,
    /// The ids of the servers GitHub and Other, which are ticked for all projects.
    pub github: String,
    pub other: String,
}

/// An id in the one form ids have.
pub fn uid(n: u32) -> String {
    format!("0193a1b2-c3d4-7e5f-8a9b-{n:012x}")
}

pub fn service(name: &str, port: u16) -> NewToolServer {
    NewToolServer {
        name: name.to_owned(),
        confirm_name: false,
        all_projects: true,
        setup: NewToolServerSetup::Service {
            address: Secret::new(format!("https://localhost:{port}/mcp")),
            address_secret: false,
            keep_address_rest: None,
            header: "Authorization".to_owned(),
            key: None,
            headers: Vec::new(),
        },
    }
}

/// A tool whose version tells its description apart.
pub fn tool(name: &str, description: &str) -> Tool {
    let input =
        json!({ "type": "object", "properties": { "number": { "description": description } } });
    Tool {
        name: name.to_owned(),
        title: Some("A title".to_owned()),
        description: Some(description.to_owned()),
        input: input.as_object().cloned().expect("an object"),
        version: svapna_mcp::sha256_hex(format!("{name}\n{description}").as_bytes()),
        only_reads: Some(true),
    }
}

/// A rule as the user would type it; `more` are lines of its own.
pub fn typed(n: u32, verdict: &str, server: &str, more: &str) -> String {
    let id = uid(n);
    format!(
        "\n[[rule]]\nid = \"{id}\"\nclass = \"outside\"\nverdict = \"{verdict}\"\nserver = \"{server}\"\n{more}"
    )
}

pub const NO_RULES: &str = "# my rules\nv = 1\n";

/// A rule of another class, which no change for an outside tool may touch.
pub const SHELL: &str = "\n# keep this\n[[rule]]\nid = \"0193a1b2-c3d4-7e5f-8a9b-0000000000ff\"\nclass = \"shell\"\nverdict = \"allow\"\nwords = [\"npm\", \"test\"]\nexact = false\n";

impl W {
    pub fn new(label: &str) -> Self {
        let root = Root::new(&format!("mcp4-{label}"));
        let keys = Arc::new(Ks::default());
        let servers = Arc::new(ToolServerBook::new(
            &root.path,
            "0a1b2c3d4e5f".to_owned(),
            keys,
        ));
        servers.start();
        let project = |n| ProjectId::parse(&uid(n)).expect("a project id");
        let (pa, pb) = (project(0xa), project(0xb));
        let add = |server| servers.add(&pa, &server).expect("a server");
        let github = add(service("GitHub", 4_000));
        let other = add(service("Other", 4_001));
        Self {
            rules: book(&root, &servers),
            root,
            servers,
            pa,
            pb,
            github,
            other,
        }
    }

    /// A new book on the same home, as after a restart.
    pub fn restart(&mut self) {
        self.rules = book(&self.root, &self.servers);
    }

    pub fn file(&self, project: &ProjectId) -> PathBuf {
        layout::rules_path(&self.root.path, project)
    }

    pub fn text(&self, project: &ProjectId) -> String {
        std::fs::read_to_string(self.file(project)).expect("the rules file")
    }

    /// Writes the rules file as another program would.
    pub fn put(&self, project: &ProjectId, text: &str) {
        let file = self.file(project);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
        std::fs::write(file, text).expect("the rules file");
    }

    pub fn accept(&self, project: &ProjectId) {
        let hash = self.rules.status_now(project).hash;
        let accepted = self.rules.acknowledge(project, hash.as_deref());
        accepted.expect("accept the change");
    }

    /// Writes the rules file by hand, and the user accepts it.
    pub fn put_accepted(&self, project: &ProjectId, text: &str) {
        self.put(project, text);
        self.accept(project);
    }

    /// A tool of a server as it is now.
    pub fn now(&self, server: &str, tool: Tool) -> OutsideTool {
        let found = self.servers.fingerprint(&self.pa, server);
        OutsideTool {
            server: server.to_owned(),
            entry: found.expect("a server in use").0,
            tool,
        }
    }

    /// `read_issue` of GitHub, as most cases remember it.
    pub fn read_issue(&self) -> OutsideTool {
        self.now(&self.github, tool("read_issue", "Reads."))
    }

    pub fn remember(&self, project: &ProjectId, shown: &OutsideTool) -> String {
        let saved = self.rules.remember_outside(project, shown);
        saved.expect("a remembered tool")
    }

    pub fn look(&self, project: &ProjectId, now: &OutsideTool) -> OutsideRules {
        self.rules.outside(project, now)
    }

    /// The rule that lets the tool run without a card.
    pub fn covered(&self, project: &ProjectId, now: &OutsideTool) -> Option<String> {
        let said = self.look(project, now);
        match said.remembered {
            Remembered::Covered(id) if said.state == RulesState::Ok && !said.always_asks => {
                Some(id)
            }
            _ => None,
        }
    }

    pub fn is_blocked(&self, project: &ProjectId, server: &str, tool: Option<&str>) -> bool {
        let blocks = self.rules.outside_blocks(project);
        blocks.on(server, tool).is_some()
    }

    pub fn records_dir(&self, project: &ProjectId) -> PathBuf {
        layout::approved_tools_dir(&self.root.path, project)
    }

    pub fn record_path(&self, project: &ProjectId, rule: &str) -> PathBuf {
        self.records_dir(project).join(format!("{rule}.json"))
    }

    pub fn record(&self, project: &ProjectId, rule: &str) -> Value {
        let bytes = std::fs::read(self.record_path(project, rule)).expect("a record");
        serde_json::from_slice(&bytes).expect("the record's JSON")
    }

    pub fn put_record(&self, project: &ProjectId, rule: &str, text: &str) {
        std::fs::create_dir_all(self.records_dir(project)).expect("the folder");
        std::fs::write(self.record_path(project, rule), text).expect("a record");
    }

    /// The names of what stands beside the project's rules, sorted.
    pub fn records(&self, project: &ProjectId) -> Vec<String> {
        let entries = std::fs::read_dir(self.records_dir(project)).into_iter();
        let mut names: Vec<String> = entries
            .flatten()
            .map(|entry| entry.expect("an entry").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The ids of the rules in the file with this verdict, in order.
    pub fn ids(&self, project: &ProjectId, verdict: Decision) -> Vec<String> {
        let view = self.rules.current(project);
        let rules = view.rules.rules().iter();
        let own = rules.filter(|rule| rule.verdict == verdict);
        own.map(|rule| rule.id.clone()).collect()
    }
}

fn book(root: &Root, servers: &Arc<ToolServerBook>) -> RulesBook {
    let rules = RulesBook::new(root.path.clone());
    rules.set_servers(Arc::clone(servers));
    rules
}

/// The names of the records of these rules, sorted.
pub fn files_of(rules: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = rules.iter().map(|rule| format!("{rule}.json")).collect();
    names.sort();
    names
}

pub fn why<T>(outcome: &Result<T, RulesError>) -> &'static str {
    match outcome {
        Ok(_) => "ok",
        Err(RulesError::Unreadable) => "unreadable",
        Err(RulesError::Held) => "held",
        Err(RulesError::Invalid) => "invalid",
        Err(RulesError::UnknownRule) => "unknownRule",
        Err(RulesError::HashMismatch) => "hashMismatch",
        Err(RulesError::Store(_)) => "store",
    }
}
