//! This Mac: what Macus is doing, the facts about it, the app's access to
//! workloads and where this copy of the app is.
use super::*;
use crate::{
    access::{UNDO, connected, describe, reason},
    installation,
    panel::Status,
    parts::{Notice, StateLabel},
    status::State,
};
use observation::{Connection, Freshness, InstanceState};

/// What the page shows, read once for each drawing.
pub(super) struct Facts {
    /// The state in words, for the live region.
    pub(super) state: String,
    /// Whether the facts are current.
    information: &'static str,
    status: Status,
    /// None if the app cannot have access at all.
    workloads: Option<Workloads>,
    check: Option<installation::Facts>,
}

struct Workloads {
    notice: Option<Notice>,
    /// Why nothing is known, without a notice.
    unknown: (&'static str, &'static str),
    /// The owner can connect, or it is under way.
    offered: bool,
    connecting: bool,
    undo: bool,
}

impl Facts {
    pub(super) fn new(workspace: &Workspace, p: Palette, cx: &App) -> Self {
        let status = Status::new(&workspace.observation, p);
        let information = match workspace.observation.freshness() {
            Freshness::Current => "Up to date",
            Freshness::Stale => "Out of date",
            Freshness::Unavailable => "Not known",
        };
        let state = format!(
            "{}. {}: {}. Information: {information}. {} {}",
            status.connection, status.health_label, status.health, status.message, workspace.detail
        );
        let workloads = workspace
            .offers_instances
            .then(|| Workloads::new(workspace, p, cx));
        Self {
            state: state.trim().to_owned(),
            information,
            status,
            workloads,
            check: workspace.check.facts(),
        }
    }

    pub(super) fn workloads_said(&self) -> String {
        let notice = self.workloads.as_ref().and_then(|w| w.notice.as_ref());
        notice.map(Notice::words).unwrap_or_default()
    }

    pub(super) fn check_said(&self) -> String {
        self.check.as_ref().map(|f| f.words()).unwrap_or_default()
    }
}

impl Workloads {
    fn new(workspace: &Workspace, p: Palette, cx: &App) -> Self {
        let projects = workspace.projects.read(cx);
        let data = projects.list();
        let state = data.as_ref().map(|data| data.state);
        let connecting = state == Some(InstanceState::Connecting);
        let notice = match (&data, state) {
            (Some(_), Some(InstanceState::NotCurrent(why))) => {
                let mut notice = connected(p);
                notice.body = format!("Macus trusts this app. {}", reason(why));
                Some(notice)
            }
            (Some(_), Some(InstanceState::Current)) => Some(connected(p)),
            (Some(data), _) => Some(describe(data, p)),
            (None, _) => None,
        };
        let live = workspace.observation.connection() == Connection::Live;
        Self {
            notice,
            unknown: match (live, workspace.visible) {
                (true, false) => (
                    "Not read now",
                    "The app reads your containers and virtual machines only while its main window shows.",
                ),
                _ => (
                    "Not known now",
                    "The app learns from Macus whether it has access. Macus has not said it yet.",
                ),
            },
            offered: data.is_some() && (connecting || projects.instances.can_connect()),
            connecting,
            undo: state == Some(InstanceState::NotConnected),
        }
    }
}

impl Settings {
    /// Move the focus on if the button that had it is gone.
    pub(super) fn keep_focus(&self, facts: &Facts, window: &mut Window, cx: &mut Context<Self>) {
        let connects = facts.workloads.as_ref().is_some_and(|w| w.offered);
        let checks = facts.check.as_ref().is_some_and(|check| check.offered);
        if (!connects && self.connect.is_focused(window))
            || (!checks && self.check_focus.is_focused(window))
        {
            window.focus(&self.tabs[self.tab as usize], cx);
        }
    }

    pub(super) fn this_mac(
        &self,
        entity: &Entity<Workspace>,
        facts: Facts,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let workspace = entity.read(cx);
        let status = facts.status;
        let state = State::of(&workspace.observation);
        let now = Row::new("state", "State")
            .beside(state.word())
            .note(status.explanation(&workspace.observation, &workspace.detail));
        let now = match workspace.detail.is_empty() {
            true => now,
            false => now.strong(workspace.detail.clone()),
        };
        let warning = workspace.check.location().and_then(|at| at.warning());
        let warning = warning.map(|warning| {
            group(
                "This copy of the app",
                [Row::new("location-warning", "Move Macus to Applications")
                    .icon(icons::WARNING, p.stale.text)
                    .note(warning)],
                p,
            )
        });
        let macus = group(
            "Macus",
            [
                now.side(div().pr(px(6.)).child(StateLabel::from(state))),
                Row::new("health", status.health_label).value(status.health),
                Row::new("connection", "Connection").value(status.connection),
                Row::new("information", "Information").value(facts.information),
            ],
            p,
        );
        let selection = group(
            "Local service",
            [
                Row::new("installation", "Installation")
                    .note(workspace.observation.installation().to_owned()),
                Row::new("target", "Target").note(status.target),
                Row::new("scope", "What this app may see").value(workspace.scope()),
            ],
            p,
        );
        let workloads = facts.workloads.map(|w| self.workloads(w, p, cx));
        let check = facts.check.map(|check| self.installation(check, p, cx));
        let groups = [warning, Some(macus), Some(selection), workloads, check];
        groups.into_iter().flatten().collect()
    }

    fn workloads(&self, shown: Workloads, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let row = match &shown.notice {
            Some(notice) => Row::new("workloads", notice.title())
                .icon(notice.icon, notice.tone.text)
                .note(notice.body.clone()),
            None => Row::new("workloads", shown.unknown.0)
                .icon(icons::NEUTRAL, p.secondary)
                .note(shown.unknown.1),
        };
        let row = match shown.undo {
            true => row.note(UNDO),
            false => row,
        };
        let row = match shown.offered {
            false => row,
            true => {
                let connect =
                    Action::new("connect-workloads", "Connect to workloads", &self.connect)
                        .disabled(shown.connecting)
                        .on_press(cx.listener(|this, _, _, cx| {
                            if let Some(workspace) = this.workspace.upgrade() {
                                let projects = workspace.read(cx).projects.clone();
                                projects.update(cx, |projects, cx| projects.connect(cx));
                            }
                        }));
                row.side(self.button(connect, &self.connect))
            }
        };
        group("Access to workloads", [row], p)
    }

    fn installation(
        &self,
        check: installation::Facts,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = check.button();
        let place = Row::new("location", "Location")
            .value(check.place)
            .note(check.guidance);
        let registration = Row::new("registration", "Registration")
            .note(format!("{}. {}", check.state, check.explanation));
        let registration = match check.offered {
            false => registration,
            true => {
                let button = Action::new("check-installation", label, &self.check_focus)
                    .disabled(check.pending)
                    .on_press(cx.listener(|this, _, _, cx| {
                        if let Some(workspace) = this.workspace.upgrade() {
                            workspace.update(cx, |view, cx| view.request_check(cx));
                        }
                    }));
                registration.side(self.button(button, &self.check_focus))
            }
        };
        let executable = check
            .executable
            .map(|path| Row::new("executable", "Registered executable").note(path));
        let rows = [Some(place), Some(registration), executable];
        group("App installation", rows.into_iter().flatten(), p)
    }
}
