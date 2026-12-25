//! Starting, stopping and restarting an instance, rehearsed with invented
//! answers. The page asks and confirms as it does in the app. Nothing here
//! can reach a product.
use gpui_kit::{Context, Entity, Window};
use observation::{
    Action, Actions, Blocked, Instance, InstanceKey, InstanceState, Message, Outcome, Outdated,
    Roster, Subject, Update,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};
use workspace_ui::Workspace;

/// Statuses without an action. The review shows them after its other scenes.
pub const STATUSES: [(&str, &str); 4] = [
    ("Paused", "Frozen"),
    ("InError", "Error"),
    ("Changing", "Stopping"),
    ("UnknownStatus", "Sample status"),
];

/// How the confirmed actions end, in turn.
pub const RESULTS: [&str; 9] = [
    "Done",
    "OutOfTime",
    "Failed",
    "UnknownAccepted",
    "Unknown",
    "Refused",
    "RefusedGone",
    "NotSent",
    "NoLongerTheSame",
];

pub fn result(name: &str) -> Outcome {
    let message = |text| Message::new(text);
    match name {
        "Done" => Outcome::Done,
        "OutOfTime" => Outcome::OutOfTime { force: true },
        "Failed" => Outcome::Failed(message(
            "Failed to run: sample-tool forkstart sample-instance: exit status 1",
        )),
        "UnknownAccepted" | "Unknown" => Outcome::Unknown {
            accepted: name == "UnknownAccepted",
            status: None,
        },
        "Refused" => Outcome::Refused {
            gone: false,
            message: message("The instance is busy running a sample operation"),
        },
        "RefusedGone" => Outcome::Refused {
            gone: true,
            message: None,
        },
        "NotSent" => Outcome::NotSent(Blocked::NoConnection),
        _ => Outcome::NotSent(Blocked::Replaced),
    }
}

/// What the read before a confirmation says. Two invented instances are
/// special, and one cannot be read.
pub fn subject(instance: &Instance) -> Result<Subject, Blocked> {
    let (project, name) = instance.key();
    if name.contains("longer-than-its-column") {
        return Err(Blocked::Unreadable);
    }
    Ok(Subject {
        kind: instance.kind.clone(),
        status: instance.status.clone(),
        // 2026-11-02 09:30 UTC.
        created: UNIX_EPOCH + Duration::from_secs(1_793_611_800),
        uuid: Some("sample-uuid".into()),
        temporary: project == "sample-project",
        saved_memory: name == "sample-build",
    })
}

/// Give the page its buttons. What they ask for goes to the rehearsal.
pub fn offer(actions: &Shared, view: &mut Workspace, cx: &mut Context<Workspace>) {
    let [ask, confirm, dismiss] = std::array::from_fn(|_| actions.clone());
    view.offer_actions(
        move |instance, action| ask.borrow_mut().ask(instance, action),
        move |id| confirm.borrow_mut().confirm(id),
        move || dismiss.borrow_mut().dismiss(),
        cx,
    );
}

/// Tell the page what has changed since the last time.
pub fn pass<T: 'static>(
    actions: &Shared,
    view: &Entity<Workspace>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let changed = actions.borrow_mut().take();
    if let Some(actions) = changed {
        view.update(cx, |view, cx| view.receive_actions(actions, window, cx));
    }
}

pub type Shared = Rc<RefCell<Rehearsal>>;

/// The product, as the page sees it.
#[derive(Default)]
pub struct Rehearsal {
    actions: Actions,
    roster: Roster,
    /// What finished actions have changed.
    statuses: HashMap<InstanceKey, &'static str>,
    asked: u64,
    ended: usize,
    changed: bool,
}

impl Rehearsal {
    /// Put the changes into what the page is about to get, and follow it.
    pub fn follow(&mut self, update: &mut Update, status: Option<&'static str>) {
        let opened = update.opened.as_ref().map(|opened| opened.key.clone());
        let change = |row: &mut Arc<Instance>| {
            let key = row.key();
            let shown = status.filter(|_| opened.as_ref() == Some(&key));
            if let Some(status) = shown.or_else(|| self.statuses.get(&key).copied()) {
                Arc::make_mut(row).status = status.into();
            }
        };
        let Some(list) = &mut update.instances else {
            return;
        };
        let mut rows: Vec<_> = list.rows.iter().cloned().collect();
        let mut own = update
            .opened
            .as_mut()
            .and_then(|open| open.instance.as_mut());
        // A scene can show the open instance stopped or gone.
        if let Some(own) = &mut own {
            change(own);
        }
        for row in &mut rows {
            change(row);
            if let Some(own) = own.as_ref().filter(|own| own.key() == row.key()) {
                *row = (*own).clone();
            }
        }
        list.rows = rows.iter().cloned().collect();
        self.roster = Roster::default();
        self.roster
            .complete(rows.iter().map(|row| (**row).clone()).collect());
        if list.state != InstanceState::Current {
            self.roster.outdated(Outdated::Interrupted);
        }
        self.actions.follow(&self.roster);
        self.changed = true;
    }

    pub fn ask(&mut self, key: InstanceKey, action: Action) -> u64 {
        self.asked += 1;
        let read = self
            .actions
            .ask(self.asked, key.clone(), action, &self.roster);
        if let Some(instance) = self.roster.get(&key).filter(|_| read) {
            self.actions.checked(subject(instance));
        }
        self.changed = true;
        self.asked
    }

    pub fn confirm(&mut self, id: u64) {
        self.actions.confirm(id);
        self.changed = true;
    }

    pub fn dismiss(&mut self) {
        self.actions.dismiss();
        self.changed = true;
    }

    /// The owner opened or left an instance.
    pub fn leave(&mut self) {
        self.actions.leave();
        self.changed = true;
    }

    /// End the action under way, if there is one.
    pub fn advance(&mut self) -> bool {
        let Some(run) = self.actions.run.clone().filter(|run| run.outcome.is_none()) else {
            return false;
        };
        let mut outcome = result(RESULTS[self.ended % RESULTS.len()]);
        self.ended += 1;
        // Only a clean stop or restart can run out of time.
        if matches!(outcome, Outcome::OutOfTime { .. }) && run.action.forced().is_none() {
            outcome = Outcome::Done;
        }
        if outcome == Outcome::Done {
            let status = match run.action {
                Action::Stop | Action::ForceStop => "Stopped",
                _ => "Running",
            };
            self.statuses.insert(run.key, status);
        }
        self.actions.finish(outcome);
        self.changed = true;
        true
    }

    /// What the page does not know yet.
    pub fn take(&mut self) -> Option<Actions> {
        std::mem::take(&mut self.changed).then(|| self.actions.clone())
    }
}
