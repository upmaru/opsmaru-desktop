//! Creating an instance, rehearsed with invented answers. The page asks as it
//! does in the app. Nothing here can reach a product.
use gpui_kit::{Context, Entity, Window};
use observation::{
    CreationOutcome, CreationStage, Creations, Defaults, DownloadProgress, Extra, Facts, Instance,
    InstanceKey, InstanceKind, Instances, Message, Obstacle, Order, Unsent, Update,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use workspace_ui::Workspace;

const GIB: u64 = 1 << 30;

/// What Macus says about itself while the form is open.
pub const FORMS: [&str; 8] = [
    "FormReady",
    "FormChecking",
    "FormUnread",
    "FormLimits",
    "FormExtras",
    "FormNoMachines",
    "FormNoSpace",
    "FormNoRootDisk",
];

/// How a request goes on.
pub const STAGES: [&str; 7] = [
    "Checking",
    "Sending",
    "Preparing",
    "Downloading",
    "DownloadingWithoutNumber",
    "DownloadStandsStill",
    "Creating",
];

/// How the creations end, in turn.
pub const RESULTS: [&str; 13] = [
    "Done",
    "NotStarted",
    "NotCreated",
    "MadeByAnother",
    "Failed",
    "Exists",
    "NotFound",
    "Unknown",
    "Refused",
    "NotSent",
    "Changed",
    "Taken",
    "NoSpace",
];

/// The facts of a form, `None` while they are read, `Some(None)` if that
/// failed.
pub fn facts(name: &str) -> Option<Option<Facts>> {
    let extra = |name: &str, device: Option<&str>| Extra {
        name: name.into(),
        device: device.map(Into::into),
    };
    let mut facts = Facts {
        machines: name != "FormNoMachines",
        defaults: Defaults {
            root_disk: name != "FormNoRootDisk",
            ..Default::default()
        },
        free: 24 * GIB + GIB / 2,
    };
    match name {
        "FormChecking" => return None,
        "FormUnread" => return Some(None),
        "FormLimits" => {
            facts.defaults.cpu = Some("2".into());
            facts.defaults.memory = Some("2GiB".into());
        }
        "FormExtras" => {
            facts.defaults.extras = vec![
                extra("sample-projects", Some("disk")),
                extra("limits.processes", None),
            ];
        }
        "FormNoSpace" => facts.free = 3 * GIB,
        _ => {}
    }
    Some(Some(facts))
}

pub fn stage(name: &str) -> CreationStage {
    let at = |percent, speed: &str| DownloadProgress {
        percent,
        speed: speed.into(),
    };
    let download = |progress, still| CreationStage::Downloading { progress, still };
    match name {
        "Checking" => CreationStage::Checking,
        "Sending" => CreationStage::Sending,
        "Preparing" => CreationStage::Preparing,
        "Downloading" => download(Some(at(42, "3.10MB/s")), false),
        "DownloadingWithoutNumber" => download(None, false),
        "DownloadStandsStill" => download(Some(at(57, "12.40kB/s")), true),
        "FindingOut" => CreationStage::FindingOut,
        _ => CreationStage::Creating,
    }
}

pub fn result(name: &str) -> CreationOutcome {
    use CreationOutcome::*;
    let message = Message::new;
    match name {
        "Done" => Done,
        "NotStarted" => NotStarted(message(
            "Failed to run: sample-tool forkstart sample-instance: exit status 1",
        )),
        "NotCreated" => NotCreated(message(
            "Failed getting image: Get \"https://images.example.invalid/sample\": sample network failure",
        )),
        "MadeByAnother" => MadeByAnother(None),
        "Failed" => Failed(message("The sample operation was cancelled")),
        "Exists" => Exists,
        "NotFound" => NotFound,
        "Unknown" => Unknown,
        "Refused" => Refused(message("The sample limit of instances is reached")),
        "NotSent" => NotSent(Unsent::NoConnection),
        "Changed" => NotSent(Unsent::Changed),
        "Taken" => NotSent(Unsent::Obstacle(Obstacle::Taken)),
        _ => NotSent(Unsent::Obstacle(Obstacle::NoSpace {
            free: 3 * GIB,
            needed: 5 * GIB,
        })),
    }
}

/// Give the page its form. What it asks for goes to the rehearsal.
pub fn offer(creation: &Shared, view: &mut Workspace, cx: &mut Context<Workspace>) {
    let [open, check, close, create] = std::array::from_fn(|_| creation.clone());
    view.offer_creation(
        move || open.borrow_mut().open(),
        move || check.borrow_mut().check(),
        move || close.borrow_mut().close(),
        move |ticket, order| create.borrow_mut().create(ticket, order),
        cx,
    );
}

/// Tell the page what has changed since the last time.
pub fn pass<T: 'static>(
    creation: &Shared,
    view: &Entity<Workspace>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let changed = creation.borrow_mut().take();
    if let Some(state) = changed {
        view.update(cx, |view, cx| view.receive_creations(state, window, cx));
    }
}

pub type Shared = Rc<RefCell<Rehearsal>>;

/// The product, as the page sees it.
#[derive(Default)]
pub struct Rehearsal {
    state: Creations,
    /// The list that the page has.
    list: Option<Instances>,
    /// What was made here.
    made: Vec<Instance>,
    forms: u64,
    form: usize,
    stage: usize,
    ended: usize,
    changed: bool,
}

impl Rehearsal {
    /// Put what was made into the list that the page is about to get.
    pub fn follow(&mut self, update: &mut Update) {
        let Some(list) = &mut update.instances else {
            return;
        };
        if list.state == observation::InstanceState::Current {
            let mut rows: Vec<_> = list.rows.iter().cloned().collect();
            rows.extend(self.made.iter().cloned().map(Arc::new));
            rows.sort_by_key(|row| row.key());
            list.rows = rows.into_iter().collect();
        }
        list.making = self.state.making();
        self.list = Some(list.clone());
        self.changed = true;
    }

    /// An instance that was made here.
    pub fn made(&self, key: &InstanceKey) -> Option<Instance> {
        self.made.iter().find(|made| made.key() == *key).cloned()
    }

    /// What **Next scenario** shows now, while it is about a new instance.
    pub fn scene(&self) -> Option<&'static str> {
        if self.state.is_running() {
            Some(STAGES[self.stage])
        } else {
            self.state.form.as_ref().map(|_| FORMS[self.form])
        }
    }

    fn open(&mut self) -> u64 {
        self.forms += 1;
        self.form = 0;
        self.state.open(self.forms);
        self.answer();
        self.forms
    }

    /// The invented Macus answers at once.
    fn answer(&mut self) {
        if let Some(facts) = facts(FORMS[self.form]) {
            self.state.checked(facts);
        } else {
            let id = self.state.form.as_ref().map(|form| form.id);
            self.state.open(id.unwrap_or_default());
        }
        self.changed = true;
    }

    fn check(&mut self) {
        if self.state.check() {
            self.form = 0;
            self.answer();
        }
    }

    fn close(&mut self) {
        self.state.close();
        self.changed = true;
    }

    fn create(&mut self, ticket: u64, order: Order) {
        if let Some(list) = &self.list
            && self.state.send(ticket, order, list)
        {
            self.stage = 0;
        }
        self.changed = true;
    }

    /// Go on with the request under way, or with what the open form shows.
    pub fn advance(&mut self) -> bool {
        self.changed = true;
        if !self.state.is_running() {
            if self.state.form.is_none() {
                return false;
            }
            self.form = (self.form + 1) % FORMS.len();
            self.answer();
            return true;
        }
        let outcome = result(RESULTS[self.ended % RESULTS.len()]);
        // Nothing was sent, or it was refused at once.
        let early = matches!(
            outcome,
            CreationOutcome::NotSent(_) | CreationOutcome::Refused(_)
        );
        self.stage += 1;
        if self.stage < STAGES.len() && !(early && self.stage > 1) {
            self.state.advance(stage(STAGES[self.stage]));
            return true;
        }
        self.ended += 1;
        let order = self.state.run.as_ref().map(|run| run.order.clone());
        let started = !matches!(outcome, CreationOutcome::NotStarted(_));
        if let Some(order) = order
            && matches!(
                outcome,
                CreationOutcome::Done | CreationOutcome::NotStarted(_) | CreationOutcome::Exists
            )
        {
            let (project, name) = order.name.key();
            self.made.push(Instance {
                project,
                name,
                kind: match order.kind {
                    InstanceKind::Container => "container".into(),
                    InstanceKind::Machine => "virtual-machine".into(),
                },
                status: if started { "Running" } else { "Stopped" }.into(),
                image: Some(order.image.title().into()),
            });
        }
        self.state.finish(outcome);
        true
    }

    /// What the page does not know yet.
    pub fn take(&mut self) -> Option<Creations> {
        std::mem::take(&mut self.changed).then(|| self.state.clone())
    }
}
