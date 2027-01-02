//! The harness: a temporary home with its book and key store, the list and the record as files, servers as sent, and copies of both as a crash at one step would leave them.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use svapna_mcp::{ReadyServer, ReadySetup, Step, ToolServerBook, ToolServerError};
use svapna_protocol::{
    NewToolServer, NewToolServerArg, NewToolServerEnv, NewToolServerSetup, Secret, ToolServerArg,
    ToolServerKept, ToolServerSecret, ToolServerSetup, ToolServerView, ToolServersState,
    ToolServersStatus,
};
use svapna_store::{ProjectId, layout};

pub use crate::fixture::Root;
pub use crate::ks::{Ks, Op, long_key};

use crate::disk::copy_folder;
use crate::env;
use crate::sweep::sweep;

pub const KEY: &str = "TESTONLY-key-QzWdExRgCvTnByHuJmIkOlPaSfLeGo";
pub const KEY2: &str = "TESTONLY-key-mVbXzPoKiNjUhBgYtFcRdEsWaQlMwT";
pub const SITE: &str = "https://tools.example.test/mcp";
pub const HERE: &str = "https://localhost:4000/mcp";

/// What the test writes into the list where a newer svapna or the user would.
pub const NOTE: &str = "# by hand\nsince = \"a newer version\"\n";

pub const HOME: &str = "0a1b2c3d4e5f";

/// An id in the one form ids have.
pub fn uid(n: u32) -> String {
    format!("0193a1b2-c3d4-7e5f-8a9b-{n:012x}")
}

fn project(n: u32) -> ProjectId {
    ProjectId::parse(&uid(n)).expect("a project id")
}

pub fn pa() -> ProjectId {
    project(0xa)
}

pub fn pb() -> ProjectId {
    project(0xb)
}

/// The list, the record and the key store, to compare.
pub type Disk = (Option<Vec<u8>>, Option<Vec<u8>>, Vec<(String, String)>);

/// One svapna home that is running.
pub struct W {
    pub root: Root,
    pub ks: Ks,
    pub book: ToolServerBook,
    told: Arc<Mutex<Vec<ToolServersStatus>>>,
}

impl W {
    pub fn new(label: &str) -> Self {
        Self::on(Root::new(&format!("mcp1-{label}")), Ks::default(), HOME)
    }

    /// Starts on a home and a key store that may hold something already.
    pub fn on(root: Root, ks: Ks, home_hash: &str) -> Self {
        let book = ToolServerBook::new(&root.path, home_hash.to_owned(), Arc::new(ks.clone()));
        let told: Arc<Mutex<Vec<ToolServersStatus>>> = Arc::default();
        let all = Arc::clone(&told);
        book.set_listener(Arc::new(move |status: &ToolServersStatus| {
            all.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(status.clone());
        }));
        book.start();
        Self {
            root,
            ks,
            book,
            told,
        }
    }

    pub fn restart(self) -> Self {
        let Self { root, ks, .. } = self;
        Self::on(root, ks, HOME)
    }

    pub fn list_path(&self) -> PathBuf {
        layout::tool_servers_path(&self.root.path)
    }

    pub fn record_path(&self) -> PathBuf {
        layout::tool_servers_record_path(&self.root.path)
    }

    pub fn text(&self) -> String {
        std::fs::read_to_string(self.list_path()).expect("the list")
    }

    /// Writes the list as another program would.
    pub fn put(&self, text: &str) {
        std::fs::write(self.list_path(), text).expect("write the list");
    }

    pub fn delete_list(&self) {
        std::fs::remove_file(self.list_path()).expect("delete the list");
    }

    /// Writes the list and a record that accepts it, for a start that follows.
    pub fn put_accepted(&self, text: &str) {
        self.put(text);
        let mut record = self.record();
        record["accepted"] = Value::from(text);
        std::fs::write(self.record_path(), record.to_string()).expect("write the record");
    }

    pub fn record(&self) -> Value {
        let bytes = std::fs::read(self.record_path()).expect("the record");
        serde_json::from_slice(&bytes).expect("the record's JSON")
    }

    pub fn disk(&self) -> Disk {
        (
            std::fs::read(self.list_path()).ok(),
            std::fs::read(self.record_path()).ok(),
            self.ks.entries(),
        )
    }

    /// What windows were told since the last time this was asked.
    pub fn told(&self) -> Vec<ToolServersStatus> {
        std::mem::take(&mut *self.told.lock().unwrap_or_else(PoisonError::into_inner))
    }

    #[track_caller]
    pub fn told_nothing(&self) {
        assert_eq!(self.told(), Vec::<ToolServersStatus>::new());
    }

    pub fn status(&self) -> ToolServersStatus {
        self.book.list(&pa()).status
    }

    pub fn state(&self) -> ToolServersState {
        self.status().state
    }

    pub fn hash(&self) -> String {
        self.status().hash.expect("a file that opens")
    }

    /// A server as PA or PB sees it.
    pub fn find(&self, id: &str) -> Option<ToolServerView> {
        [pa(), pb()]
            .iter()
            .flat_map(|p| self.book.list(p).servers)
            .find(|s| s.server_id == id)
    }

    pub fn view(&self, id: &str) -> ToolServerView {
        self.find(id).unwrap_or_else(|| panic!("no server {id}"))
    }

    pub fn names_in(&self, project: &ProjectId) -> Vec<String> {
        let servers = self.book.list(project).servers;
        servers.into_iter().map(|s| s.name).collect()
    }

    pub fn add(&self, server: &NewToolServer) -> String {
        self.add_in(&pa(), server)
    }

    pub fn add_in(&self, project: &ProjectId, server: &NewToolServer) -> String {
        self.book
            .add(project, server)
            .unwrap_or_else(|e| panic!("add {}: {e}", server.name))
    }

    /// An edit that starts from the server as it is now.
    pub fn edit(&self, id: &str, server: &NewToolServer) -> Result<(), ToolServerError> {
        self.book.edit(id, &self.view(id).hash, server)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<(), ToolServerError> {
        let server = NewToolServer {
            name: name.to_owned(),
            ..kept(&self.view(id))
        };
        self.edit(id, &server)
    }

    pub fn open(&self, id: &str) -> Result<ReadyServer, ToolServerError> {
        self.book.open(&pa(), id)
    }

    pub fn fingerprint(&self, id: &str) -> String {
        self.open(id).expect("a usable server").fingerprint
    }

    /// What a chat of PA would use, in one line, or why it can't.
    pub fn given(&self, id: &str) -> String {
        self.open(id)
            .map_or_else(|e| said(&e), |ready| line(&ready))
    }

    /// SWEEP over the home, everything told and both projects' lists, for each value and its hash.
    #[track_caller]
    pub fn swept(&self, values: &[&str]) {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let mut texts: Vec<String> = told.iter().map(json).collect();
        drop(told);
        texts.extend([pa(), pb()].iter().map(|p| json(&self.book.list(p))));
        let texts: Vec<(&str, &str)> = texts.iter().map(|t| ("a window", t.as_str())).collect();
        for value in values {
            sweep(value, &[self.root.path.as_path()], &texts);
            sweep(&sha256(value), &[self.root.path.as_path()], &texts);
        }
    }

    /// Runs `step_work` at each step of the changes that follow.
    pub fn at_each(&self, step_work: impl Fn(Step) + Send + Sync + 'static) {
        self.book.set_step_hook(Arc::new(step_work));
    }

    /// Runs `work` once, at the first `step` that follows.
    pub fn at_first(&self, step: Step, work: impl FnOnce() + Send + 'static) {
        let work = Mutex::new(Some(work));
        self.at_each(move |now| {
            if now == step {
                let work = work.lock().unwrap_or_else(PoisonError::into_inner).take();
                if let Some(work) = work {
                    work();
                }
            }
        });
    }

    /// Makes a change and gives the home and the key store as they were after each step.
    pub fn images(&self, change: impl FnOnce(&Self)) -> Vec<Image> {
        let taken: Arc<Mutex<Vec<Image>>> = Arc::default();
        let (to, home, ks) = (Arc::clone(&taken), self.root.path.clone(), self.ks.clone());
        self.at_each(move |step| {
            let root = Root::new("mcp1-image");
            copy_folder(&home, &root.path);
            let ks = ks.image();
            to.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Image { step, root, ks });
        });
        change(self);
        self.at_each(|_| {});
        let images = std::mem::take(&mut *taken.lock().unwrap_or_else(PoisonError::into_inner));
        assert!(!images.is_empty(), "the change had no step");
        images
    }
}

/// A home and a key store as a crash after `step` leaves them.
pub struct Image {
    pub step: Step,
    pub root: Root,
    pub ks: Ks,
}

impl Image {
    pub fn list_path(&self) -> PathBuf {
        layout::tool_servers_path(&self.root.path)
    }

    pub fn put(&self, text: &str) {
        std::fs::write(self.list_path(), text).expect("write the list");
    }

    pub fn start(self) -> W {
        W::on(self.root, self.ks, HOME)
    }
}

/// The image taken after `step`.
pub fn image_at(images: Vec<Image>, step: Step) -> Image {
    images
        .into_iter()
        .find(|image| image.step == step)
        .unwrap_or_else(|| panic!("no step {step:?}"))
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("JSON")
}

pub fn sha256(value: &str) -> String {
    let mut out = String::new();
    for byte in Sha256::digest(value.as_bytes()) {
        write!(out, "{byte:02x}").expect("write");
    }
    out
}

pub fn said(e: &ToolServerError) -> String {
    match e {
        ToolServerError::Unreadable => "unreadable".to_owned(),
        ToolServerError::Held => "held".to_owned(),
        ToolServerError::UnknownServer => "unknownServer".to_owned(),
        ToolServerError::OffOrGone => "offOrGone".to_owned(),
        ToolServerError::OutOfDate => "outOfDate".to_owned(),
        ToolServerError::HashMismatch => "hashMismatch".to_owned(),
        ToolServerError::NotOffered => "notOffered".to_owned(),
        ToolServerError::Refused(r) => format!("{} {:?}", r.field, r.problem),
        ToolServerError::EnterKeyAgain(field) => format!("enterKeyAgain {field}"),
        ToolServerError::KeyNotStored => "keyNotStored".to_owned(),
        ToolServerError::KeyUnavailable => "keyUnavailable".to_owned(),
        ToolServerError::NotAService => "notAService".to_owned(),
        ToolServerError::HasKey => "hasKey".to_owned(),
        ToolServerError::Store(_) => "store".to_owned(),
    }
}

/// `ok`, or why not.
pub fn why<T>(outcome: Result<T, ToolServerError>) -> String {
    match outcome {
        Ok(_) => "ok".to_owned(),
        Err(e) => said(&e),
    }
}

fn line(ready: &ReadyServer) -> String {
    match &ready.setup {
        ReadySetup::Service { address, headers } => {
            let mut words = vec![address.expose().to_owned()];
            let each = headers.iter();
            words.extend(each.map(|(name, value)| format!("{name}: {}", value.expose())));
            words.join(" | ")
        }
        ReadySetup::Program { command, args, env } => {
            let mut words = vec![command.clone()];
            words.extend(args.iter().map(|a| a.expose().to_owned()));
            words.extend(env.iter().map(|(name, v)| format!("{name}={}", v.expose())));
            words.join(" | ")
        }
    }
}

/// What [`W::given`] says of a service at `address` with `key`.
pub fn bearer(address: &str, key: &str) -> String {
    format!("{address} | Authorization: Bearer {key}")
}

pub fn value(text: &str) -> ToolServerSecret {
    ToolServerSecret::Value(Secret::new(text.to_owned()))
}

pub fn keep(id: &str) -> ToolServerSecret {
    ToolServerSecret::Keep(id.to_owned())
}

pub fn plain(text: &str) -> NewToolServerArg {
    NewToolServerArg::Text(text.to_owned())
}

pub fn hidden(text: &str) -> NewToolServerArg {
    NewToolServerArg::Secret(value(text))
}

fn server(name: &str, setup: NewToolServerSetup) -> NewToolServer {
    NewToolServer {
        name: name.to_owned(),
        confirm_name: false,
        all_projects: false,
        setup,
    }
}

pub fn service(name: &str, address: &str, key: Option<&str>) -> NewToolServer {
    service_with(name, address, "Authorization", key.map(value))
}

pub fn service_with(
    name: &str,
    address: &str,
    header: &str,
    key: Option<ToolServerSecret>,
) -> NewToolServer {
    server(
        name,
        NewToolServerSetup::Service {
            address: Secret::new(address.to_owned()),
            address_secret: false,
            keep_address_rest: None,
            header: header.to_owned(),
            key,
            headers: Vec::new(),
        },
    )
}

/// The service with these headers beside its key.
pub fn with_headers(mut server: NewToolServer, sent: Vec<NewToolServerEnv>) -> NewToolServer {
    if let NewToolServerSetup::Service { headers, .. } = &mut server.setup {
        *headers = sent;
    }
    server
}

pub fn program(
    name: &str,
    command: &str,
    args: Vec<NewToolServerArg>,
    env: &[(&str, &str)],
) -> NewToolServer {
    let env = env.iter().map(|(name, v)| env::entered(name, v)).collect();
    server(
        name,
        NewToolServerSetup::Program {
            command: command.to_owned(),
            args,
            env,
        },
    )
}

/// The address's tick, and which kept rest stays.
pub fn hide(server: &mut NewToolServer, tick: bool, rest: Option<&str>) {
    if let NewToolServerSetup::Service {
        address_secret,
        keep_address_rest,
        ..
    } = &mut server.setup
    {
        *address_secret = tick;
        *keep_address_rest = rest.map(str::to_owned);
    }
}

fn same(arg: &ToolServerArg) -> NewToolServerArg {
    match arg {
        ToolServerArg::Text(text) => NewToolServerArg::Text(text.clone()),
        ToolServerArg::Kept(k) => NewToolServerArg::Secret(keep(&k.value_id)),
    }
}

/// A shown server as sent when nothing is entered anew.
pub fn kept(view: &ToolServerView) -> NewToolServer {
    let setup = match &view.setup {
        ToolServerSetup::Service {
            address,
            address_secret,
            address_rest,
            header,
            key,
            headers,
        } => NewToolServerSetup::Service {
            address: Secret::new(address.clone()),
            address_secret: *address_secret,
            keep_address_rest: address_rest.as_ref().map(|k| k.value_id.clone()),
            header: header.clone(),
            key: key.as_ref().map(|k| keep(&k.value_id)),
            headers: headers
                .iter()
                .map(|sent| NewToolServerEnv {
                    name: sent.name.clone(),
                    value: same(&sent.value),
                })
                .collect(),
        },
        ToolServerSetup::Program { command, args, env } => NewToolServerSetup::Program {
            command: command.clone(),
            args: args.iter().map(same).collect(),
            env: env
                .iter()
                .map(|sent| NewToolServerEnv {
                    name: sent.name.clone(),
                    value: same(&sent.value),
                })
                .collect(),
        },
    };
    NewToolServer {
        all_projects: view.all_projects,
        ..server(&view.name, setup)
    }
}

/// The kept values of a service: its key, and its address's rest.
pub fn service_values(view: &ToolServerView) -> (Option<ToolServerKept>, Option<ToolServerKept>) {
    match &view.setup {
        ToolServerSetup::Service {
            key, address_rest, ..
        } => (key.clone(), address_rest.clone()),
        ToolServerSetup::Program { .. } => panic!("{} is a program", view.name),
    }
}

pub fn key_id(view: &ToolServerView) -> String {
    service_values(view).0.expect("a key").value_id
}

pub fn address_of(view: &ToolServerView) -> String {
    match &view.setup {
        ToolServerSetup::Service { address, .. } => address.clone(),
        ToolServerSetup::Program { .. } => panic!("{} is a program", view.name),
    }
}

const TABLE: &str = "[[server]]";

fn place_of(text: &str, id: &str) -> std::ops::Range<usize> {
    let at = text
        .find(&format!("\nid = \"{id}\""))
        .unwrap_or_else(|| panic!("no entry {id}"));
    let start = text[..at].rfind(TABLE).expect("the entry's start");
    let end = text[at..].find(TABLE).map_or(text.len(), |next| at + next);
    start..end
}

pub fn without_entry(text: &str, id: &str) -> String {
    let place = place_of(text, id);
    format!("{}{}", &text[..place.start], &text[place.end..])
}

/// The list with one thing changed in one entry.
#[track_caller]
pub fn changed(text: &str, id: &str, from: &str, to: &str) -> String {
    let place = place_of(text, id);
    let entry = &text[place.clone()];
    assert_eq!(entry.matches(from).count(), 1, "{from} in the entry");
    let entry = entry.replace(from, to);
    format!("{}{entry}{}", &text[..place.start], &text[place.end..])
}

/// An entry as someone would write it by hand; `setup` holds the lines from `kind` on.
pub fn entry(n: u32, name: &str, project: &ProjectId, setup: &str) -> String {
    entry_of(&uid(n), name, project, setup)
}

pub fn entry_of(id: &str, name: &str, project: &ProjectId, setup: &str) -> String {
    format!(
        "\n{TABLE}\nid = \"{id}\"\nname = \"{name}\"\nproject = \"{project}\"\nallProjects = false\non = true\n{setup}\ncreatedAt = \"2026-12-29T10:00:00Z\"\n"
    )
}

pub fn service_lines(address: &str) -> String {
    format!("kind = \"service\"\naddress = \"{address}\"\nheader = \"Authorization\"")
}

pub fn program_lines(command: &str) -> String {
    format!("kind = \"program\"\ncommand = '{command}'")
}
