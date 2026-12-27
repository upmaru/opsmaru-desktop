//! Creating one instance through the native Incus API, with this app's
//! certificate and never the owner's credential. One click sends one request,
//! and nothing sends it again: Incus downloads the image, creates the instance
//! and starts it in one operation. What became of a lost answer is found out
//! by reading. A mark that only this request has tells its instance from one
//! that another client made.
use crate::{
    actions::{
        INSTANCE_LIMIT, Job, OPERATION_LIMIT, Patience, Progress, accepted, encoded, follow, get,
        metadata, path, refusal, spawn,
    },
    discovery::Endpoint,
    http::{self, Reply, Revision},
    identity::{Identity, Store},
    transport,
};
use futures_util::StreamExt;
use observation::{
    CREATION_PROJECT, CreationOutcome, CreationStage, Creations, Defaults, DownloadProgress, Extra,
    Facts, IMAGE_SERVER, Image, InstanceKind, Instances, Message, Obstacle, Order, Unsent,
};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use tokio::{
    sync::{mpsc, watch as signal},
    task::JoinSet,
    time::{Instant, sleep, sleep_until, timeout},
};
use tokio_tungstenite::tungstenite;

/// The setting that holds the mark. Incus stores `user.*` as it is.
const MARK: &str = "user.macus.request";

/// The most one event may hold. A larger one ends the progress.
const EVENT_LIMIT: usize = 1 << 20;

/// How long each part may take.
#[derive(Clone, Copy)]
struct Pace {
    /// All reads for the form, or before sending, or one read afterwards.
    read: Duration,
    /// Connecting to send the request. Macus was read just before.
    connect: Duration,
    /// The answer to the request.
    answer: Duration,
    /// One held wait. Incus answers after 30 seconds at the latest.
    held: Duration,
    /// The first and the longest pause before a lost wait is repeated.
    retry: (Duration, Duration),
    /// How long Macus may say nothing about a running operation.
    silence: Duration,
    /// How long to wait before looking once more for a lost request.
    again: Duration,
    /// When a download has stood still.
    still: Duration,
}

impl Pace {
    const REAL: Self = Self {
        read: Duration::from_secs(10),
        connect: Duration::from_secs(2),
        answer: Duration::from_secs(15),
        held: Duration::from_secs(40),
        retry: (Duration::from_secs(1), Duration::from_secs(30)),
        silence: Duration::from_secs(10 * 60),
        again: Duration::from_secs(15),
        still: Duration::from_secs(2 * 60),
    };
}

#[cfg(not(test))]
const PACE: Pace = Pace::REAL;
/// The real limits, so that a slow machine reaches none that a test is not
/// about. Only the pauses, which tests always wait for, are short.
#[cfg(test)]
const PACE: Pace = Pace {
    retry: (Duration::from_millis(20), Duration::from_millis(80)),
    again: Duration::from_millis(100),
    ..Pace::REAL
};

// What Macus gives a new instance

/// The default profile. The root disk goes into the request, so it is kept
/// whole here and shown nowhere.
struct Profile {
    shown: Defaults,
    root: Option<RootDisk>,
}

struct RootDisk {
    name: String,
    pool: String,
    device: BTreeMap<String, String>,
}

/// Keeps the two limits and the root disk. Every other value is dropped
/// here, since it can hold a secret.
fn profile(body: &[u8]) -> Option<Profile> {
    #[derive(Deserialize)]
    struct Reply {
        name: String,
        config: Option<Settings>,
        devices: Option<BTreeMap<String, BTreeMap<String, String>>>,
    }
    #[derive(Default, Deserialize)]
    struct Settings {
        #[serde(rename = "limits.cpu")]
        cpu: Option<String>,
        #[serde(rename = "limits.memory")]
        memory: Option<String>,
        #[serde(flatten)]
        others: BTreeMap<String, IgnoredAny>,
    }
    let reply: Reply = metadata("sync", body)?;
    if reply.name != "default" {
        return None;
    }
    let mut root = None;
    let mut others = Vec::new();
    for (name, device) in reply.devices.unwrap_or_default() {
        let field = |field: &str| device.get(field).map_or("", String::as_str);
        let is_root = field("type") == "disk" && field("path") == "/" && field("source").is_empty();
        let pool = field("pool").to_owned();
        if is_root && !matches!(&pool[..], "" | "." | "..") {
            root = Some(RootDisk { name, pool, device });
        } else {
            let kind = field("type").to_owned();
            others.push((name, kind));
        }
    }
    // One network is expected. Of several, the owner should know each.
    if others.iter().filter(|(_, kind)| kind == "nic").count() == 1 {
        others.retain(|(_, kind)| kind != "nic");
    }
    let devices = others.into_iter().map(|(name, kind)| Extra {
        name,
        device: Some(kind),
    });
    let settings = reply.config.unwrap_or_default();
    let names = settings.others.into_keys();
    let limit = |value: Option<String>| value.filter(|value| !value.is_empty());
    let shown = Defaults {
        root_disk: root.is_some(),
        cpu: limit(settings.cpu),
        memory: limit(settings.memory),
        extras: devices
            .chain(names.map(|name| Extra { name, device: None }))
            .collect(),
    };
    Some(Profile { shown, root })
}

/// The bytes that are free in a storage pool.
fn free(body: &[u8]) -> Option<u64> {
    #[derive(Deserialize)]
    struct Resources {
        space: Space,
    }
    #[derive(Deserialize)]
    struct Space {
        /// Incus leaves it out at zero.
        #[serde(default)]
        used: u64,
        total: u64,
    }
    let Resources { space } = metadata("sync", body)?;
    Some(space.total.saturating_sub(space.used))
}

/// Whether Incus can run virtual machines. It names only the drivers that
/// work, such as `lxc | qemu`.
fn machines(body: &[u8]) -> Option<bool> {
    #[derive(Deserialize)]
    struct Server {
        environment: Environment,
    }
    #[derive(Deserialize)]
    struct Environment {
        driver: String,
    }
    let Server { environment } = metadata("sync", body)?;
    let mut drivers = environment.driver.split('|').map(str::trim);
    Some(drivers.any(|driver| driver == "qemu"))
}

/// What the request depends on. It is read for the form and again right
/// before sending.
struct Survey {
    profile: Profile,
    /// Of the whole profile, with every value that is dropped.
    revision: Revision,
    free: u64,
}

impl Survey {
    fn offer(&self, machines: bool) -> Offer {
        let facts = Facts {
            machines,
            defaults: self.profile.shown.clone(),
            free: self.free,
        };
        Offer {
            facts,
            revision: self.revision.clone(),
        }
    }
}

/// What one click agrees to. The form shows the facts. The revision stands
/// for what the profile gives besides them, such as the folder behind the
/// name of a disk. It stays in memory and in this file.
#[derive(Clone)]
pub struct Offer {
    facts: Facts,
    revision: Revision,
}

/// Only what the form shows.
#[cfg(test)]
impl std::fmt::Debug for Offer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.facts.fmt(f)
    }
}

/// One connection to read from, until a deadline.
struct Reader<'a> {
    endpoint: &'a Endpoint,
    identity: &'a Identity,
    deadline: Instant,
}

impl Reader<'_> {
    async fn get(&self, path: &str) -> Option<Reply> {
        let Self {
            endpoint,
            identity,
            deadline,
        } = self;
        get(endpoint, identity, path, INSTANCE_LIMIT, *deadline).await
    }

    /// The body of an answer with status 200.
    async fn body(&self, path: &str) -> Option<Vec<u8>> {
        let reply = self.get(path).await?;
        reply.body.filter(|_| reply.status == 200)
    }

    /// Without a revision a change could go unnoticed, so then nothing was
    /// read.
    async fn survey(&self) -> Option<Survey> {
        let reply = self.get("/1.0/profiles/default?project=default").await?;
        let revision = reply.revision?;
        let profile = profile(&reply.body.filter(|_| reply.status == 200)?)?;
        let free = match &profile.root {
            Some(root) => {
                let pool = encoded(&root.pool);
                let path = format!("/1.0/storage-pools/{pool}/resources");
                free(&self.body(&path).await?)?
            }
            None => 0,
        };
        Some(Survey {
            profile,
            revision,
            free,
        })
    }

    async fn offer(&self) -> Option<Offer> {
        let machines = machines(&self.body("/1.0").await?)?;
        Some(self.survey().await?.offer(machines))
    }
}

// The request

/// What the image is called on the server.
fn alias(image: Image) -> &'static str {
    match image {
        Image::Debian => "debian/trixie",
        Image::Ubuntu => "ubuntu/resolute",
        Image::Alpine => "alpine/3.25",
    }
}

/// A new random UUID for one click.
fn mark() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let digits = hex::encode(bytes);
    let parts = [0..8, 8..12, 12..16, 16..20, 20..32].map(|part| &digits[part]);
    Some(parts.join("-"))
}

/// The only body there is. Everything in it is from the lists of the app,
/// besides the name, the mark and the root disk of the default profile.
fn body(order: &Order, mark: &str, profile: &Profile) -> Option<String> {
    let root = profile.root.as_ref()?;
    let size = order.kind.size();
    let mut disk = root.device.clone();
    disk.insert("size".into(), format!("{}GiB", size.disk));
    let mut config = BTreeMap::from([(MARK, mark.to_owned())]);
    if let Some(cpus) = size.cpus.filter(|_| profile.shown.cpu.is_none()) {
        config.insert("limits.cpu", cpus.to_string());
    }
    if let Some(memory) = size.memory.filter(|_| profile.shown.memory.is_none()) {
        config.insert("limits.memory", format!("{memory}GiB"));
    }
    let kind = match order.kind {
        InstanceKind::Container => "container",
        InstanceKind::Machine => "virtual-machine",
    };
    let body = json!({
        "name": order.name.text(),
        "type": kind,
        "start": true,
        "profiles": ["default"],
        "source": {
            "type": "image",
            "mode": "pull",
            "protocol": "simplestreams",
            "server": format!("https://{IMAGE_SERVER}"),
            "alias": alias(order.image),
        },
        "config": config,
        "devices": {&root.name: disk},
    });
    Some(body.to_string())
}

fn create(endpoint: &Endpoint, body: &str) -> String {
    format!(
        "POST /1.0/instances?project={CREATION_PROJECT} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        endpoint.authority(),
        body.len()
    )
}

// Progress. It is for show only, and no result depends on it.

/// What an event of this operation says, `None` for any other. The stream
/// carries the operations of every client, so the ID is read first and
/// nothing is kept of the others.
fn stage(event: &str, id: &str) -> Option<CreationStage> {
    #[derive(Deserialize)]
    struct Event<T> {
        metadata: T,
    }
    #[derive(Deserialize)]
    struct Whose {
        id: String,
    }
    #[derive(Deserialize)]
    struct Operation {
        metadata: Option<Details>,
    }
    #[derive(Default, Deserialize)]
    struct Details {
        download_progress: Option<String>,
        progress: Option<Unpacking>,
    }
    #[derive(Deserialize)]
    struct Unpacking {
        stage: String,
    }
    let whose: Event<Whose> = serde_json::from_str(event).ok()?;
    if whose.metadata.id != id {
        return None;
    }
    let ours: Event<Operation> = serde_json::from_str(event).ok()?;
    let details = ours.metadata.metadata.unwrap_or_default();
    let unpacking = details.progress.map(|progress| progress.stage);
    if unpacking.as_deref() == Some("create_instance_from_image_unpack") {
        return Some(CreationStage::Creating);
    }
    Some(match details.download_progress.as_deref() {
        None => CreationStage::Preparing,
        // A few kilobytes that come before the image.
        Some(text) if text.starts_with("metadata: ") => CreationStage::Preparing,
        Some(text) => match download(text) {
            Some(progress) if progress.percent == 100 => CreationStage::Creating,
            progress => CreationStage::Downloading {
                progress,
                still: false,
            },
        },
    })
}

/// Incus 7.0.2 words it `rootfs: 42% (3.10MB/s)`.
fn download(text: &str) -> Option<DownloadProgress> {
    let (percent, speed) = text.strip_prefix("rootfs: ")?.split_once("% (")?;
    let speed = speed.strip_suffix(')')?;
    let digits = percent.bytes().all(|byte| byte.is_ascii_digit());
    let percent = percent.parse().ok().filter(|n| digits && *n <= 100)?;
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'/');
    let known = speed.ends_with("B/s") && speed.len() <= 16 && speed.bytes().all(plain);
    known.then(|| DownloadProgress {
        percent,
        speed: speed.into(),
    })
}

/// Report the progress of the operation until the stream ends.
async fn watch(
    endpoint: &Endpoint,
    identity: &Identity,
    id: &str,
    pace: Pace,
    report: impl Fn(CreationStage),
) {
    const EVENTS: &str = "/1.0/events?type=operation&project=default";
    let unnumbered = CreationStage::Downloading {
        progress: None,
        still: false,
    };
    let connect = transport::connect_native(endpoint, identity, EVENTS, EVENT_LIMIT);
    let Ok(Ok(mut events)) = timeout(pace.read, connect).await else {
        return report(unnumbered);
    };
    let percent = |stage: &CreationStage| match stage {
        CreationStage::Downloading {
            progress: Some(progress),
            still,
        } => Some((progress.percent, *still)),
        _ => None,
    };
    let mut now = CreationStage::Preparing;
    let mut moved = Instant::now();
    loop {
        let moves = percent(&now).is_some_and(|(_, still)| !still);
        let event = tokio::select! {
            event = events.next() => event,
            () = sleep_until(moved + pace.still), if moves => {
                if let CreationStage::Downloading { still, .. } = &mut now {
                    *still = true;
                }
                report(now.clone());
                continue;
            }
        };
        let text = match event {
            Some(Ok(tungstenite::Message::Text(text))) => text,
            Some(Ok(_)) => continue,
            Some(Err(_)) | None => break,
        };
        let Some(mut next) = stage(&text, id) else {
            continue;
        };
        match (percent(&now), &mut next) {
            (
                Some((before, stood)),
                CreationStage::Downloading {
                    progress: Some(progress),
                    still,
                },
            ) if progress.percent == before => *still = stood,
            _ => moved = Instant::now(),
        }
        if next != now {
            now = next;
            report(now.clone());
        }
    }
    // The last number would soon be wrong.
    if now != CreationStage::Creating {
        report(unnumbered);
    }
}

// Finding out

/// The operation that creates an instance with this name now, if there is
/// one. It can be of another client.
fn running(body: &[u8], name: &str) -> Option<Option<String>> {
    #[derive(Deserialize)]
    struct Operation {
        id: String,
        class: String,
        description: String,
        status_code: i64,
        resources: Option<Resources>,
    }
    #[derive(Deserialize)]
    struct Resources {
        instances: Option<Vec<String>>,
    }
    // Grouped by status.
    let groups: BTreeMap<String, Vec<Operation>> = metadata("sync", body)?;
    let wanted = format!("/1.0/instances/{name}");
    let creates = |operation: &Operation| {
        let instances = operation
            .resources
            .as_ref()
            .and_then(|r| r.instances.as_ref());
        // A copy names the new instance first and its source second.
        let new = instances.and_then(|names| names.first());
        operation.class == "task"
            && operation.description == "Creating instance"
            && operation.status_code < 200
            && new.is_some_and(|new| new.split('?').next() == Some(&wanted[..]))
    };
    let mut operations = groups.into_values().flatten();
    let found = operations.find(creates).map(|operation| operation.id);
    Some(found.filter(|id| crate::actions::is_uuid(id)))
}

/// Whose instance has the name.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
enum Owner {
    /// It has the mark of this request.
    Ours,
    Another,
    Nobody,
    /// Macus did not say.
    Unread,
}

fn owner(reply: Option<Reply>, name: &str, mark: &str) -> Owner {
    #[derive(Deserialize)]
    struct Instance {
        name: String,
        config: Option<Settings>,
    }
    #[derive(Deserialize)]
    struct Settings {
        #[serde(rename = "user.macus.request")]
        mark: Option<String>,
    }
    let body = match reply {
        Some(Reply { status: 404, .. }) => return Owner::Nobody,
        Some(Reply {
            status: 200,
            body: Some(body),
            ..
        }) => body,
        _ => return Owner::Unread,
    };
    match metadata::<Instance>("sync", &body) {
        Some(instance) if instance.name == name => {
            let found = instance.config.and_then(|config| config.mark);
            match found.as_deref() == Some(mark) {
                true => Owner::Ours,
                false => Owner::Another,
            }
        }
        _ => Owner::Unread,
    }
}

// The work

#[cfg_attr(test, derive(Debug))]
enum Step {
    /// Macus gives something else than the form shows.
    Differs(Offer),
    Stage(CreationStage),
    Ended(CreationOutcome),
}

/// One click, from the last reads to the result.
struct Work {
    /// The installation. Its address can change while it restarts.
    place: signal::Receiver<Endpoint>,
    identity: Arc<Identity>,
    order: Order,
    /// What the owner agreed to.
    offer: Offer,
    mark: String,
    /// Whether the list allows to send.
    current: signal::Receiver<bool>,
    steps: mpsc::UnboundedSender<Step>,
    pace: Pace,
}

impl Work {
    async fn carry_out(mut self) {
        let outcome = match self.send().await {
            Ok(id) => self.accepted(&id).await,
            Err(Some(outcome)) => outcome,
            Err(None) => self.find_out().await,
        };
        self.report(Step::Ended(outcome));
    }

    fn report(&self, step: Step) {
        let _ = self.steps.send(step);
    }

    /// Check once more and send the one request. The error is the outcome, or
    /// `None` if Macus may have the request.
    async fn send(&mut self) -> Result<String, Option<CreationOutcome>> {
        let no = |why| Err(Some(CreationOutcome::NotSent(why)));
        let endpoint = self.place.borrow().clone();
        let reader = Reader {
            endpoint: &endpoint,
            identity: &self.identity,
            deadline: Instant::now() + self.pace.read,
        };
        let Some(survey) = reader.survey().await else {
            return no(Unsent::Obstacle(Obstacle::Unread));
        };
        let offer = survey.offer(self.offer.facts.machines);
        let changed = offer.revision != self.offer.revision
            || offer.facts.defaults != self.offer.facts.defaults;
        let lack = offer.facts.lack(self.order.kind);
        if changed || lack.is_some() {
            self.report(Step::Differs(offer));
            return no(lack
                .filter(|_| !changed)
                .map_or(Unsent::Changed, Unsent::Obstacle));
        }
        let name = path(&self.order.name.key(), "");
        let taken = match &name {
            Some(path) => reader.get(path).await.map(|reply| reply.status),
            None => None,
        };
        match taken {
            Some(404) => {}
            Some(200) => return no(Unsent::Obstacle(Obstacle::Taken)),
            _ => return no(Unsent::Obstacle(Obstacle::Unread)),
        }
        let Some(body) = body(&self.order, &self.mark, &survey.profile) else {
            return no(Unsent::Obstacle(Obstacle::NoRootDisk));
        };
        let connect = transport::connect_tls(&endpoint, Some(&self.identity));
        let Ok(Ok(stream)) = timeout(self.pace.connect, connect).await else {
            return no(Unsent::NoConnection);
        };
        if !*self.current.borrow() {
            return no(Unsent::Obstacle(Obstacle::NotCurrent));
        }
        self.report(Step::Stage(CreationStage::Sending));
        let request = create(&endpoint, &body);
        let deadline = Instant::now() + self.pace.answer;
        match http::exchange(stream, &request, OPERATION_LIMIT, deadline).await {
            Some(Reply {
                status: 202,
                body: Some(body),
                ..
            }) => accepted(&body).ok_or(None),
            Some(Reply {
                status: 400..500,
                body,
                ..
            }) => {
                let message = body.and_then(|body| refusal(&body));
                Err(Some(CreationOutcome::Refused(message)))
            }
            // Even an error from the gateway does not say whether Incus has
            // the request.
            _ => Err(None),
        }
    }

    /// Follow the operation of this request to its end.
    async fn accepted(&mut self, id: &str) -> CreationOutcome {
        match self.follow(id).await {
            Some(Progress::Success) => CreationOutcome::Done,
            Some(Progress::Failure(error)) => {
                let message = Message::new(&error);
                match self.owner().await {
                    Owner::Ours => CreationOutcome::NotStarted(message),
                    Owner::Nobody => CreationOutcome::NotCreated(message),
                    Owner::Another => CreationOutcome::MadeByAnother(message),
                    Owner::Unread => CreationOutcome::Failed(message),
                }
            }
            _ => self.find_out().await,
        }
    }

    /// Wait for the end as long as Macus says that the operation runs, and
    /// show its progress meanwhile.
    async fn follow(&mut self, id: &str) -> Option<Progress> {
        self.report(Step::Stage(CreationStage::Preparing));
        let endpoint = self.place.borrow().clone();
        let steps = self.steps.clone();
        let report = move |stage| {
            let _ = steps.send(Step::Stage(stage));
        };
        let progress = watch(&endpoint, &self.identity, id, self.pace, report);
        let patience = Patience {
            held: self.pace.held,
            retry: self.pace.retry,
            until: Instant::now() + self.pace.silence,
            renewed: Some(self.pace.silence),
        };
        let end = follow(
            &mut self.place,
            &self.identity,
            CREATION_PROJECT,
            id,
            patience,
        );
        tokio::pin!(progress, end);
        let mut watching = true;
        loop {
            tokio::select! {
                end = &mut end => return end,
                () = &mut progress, if watching => watching = false,
            }
        }
    }

    async fn read(&self, path: &str) -> Option<Reply> {
        let endpoint = self.place.borrow().clone();
        let reader = Reader {
            endpoint: &endpoint,
            identity: &self.identity,
            deadline: Instant::now() + self.pace.read,
        };
        reader.get(path).await
    }

    async fn owner(&self) -> Owner {
        match path(&self.order.name.key(), "") {
            Some(path) => owner(self.read(&path).await, self.order.name.text(), &self.mark),
            None => Owner::Unread,
        }
    }

    /// The answer or the end was lost. Look what became of the request, and
    /// send nothing again. Operations are read first, so that one which ends
    /// in between is not missed.
    async fn find_out(&mut self) -> CreationOutcome {
        let mut followed = None;
        let mut last = false;
        loop {
            self.report(Step::Stage(CreationStage::FindingOut));
            let operations = self
                .read("/1.0/operations?recursion=1&project=default")
                .await
                .filter(|reply| reply.status == 200)
                .and_then(|reply| running(&reply.body?, self.order.name.text()));
            // One that was lost before is not followed forever.
            if let Some(Some(id)) = &operations
                && followed.as_ref() != Some(id)
            {
                followed = Some(id.clone());
                match self.follow(id).await {
                    Some(end) => return self.judge(end).await,
                    None => continue,
                }
            }
            let certain = operations.is_some_and(|running| running.is_none());
            match self.owner().await {
                Owner::Ours if certain || last => return CreationOutcome::Exists,
                Owner::Another if certain || last => return CreationOutcome::MadeByAnother(None),
                Owner::Nobody if certain && last => return CreationOutcome::NotFound,
                _ if last => return CreationOutcome::Unknown,
                _ => {}
            }
            // The request may still be on its way.
            last = true;
            sleep(self.pace.again).await;
        }
    }

    /// The end of an operation that may belong to another client. Only the
    /// mark tells, and a message of another client is not shown.
    async fn judge(&self, end: Progress) -> CreationOutcome {
        match (self.owner().await, end) {
            (Owner::Ours, Progress::Failure(error)) => {
                CreationOutcome::NotStarted(Message::new(&error))
            }
            (Owner::Ours, _) => CreationOutcome::Done,
            (Owner::Another, _) => CreationOutcome::MadeByAnother(None),
            (Owner::Nobody, Progress::Failure(_)) => CreationOutcome::NotCreated(None),
            (Owner::Nobody, _) => CreationOutcome::NotFound,
            (Owner::Unread, _) => CreationOutcome::Unknown,
        }
    }
}

// The owner's side

/// What the owner did last with the form. Numbers tell one time from the
/// next, since the driver may see only the latest state.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Wish {
    opened: u64,
    form: Option<u64>,
    checks: u64,
    /// The last click, with the ticket that it used.
    sent: Option<(u64, Order)>,
}

impl Wish {
    pub fn open(&mut self) -> u64 {
        self.opened += 1;
        self.form = Some(self.opened);
        self.opened
    }
    pub fn check(&mut self) {
        self.checks += 1;
    }
    /// Whether the ticket is a new one. A double click uses the same twice.
    pub fn send(&mut self, ticket: u64, order: Order) -> bool {
        let new = self.form.is_some() && self.sent.as_ref().is_none_or(|sent| sent.0 < ticket);
        if new {
            self.sent = Some((ticket, order));
        }
        new
    }
    pub fn close(&mut self) -> bool {
        self.form.take().is_some()
    }
}

/// The driver's part: one form and one creation at a time.
pub struct Maker {
    out: async_channel::Sender<Creations>,
    shown: Creations,
    state: Creations,
    wish: Wish,
    /// Where the creation under way finds Macus.
    place: Option<signal::Sender<Endpoint>>,
    /// Whether the list allows to send. Out of sight there is none, and the
    /// last reads have to do.
    current: signal::Sender<bool>,
    /// What the open form offers, once it shows its facts.
    offer: Option<Offer>,
    reading: Option<Job<Option<Offer>>>,
    job: Option<Job<Step>>,
}

impl Maker {
    pub fn new(out: async_channel::Sender<Creations>) -> Self {
        Self {
            out,
            shown: Creations::default(),
            state: Creations::default(),
            wish: Wish::default(),
            place: None,
            current: signal::channel(false).0,
            offer: None,
            reading: None,
            job: None,
        }
    }

    /// Carry out what the owner clicked. Do this before anything else the
    /// owner did, such as leaving the page right afterwards.
    pub fn send(
        &mut self,
        wish: &Wish,
        list: &Instances,
        endpoint: Option<&Endpoint>,
        store: &Store,
        tasks: &mut JoinSet<()>,
    ) {
        if wish.sent == self.wish.sent {
            return;
        }
        self.wish.sent.clone_from(&wish.sent);
        let Some((ticket, order)) = wish.sent.clone() else {
            return;
        };
        let offer = self.offer.clone();
        if !self.state.send(ticket, order.clone(), list) {
            return;
        }
        let reach = endpoint.cloned().zip(store.load().ok());
        let (Some(offer), Some((endpoint, identity)), Some(mark)) = (offer, reach, mark()) else {
            let why = Unsent::NoConnection;
            return self.state.finish(CreationOutcome::NotSent(why));
        };
        let (sender, place) = signal::channel(endpoint);
        self.place = Some(sender);
        self.current.send_replace(true);
        let current = self.current.subscribe();
        self.job = Some(spawn(tasks, |steps| {
            Work {
                place,
                identity: Arc::new(identity),
                order,
                offer,
                mark,
                current,
                steps,
                pace: PACE,
            }
            .carry_out()
        }));
    }

    /// Open, check or close the form.
    pub fn follow(
        &mut self,
        wish: &Wish,
        endpoint: Option<&Endpoint>,
        store: &Store,
        tasks: &mut JoinSet<()>,
    ) {
        let opened = wish.form != self.wish.form;
        let checks = wish.checks != self.wish.checks;
        (self.wish.form, self.wish.checks) = (wish.form, wish.checks);
        let reads = match wish.form {
            Some(id) if opened => {
                self.state.open(id);
                true
            }
            Some(_) => checks && self.state.check(),
            None => {
                self.state.close();
                self.reading = None;
                false
            }
        };
        if !reads {
            return;
        }
        self.offer = None;
        let Some((endpoint, identity)) = endpoint.cloned().zip(store.load().ok()) else {
            self.reading = None;
            return self.state.checked(None);
        };
        self.reading = Some(spawn(tasks, |steps| async move {
            let reader = Reader {
                endpoint: &endpoint,
                identity: &identity,
                deadline: Instant::now() + PACE.read,
            };
            let _ = steps.send(reader.offer().await);
        }));
    }

    /// The app quits. What Macus accepted goes on there.
    pub fn quit(&mut self) {
        self.reading = None;
        self.job = None;
    }

    /// The same installation, perhaps at another address.
    pub fn place(&self, endpoint: &Endpoint) {
        if let Some(place) = &self.place {
            place.send_if_modified(|place| {
                let moved = place != endpoint;
                place.clone_from(endpoint);
                moved
            });
        }
    }

    /// The instance that nothing else may be done to yet.
    pub fn making(&self) -> Option<observation::InstanceKey> {
        self.state.making()
    }

    /// Wait for the next step, or forever without work.
    pub async fn next(&mut self) -> Next {
        async fn step<S>(job: &mut Option<Job<S>>) -> Option<S> {
            match job {
                Some(job) => job.steps.recv().await,
                None => std::future::pending().await,
            }
        }
        tokio::select! {
            offer = step(&mut self.reading) => Next::Offer(offer.flatten()),
            step = step(&mut self.job) => Next::Step(step),
        }
    }

    pub fn take(&mut self, next: Next) {
        match next {
            Next::Offer(offer) => {
                self.reading = None;
                self.state
                    .checked(offer.as_ref().map(|offer| offer.facts.clone()));
                self.offer = offer;
            }
            Next::Step(Some(Step::Differs(offer))) => {
                self.state.differs(offer.facts.clone());
                // A form that was opened since keeps its own.
                let form = self.state.form.as_ref().map(|form| form.id);
                if form.is_some() && form == self.state.run.as_ref().map(|run| run.form) {
                    self.offer = Some(offer);
                }
            }
            Next::Step(Some(Step::Stage(stage))) => self.state.advance(stage),
            Next::Step(Some(Step::Ended(outcome))) => {
                self.job = None;
                self.state.finish(outcome);
            }
            // The work ended without a word.
            Next::Step(None) => {
                self.job = None;
                let sent = self.sent();
                self.state.finish(match sent {
                    true => CreationOutcome::Unknown,
                    false => CreationOutcome::NotSent(Unsent::NoConnection),
                });
            }
        }
    }

    /// Whether the request may be with Macus.
    fn sent(&self) -> bool {
        self.state.making().is_some()
    }

    /// Stop whatever is under way for good, and tell whether it was sent.
    fn end(&mut self) -> bool {
        // It may have got further than was read.
        while let Some(Ok(step)) = self.job.as_mut().map(|job| job.steps.try_recv()) {
            self.take(Next::Step(Some(step)));
        }
        self.job = None;
        self.reading = None;
        self.place = None;
        self.sent()
    }

    pub fn lose_access(&mut self) {
        let sent = self.end();
        self.state.lose_access(sent);
    }

    pub fn move_away(&mut self) {
        let sent = self.end();
        self.state.move_away(sent);
    }

    /// Show what changed.
    pub fn publish(&mut self, current: bool) {
        self.current.send_replace(current);
        if self.shown != self.state {
            self.shown = self.state.clone();
            let _ = self.out.force_send(self.state.clone());
        }
    }
}

/// What [`Maker::next`] waited for.
pub enum Next {
    Offer(Option<Offer>),
    #[expect(private_interfaces)]
    Step(Option<Step>),
}

#[cfg(test)]
#[path = "creation_tests.rs"]
mod tests;
