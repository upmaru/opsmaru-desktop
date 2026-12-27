//! Macus gateway observations, and the few changes that the owner confirms.
//! One owner task serializes file, visibility and socket events. Dropping the
//! last handle cancels it.
mod actions;
mod channels;
mod creation;
mod discovery;
mod enrollment;
mod history;
mod http;
mod identity;
mod instance;
mod instances;
mod runtime;
mod shell;
mod transport;
mod watch;

use actions::{Desk, Wish};
use channels::{Channels, Event as Frame, Topic};
use creation::Maker;
use discovery::{Endpoint, Error};
use enrollment::{Answer, Attempt};
pub use enrollment::{Reply, TokenRequest, Tokens};
use futures_util::{SinkExt, StreamExt};
use history::History;
use identity::{Identity, Refusal, Store};
use instances::Change;
use observation::{
    Access, AccessSource, Action, Actions, Blocked, ConnectFailure, Creations, Event, InstanceKey,
    InstanceState, Instances, Observation, Order, Outdated, Page, Product, Report, Roster,
    ShellSize, ShellUser, Update, Visit,
};
use shell::Shells;
pub use shell::{Content, INPUT_LIMIT, Shell, Untaken};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};
use tokio::{
    sync::{Notify, watch as signal},
    task::JoinSet,
    time::{Instant, sleep_until, timeout},
};
use tokio_tungstenite::tungstenite::{
    Error as SocketError, Message, protocol::frame::coding::CloseCode,
};
use transport::{Failure, Socket};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
struct Interest {
    window: bool,
    menu: bool,
    /// The owner sees Settings, which shows the runtime but no instances.
    settings: bool,
    /// The access history shows.
    history: bool,
    /// How often the owner has asked to connect to workloads.
    asked: u64,
    /// How often the owner has asked to try the connection now.
    tries: u64,
    /// The instance whose page or details show.
    opened: Option<InstanceKey>,
    /// Only its details show, beside a list. The owner can be on the way to
    /// another one.
    selected: bool,
    /// How often the owner has opened or left one. The same name can be
    /// another instance the next time.
    visits: u64,
    /// How often the window was hidden. The driver can miss one time that
    /// lasts only a moment.
    hides: u64,
    wish: Wish,
    creation: creation::Wish,
    /// The shell of the open instance, and how many there were.
    shell: Option<shell::Request>,
    shells: u64,
}
impl Interest {
    fn runtime(&self) -> bool {
        self.window || self.menu || self.settings
    }
    fn access(&self) -> bool {
        self.window && self.history
    }
    /// Every page can show instances and projects.
    fn instances(&self) -> bool {
        self.window
    }
    /// The window appears, is hidden or shows another page. False if that
    /// changes nothing here. A hidden window keeps the shell and the form.
    fn show(&mut self, visible: bool, page: Page) -> bool {
        let old = (self.window, self.history);
        (self.window, self.history) = (visible, page == Page::History);
        if old.0 && !visible {
            self.hides += 1;
            self.wish.dismiss();
        }
        old != (self.window, self.history)
    }
    /// Show this instance, or none. False if that changes nothing.
    fn visit(&mut self, instance: Option<InstanceKey>, selected: bool) -> bool {
        if instance.is_none() && self.opened.is_none() {
            return false;
        }
        // From its details to its page, the reading goes on.
        let same = self.selected && !selected && self.opened == instance;
        if !same {
            self.visits += 1;
        }
        self.selected = selected && instance.is_some();
        self.opened = instance;
        self.wish.dismiss();
        self.creation.close();
        self.shell = None;
        true
    }
}

#[derive(Clone)]
pub struct Client(
    signal::Sender<Interest>,
    Option<PathBuf>,
    async_channel::Receiver<Actions>,
    Arc<AtomicBool>,
    async_channel::Receiver<Creations>,
);
impl Client {
    /// The state directory this observer selected, if the selection is
    /// valid. Hosts bind other work to it instead of deriving a selection
    /// from the displayed installation name.
    pub fn selection(&self) -> Option<&std::path::Path> {
        self.1.as_deref()
    }
    /// Whether the last connection was made with this app's own certificate,
    /// so the owner has connected it to workloads before.
    pub fn enrolled(&self) -> bool {
        self.3.load(Ordering::Relaxed)
    }
    /// What to show until the first update arrives. Nothing is known yet.
    pub fn observation(&self) -> Observation {
        let mut obs = match &self.1 {
            Some(path) => Observation::new(Product::Macus, path.display().to_string()),
            None => Observation::new(Product::Macus, INVALID),
        };
        obs.begin();
        obs
    }
    /// Report whether the window is visible, and its page. The adapter reads
    /// the list for every page, and the access history only for its own.
    /// Another page ends nothing: the host says when the owner leaves an
    /// instance or a form.
    pub fn window(&self, visible: bool, page: Page) {
        self.0.send_if_modified(|v| v.show(visible, page));
    }
    /// Open the page of an instance of the list, or leave it. The adapter
    /// reads what runs inside it only while the window is visible. Opening
    /// the same name again starts over, unless its details showed until now.
    pub fn open(&self, instance: Option<InstanceKey>) {
        self.0.send_if_modified(|v| v.visit(instance, false));
    }
    /// Show the details of an instance beside a list, or of none. The adapter
    /// reads it once the selection has rested, so that moving through a list
    /// asks for nothing. No shell opens from there.
    pub fn select(&self, instance: Option<InstanceKey>) {
        self.0.send_if_modified(|v| v.visit(instance, true));
    }
    /// Ask the owner to confirm an action on an instance of the list. This
    /// only reads the instance. Returns the number of the confirmation.
    pub fn ask(&self, instance: InstanceKey, action: Action) -> u64 {
        let mut id = 0;
        self.0.send_modify(|v| id = v.wish.ask(instance, action));
        id
    }
    /// Carry out the action of this confirmation. Call this only when the
    /// owner confirms it. It works once, and only for the confirmation that is
    /// open and ready. Confirming too early uses it up.
    pub fn confirm(&self, id: u64) {
        self.0.send_if_modified(|v| v.wish.confirm(id));
    }
    /// Close the confirmation. An action that was confirmed goes on.
    pub fn dismiss(&self) {
        self.0.send_if_modified(|v| v.wish.dismiss());
    }
    /// The open confirmation and the last action, each time they change.
    /// Only one receiver gets each state.
    pub fn actions(&self) -> async_channel::Receiver<Actions> {
        self.2.clone()
    }
    /// Open the form for a new instance, or an empty one in its place. This
    /// only reads what the form has to show. Returns the number of the form.
    pub fn open_form(&self) -> u64 {
        let mut id = 0;
        self.0.send_modify(|v| id = v.creation.open());
        id
    }
    /// Read again what the form has to show, after that failed.
    pub fn check_form(&self) {
        self.0.send_modify(|v| v.creation.check());
    }
    /// The owner left the form. A creation that was sent goes on.
    pub fn close_form(&self) {
        self.0.send_if_modified(|v| v.creation.close());
    }
    /// Create this instance. Call this only when the owner chooses **Create
    /// and start** in the open form, with the form's ticket. Each ticket sends
    /// one request at most, and nothing sends it again.
    pub fn create(&self, ticket: u64, order: Order) {
        self.0.send_if_modified(|v| v.creation.send(ticket, order));
    }
    /// The open form and the last creation, each time they change. Only one
    /// receiver gets each state.
    pub fn creations(&self) -> async_channel::Receiver<Creations> {
        self.4.clone()
    }
    /// Open a shell in the open instance. Call this only when the owner
    /// chooses it: it sends one request, and never again. An earlier shell
    /// ends. The shell also ends when its page is left, but not while the
    /// window is hidden. `None` if no page of an instance is open.
    pub fn open_shell(&self, user: ShellUser, size: ShellSize) -> Option<Shell> {
        let mut shell = None;
        self.0.send_if_modified(|v| {
            let Some(key) = v.opened.clone().filter(|_| v.window && !v.selected) else {
                return false;
            };
            v.shells += 1;
            let (request, end) = shell::Request::new(v.shells, key, user, size);
            v.shell = Some(request);
            shell = Some(end);
            true
        });
        shell
    }
    /// Ask Macus to trust this app with workloads. Call this only when the
    /// owner chooses it. It does nothing while an attempt is under way.
    pub fn connect(&self) {
        self.0.send_modify(|v| v.asked += 1);
    }
    /// Try the connection now instead of at the end of the wait after a
    /// failure. It changes nothing in Macus. It does nothing while an attempt
    /// or a connection is there, or where only another publication can help.
    pub fn try_again(&self) {
        self.0.send_modify(|v| v.tries += 1);
    }
    pub fn menu(&self, visible: bool) {
        self.0
            .send_if_modified(|v| std::mem::replace(&mut v.menu, visible) != visible);
    }
    /// The owner sees Settings, or not any more. The state of the runtime is
    /// read for it, also while the main window is hidden.
    pub fn settings(&self, visible: bool) {
        self.0
            .send_if_modified(|v| std::mem::replace(&mut v.settings, visible) != visible);
    }
}

const INVALID: &str = "Invalid selection";

/// Observe the selected installation. `tokens` is used only by
/// [`Client::connect`].
pub fn start(tokens: Tokens) -> (Client, async_channel::Receiver<Update>) {
    let env = ["MACUS_STATE_DIR", "TIM_STATE_DIR"]
        .into_iter()
        .filter_map(|k| {
            std::env::var_os(k).map(|v| (k.to_string(), v.into_string().unwrap_or_default()))
        })
        .collect();
    let args = std::env::args_os()
        .skip(1)
        .map(|s| s.into_string().unwrap_or_default())
        .collect::<Vec<_>>();
    let home = std::env::home_dir().unwrap_or_default();
    let selection = discovery::select(&args, None, &env, &home);
    launch(
        selection.map(|path| discovery::system_alias(&path)),
        Store::new(home),
        tokens,
    )
}

fn launch(
    selection: Result<PathBuf, Error>,
    store: Store,
    tokens: Tokens,
) -> (Client, async_channel::Receiver<Update>) {
    let (tx, rx) = signal::channel(Interest::default());
    let (out, updates) = async_channel::bounded(1);
    let (acted, actions) = async_channel::bounded(1);
    let (made, creations) = async_channel::bounded(1);
    let selected = selection.as_ref().ok().cloned();
    let enrolled = Arc::new(AtomicBool::new(false));
    let known = enrolled.clone();
    std::thread::spawn(move || {
        let Ok(state) = selection else {
            let mut obs = Observation::new(Product::Macus, INVALID);
            let generation = obs.begin();
            obs.apply(&generation, Event::Missing);
            let _ = out.force_send(Update {
                observation: obs,
                detail: "Invalid state directory selection".into(),
                restricted: false,
                access: None,
                instances: None,
                opened: None,
            });
            return;
        };
        let mut driver = Driver::new(state, out, (acted, made), store, tokens);
        driver.enrolled = known;
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            driver.stop("Cannot start observation worker", Event::Offline);
            return;
        };
        rt.block_on(async {
            driver.run(rx).await;
            // Cancel an attempt, but let it revoke its token.
            driver.attempt = None;
            driver.desk.quit();
            driver.maker.quit();
            driver.shells.quit();
            while driver.tasks.join_next().await.is_some() {}
        });
    });
    (Client(tx, selected, actions, enrolled, creations), updates)
}

struct Driver {
    state: PathBuf,
    out: async_channel::Sender<Update>,
    interest: Interest,
    obs: Observation,
    detail: String,
    /// The detail tells of an upgrade or of closed instance access.
    restricted: bool,
    history: History,
    access: Option<Access>,
    access_denied: Option<Endpoint>,
    joined: bool,
    retry: u64,
    store: Store,
    tokens: Tokens,
    /// Where an attempt goes. Absent while Macus cannot be used.
    endpoint: Option<Endpoint>,
    /// What this connection was made with: this app's certificate, or why not.
    presented: Result<(), Refusal>,
    /// Tells the client whether there is one.
    enrolled: Arc<AtomicBool>,
    /// The last request to connect that was seen.
    asked: u64,
    /// The last request to try the connection that was seen, and whether it
    /// was not answered yet.
    tries: u64,
    hurry: bool,
    attempt: Option<Attempt>,
    /// The owner's confirmation and action.
    desk: Desk,
    /// The form for a new instance and its creation.
    maker: Maker,
    /// The shell of the open instance.
    shells: Shells,
    /// Attempts, including cancelled ones that still clean up, and the work
    /// of the desk, the maker and the shell.
    tasks: JoinSet<()>,
    /// An attempt ended and the next join decides. If it is refused, this is
    /// what the owner reads.
    verifying: Option<InstanceState>,
    /// How many short sessions with the certificate in a row the server
    /// closed.
    closes: u32,
    roster: Roster,
    /// How the server refused the list. Shown until it answers otherwise.
    refusal: Option<InstanceState>,
    /// Whether the server has admitted this app to the list before.
    trusted: bool,
    /// The list ended the connection by its size. Not joined again until the
    /// window has been hidden.
    oversized: bool,
    /// The open instance.
    visit: Option<Visit>,
    /// The last opening or leaving that was seen.
    visits: u64,
    /// The last time the window was hidden that was seen.
    hides: u64,
    /// The certificate of the installation the instance was opened in. It
    /// stays the same when the server restarts.
    visited: Option<String>,
}

impl Driver {
    fn new(
        state: PathBuf,
        out: async_channel::Sender<Update>,
        (acted, made): (
            async_channel::Sender<Actions>,
            async_channel::Sender<Creations>,
        ),
        store: Store,
        tokens: Tokens,
    ) -> Self {
        let obs = Observation::new(Product::Macus, state.display().to_string());
        Self {
            state,
            out,
            interest: Interest::default(),
            obs,
            detail: String::new(),
            restricted: false,
            history: History::default(),
            access: None,
            access_denied: None,
            joined: false,
            retry: 1,
            store,
            tokens,
            endpoint: None,
            presented: Err(Refusal::Missing),
            enrolled: Arc::default(),
            asked: 0,
            tries: 0,
            hurry: false,
            attempt: None,
            desk: Desk::new(acted),
            maker: Maker::new(made),
            shells: Shells::new(),
            tasks: JoinSet::new(),
            verifying: None,
            closes: 0,
            roster: Roster::default(),
            refusal: None,
            trusted: false,
            oversized: false,
            visit: None,
            visits: 0,
            hides: 0,
            visited: None,
        }
    }
    /// Follow the owner's view. A list or an instance nobody sees is dropped,
    /// so that it cannot return as if it were current.
    fn follow(&mut self, interest: Interest) {
        self.interest = interest;
        self.desk.confirm(&self.interest.wish, &mut self.tasks);
        self.maker.send(
            &self.interest.creation,
            &self.list(),
            self.endpoint.as_ref(),
            &self.store,
            &mut self.tasks,
        );
        self.roster.making(self.maker.making());
        if self.interest.visits != self.visits {
            self.visits = self.interest.visits;
            self.desk.leave();
            self.visit = self.interest.opened.clone().map(Visit::new);
        }
        self.shells.follow(
            self.interest.shell.as_ref(),
            &self.roster,
            self.endpoint.as_ref(),
            &self.store,
            &mut self.tasks,
        );
        if !self.interest.instances() {
            self.roster = Roster::default();
            self.oversized = false;
        }
        if self.interest.hides != self.hides {
            self.hides = self.interest.hides;
            if let Some(visit) = &mut self.visit {
                visit.hide();
            }
        }
        if self.interest.tries != self.tries {
            self.tries = self.interest.tries;
            self.hurry = true;
        }
        if self.interest.asked != self.asked {
            self.asked = self.interest.asked;
            self.enroll();
        }
        self.desk.ask(
            &self.interest.wish,
            &self.roster,
            self.endpoint.as_ref(),
            &self.store,
            &mut self.tasks,
        );
        self.maker.follow(
            &self.interest.creation,
            self.endpoint.as_ref(),
            &self.store,
            &mut self.tasks,
        );
    }
    /// The server does not trust this app, or the server cannot be trusted.
    fn lose_access(&mut self) {
        self.visit = None;
        self.desk.end(Blocked::AccessRemoved);
        self.maker.lose_access();
        self.shells.withdraw();
    }
    /// What to watch now, if anything. It differs after each opening and each
    /// time out of sight, which both start over.
    fn watched(&self) -> Option<(u64, u64)> {
        let visit = self.visit.as_ref()?;
        let wanted = self.interest.instances() && self.presented.is_ok() && !visit.is_gone();
        wanted.then_some((self.visits, self.hides))
    }
    fn report(&mut self, report: Report) {
        if let Some(visit) = &mut self.visit {
            visit.report(report, SystemTime::now());
        }
    }
    /// Start the one attempt that the owner asked for, if it was offered.
    fn enroll(&mut self) {
        // Another answer may have arrived since the click.
        let offered = matches!(
            self.list().state,
            InstanceState::NotConnected | InstanceState::Failed(_) | InstanceState::Removed
        );
        if let Some(endpoint) = self.endpoint.clone().filter(|_| offered) {
            self.refusal = None;
            self.attempt = Some(Attempt::start(
                &mut self.tasks,
                self.store.clone(),
                self.tokens.clone(),
                self.state.clone(),
                endpoint,
            ));
        }
    }
    /// Whether to connect again, now with the certificate.
    fn settle(&mut self, answer: Answer) -> bool {
        self.attempt = None;
        match answer {
            Answer::Failed(why) => {
                self.refusal = Some(InstanceState::Failed(why));
                false
            }
            Answer::Accepted => {
                self.trusted = true;
                self.verifying = Some(InstanceState::Removed);
                true
            }
            Answer::Verify(why) => {
                self.verifying = Some(InstanceState::Failed(why));
                true
            }
        }
    }
    /// The certificate for the next connection. Never creates one.
    fn identity(&mut self) -> Option<Identity> {
        let identity = self.store.load();
        self.presented = identity.as_ref().map(|_| ()).map_err(|why| *why);
        self.enrolled
            .store(self.presented.is_ok(), Ordering::Relaxed);
        if self.presented.is_err() {
            self.verifying = None;
            self.lose_access();
        } else if self.refusal == Some(InstanceState::Failed(ConnectFailure::Identity)) {
            self.refusal = None;
        }
        identity.ok()
    }
    fn forget_instances(&mut self) {
        self.roster = Roster::default();
        self.refusal = None;
        self.trusted = false;
        self.oversized = false;
        self.attempt = None;
        self.verifying = None;
        self.closes = 0;
        // The instance stays open while the server restarts.
        if let Some(visit) = &mut self.visit {
            visit.hide();
        }
    }
    fn instances(&self) -> Option<Instances> {
        self.interest.instances().then(|| self.list())
    }
    /// What a visible window would show.
    fn list(&self) -> Instances {
        let list = self.roster.snapshot();
        let verifying = self.verifying.is_some() && list.state == InstanceState::Waiting;
        let state = if self.attempt.is_some() || verifying {
            InstanceState::Connecting
        } else if let Some(refusal) = self.refusal {
            refusal
        } else {
            match self.presented {
                Ok(()) => return list,
                Err(Refusal::Missing) => InstanceState::NotConnected,
                Err(Refusal::Unsafe) => InstanceState::Failed(ConnectFailure::Identity),
            }
        };
        Instances {
            state,
            ..Default::default()
        }
    }
    fn publish(&mut self) {
        self.roster.making(self.maker.making());
        // Out of sight there is no list that could speak against a request.
        let current = self.list().state == InstanceState::Current;
        self.maker.publish(current || !self.interest.instances());
        // Every change of the list passes here, so no removal is missed.
        if let Some(visit) = &mut self.visit {
            visit.follow(&self.roster, SystemTime::now());
        }
        self.desk.publish(&self.roster);
        self.shells.publish(&self.roster);
        let shown = self.visit.as_ref().filter(|_| self.interest.instances());
        let _ = self.out.force_send(Update {
            observation: self.obs.clone(),
            detail: self.detail.clone(),
            restricted: self.restricted && self.obs.connection() == observation::Connection::Live,
            access: self.access.clone(),
            instances: self.instances(),
            opened: shown.map(Visit::snapshot),
        });
    }
    fn apply(&mut self, event: Event) {
        let generation = self.obs.begin();
        self.obs.apply(&generation, event);
    }
    fn stop(&mut self, why: &str, event: Event) {
        self.history = History::default();
        self.access = None;
        self.joined = false;
        self.forget_instances();
        if matches!(event, Event::Denied) {
            self.lose_access();
        }
        self.obs.cancel();
        self.apply(event);
        self.detail = why.into();
        self.publish();
    }
    fn update_history(&mut self, records: Option<Vec<serde_json::Value>>) {
        if !self.interest.access() {
            return;
        }
        if self.access_denied.is_some() {
            self.access = Some(Access {
                source: AccessSource::Denied,
                ..Default::default()
            });
            return;
        }
        // Revalidate ownership even after handoff. An unsafe log invalidates
        // the visible rows immediately, including a previously safe selection.
        if self.history.follow(&self.state).is_err() {
            self.history = History::default();
            self.access = Some(Access {
                source: AccessSource::Unsafe,
                ..Default::default()
            });
            return;
        }
        if let Some(records) = records {
            self.history.live(records);
        }
        // Hold the file snapshot during a pending first join. Only a
        // verified access reply or a genuine offline state can reveal it.
        if !self.joined
            && !matches!(
                self.obs.connection(),
                observation::Connection::Missing
                    | observation::Connection::Offline
                    | observation::Connection::Outdated
                    | observation::Connection::Stale
            )
        {
            self.access = Some(Access {
                source: AccessSource::Checking,
                ..Default::default()
            });
            return;
        }
        self.access = Some(Access {
            context: self.history.context.clone(),
            source: if self.history.is_live() {
                AccessSource::Live
            } else if self.joined {
                AccessSource::CatchingUp
            } else {
                AccessSource::Saved
            },
            rows: self.history.published_rows(),
        });
    }

    async fn run(&mut self, mut input: signal::Receiver<Interest>) {
        let Ok(mut files) = watch::Changes::new(&self.state) else {
            self.stop("Cannot watch the selected installation", Event::Offline);
            return;
        };
        let mut publication = None;
        // Removing a refused endpoint cannot grant access to saved history.
        // Only a different complete publication permits another attempt.
        let mut rejected: Option<Endpoint> = None;
        // The endpoint of a Macus without the live channel, and its
        // publication. Asking again is pointless until the server restarts.
        let mut outdated: Option<(Endpoint, Option<Vec<u8>>)> = None;

        let mut next = Instant::now();
        loop {
            // Read before connecting, so a restart during the attempt shows.
            let published = discovery::publication(&self.state);
            let current = discovery::discover(&self.state);
            if publication.as_ref() != Some(&current) {
                self.obs.cancel();
                self.detail.clear();
                self.access = None;
                if let Ok(endpoint) = &current
                    && rejected.as_ref() != Some(endpoint)
                {
                    rejected = None;
                    if self.access_denied.as_ref() != Some(endpoint) {
                        self.access_denied = None;
                    }
                }
                if let Ok(endpoint) = &current {
                    let before = self.visited.replace(endpoint.fingerprint.clone());
                    if before.is_some_and(|before| before != endpoint.fingerprint) {
                        self.visit = None;
                        self.desk.end(Blocked::OtherInstallation);
                        self.maker.move_away();
                        self.shells.withdraw();
                    }
                    self.desk.place(endpoint);
                    self.maker.place(endpoint);
                }
                self.history = History::default();
                self.joined = false;
                self.forget_instances();
                self.retry = 1;
                next = Instant::now();

                publication = Some(current.clone());
                match &current {
                    Ok(_) if rejected.is_some() => {
                        self.stop("Waiting for corrected gateway authorization", Event::Denied)
                    }
                    Ok(_) => {
                        self.obs.begin();
                        self.publish();
                    }
                    Err(error) => {
                        let (why, event) = match error {
                            Error::Missing | Error::NotSetUp => {
                                ("Waiting for endpoint publication", Event::Missing)
                            }
                            Error::Unsafe => {
                                ("Unsafe state directory or file permissions", Event::Denied)
                            }
                            Error::Credential => {
                                ("Local credential missing or unsafe", Event::Denied)
                            }
                            Error::Malformed => {
                                ("Malformed endpoint publication", Event::Incompatible)
                            }
                            Error::Invalid => ("Invalid selection", Event::Missing),
                            Error::Unreadable => {
                                ("Cannot read the selected installation", Event::Offline)
                            }
                        };
                        self.stop(why, event);
                    }
                }
            }
            if let Some((endpoint, seen)) = &outdated
                && (current.as_ref() != Ok(endpoint) || published != *seen)
            {
                outdated = None;
                if current.is_ok() && rejected.is_none() {
                    self.obs.begin();
                    self.detail.clear();
                    self.retry = 1;
                    next = Instant::now();
                }
            }
            self.endpoint = current
                .as_ref()
                .ok()
                .filter(|_| rejected.is_none() && outdated.is_none())
                .cloned();
            let interest = input.borrow_and_update().clone();
            self.follow(interest);
            if std::mem::take(&mut self.hurry) {
                self.retry = 1;
                next = Instant::now();
            }
            if !self.interest.access() {
                self.access = None;
                self.history = History::default();
            } else if rejected.is_none() && matches!(current, Ok(_) | Err(Error::NotSetUp)) {
                self.update_history(None);
            }
            self.publish();

            let endpoint = match &current {
                Ok(e) if rejected.is_none() && outdated.is_none() && self.interest.runtime() => e,
                _ => {
                    tokio::select! {
                        _ = files.changed() => {
                            if files.arm(&self.state).is_err() {
                                self.stop("Cannot monitor publication", Event::Offline);
                                return;
                            }
                        }
                        changed = input.changed() => if changed.is_err() {return},
                        answer = enrollment::answer(&mut self.attempt) => {
                            self.settle(answer);
                        }
                        // Shown above, also while the window is hidden.
                        step = self.desk.next() => self.desk.take(step),
                        step = self.maker.next() => self.maker.take(step),
                        step = self.shells.next() => self.shells.take(step),
                    }
                    continue;
                }
            };
            let identity = self.identity();
            // Ends the wait, and does nothing to an attempt under way.
            let hurry = Notify::new();
            let hurried = hurry.notified();
            let connect = async move {
                tokio::select! {
                    _ = sleep_until(next) => {}
                    _ = hurried => {}
                }
                transport::connect(endpoint, identity.as_ref()).await
            };
            tokio::pin!(connect);
            let mut opened = None;
            let result = loop {
                tokio::select! {
                    changed = input.changed() => {
                        if changed.is_err() { return; }
                        let interest = input.borrow_and_update().clone();
                        self.follow(interest);
                        if !self.interest.runtime() { break Ok(End::Changed); }
                        if std::mem::take(&mut self.hurry) {
                            self.retry = 1;
                            hurry.notify_waiters();
                        }
                        if self.interest.access() {
                            self.update_history(None);
                        } else {
                            self.access = None;
                            self.history = History::default();
                        }
                        self.publish();
                    }
                    _ = files.changed() => {
                        if files.arm(&self.state).is_err() {
                            self.stop("Cannot monitor publication", Event::Offline);
                            return;
                        }
                        if discovery::discover(&self.state) != current { break Ok(End::Changed); }
                        self.update_history(None);
                        self.publish();
                    }
                    // This connection has no certificate, or one that Macus
                    // did not trust yet.
                    answer = enrollment::answer(&mut self.attempt) => {
                        if self.settle(answer) { break Ok(End::Enrolled); }
                        self.publish();
                    }
                    step = self.desk.next() => {
                        self.desk.take(step);
                        self.publish();
                    }
                    step = self.maker.next() => {
                        self.maker.take(step);
                        self.publish();
                    }
                    step = self.shells.next() => {
                        self.shells.take(step);
                        self.publish();
                    }
                    socket = &mut connect => break match socket {
                        Ok(socket) => {
                            opened = Some(Instant::now());
                            self.session(socket, endpoint, &mut input, &mut files).await
                        }
                        Err(error) => Err(error),
                    }
                }
            };
            self.joined = false;
            self.history.disconnected();
            self.roster.disconnected();
            // Out of sight nothing was read that this could interrupt.
            if self.interest.instances() {
                self.report(Report::Lost);
            }
            if self.oversized {
                self.roster.outdated(Outdated::TooLarge);
            }
            // What the attempt means was up to this connection, if it asked
            // for the list. Later the owner may have removed the certificate.
            if opened.is_some()
                && !matches!(result, Ok(End::Enrolled))
                && !self.interest.instances()
            {
                self.verifying = None;
            }
            match result {
                Ok(end) => {
                    if input.has_changed().is_err() {
                        return;
                    }
                    match end {
                        End::Closed => self.apply(Event::Offline),
                        // The reconnect after enrolling is planned. History
                        // needs to know, or it would hide its rows meanwhile.
                        End::Enrolled if !self.interest.access() => {}
                        // The app ended this itself. It is lost only if the
                        // next attempt fails. Without an earlier answer there
                        // was nothing to end, so the state stays.
                        End::Enrolled | End::Changed => {
                            if self.obs.snapshot().is_some() {
                                self.apply(Event::Rechecking);
                            }
                        }
                    }
                    next = Instant::now();
                    if end == End::Closed {
                        // The server trusts something less than before, so
                        // no earlier reason holds.
                        self.verifying = None;
                        self.refusal = None;
                        // Follow a removal at once, but never loop with a
                        // server that keeps closing, even if it answers first.
                        if opened.is_some_and(|at| at.elapsed() >= SHORT_SESSION) {
                            self.closes = 0;
                        }
                        next += closed_delay(self.closes);
                        self.closes += 1;
                        self.detail = "Checking access again".into();
                    }
                }
                Err(Failure::Transient) => {
                    self.apply(Event::Offline);
                    self.detail = "Waiting for the local gateway".into();
                    next = Instant::now() + backoff(&mut self.retry);
                }
                Err(Failure::Outdated) => {
                    // The endpoint is trusted, so saved history stays.
                    self.forget_instances();
                    self.apply(Event::Outdated);
                    self.detail = "Update Macus to see its status here".into();
                    outdated = Some((endpoint.clone(), published));
                }
                Err(failure) => {
                    rejected = Some(endpoint.clone());

                    match failure {
                        Failure::Pin => self.stop(
                            "Certificate does not match the published pin",
                            Event::Denied,
                        ),
                        Failure::Refused => {
                            self.stop("Local authorization refused or revoked", Event::Denied)
                        }
                        _ => self.stop("Unsupported gateway protocol", Event::Incompatible),
                    }
                }
            }
        }
    }
}

/// Why a session ended without a failure.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// The owner's view or the publication changed.
    Changed,
    /// Macus may trust the certificate now.
    Enrolled,
    /// The server closed a session that had the certificate. It does not say
    /// which credential was removed. The next connection does.
    Closed,
}

fn backoff(delay: &mut u64) -> Duration {
    let seconds = *delay;
    *delay = (seconds * 2).min(30);
    Duration::from_secs(seconds)
}

/// No wait after the first close, then 1 second, doubling up to 30.
fn closed_delay(closes: u32) -> Duration {
    Duration::from_secs(match closes {
        0 => 0,
        n => (1 << (n - 1).min(5)).min(30),
    })
}

const SHORT_SESSION: Duration = Duration::from_secs(10);
const HEARTBEAT: Duration = Duration::from_secs(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the details of an instance show before it is asked for.
const REST: Duration = Duration::from_millis(300);
/// How long a join of the list or of one instance may take.
const LIST_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

async fn send(socket: &mut Socket, text: Option<String>) -> Result<(), Failure> {
    if let Some(text) = text {
        timeout(REQUEST_TIMEOUT, socket.send(Message::Text(text.into())))
            .await
            .map_err(|_| Failure::Transient)?
            .map_err(|_| Failure::Transient)?;
    }
    Ok(())
}

impl Driver {
    fn frame(&mut self, event: Frame, endpoint: &Endpoint, access: bool) -> Result<(), Failure> {
        match event {
            Frame::Retry => return Err(Failure::Transient),
            // Only the list is affected. The session leaves the topic.
            Frame::Incompatible(Topic::Instances) => {
                self.refusal = None;
                self.verifying = None;
                self.roster.outdated(Outdated::Incompatible);
            }
            // Only the open instance is affected.
            Frame::Incompatible(Topic::Instance) => self.report(Report::Incompatible),
            Frame::Instance(report) => self.report(report),
            Frame::Denied(Topic::Instances) => {
                self.lose_access();
                // A reconnect does not make the last attempt's reason wrong.
                let failed = self
                    .refusal
                    .filter(|state| matches!(state, InstanceState::Failed(_)));
                self.refusal = Some(match self.verifying.take().or(failed) {
                    Some(state) => state,
                    None if self.trusted => InstanceState::Removed,
                    None => InstanceState::NotConnected,
                });
                self.roster = Roster::default();
            }
            Frame::Instances(change) => {
                self.refusal = None;
                if change != Change::Lost {
                    self.trusted = true;
                    self.verifying = None;
                }
                match change {
                    Change::Complete(instances) => self.roster.complete(instances),
                    Change::Upsert(instances) => self.roster.upsert(instances),
                    Change::Remove(keys) => self.roster.remove(&keys),
                    Change::Pending => self.roster.pending(),
                    Change::Outdated(why) => self.roster.outdated(why),
                    Change::Lost => self.roster.outdated(Outdated::Interrupted),
                }
            }
            Frame::Incompatible(_) => return Err(Failure::Protocol),
            Frame::Denied(Topic::Runtime | Topic::Instance) => return Err(Failure::Refused),
            Frame::Denied(Topic::Access) => {
                self.access_denied = Some(endpoint.clone());
                self.history = History::default();
                self.access = Some(Access {
                    source: AccessSource::Denied,
                    ..Default::default()
                });
                self.joined = false;
            }
            Frame::Runtime(value) => {
                let (snapshot, detail, restricted) =
                    runtime::snapshot(&value, endpoint.url.as_str(), self.joined)
                        .ok_or(Failure::Protocol)?;
                self.apply(Event::Authenticated(snapshot));
                self.detail = detail;
                self.restricted = restricted;
            }
            Frame::Pending | Frame::Unavailable => {
                self.apply(Event::Offline);
                self.detail = "Waiting for a current runtime snapshot".into();
            }
            Frame::Records(batch) if access => {
                self.joined = true;
                if let Some(mut current) = self
                    .obs
                    .snapshot()
                    .cloned()
                    .filter(|_| self.obs.connection() == observation::Connection::Live)
                {
                    current.access_history = true;
                    self.apply(Event::Authenticated(current));
                }
                self.update_history(Some(batch));
            }
            Frame::Records(_) => return Ok(()),
            Frame::Ack => {}
        }
        if !matches!(self.obs.connection(), observation::Connection::Connecting) {
            self.retry = 1;
        }
        Ok(())
    }

    async fn session(
        &mut self,
        mut socket: Socket,
        endpoint: &Endpoint,
        input: &mut signal::Receiver<Interest>,
        files: &mut watch::Changes,
    ) -> Result<End, Failure> {
        let mut channels = Channels::default();
        let mut heartbeat = Instant::now() + HEARTBEAT;
        let runtime_deadline = Instant::now() + REQUEST_TIMEOUT;
        let mut access_deadline = runtime_deadline;
        let mut access = false;
        // The list has its own deadline and backoff. Losing it leaves the
        // rest of the session alone.
        let mut listing = false;
        let mut list_deadline = runtime_deadline;
        let mut list_retry = 1;
        let mut rejoin: Option<Instant> = None;
        // After an unsupported message, ask again when the window has been
        // hidden. A refusal lasts until a new connection.
        let mut blocked = self.oversized;
        // The open instance has its own too, and needs the list. `due` is
        // when to ask for it next, and `None` if that has to wait for the
        // owner or a new connection.
        let mut watching = None;
        let mut watch_deadline = runtime_deadline;
        let mut watch_retry = 1;
        let mut due: Option<Instant> = None;
        let mut resting = false;
        send(&mut socket, channels.subscribe(Topic::Runtime)).await?;
        loop {
            let want = self.interest.access() && self.access_denied.is_none();
            if want != access {
                access = want;
                if want {
                    access_deadline = Instant::now() + REQUEST_TIMEOUT;
                    self.update_history(None);
                    send(&mut socket, channels.subscribe(Topic::Access)).await?;
                } else {
                    self.history = History::default();
                    self.joined = false;
                    if self.access_denied.is_none() {
                        self.access = None;
                    }
                    send(&mut socket, channels.leave(Topic::Access)).await?;
                }
                self.publish();
            }
            blocked &= self.interest.instances();
            let want = self.interest.instances() && self.presented.is_ok() && !blocked;
            if want != listing {
                listing = want;
                rejoin = None;
                if want {
                    list_deadline = Instant::now() + LIST_TIMEOUT;
                    send(&mut socket, channels.subscribe(Topic::Instances)).await?;
                } else {
                    send(&mut socket, channels.leave(Topic::Instances)).await?;
                }
                self.publish();
            }
            // Leave one instance before asking for another.
            let watched = self.watched();
            if watched != watching {
                watching = watched;
                watch_retry = 1;
                resting = self.interest.selected;
                let rest = if resting { REST } else { Duration::ZERO };
                due = watched.map(|_| Instant::now() + rest);
                send(&mut socket, channels.leave(Topic::Instance)).await?;
            } else if resting && !self.interest.selected {
                // The owner opened its page meanwhile.
                resting = false;
                due = due.map(|_| Instant::now());
            }
            // Ask only for what the current list has.
            let listed = self.visit.as_ref().filter(|visit| visit.is_listed());
            if let Some(visit) = listed
                && due.is_some_and(|due| due <= Instant::now())
            {
                due = None;
                resting = false;
                if instance::topic(visit.key()).is_some() {
                    watch_deadline = Instant::now() + LIST_TIMEOUT;
                    let join = channels.watch(visit.key());
                    send(&mut socket, join).await?;
                } else {
                    self.report(Report::BadName);
                    self.publish();
                }
            }
            let waits = due.is_some() && self.visit.as_ref().is_some_and(Visit::is_listed);
            tokio::select! {
                changed = input.changed() => {
                    let interest = input.borrow_and_update().clone();
                    self.follow(interest);
                    // There is a connection.
                    self.hurry = false;
                    if changed.is_err() || !self.interest.runtime() {
                        send(&mut socket, channels.leave(Topic::Instance)).await?;
                        send(&mut socket, channels.leave(Topic::Instances)).await?;
                        send(&mut socket, channels.leave(Topic::Access)).await?;
                        send(&mut socket, channels.leave(Topic::Runtime)).await?;
                        return Ok(End::Changed);
                    }
                    if self.interest.access() && self.access_denied.is_some() {
                        self.update_history(None);
                    }
                    // The view forgets what it hides, and a refused topic sends
                    // nothing that would show it again.
                    self.publish();
                }
                _ = files.changed() => {
                    files.arm(&self.state).map_err(|_| Failure::Transient)?;
                    if discovery::discover(&self.state).as_ref() != Ok(endpoint) { return Ok(End::Changed); }
                    if access {
                        self.update_history(None);
                        self.publish();
                    }
                }
                answer = enrollment::answer(&mut self.attempt) => {
                    if self.settle(answer) { return Ok(End::Enrolled); }
                    self.publish();
                }
                step = self.desk.next() => {
                    self.desk.take(step);
                    self.publish();
                }
                step = self.maker.next() => {
                    self.maker.take(step);
                    self.publish();
                }
                step = self.shells.next() => {
                    self.shells.take(step);
                    self.publish();
                }
                _ = sleep_until(runtime_deadline), if channels.joining(Topic::Runtime) => return Err(Failure::Transient),
                _ = sleep_until(access_deadline), if channels.joining(Topic::Access) => return Err(Failure::Transient),
                _ = sleep_until(list_deadline), if channels.joining(Topic::Instances) => {
                    send(&mut socket, channels.leave(Topic::Instances)).await?;
                    self.roster.outdated(Outdated::Interrupted);
                    rejoin = Some(Instant::now() + backoff(&mut list_retry));
                    self.publish();
                }
                _ = sleep_until(rejoin.unwrap_or(list_deadline)), if rejoin.is_some() => {
                    rejoin = None;
                    list_deadline = Instant::now() + LIST_TIMEOUT;
                    send(&mut socket, channels.subscribe(Topic::Instances)).await?;
                }
                _ = sleep_until(watch_deadline), if channels.joining(Topic::Instance) => {
                    send(&mut socket, channels.leave(Topic::Instance)).await?;
                    self.report(Report::Lost);
                    due = Some(Instant::now() + backoff(&mut watch_retry));
                    self.publish();
                }
                // Asked for above.
                _ = sleep_until(due.unwrap_or(watch_deadline)), if waits => {}
                _ = sleep_until(heartbeat) => {
                    let beat = channels.heartbeat().ok_or(Failure::Transient)?;
                    send(&mut socket, Some(beat)).await?;
                    heartbeat = Instant::now() + HEARTBEAT;
                }
                msg = socket.next() => {
                    let text = match msg {
                        Some(Ok(Message::Text(text))) => text,
                        // Phoenix disconnects revoked sockets with a normal close.
                        Some(Ok(Message::Close(Some(frame))))
                            if matches!(frame.code, CloseCode::Normal | CloseCode::Policy) =>
                        {
                            return if self.presented.is_ok() {
                                Ok(End::Closed)
                            } else {
                                Err(Failure::Refused)
                            };
                        }
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                        // Only the list can be this large. Reconnect without
                        // it, or it would end every connection.
                        Some(Err(SocketError::Capacity(_))) if listing => {
                            self.oversized = true;
                            return Err(Failure::Transient);
                        }
                        _ => return Err(Failure::Transient),
                    };
                    let Some(event) = channels.receive(&text) else {
                        if channels.protocol_error() { return Err(Failure::Protocol); }
                        continue;
                    };
                    match event {
                        Frame::Instances(Change::Lost) => {
                            rejoin = Some(Instant::now() + backoff(&mut list_retry));
                        }
                        Frame::Denied(Topic::Instances) | Frame::Incompatible(Topic::Instances) => {
                            blocked = true;
                        }
                        Frame::Instance(Report::Lost | Report::Busy | Report::Refused) => {
                            due = Some(Instant::now() + backoff(&mut watch_retry));
                        }
                        Frame::Incompatible(Topic::Instance) => {
                            send(&mut socket, channels.leave(Topic::Instance)).await?;
                        }
                        _ => {}
                    }
                    self.frame(event, endpoint, access)?;
                    if self.roster.is_current() {
                        list_retry = 1;
                    }
                    if self.visit.as_ref().is_some_and(Visit::is_live) {
                        watch_retry = 1;
                    }
                    self.publish();
                }
            }
        }
    }
}

#[cfg(test)]
mod instance_tests;
#[cfg(test)]
pub(crate) mod instances_tests;
#[cfg(test)]
mod tests;
