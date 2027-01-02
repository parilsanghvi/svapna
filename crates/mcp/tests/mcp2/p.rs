//! The harness of the sign-in tests: a svapna home with its clock, its look-up of names, its proxy and its ports given by the test.

use std::collections::HashMap;
use std::io::{Error, ErrorKind};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use svapna_mcp::{
    Around, CallFailure, Fault, Limits, Shown, ToolConnections, ToolResult, ToolServerBook, Who,
    sha256_hex,
};
use svapna_protocol::{
    NewToolServer, Secret, ToolServerFaultKind as Kind, ToolServerSignIn, ToolServerSignInFault,
    ToolServerSignInFaultKind as Why, ToolServerSignInState as State, ToolServerView,
};
use svapna_provider::KeyStore as _;
use svapna_provider::keychain::{KeyEntry, SERVICE};
use svapna_store::{ProjectId, layout};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::disk::copy_folder;
use crate::fa::{GUARD, Site, visit};
use crate::fixture::Root;
use crate::h::{lock, object};
use crate::h1::{HOME, pa, service};
use crate::ks::{Ks, Op};
use crate::sweep::sweep;

/// The most UTF-16 units of one part of a kept value.
const PART: usize = 1_200;

/// Room for a long list on a slow and busy PC; comparing each of its entries with all before it takes many times as long.
pub const SOON: Duration = Duration::from_secs(3);

/// The shortest of up to three runs; the first one that ends [`SOON`] is enough.
pub async fn best_of_three(run: impl AsyncFn()) -> Duration {
    let mut shortest = Duration::MAX;
    for _ in 0..3 {
        let began = Instant::now();
        run().await;
        shortest = shortest.min(began.elapsed());
        if shortest < SOON {
            break;
        }
    }
    shortest
}

/// So many rights of `width` letters, all different.
pub fn many_rights(width: usize, count: usize) -> Vec<String> {
    (0..count).map(|n| format!("{n:0width$x}")).collect()
}

/// CLOCK, which stands still until the test moves it.
#[derive(Clone)]
pub struct Clock(Arc<Mutex<SystemTime>>);

impl Clock {
    pub fn on(&self, seconds: u64) {
        *lock(&self.0) += Duration::from_secs(seconds);
    }

    pub fn back(&self, seconds: u64) {
        *lock(&self.0) -= Duration::from_secs(seconds);
    }
}

/// LOOKUP: the names the test knows, and each name it was asked for.
#[derive(Clone, Default)]
pub struct Names {
    known: Arc<Mutex<HashMap<String, IpAddr>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Names {
    pub fn knows(&self, name: &str, address: &str) {
        let address = address.parse().expect("an address");
        lock(&self.known).insert(name.to_owned(), address);
    }

    pub fn asked(&self) -> Vec<String> {
        lock(&self.asked).clone()
    }

    fn look_up(&self, name: &str) -> std::io::Result<Vec<SocketAddr>> {
        lock(&self.asked).push(name.to_owned());
        let known = lock(&self.known).get(name).copied();
        let known = known.ok_or_else(|| Error::new(ErrorKind::NotFound, "no such name"))?;
        Ok(vec![SocketAddr::new(known, 0)])
    }
}

/// What a test sets otherwise than svapna does.
pub struct Opts {
    pub limits: Limits,
    pub proxy: Option<String>,
    pub ports: Vec<u16>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            proxy: None,
            ports: vec![0; 10],
        }
    }
}

pub type Pressed = JoinHandle<Option<(String, String)>>;

/// A home and a key store as a crash at one moment leaves them.
pub struct Image {
    /// The moment.
    pub name: String,
    root: Root,
    ks: Ks,
}

/// Takes such images; a clone takes them into the same row.
#[derive(Clone)]
pub struct Camera {
    home: PathBuf,
    ks: Ks,
    taken: Arc<Mutex<Vec<Image>>>,
}

impl Camera {
    pub fn shoots(&self, name: &str) {
        let root = Root::new("mcp6-image");
        copy_folder(&self.home, &root.path);
        lock(&self.taken).push(Image {
            name: name.to_owned(),
            root,
            ks: self.ks.image(),
        });
    }

    /// One image just before the `nth` such call of the key store from now.
    pub fn shoots_at(&self, op: Op, nth: usize) {
        let me = self.clone();
        let name = format!("{op:?} {nth}");
        self.ks.run_at(op, nth, move || me.shoots(&name));
    }

    pub fn taken(&self) -> Vec<Image> {
        std::mem::take(&mut *lock(&self.taken))
    }
}

pub struct P {
    pub con: Arc<ToolConnections>,
    pub book: Arc<ToolServerBook>,
    pub ks: Ks,
    pub clock: Clock,
    pub names: Names,
    pub project: ProjectId,
    heard: Arc<Notify>,
    opts: Opts,
    root: Root,
}

impl P {
    pub fn new(label: &str) -> Self {
        Self::with(label, Opts::default())
    }

    pub fn with(label: &str, opts: Opts) -> Self {
        let root = Root::new(&format!("mcp6-{label}"));
        let (clock, names) = (
            Clock(Arc::new(Mutex::new(SystemTime::now()))),
            Names::default(),
        );
        let (ks, heard) = (Ks::default(), Arc::new(Notify::new()));
        let (book, con) = opened(&root, &ks, (&clock, &names), &opts, &heard);
        Self {
            con,
            book,
            ks,
            clock,
            names,
            project: pa(),
            heard,
            opts,
            root,
        }
    }

    pub fn camera(&self) -> Camera {
        Camera {
            home: self.root.path.clone(),
            ks: self.ks.clone(),
            taken: Arc::default(),
        }
    }

    /// Starts svapna on an image, with this one's clock and names.
    pub fn start(&self, image: Image) -> Self {
        let Image { root, ks, .. } = image;
        let (clock, names) = (self.clock.clone(), self.names.clone());
        let (heard, opts) = (Arc::new(Notify::new()), Opts::default());
        let (book, con) = opened(&root, &ks, (&clock, &names), &opts, &heard);
        Self {
            con,
            book,
            ks,
            clock,
            names,
            project: pa(),
            heard,
            opts,
            root,
        }
    }

    /// Starts svapna's side anew on the same home; what was running there is dropped.
    pub fn restart(&mut self) {
        let around = (&self.clock, &self.names);
        (self.book, self.con) = opened(&self.root, &self.ks, around, &self.opts, &self.heard);
    }

    pub fn add(&self, server: &NewToolServer) -> String {
        let added = self.book.add(&self.project, server);
        added.unwrap_or_else(|e| panic!("add {}: {e}", server.name))
    }

    /// Adds the service without a key.
    pub fn add_site(&self, name: &str, site: &Site) -> String {
        self.add(&service(name, &site.url(), None))
    }

    /// A service that is signed in.
    pub async fn signed(&self, name: &str) -> (Site, String) {
        let site = Site::new();
        let id = self.add_site(name, &site);
        self.sign(&site, &id).await;
        (site, id)
    }

    pub fn view(&self, id: &str) -> ToolServerView {
        let mut servers = self.book.list(&self.project).servers.into_iter();
        let found = servers.find(|s| s.server_id == id);
        found.unwrap_or_else(|| panic!("no server {id}"))
    }

    pub fn sign_in(&self, id: &str) -> Option<ToolServerSignIn> {
        self.con.sign_in_view(&self.project, &self.view(id))
    }

    pub fn state(&self, id: &str) -> Option<State> {
        Some(self.sign_in(id)?.state)
    }

    pub fn fault(&self, id: &str) -> Option<ToolServerSignInFault> {
        self.sign_in(id)?.fault
    }

    pub fn why(&self, id: &str) -> Option<Why> {
        Some(self.fault(id)?.kind)
    }

    /// The kind of the last reading's failure.
    pub fn failure(&self, id: &str) -> Option<Kind> {
        let connection = self.con.connection(&self.project, id)?;
        connection.failure.map(|failure| failure.kind)
    }

    pub fn fingerprint(&self, id: &str) -> String {
        self.book.entry(&self.project, id).expect("an entry").0
    }

    /// Waits until `done`, looking again at each thing that windows are told.
    pub async fn wait(&self, what: &str, mut done: impl FnMut() -> bool) {
        let waiting = async {
            loop {
                let began = Instant::now();
                if done() {
                    return;
                }
                // A look reads files, so many that wait side by side leave the thread free in between.
                let pause = Duration::from_millis(5).max(began.elapsed() * 20);
                let told = self.heard.notified();
                let _ = tokio::time::timeout(pause, told).await;
            }
        };
        let waited = tokio::time::timeout(GUARD, waiting).await;
        waited.unwrap_or_else(|_| panic!("never: {what}"));
    }

    /// Presses "Sign in" and gives what the window gets.
    pub async fn press(&self, id: &str) -> Option<(String, String)> {
        self.presses(id).await.expect("the press")
    }

    /// A press that goes on while the test does something else.
    pub fn presses(&self, id: &str) -> Pressed {
        let (con, id, project) = (Arc::clone(&self.con), id.to_owned(), self.project.clone());
        tokio::spawn(async move {
            let pressed = tokio::time::timeout(GUARD, con.sign_in(&project, &id)).await;
            let pressed = pressed.expect("an answer to the press");
            pressed.unwrap_or_else(|e| panic!("the press was refused: {e}"))
        })
    }

    /// A press that must give a link.
    pub async fn link(&self, id: &str) -> String {
        let pressed = self.press(id).await;
        let (link, _) = pressed.unwrap_or_else(|| panic!("no link: {:?}", self.sign_in(id)));
        link
    }

    /// The whole way, until the tools are read.
    pub async fn sign(&self, site: &Site, id: &str) {
        let link = self.link(id).await;
        let page = visit(&site.fa.allow(&link)).await;
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        self.is_signed(id).await;
    }

    pub async fn is_signed(&self, id: &str) {
        self.wait("signed in, and the tools are read", || {
            let connection = self.con.connection(&self.project, id);
            self.state(id) == Some(State::Done)
                && connection.is_some_and(|c| c.read_at.is_some() && c.failure.is_none())
        })
        .await;
    }

    /// Waits until the attempt is over.
    pub async fn is_over(&self, id: &str) {
        self.wait("the attempt is over", || {
            let running = [State::Finding, State::Waiting, State::Finishing];
            !self.state(id).is_some_and(|state| running.contains(&state))
        })
        .await;
    }

    pub fn who<'a>(&'a self, chat: &'a str) -> Who<'a> {
        Who {
            project: &self.project,
            chat,
            task: "task-1",
            place: None,
            hidden: &[],
        }
    }

    /// How many tools a look-up of this chat finds.
    pub async fn look(&self, chat: &str, id: &str) -> Result<usize, Fault> {
        let found = self.con.tools(&self.who(chat), id).await?;
        Ok(found.list.tools.len())
    }

    /// One call of `read_issue` with this number.
    pub async fn call_with(
        &self,
        chat: &str,
        id: &str,
        number: u64,
    ) -> Result<ToolResult, CallFailure> {
        let who = self.who(chat);
        let found = self.con.ready(&who, id).await;
        let found = found.map_err(CallFailure::unsent)?;
        let tool = "read_issue".to_owned();
        let version = found.list.find(&tool).map(|t| t.version.clone());
        let shown = Shown {
            fingerprint: found.fingerprint,
            tool,
            version: version.unwrap_or_default(),
        };
        let ready = self.con.prepare(&who, id, &shown).await;
        let ready = ready.map_err(CallFailure::unsent)?;
        ready.send(object(json!({ "number": number }))).await
    }

    pub async fn call(&self, chat: &str, id: &str) -> Result<ToolResult, CallFailure> {
        self.call_with(chat, id, 1).await
    }

    /// An edit in the app, and what the daemon does after it.
    pub async fn edit(&self, id: &str, server: &NewToolServer) {
        let base = self.view(id).hash;
        let edited = self.con.edit(id, &base, server);
        edited.unwrap_or_else(|e| panic!("edit {}: {e}", server.name));
        self.con.recheck().await;
    }

    pub async fn sign_out(&self, id: &str) {
        self.con.sign_out(id).expect("signed out");
        self.con.recheck().await;
    }

    pub async fn remove(&self, id: &str) {
        self.con.remove(id).expect("removed");
        self.con.recheck().await;
    }

    pub async fn set_on(&self, id: &str, on: bool) {
        self.book.set_on(id, on).expect("the switch");
        self.con.recheck().await;
    }

    pub fn list(&self) -> String {
        std::fs::read_to_string(layout::tool_servers_path(&self.root.path)).expect("the list")
    }

    /// The list and the record, to compare.
    pub fn files(&self) -> (String, Vec<u8>) {
        let record = layout::tool_servers_record_path(&self.root.path);
        (self.list(), std::fs::read(record).expect("the record"))
    }

    /// Writes the list as another program would.
    pub fn put(&self, text: &str) {
        std::fs::write(layout::tool_servers_path(&self.root.path), text).expect("the list");
    }

    /// The user accepts the list as it lies there now.
    pub async fn accept(&self) {
        let hash = self.book.list(&self.project).status.hash;
        let accepted = self.book.accept_change(&hash.expect("a hash"));
        accepted.expect("the change is accepted");
        self.con.recheck().await;
    }

    /// The two places the list names for this server's sign-in.
    pub fn places(&self, id: &str) -> Option<[String; 2]> {
        let text = self.list();
        let at = text.find(&format!("id = \"{id}\""))?;
        let entry = text[at..].split("[[server]]").next()?;
        let entry = entry.split_once("signIn")?.1;
        let named = |name: &str| -> Option<String> {
            let rest = entry.split_once(&format!("{name} = \""))?.1;
            Some(rest.split_once('"')?.0.to_owned())
        };
        Some([named("first")?, named("second")?])
    }

    fn start_of(id: &str, place: &str) -> String {
        format!("mcp-{HOME}-{id}-{place}-")
    }

    /// The names of the entries a place has in KS.
    pub fn entries(&self, id: &str, place: &str) -> Vec<String> {
        let mut names = self.ks.names();
        names.retain(|name| name.starts_with(&Self::start_of(id, place)));
        names
    }

    /// What a place holds: `None` when it is empty, null when it isn't whole.
    pub fn held(&self, id: &str, place: &str) -> Option<Value> {
        let start = Self::start_of(id, place);
        let parts: HashMap<usize, String> = (self.ks.entries().into_iter())
            .filter_map(|(name, text)| Some((name.strip_prefix(&start)?.parse().ok()?, text)))
            .collect();
        if parts.is_empty() {
            return None;
        }
        let rest = (1..parts.len()).filter_map(|n| parts.get(&n).cloned());
        let text = rest.collect::<Vec<String>>().concat();
        Some(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    /// What the two places of a server hold.
    pub fn both(&self, id: &str) -> [Option<Value>; 2] {
        let places = self.places(id).expect("a sign-in in the list");
        places.map(|place| self.held(id, &place))
    }

    /// The sign-in that is kept, which lies in one place only.
    #[track_caller]
    pub fn kept(&self, id: &str) -> Value {
        match self.both(id) {
            [Some(kept), None] | [None, Some(kept)] => kept,
            both => panic!("not in exactly one place: {both:?}"),
        }
    }

    /// Writes a text into a place as svapna writes a kept value, for the use that `like` is for.
    pub fn lay(&self, id: &str, place: &str, text: &str, like: &str) {
        let first = |place: &str| format!("{}0", Self::start_of(id, place));
        let head = self
            .ks
            .entries()
            .into_iter()
            .find(|(n, _)| *n == first(like));
        let (_, head) = head.expect("a whole value to go by");
        let mut head: Value = serde_json::from_str(&head).expect("a head");
        for name in self.entries(id, place) {
            self.ks.tamper(&name, None);
        }
        let parts: Vec<&[u8]> = text.as_bytes().chunks(PART).collect();
        head["parts"] = json!(parts.len());
        head["chars"] = json!(text.len());
        head["sha256"] = json!(sha256_hex(text.as_bytes()));
        let parts = parts
            .iter()
            .map(|part| String::from_utf8_lossy(part).into_owned());
        for (n, part) in [head.to_string()].into_iter().chain(parts).enumerate() {
            let entry = KeyEntry::new(SERVICE, &format!("{}{n}", Self::start_of(id, place)));
            self.ks.set(&entry, &Secret::new(part)).expect("an entry");
        }
    }

    /// Nothing of a sign-in of this server is left in KS or in the list.
    #[track_caller]
    pub fn assert_nothing_kept(&self, id: &str, what: &str) {
        assert!(!self.list().contains("signIn"), "{what}: {}", self.list());
        let mut left = self.ks.names();
        left.retain(|name| name.contains(id));
        assert_eq!(left, Vec::<String>::new(), "{what}");
    }

    /// SWEEP over the home and everything a window could get now.
    #[track_caller]
    pub fn swept(&self, secrets: &[&str]) {
        let mut list = self.book.list(&self.project);
        for server in &mut list.servers {
            server.connection = self.con.connection(&self.project, &server.server_id);
            server.sign_in = self.con.sign_in_view(&self.project, server);
        }
        let list = serde_json::to_string(&list).expect("JSON");
        for secret in secrets {
            sweep(secret, &[&self.root.path], &[("a window", &list)]);
        }
    }
}

fn opened(
    root: &Root,
    ks: &Ks,
    (clock, names): (&Clock, &Names),
    opts: &Opts,
    heard: &Arc<Notify>,
) -> (Arc<ToolServerBook>, Arc<ToolConnections>) {
    let book = ToolServerBook::new(&root.path, HOME.to_owned(), Arc::new(ks.clone()));
    book.start();
    let book = Arc::new(book);
    let (time, names) = (Arc::clone(&clock.0), names.clone());
    let around = Around {
        clock: Arc::new(move || *lock(&time)),
        lookup: Arc::new(move |name: &str| names.look_up(name)),
        proxy: opts.proxy.clone(),
        ports: opts.ports.clone().into(),
    };
    let con = ToolConnections::with(&root.path, Arc::clone(&book), opts.limits, around);
    let heard = Arc::clone(heard);
    con.set_listener(Arc::new(move |_: &str| heard.notify_one()));
    (book, con)
}
