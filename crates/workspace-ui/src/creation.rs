//! Creating an instance: the button, the form, and the line that says how far
//! it is and what became of it. The product reads, sends and follows. Nothing
//! here reaches it except through [`Control`].
use super::*;
use actions::{ELSEWHERE, Line, Speaker, sentences};
use gpui_kit::{
    AnyElement, Subscription,
    assets::IconName,
    component::{
        Disableable, FocusableExt, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
        progress::Progress,
        radio::{Radio, RadioGroup},
    },
};
use instances::{known, text};
use observation::{
    Creation, CreationOutcome, CreationStage, Creations, Facts, FormFacts, IMAGE_SERVER, Image,
    InstanceKind, InstanceName, InstanceState, Instances, NAME_LIMIT, NameProblem, Obstacle, Order,
    Unsent, visible,
};
use panel::Tone;
use std::rc::Rc;

const CHECK: &str = "Check that this Mac is online and that Macus has free space.";
/// The width of the names of the fields, and the height of a line.
const LABEL: f32 = 72.;
const LINE: f32 = 22.;
const NAME: f32 = 320.;
const KINDS: [InstanceKind; 2] = [InstanceKind::Container, InstanceKind::Machine];

/// How the page reaches the product.
pub(super) struct Control {
    /// Read what the form has to show, and return the number of the form.
    open: Rc<dyn Fn() -> u64>,
    check: Rc<dyn Fn()>,
    close: Rc<dyn Fn()>,
    /// Send this with the ticket of the form.
    create: Rc<dyn Fn(u64, Order)>,
}

/// What the owner chooses. It goes when they leave the form.
struct Form {
    id: u64,
    /// The product has answered about it.
    seen: bool,
    kind: InstanceKind,
    image: Image,
    name: Entity<InputState>,
    /// The name is the owner's, so it no longer follows the image.
    typed: bool,
    /// The name of a request that may still arrive.
    late: Option<String>,
    back: FocusHandle,
    /// Around the field and each group. Kit keeps the handles inside.
    parts: [FocusHandle; 3],
    check: FocusHandle,
    cancel: FocusHandle,
    send: FocusHandle,
    /// The part that the keyboard has just reached.
    reveal: Option<usize>,
    _events: Vec<Subscription>,
}

pub(super) struct Board {
    pub(super) control: Option<Control>,
    state: Creations,
    form: Option<Form>,
    /// The ticket of a click that the product has not answered.
    waiting: Option<u64>,
    /// The owner has dismissed the result.
    read: bool,
    create: FocusHandle,
    open: FocusHandle,
    again: FocusHandle,
    dismiss: FocusHandle,
    /// The steps of this creation that were said.
    heard: Vec<String>,
    speaker: Speaker,
}

// Words

/// Rounded down, so that too little never looks like enough.
fn gib(bytes: u64) -> String {
    let tenths = u128::from(bytes) * 10 / (1 << 30);
    match tenths % 10 {
        0 => format!("{} GiB", tenths / 10),
        rest => format!("{}.{rest} GiB", tenths / 10),
    }
}

fn problem(why: NameProblem) -> String {
    match why {
        NameProblem::Empty => "Enter a name.".into(),
        NameProblem::Capital => "Use lowercase letters only.".into(),
        NameProblem::Character => "Use only lowercase letters, digits and hyphens.".into(),
        NameProblem::Start => "Start the name with a letter.".into(),
        NameProblem::End => "A name cannot end with a hyphen.".into(),
        NameProblem::TooLong => format!("Use at most {NAME_LIMIT} characters."),
    }
}

/// Why the form cannot be sent, or why nothing was sent.
fn obstacle(why: Obstacle, image: Image) -> String {
    match why {
        Obstacle::NoAccess => "Macus does not trust this app with workloads.".into(),
        Obstacle::NotCurrent => "The list of instances is not current.".into(),
        Obstacle::Busy => "Macus is still creating another instance.".into(),
        Obstacle::Reading => "Checking Macus…".into(),
        Obstacle::Unread => "The app could not check Macus.".into(),
        Obstacle::NoRootDisk => {
            "Your default profile has no root disk, so there is no place for an instance.".into()
        }
        Obstacle::NoMachines => "This Mac cannot run virtual machines inside Macus.".into(),
        Obstacle::ContainerOnly => format!("{} is offered as a container only.", image.title()),
        Obstacle::NoSpace { free, needed } => format!(
            "Macus has {} of free space. This instance needs {}.",
            gib(free),
            gib(needed)
        ),
        Obstacle::Taken => "Another instance has this name. Choose another one.".into(),
    }
}

fn unsent(why: Unsent, image: Image) -> String {
    let reason = match why {
        Unsent::Obstacle(why) => obstacle(why, image),
        Unsent::Changed => {
            "Your default profile has changed. Check what the instance gets now.".into()
        }
        Unsent::NoConnection => "The app could not reach Macus.".into(),
        Unsent::OtherInstallation => "Another installation was selected.".into(),
    };
    sentences([reason, "Nothing was sent.".into()])
}

fn joined(parts: &[String]) -> String {
    parts.join(" and ")
}

/// What the new instance gets. A limit of the default profile comes first.
fn size(kind: InstanceKind, facts: Option<&Facts>) -> String {
    let size = kind.size();
    let defaults = facts.map(|facts| &facts.defaults);
    let cpu = defaults.and_then(|defaults| defaults.cpu.as_deref());
    let memory = defaults.and_then(|defaults| defaults.memory.as_deref());
    let count = |n: &str| match n.bytes().all(|byte| byte.is_ascii_digit()) {
        true if n == "1" => "1 CPU".to_owned(),
        true => format!("{n} CPUs"),
        // Incus also takes a range or a list of them.
        false => format!("CPUs {}", visible(n)),
    };
    let (mut own, mut given, mut open) = (vec![], vec![], vec![]);
    match (cpu, size.cpus) {
        (Some(cpu), _) => given.push(count(cpu)),
        (None, Some(cpus)) => own.push(count(&cpus.to_string())),
        (None, None) => open.push("CPUs".to_owned()),
    }
    match (memory, size.memory) {
        (Some(memory), _) => given.push(format!("{} of memory", visible(memory))),
        (None, Some(memory)) => own.push(format!("{memory} GiB of memory")),
        (None, None) => open.push("memory".to_owned()),
    }
    let disk = format!("{} GiB of disk", size.disk);
    let first = match own.is_empty() {
        true => format!("{disk}."),
        false => format!("{disk}, {}.", joined(&own)),
    };
    let sentence = |parts: &[String], text: String| match parts.is_empty() {
        true => String::new(),
        false => text,
    };
    let given = sentence(
        &given,
        format!("{}, from your default profile.", joined(&given)),
    );
    let open = sentence(&open, format!("It can use all {} of Macus.", joined(&open)));
    sentences([first, given, open])
}

/// What else the default profile adds, by name only.
fn extras(facts: &Facts) -> Option<String> {
    let extras = facts.defaults.extras.iter();
    let names: Vec<_> = extras
        .map(|extra| match &extra.device {
            Some(kind) => format!("{} ({})", visible(&extra.name), visible(kind)),
            None => visible(&extra.name),
        })
        .collect();
    let all = names.join(", ");
    (!names.is_empty()).then(|| format!("Your default profile also adds: {all}."))
}

/// How far the creation is. A percentage is for the screen only.
fn under_way(run: &Creation, spoken: bool) -> String {
    let (name, image) = (run.order.name.text(), run.order.image.title());
    match &run.stage {
        CreationStage::Checking => "The app is checking Macus once more.".into(),
        CreationStage::Sending => "The app is asking Macus.".into(),
        CreationStage::Preparing => format!("Macus is getting {image} ready."),
        CreationStage::Downloading {
            progress: Some(progress),
            still,
        } if !spoken => sentences([
            format!(
                "Macus is downloading {image}: {} % at {}.",
                progress.percent, progress.speed
            ),
            match still {
                true => "The download has not moved for 2 minutes.".into(),
                false => String::new(),
            },
        ]),
        CreationStage::Downloading { .. } => format!("Macus is downloading {image}."),
        CreationStage::Creating => format!("Macus is creating {name}."),
        CreationStage::FindingOut => {
            "The answer was lost. The app is looking at what became of the request.".into()
        }
    }
}

fn line(run: &Creation, spoken: bool, p: Palette) -> Line {
    let name = run.order.name.text();
    let failed: Tone = p.denied.into();
    let doubt: Tone = p.stale.into();
    let (tone, icon, title, body, message) = match &run.outcome {
        None => (
            p.live.into(),
            IconName::Info,
            format!("Creating {name}"),
            under_way(run, spoken),
            None,
        ),
        Some(CreationOutcome::Done) => {
            let body = match run.order.kind {
                InstanceKind::Container => "",
                InstanceKind::Machine => "It may still be starting.",
            };
            (
                p.current.into(),
                IconName::CircleCheck,
                format!("{name} was created and started"),
                body.into(),
                None,
            )
        }
        Some(CreationOutcome::NotStarted(message)) => (
            failed,
            IconName::CircleX,
            format!("{name} was created but did not start"),
            sentences([
                "Start is on its page. To delete it, use incus delete.".into(),
                CHECK.into(),
            ]),
            message.clone(),
        ),
        Some(CreationOutcome::NotCreated(message)) => (
            failed,
            IconName::CircleX,
            format!("{name} was not created"),
            CHECK.into(),
            message.clone(),
        ),
        Some(CreationOutcome::MadeByAnother(message)) => (
            failed,
            IconName::CircleX,
            format!("{name} was not created"),
            "Another client made an instance with this name.".into(),
            message.clone(),
        ),
        Some(CreationOutcome::Failed(message)) => (
            failed,
            IconName::CircleX,
            format!("Creating {name} failed"),
            sentences(["The list shows whether it exists.".into(), CHECK.into()]),
            message.clone(),
        ),
        Some(CreationOutcome::NotSent(why)) => (
            failed,
            IconName::CircleX,
            format!("{name} was not created"),
            unsent(*why, run.order.image),
            None,
        ),
        Some(CreationOutcome::Refused(message)) => (
            failed,
            IconName::CircleX,
            format!("Macus refused to create {name}"),
            "Nothing was created.".into(),
            message.clone(),
        ),
        Some(CreationOutcome::Exists) => (
            doubt,
            IconName::ClockAlert,
            format!("{name} exists"),
            "Macus did not say whether everything worked.".into(),
            None,
        ),
        Some(CreationOutcome::NotFound) => (
            doubt,
            IconName::ClockAlert,
            format!("Macus does not show {name}"),
            "The app did not send the request again.".into(),
            None,
        ),
        Some(CreationOutcome::Unknown) => (
            doubt,
            IconName::ClockAlert,
            format!("It is not known whether {name} was created"),
            "The app did not send the request again. The list shows it once it is current.".into(),
            None,
        ),
    };
    let known = run.outcome == Some(CreationOutcome::NotSent(Unsent::OtherInstallation));
    let body = match run.elsewhere && !known {
        // The list is now of another installation.
        true if run.outcome == Some(CreationOutcome::Unknown) => sentences([
            "The app did not send the request again.".into(),
            ELSEWHERE.into(),
        ]),
        true => sentences([body, ELSEWHERE.into()]),
        false => body,
    };
    Line {
        tone,
        icon,
        title,
        body,
        message,
    }
}

/// Whether the owner can go on with the instance.
fn opens(run: &Creation) -> bool {
    use CreationOutcome::*;
    !run.elsewhere && matches!(run.outcome, Some(Done | NotStarted(_) | Exists))
}

/// Whether the owner can try the same once more.
fn repeats(run: &Creation) -> bool {
    use CreationOutcome::*;
    !run.elsewhere
        && matches!(
            run.outcome,
            Some(NotCreated(_) | MadeByAnother(_) | Failed(_) | NotSent(_) | Refused(_) | NotFound)
        )
}

/// A field with its name before it.
fn field(name: &'static str, p: Palette) -> gpui_kit::Div {
    div().flex().items_start().gap(px(theme::GAP)).child(
        div()
            .flex_shrink_0()
            .w(px(LABEL))
            .text_color(rgb(p.secondary))
            .child(name),
    )
}

/// A fact that the owner agrees to with the click.
fn fact(name: &'static str, id: &'static str, value: &str, p: Palette) -> impl IntoElement + use<> {
    field(name, p).child(
        div()
            .id(id)
            .debug_selector(|| id.into())
            .role(Role::Group)
            .aria_label(format!("{name}: {value}"))
            .flex_1()
            .min_w_0()
            .child(value.to_owned()),
    )
}

impl Form {
    fn name(&self, cx: &App) -> Result<InstanceName, NameProblem> {
        InstanceName::new(&self.name.read(cx).value())
    }

    /// Fills the part that the keyboard has just reached, and shows it whole.
    fn in_view(
        &self,
        part: usize,
        scroll: &gpui_kit::ScrollHandle,
    ) -> Option<impl IntoElement + use<>> {
        (self.reveal == Some(part)).then(|| step::bring_into_view(scroll))
    }
}

impl Board {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            control: None,
            state: Creations::default(),
            form: None,
            waiting: None,
            read: false,
            create: handle(),
            open: handle(),
            again: handle(),
            dismiss: handle(),
            heard: Vec::new(),
            speaker: Speaker::default(),
        }
    }

    /// The form takes the place of the list.
    pub(super) fn has_form(&self) -> bool {
        self.form.is_some()
    }

    /// Forget the form, and tell the product.
    pub(super) fn drop_form(&mut self) -> bool {
        let left = self.form.take().is_some();
        if left && let Some(control) = &self.control {
            (control.close)();
        }
        left
    }

    /// The creation to show, unless the owner has read its result.
    fn run(&self) -> Option<&Creation> {
        self.state.run.as_ref().filter(|_| !self.read)
    }

    /// What the product says about the open form.
    fn ready(&self) -> Option<&observation::CreationForm> {
        let form = self.form.as_ref()?;
        self.state.form.as_ref().filter(|ours| ours.id == form.id)
    }

    fn facts(&self) -> Option<&Facts> {
        match &self.ready()?.facts {
            FormFacts::Ready(facts) => Some(facts),
            _ => None,
        }
    }

    /// The click on this form is being carried out.
    fn is_sending(&self) -> bool {
        let form = self.form.as_ref().map(|form| form.id);
        let run = self.state.run.as_ref();
        self.waiting.is_some()
            || run.is_some_and(|run| run.outcome.is_none() && Some(run.form) == form)
    }

    /// What stands in the way, besides the name.
    fn hurdle(&self, list: &Instances) -> Option<Obstacle> {
        let form = self.form.as_ref()?;
        // Until the product knows this form, it may talk about the last one.
        match self.ready() {
            Some(_) => self.state.hurdle(form.kind, form.image, list),
            None => Some(Obstacle::Reading),
        }
    }

    /// What is wrong with the name.
    fn name_problem(&self, list: &Instances, cx: &App) -> Option<String> {
        let form = self.form.as_ref()?;
        match form.name(cx) {
            Err(why) => Some(problem(why)),
            Ok(name) => {
                let key = name.key();
                let taken = list.rows.iter().any(|row| row.key() == key);
                taken.then(|| obstacle(Obstacle::Taken, form.image))
            }
        }
    }

    /// Each step once, between what the page says. An image can be fetched
    /// twice, and then a step comes back.
    pub(super) fn announce(&mut self, page: String, p: Palette) -> String {
        let step = self.run().map(|run| line(run, true, p).words());
        if let Some(step) = step.as_ref().filter(|step| !self.heard.contains(step)) {
            self.heard.push(step.clone());
        }
        let step = step.and_then(|_| self.heard.last().cloned());
        self.speaker.say(step, page)
    }
}

impl Workspace {
    /// Offer to create an instance. `open` reads what the form has to show
    /// and returns the number of the form. `check` reads it again. `close`
    /// runs when the owner leaves the form. `create` runs once, when the
    /// owner chooses **Create and start**, with the ticket of the form.
    /// Without this call nothing can be created.
    pub fn offer_creation(
        &mut self,
        open: impl Fn() -> u64 + 'static,
        check: impl Fn() + 'static,
        close: impl Fn() + 'static,
        create: impl Fn(u64, Order) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.creation.control = Some(Control {
            open: Rc::new(open),
            check: Rc::new(check),
            close: Rc::new(close),
            create: Rc::new(create),
        });
        cx.notify();
    }

    /// Show what the product says about the form and the creation.
    pub fn receive_creations(
        &mut self,
        mut state: Creations,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let board = &mut self.creation;
        let sending = board.is_sending();
        let ours = |form: &Form| state.form.as_ref().is_some_and(|open| open.id == form.id);
        // The product has the click once it runs or the form has moved on.
        let ticket = state.form.as_ref().map(|form| form.ticket);
        board.waiting = board
            .waiting
            .filter(|sent| ticket == Some(*sent) && !state.is_running());
        if board.waiting.is_some() {
            state.run = None;
        }
        let mut closed = false;
        if let Some(form) = &mut board.form {
            let open = ours(form);
            // The product closes a form that was sent, or that belongs to
            // another installation.
            closed = form.seen && !open;
            form.seen |= open;
        }
        board.state = state;
        // The result stands above the form, which may be scrolled.
        if sending && !self.creation.is_sending() {
            self.scroll.set_offset(Default::default());
        }
        if closed {
            let held = self.creation_handles();
            let focused = held.iter().any(|h| h.contains_focused(window, cx));
            self.creation.form = None;
            self.scroll.set_offset(Default::default());
            if focused {
                self.focus_list(window, cx);
            }
        }
        cx.notify();
    }

    /// Where the owner goes on after the form.
    fn focus_list(&self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.can_create() {
            true => &self.creation.create,
            false => self.focus(self.page),
        };
        window.focus(target, cx);
    }

    /// The list as the page may show it.
    fn creation_list(&self) -> Instances {
        let list = self.instances.data.clone();
        let list = list.and_then(|list| known(self.observation.connection(), list));
        list.unwrap_or(Instances {
            state: InstanceState::Waiting,
            rows: Default::default(),
            more: false,
            making: None,
        })
    }

    /// Whether the list offers the form. The app has access to workloads.
    pub(super) fn can_create(&self) -> bool {
        self.creation.control.is_some()
            && matches!(
                self.creation_list().state,
                InstanceState::Current | InstanceState::NotCurrent(_)
            )
    }

    /// What can have focus here.
    pub(super) fn creation_handles(&self) -> Vec<FocusHandle> {
        let board = &self.creation;
        if let Some(form) = &board.form {
            let mut handles = vec![form.back.clone()];
            handles.extend(form.parts.iter().cloned());
            if board
                .ready()
                .is_some_and(|ours| ours.facts == FormFacts::Failed)
            {
                handles.push(form.check.clone());
            }
            handles.extend([form.cancel.clone(), form.send.clone()]);
            return handles;
        }
        let mut handles = Vec::new();
        if self.can_create() {
            handles.push(board.create.clone());
        }
        if let Some(run) = board.run() {
            if opens(run) {
                handles.push(board.open.clone());
            }
            if repeats(run) && self.can_create() {
                handles.push(board.again.clone());
            }
            if run.outcome.is_some() {
                handles.push(board.dismiss.clone());
            }
        }
        handles
    }

    /// Where focus goes when a control of the form is gone.
    pub(super) fn creation_fallback(&self) -> Option<FocusHandle> {
        self.creation.form.as_ref().map(|form| form.back.clone())
    }

    /// Open an empty form, or one with the entries of an earlier request.
    fn open_form(&mut self, from: Option<Creation>, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.creation_list();
        let board = &mut self.creation;
        let Some(control) = &board.control else {
            return;
        };
        if board.form.is_some() || self.instances.opened.is_some() {
            return;
        }
        let id = (control.open)();
        let (kind, image, name) = match &from {
            Some(run) => (run.order.kind, run.order.image, run.order.name.clone()),
            None => {
                let image = Image::default();
                (
                    InstanceKind::default(),
                    image,
                    InstanceName::free(image, &list),
                )
            }
        };
        let late = from.as_ref().filter(|run| {
            let lost = Some(&CreationOutcome::NotFound);
            run.outcome.as_ref() == lost
        });
        let late = late.map(|run| run.order.name.text().to_owned());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name.text().to_owned()));
        let typed = cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(form) = &mut this.creation.form
                && form.name == input
            {
                form.typed = true;
                this.edited(cx);
            }
        });
        let parts: [FocusHandle; 3] = std::array::from_fn(|_| cx.focus_handle());
        let mut events = vec![typed];
        for (part, handle) in parts.iter().enumerate() {
            events.push(cx.on_focus_in(handle, window, move |this, window, cx| {
                if window.last_input_was_keyboard()
                    && let Some(form) = &mut this.creation.form
                {
                    form.reveal = Some(part);
                    cx.notify();
                }
            }));
        }
        let handle = || cx.focus_handle().tab_stop(true);
        let form = Form {
            id,
            seen: false,
            kind,
            image,
            typed: from.is_some(),
            late,
            back: handle(),
            parts,
            check: handle(),
            cancel: handle(),
            send: handle(),
            reveal: None,
            _events: events,
            name: input.clone(),
        };
        self.creation.form = Some(form);
        // The result stood next to the button, and the owner went on. A click
        // without an answer yet has no result.
        let run = self.creation.state.run.as_ref();
        if run.is_some_and(|run| run.outcome.is_some()) {
            self.creation.read = true;
        }
        self.scroll.set_offset(Default::default());
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// The owner left the form. A request that was sent goes on.
    pub(super) fn leave_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.creation.drop_form() {
            self.scroll.set_offset(Default::default());
            self.focus_list(window, cx);
            cx.notify();
        }
    }

    /// What was said about the last click on this form no longer fits the
    /// entries. The result of an earlier form stays until the owner is back.
    fn edited(&mut self, cx: &mut Context<Self>) {
        let board = &mut self.creation;
        let form = board.form.as_ref().map(|form| form.id);
        let run = board.state.run.as_ref();
        if run.is_some_and(|run| run.outcome.is_some() && Some(run.form) == form) {
            board.read = true;
        }
        cx.notify();
    }

    fn choose_kind(&mut self, kind: InstanceKind, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.creation.form {
            form.kind = kind;
            self.edited(cx);
        }
    }

    fn choose_image(&mut self, image: Image, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.creation_list();
        if let Some(form) = &mut self.creation.form {
            form.image = image;
            if !form.typed {
                let name = InstanceName::free(image, &list).text().to_owned();
                form.name
                    .update(cx, |input, cx| input.set_value(name, window, cx));
            }
            self.edited(cx);
        }
    }

    /// The owner chose **Create and start**.
    fn send_form(&mut self, cx: &mut Context<Self>) {
        let list = self.creation_list();
        let board = &mut self.creation;
        let (Some(form), Some(ready), Some(control)) = (&board.form, board.ready(), &board.control)
        else {
            return;
        };
        let Ok(name) = form.name(cx) else {
            return;
        };
        let order = Order {
            name,
            kind: form.kind,
            image: form.image,
        };
        if board.is_sending() || board.state.obstacle(&order, &list).is_some() {
            return;
        }
        let ticket = ready.ticket;
        (control.create)(ticket, order);
        // A second click finds this and sends nothing.
        board.waiting = Some(ticket);
        board.state.run = None;
        board.read = false;
        board.heard.clear();
        cx.notify();
    }

    /// **Create instance**, for the page with the list.
    pub(super) fn create_button(
        &self,
        main: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.can_create().then(|| {
            let focus = &self.creation.create;
            let button = Button::new("create-instance")
                .label("Create instance")
                .small()
                .track_focus(focus)
                .on_click(cx.listener(|this, _, window, cx| this.open_form(None, window, cx)));
            let place = div()
                .debug_selector(|| "create-instance".into())
                .flex_shrink_0();
            match main {
                // A filled button has no border for Kit's ring to color.
                true => place
                    .relative()
                    .m(px(-step::RING_GAP))
                    .p(px(step::RING_GAP))
                    .children(theme::focus_ring(focus, window, cx))
                    .child(button.primary().focus_ring(false)),
                false => place.child(button.outline()),
            }
            .into_any_element()
        })
    }

    /// The progress or the result, on the page with the list.
    pub(super) fn creation_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = palette(cx);
        let run = self.creation.run()?;
        let words = line(run, false, p);
        let name = run.order.name.text().to_owned();
        let bar = match &run.stage {
            CreationStage::Downloading {
                progress: Some(progress),
                ..
            } if run.outcome.is_none() => Some(
                div()
                    .debug_selector(|| "creation-progress".into())
                    .py_1()
                    .child(
                        Progress::new("creation-progress")
                            .accessibility_label(format!("Download of {}", run.order.image.title()))
                            .value(progress.percent.into())
                            .small(),
                    )
                    .into_any_element(),
            ),
            _ => None,
        };
        let button = |id: &'static str, label: String, spoken: String, focus: &FocusHandle| {
            let button = Button::new(id)
                .label(label)
                .accessibility_label(spoken)
                .small()
                .outline()
                .track_focus(focus);
            let place = div().debug_selector(|| id.into()).flex_shrink_0();
            (place, button)
        };
        let key = run.order.name.key();
        let list = self.creation_list();
        let row = list.rows.iter().find(|row| row.key() == key).cloned();
        let board = &self.creation;
        let open = opens(run).then(|| {
            let label = format!("Open {name}");
            let (place, button) = button("creation-open", label.clone(), label, &board.open);
            // The list can be a moment behind.
            let button = button.disabled(row.is_none()).when(row.is_none(), |b| {
                b.tooltip("Not available until the list shows it.")
            });
            let click = cx.listener(move |this, _, window, cx| {
                if let Some(row) = row.clone() {
                    this.open_listed(row, window, cx);
                }
            });
            place.child(button.on_click(click)).into_any_element()
        });
        let again = (repeats(run) && self.can_create()).then(|| {
            let label = "Back to the form".to_owned();
            let spoken = format!("Back to the form for {name}");
            let (place, button) = button("creation-again", label, spoken, &board.again);
            let run = run.clone();
            let click = cx
                .listener(move |this, _, window, cx| this.open_form(Some(run.clone()), window, cx));
            place.child(button.on_click(click)).into_any_element()
        });
        let dismiss = run.outcome.is_some().then(|| {
            let spoken = "Dismiss this result".to_owned();
            let label = "Dismiss".to_owned();
            let (place, button) = button("creation-dismiss", label, spoken, &board.dismiss);
            let click = cx.listener(|this, _, _, cx| {
                this.creation.read = true;
                cx.notify();
            });
            place.child(button.on_click(click)).into_any_element()
        });
        let buttons = open.into_iter().chain(again).chain(dismiss);
        Some(words.draw(["creation-line", "creation-detail"], bar, buttons, p))
    }

    /// The form in place of the list, and what the live region says.
    pub(super) fn creation_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, String)> {
        let p = palette(cx);
        let list = self.creation_list();
        let board = &self.creation;
        let form = board.form.as_ref()?;
        let sending = board.is_sending();
        let hurdle = board.hurdle(&list).filter(|_| !sending);
        let reason = hurdle.map(|why| obstacle(why, form.image));
        let wrong = board.name_problem(&list, cx).filter(|_| !sending);
        let why = reason.clone().or_else(|| wrong.clone());
        let announcement = why.clone().unwrap_or_default();
        let facts = board.facts();

        // The name
        let hint = match (&wrong, &form.late) {
            (Some(wrong), _) => wrong.clone(),
            (None, Some(late)) if *late == *form.name.read(cx).value() => {
                "Keep this name. If the first request still arrives, Incus makes only one instance with it.".into()
            }
            _ => format!("1 to {NAME_LIMIT} lowercase letters, digits and hyphens."),
        };
        let part = |index: usize| {
            div()
                .track_focus(&form.parts[index])
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .children(form.in_view(index, &self.scroll))
        };
        let small = |id, words: &str| text(id, words, p).text_size(px(theme::SMALL));
        let name = field("Name", p).child(
            part(0)
                .child(
                    div()
                        .debug_selector(|| "create-name".into())
                        .max_w(px(NAME))
                        .child(
                            Input::new(&form.name)
                                .aria_label("Name")
                                .small()
                                // What was sent stays on the page.
                                .disabled(sending),
                        ),
                )
                .child(
                    small("create-name-hint", &hint)
                        .when(wrong.is_some(), |s| s.text_color(rgb(p.denied.text))),
                ),
        );

        // The choices
        let machines = facts.is_none_or(|facts| facts.machines);
        let kinds = RadioGroup::horizontal("create-kind")
            .selected_index(KINDS.iter().position(|kind| *kind == form.kind))
            .child(
                Radio::new("create-container")
                    .label("Container")
                    .small()
                    .disabled(sending)
                    .debug_selector(|| "create-container".into()),
            )
            .child(
                Radio::new("create-machine")
                    .label("Virtual machine")
                    .small()
                    .disabled(sending || !machines)
                    .debug_selector(|| "create-machine".into()),
            )
            .on_change(cx.listener(|this, kind: &usize, _, cx| this.choose_kind(KINDS[*kind], cx)));
        let about = match form.kind {
            InstanceKind::Container => "Starts in seconds and shares the Linux system of Macus.",
            InstanceKind::Machine => {
                "Has its own Linux system. Slower to start and uses more memory."
            }
        };
        let kind = field("Kind", p).child(
            part(1)
                .child(
                    div()
                        .id("kind")
                        .flex()
                        .items_center()
                        .min_h(px(LINE))
                        .role(Role::Group)
                        .aria_label("Kind")
                        .child(kinds),
                )
                .child(small("create-kind-about", about))
                .when(!machines, |s| {
                    let why = obstacle(Obstacle::NoMachines, form.image);
                    s.child(small("create-no-machines", &why))
                }),
        );
        let images = RadioGroup::horizontal("create-image")
            .selected_index(Image::ALL.iter().position(|image| *image == form.image))
            .children(Image::ALL.map(|image| {
                Radio::new(image.title())
                    .label(image.title())
                    .small()
                    .disabled(sending || !image.offered_as(form.kind))
                    .debug_selector(move || format!("create-{}", image.title()))
            }))
            .on_change(cx.listener(|this, image: &usize, window, cx| {
                this.choose_image(Image::ALL[*image], window, cx)
            }));
        let left_out = Image::ALL.into_iter().find(|i| !i.offered_as(form.kind));
        let image = field("Image", p).child(
            part(2)
                .child(
                    div()
                        .id("image")
                        .flex()
                        .items_center()
                        .min_h(px(LINE))
                        .role(Role::Group)
                        .aria_label("Image")
                        .child(images),
                )
                .children(left_out.map(|image| {
                    small(
                        "create-container-only",
                        &obstacle(Obstacle::ContainerOnly, image),
                    )
                })),
        );

        // What the click agrees to
        let space = facts.filter(|facts| facts.defaults.root_disk).map(|facts| {
            let free = gib(facts.free);
            let words = format!("{free} are free in Macus. The image needs space too.");
            fact("Space", "create-space", &words, p)
        });
        let extras = facts.and_then(extras);
        let source = format!(
            "{IMAGE_SERVER}, the public image server for Incus and LXC. Macus downloads the image if it does not have it yet."
        );
        let fields = panel::group("create-form", p).child(
            div()
                .flex()
                .flex_col()
                .gap(px(theme::GAP))
                .text_size(px(theme::CONTROL))
                .child(name)
                .child(kind)
                .child(image)
                .child(fact("Size", "create-size", &size(form.kind, facts), p))
                .children(space)
                .children(extras.map(|extras| fact("Profile", "create-extras", &extras, p)))
                .child(fact("Source", "create-source", &source, p))
                .child(fact(
                    "Project",
                    "create-project",
                    observation::CREATION_PROJECT,
                    p,
                )),
        );

        // The result of the last click on this form, or of an earlier form
        let result = board.run().filter(|run| run.outcome.is_some());
        let result = result
            .map(|run| line(run, false, p).draw(["creation-line", "creation-detail"], None, [], p));
        let back = div().flex().flex_shrink_0().child(
            div().debug_selector(|| "back-to-instances".into()).child(
                Button::new("back-to-instances")
                    .icon(IconName::ArrowLeft)
                    .label("Back to Instances")
                    .small()
                    .outline()
                    .track_focus(&form.back)
                    .on_click(cx.listener(|this, _, window, cx| this.leave_form(window, cx))),
            ),
        );

        // The buttons, which stay below the form
        let check = (hurdle == Some(Obstacle::Unread)).then(|| {
            div().debug_selector(|| "create-check".into()).child(
                Button::new("create-check")
                    .label("Check again")
                    .outline()
                    .track_focus(&form.check)
                    .on_click(cx.listener(|this, _, _, _| {
                        if let Some(control) = &this.creation.control {
                            (control.check)();
                        }
                    })),
            )
        });
        let cancel = div().debug_selector(|| "create-cancel".into()).child(
            Button::new("create-cancel")
                .label("Cancel")
                .outline()
                // The click can no longer be taken back here.
                .disabled(sending)
                .track_focus(&form.cancel)
                .on_click(cx.listener(|this, _, window, cx| this.leave_form(window, cx))),
        );
        let send = div()
            .debug_selector(|| "create-send".into())
            .relative()
            .m(px(-step::RING_GAP))
            .p(px(step::RING_GAP))
            .children(theme::focus_ring(&form.send, window, cx))
            .child(
                Button::new("create-send")
                    .label("Create and start")
                    .primary()
                    .loading(sending)
                    .disabled(sending || why.is_some())
                    .track_focus(&form.send)
                    .focus_ring(false)
                    // This also describes the button to assistive technology.
                    .when_some(why, |button, why| button.tooltip(why))
                    .on_click(cx.listener(|this, _, _, cx| this.send_form(cx))),
            );
        let now = match sending {
            true => Some(match board.run() {
                Some(run) => under_way(run, false),
                None => obstacle(Obstacle::Reading, form.image),
            }),
            false => reason,
        };
        let bar = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_end()
            .gap_2()
            .border_t_1()
            .border_color(rgb(p.divider))
            .px(px(theme::GUTTER))
            .py(px(theme::GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .children(now.map(|now| text("create-reason", &now, p))),
            )
            .children(check)
            .child(cancel)
            .child(send);
        let page = div()
            .debug_selector(|| "create-page".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .id("create-panel")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(theme::GUTTER))
                    .gap(px(theme::GAP))
                    .child(back)
                    .children(result)
                    .child(fields),
            )
            .child(bar)
            .into_any_element();
        if let Some(form) = &mut self.creation.form {
            form.reveal = None;
        }
        Some((page, announcement))
    }
}

#[cfg(test)]
#[path = "creation_tests.rs"]
mod tests;
