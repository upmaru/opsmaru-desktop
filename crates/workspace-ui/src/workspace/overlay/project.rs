//! The cards that change a project of agents, over any page. They open from the +
//! in the sidebar and from the buttons of the project's page. The frame gives a
//! card what it knows of the project and of who has access, and keeps it up to
//! date. The product only sends what the owner wants.
use super::*;
use crate::project::agents::{Change, Read, Reading};
use observation::pairing::{Access, Agent, Standing};
use project_card::{Host, Key, Left, Outcome, Project, Question, Wish};
use std::cell::RefCell;

/// What a card is about. The + has none, because its project is not there yet.
#[derive(Clone)]
struct About {
    project: Key,
    change: Change,
}

/// What the card has from here, and so what the owner can have read.
#[derive(Clone)]
struct Given {
    /// None also if the project is gone, or if there is none yet.
    project: Option<Project>,
    /// None if nobody knows who has access.
    access: Option<Vec<(Agent, Access)>>,
}

pub(super) struct Form {
    pub(super) card: Entity<project_card::Card>,
    about: Option<About>,
    given: Rc<RefCell<Given>>,
    /// An earlier change was in doubt when the card went.
    doubted: Rc<Cell<bool>>,
}

impl Workspace {
    /// Offer the cards that open and change projects of agents: the + in the
    /// sidebar, and the buttons on the page of each project. `host` sends what
    /// the owner says yes to. `read` gets the name and the ID of a project whose
    /// page lacks its details. Answer it after it returns, with
    /// [`Self::receive_project_read`].
    ///
    /// Without this call nothing of it shows. Another installation, lost access
    /// and a lost connection end the offer, so make it again after them.
    pub fn offer_project_cards(
        &mut self,
        host: Host,
        read: impl Fn(&str, &str, Reading) + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.is_macus() || !self.is_ready() {
            return;
        }
        self.overlay.offer += 1;
        if self.overlay.projects.replace(host).is_some() {
            self.side.refresh_plus(self.overlay.offer);
        }
        let read: Read = Box::new(read);
        self.read_projects_with(read, cx);
        cx.notify();
    }

    /// The buttons of a project can open a card.
    pub(crate) fn can_change_projects(&self, cx: &App) -> bool {
        self.overlay.projects.is_some() && self.is_ready() && !self.has_lost_workloads(cx)
    }

    /// The +, if it can open a card now. That needs to know who has access,
    /// because a project is for an agent. Each offer gets its own element ID: a
    /// press on an old one that ends on a new installation must never open the
    /// card there.
    pub(crate) fn project_offer(&self, cx: &App) -> Option<usize> {
        (self.can_change_projects(cx)
            && self.visible
            && self.is_macus()
            && self.cover.is_none()
            && self.setup.is_none()
            && self.access(cx).is_some())
        .then_some(self.overlay.offer)
    }

    pub(crate) fn open_project(
        &mut self,
        offer: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project_offer(cx) == Some(offer) {
            self.show_project_card(None, window, cx);
        }
    }

    /// The owner pressed a button of the project with this ID.
    pub(crate) fn change_project(
        &mut self,
        id: &str,
        change: Change,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let projects = self.projects.read(cx);
        if projects.can_change(id, change)
            && let Some(name) = projects.agent_project_name(id)
        {
            let project = Key {
                id: id.to_owned(),
                name: name.to_owned(),
            };
            self.show_project_card(Some(About { project, change }), window, cx);
        }
    }

    /// Open a card as if the owner had pressed its button: the +, or that of
    /// the project whose page shows. False if there is no such button now. For
    /// design review only.
    pub fn rehearse_project_card(
        &mut self,
        change: Option<Change>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match change {
            None => {
                if let Some(offer) = self.project_offer(cx) {
                    self.open_project(offer, window, cx);
                }
            }
            Some(change) => {
                if let Some(id) = self.projects.read(cx).shown_agent_project() {
                    self.change_project(&id, change, window, cx);
                }
            }
        }
        self.has_card()
    }

    fn show_project_card(
        &mut self,
        about: Option<About>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.has_room(window, cx) {
            return;
        }
        let Some(host) = self.overlay.projects.clone() else {
            return;
        };
        let given = self.given(about.as_ref(), cx);
        let question = match (&about, &given.project) {
            (None, _) => Question::Open,
            (Some(about), Some(project)) => {
                let project = project.clone();
                match about.change {
                    Change::AddAgent => Question::AddAgent(project),
                    Change::RemoveAgent(agent) => Question::RemoveAgent(project, agent),
                    Change::Repository => Question::Repository(project),
                    Change::Close => Question::Close(project),
                    Change::Read => return,
                }
            }
            (Some(_), None) => return,
        };
        // Only the cards that offer the agents say anything about access, and
        // their buttons are not there while it is not known.
        let access = given.access.clone().unwrap_or_default();
        let given = Rc::new(RefCell::new(given));
        let retired = Rc::new(Cell::new(false));
        let doubted = Rc::new(Cell::new(false));
        let gone = (retired.clone(), doubted.clone());
        let host = self.guarded(host, about.clone(), given.clone(), gone, cx);
        let before = self.focus_before(window, cx);
        let card = cx.new(|cx| project_card::Card::new(question, access, host, window, cx));
        cx.subscribe_in(&card, window, |this, sender, left: &Left, window, cx| {
            if this.overlay.is(sender.entity_id()) {
                this.leave_project_card(left.clone(), window, cx);
            }
        })
        .detach();
        let form = Form {
            card: card.clone(),
            about,
            given,
            doubted,
        };
        self.show_card(&card, Card::Project(form), retired, before, cx);
    }

    fn access(&self, cx: &App) -> Option<Vec<(Agent, Access)>> {
        if !matches!(self.agents(cx), Some(ready::Known::Grants(_))) {
            return None;
        }
        let all = self.agents_with_access(cx).into_iter();
        let access = all.filter_map(|(agent, standing)| match standing {
            Standing::HasAccess { access, .. } => Some((agent, access)),
            _ => None,
        });
        Some(access.collect())
    }

    /// What is known now for this card.
    fn given(&self, about: Option<&About>, cx: &App) -> Given {
        let project = about.and_then(|about| {
            let asks = self.first.read(cx).askers(&about.project.name);
            self.projects.read(cx).for_card(&about.project, asks)
        });
        Given {
            project,
            access: self.access(cx),
        }
    }

    /// Give the open card what has changed since.
    pub(in crate::workspace) fn follow_project_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Shown {
            card: Card::Project(form),
            ..
        }) = &self.overlay.shown
        else {
            return;
        };
        let mut now = self.given(form.about.as_ref(), cx);
        // What was known last stays. The card must not say that nobody has it.
        now.access = now.access.or_else(|| form.given.borrow().access.clone());
        let last = form.given.replace(now.clone());
        form.card.update(cx, |card, cx| {
            if now.project != last.project {
                card.receive(now.project, window, cx);
            }
            if now.access != last.access {
                card.receive_access(now.access.unwrap_or_default(), window, cx);
            }
        });
    }

    /// The host of the product, for one card. A yes counts only for what the
    /// owner has read, and the page of the project hears what came of it, also
    /// after the card is closed. `gone` says whether it is, and whether an
    /// earlier change was in doubt then.
    fn guarded(
        &self,
        host: Host,
        about: Option<About>,
        given: Rc<RefCell<Given>>,
        gone: (Rc<Cell<bool>>, Rc<Cell<bool>>),
        cx: &mut Context<Self>,
    ) -> Host {
        let (view, app, source) = (cx.weak_entity(), cx.to_async(), self.overlay.source);
        let guard = move |ask: Rc<dyn Fn(Wish) -> setup::Later<Outcome>>, sends: bool| {
            let (view, app) = (view.clone(), app.clone());
            let (about, given, gone) = (about.clone(), given.clone(), gone.clone());
            Rc::new(move |wish: Wish| -> setup::Later<Outcome> {
                let (view, mut app, ask) = (view.clone(), app.clone(), ask.clone());
                let (about, (retired, doubted)) = (about.clone(), gone.clone());
                // Something newer can arrive before this goes out.
                let read = sends.then(|| given.borrow().clone());
                Box::pin(async move {
                    let refused = read.and_then(|read| {
                        let refuses = |this: &mut Self, cx: &mut Context<Self>| {
                            if retired.get() {
                                return Some(Outcome::NotSent);
                            }
                            doubted.set(this.doubts(about.as_ref(), cx));
                            this.refuses(&wish, about.as_ref(), &read, cx)
                        };
                        view.update(&mut app, refuses)
                            .unwrap_or(Some(Outcome::NotSent))
                    });
                    let outcome = match refused {
                        // Nothing went out, so an earlier doubt stays.
                        Some(outcome) if doubted.get() => return outcome,
                        Some(outcome) => outcome,
                        None => ask(wish).await,
                    };
                    if let Some(about) = about {
                        let hear = |this: &mut Self, cx: &mut Context<Self>| {
                            if this.overlay.source == source {
                                this.project_answered(&about, &outcome, retired.get(), cx);
                            }
                        };
                        view.update(&mut app, hear).ok();
                    }
                    outcome
                })
            })
        };
        Host {
            send: guard(host.send, true),
            check: guard(host.check, false),
            confirms: host.confirms,
        }
    }

    /// Why this wish cannot go out as the owner has read it.
    fn refuses(
        &self,
        wish: &Wish,
        about: Option<&About>,
        read: &Given,
        cx: &App,
    ) -> Option<Outcome> {
        let now = self.given(about, cx);
        if about.is_some() {
            let Some(project) = now.project else {
                return Some(Outcome::Gone);
            };
            if read.project.as_ref() != Some(&project) {
                return Some(Outcome::Changed(Box::new(project)));
            }
        }
        if self.doubts(about, cx) {
            return Some(Outcome::NotSent);
        }
        if let Wish::Open { agent, .. } | Wish::AddAgent { agent, .. } = wish
            && let Some(access) = &now.access
        {
            let of = |all: &[(Agent, Access)]| {
                let mut all = all.iter();
                all.find_map(|(other, access)| (other == agent).then_some(*access))
            };
            return match (of(access), of(read.access.as_deref().unwrap_or_default())) {
                (None, _) => Some(Outcome::NoAccess(*agent)),
                (now, read) if now != read => Some(Outcome::NotSent),
                _ => None,
            };
        }
        None
    }

    /// Nobody knows what an earlier change did to the project.
    fn doubts(&self, about: Option<&About>, cx: &App) -> bool {
        about.is_some_and(|about| {
            let projects = self.projects.read(cx);
            projects.is_change_unknown(&about.project.id)
        })
    }

    /// The card goes. If its wish is on the way, nobody knows yet what becomes
    /// of it.
    pub(super) fn left_project_card(&mut self, form: &Form, cx: &mut Context<Self>) {
        if let Some(About { project, change }) = &form.about
            && form.card.read(cx).is_sending()
        {
            form.doubted.set(self.doubts(form.about.as_ref(), cx));
            self.project_change_unknown(&project.id, *change, cx);
        }
    }

    /// What came of a wish for a project that is there. The page behind an open
    /// card gets the change from Macus, as every other one. If the page says
    /// that nobody knows, or if nobody saw this answer, it has to read again: an
    /// earlier reading can be from before the change.
    fn project_answered(
        &mut self,
        About { project, change }: &About,
        outcome: &Outcome,
        closed: bool,
        cx: &mut Context<Self>,
    ) {
        use Outcome::*;
        let reads = match outcome {
            Unknown => true,
            Done | Opened(_) | Changed(_) | Gone => {
                closed || self.projects.read(cx).is_change_unknown(&project.id)
            }
            Exists(_) | Refused | NoAccess(_) | NotConfirmed | NotSent => {
                return self.project_change_failed(&project.id, *change, cx);
            }
        };
        if reads {
            self.project_change_unknown(&project.id, *change, cx);
        }
    }

    /// The card says why it is not needed any more.
    fn leave_project_card(&mut self, left: Left, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.overlay.shown.as_ref();
        let quits = shown.is_some_and(|shown| shown.is_under_question(cx));
        self.close_card(cx);
        self.restore_focus(window, cx);
        match left {
            // The question before the app quits comes first.
            _ if quits => {}
            Left::Closed => {}
            Left::ForProject(key) => self.go(Place::Project(key.name), window, cx),
            Left::ForAgents => self.connect_agent(window, cx),
        }
        cx.notify();
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
pub(super) mod tests;
