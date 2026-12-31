//! What Macus says about a project that agents have: who has it, what each can
//! do there, and what its containers may use together. The product supplies
//! it, and the page of every other project stays without it.
//!
//! The page shows only what it was given. A button asks the frame for its card.
//! It changes nothing here, and shows no result by itself.
use super::*;
use crate::{
    access::agent_name,
    request::{Normal, Source},
};
use observation::{
    is_dockers,
    pairing::{Access, Agent},
};
use std::collections::HashMap;

mod view;
mod waiting;
pub(super) mod words;

/// What the owner wants to change in a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    AddAgent,
    RemoveAgent(Agent),
    Repository,
    Close,
    /// Nothing. Read the project.
    Read,
}

/// How much the values of a project can be trusted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Age {
    #[default]
    Current,
    /// The project changed after its limits were read. Its agents are current.
    MayBeOld,
    /// Macus stopped answering.
    LastKnown,
    /// Macus answers again, and has not said anything about projects since.
    Returned,
    /// Its agents are current. The rest is not here, and nobody asked for it.
    Unread,
    /// Nobody knows whether Macus did this. The rest is as it was before.
    Unsure(Change),
}

/// How far the owner's visit to a page has got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    /// The owner opened the page, or does that next.
    Opened,
    /// The product was asked for the details.
    Asked,
    Over,
}

#[derive(Clone, PartialEq, Eq)]
struct Member {
    agent: Agent,
    /// None until it is confirmed that the agent can work there.
    access: Option<Access>,
    normal: Option<Normal>,
}

/// What the containers of a project may use together. None if one of them has
/// no limit, because no number is true then.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Use {
    containers: u64,
    memory: Option<u64>,
    disk: Option<u64>,
}

/// A project that agents have. [`Workspace::agent_project`] begins one. It has
/// no `Debug`, so that its repository and its limits reach no log.
#[derive(Clone, PartialEq, Eq)]
pub struct AgentProject {
    name: String,
    /// What tells it from another project that has the same name later.
    id: String,
    /// The owner made it, and not Macus.
    own: bool,
    /// Where the work is, and the agent that says so. Without one it was the
    /// owner.
    source: Option<(Source, Option<Agent>)>,
    members: Vec<Member>,
    uses: Option<Use>,
    /// How many containers wait for the owner. None of them is an instance.
    waiting: u64,
    /// It is not in Incus any more.
    gone: bool,
    /// Makes it again.
    command: Option<String>,
    age: Age,
    /// Only what the sidebar and the page need at first is left.
    stripped: bool,
}

impl AgentProject {
    fn new(name: String, id: String) -> Self {
        Self {
            name,
            id,
            own: false,
            source: None,
            members: Vec::new(),
            uses: None,
            waiting: 0,
            gone: false,
            command: None,
            age: Age::Current,
            stripped: false,
        }
    }

    /// The repository or folder that it is for. An agent said so, or the owner
    /// if there is none. Nothing checks it.
    pub fn source(mut self, source: Source, said: Option<Agent>) -> Self {
        self.source = Some((source, said));
        self
    }

    /// An agent that has it. `access` is none until it is confirmed.
    pub fn agent(mut self, agent: Agent, access: Option<Access>, normal: Option<Normal>) -> Self {
        self.members.retain(|member| member.agent != agent);
        self.members.push(Member {
            agent,
            access,
            normal,
        });
        self
    }

    /// What its containers may use together, in bytes. None if one of them has
    /// no limit.
    pub fn uses(mut self, containers: u64, memory: Option<u64>, disk: Option<u64>) -> Self {
        self.uses = Some(Use {
            containers,
            memory,
            disk,
        });
        self
    }

    /// So many containers were asked for, and the owner has not answered. None
    /// is an instance or ever shown as one. Only their number is known here:
    /// the name that an agent wants is in the sealed preview, which nothing
    /// opens before the owner opens the card.
    pub fn waiting(mut self, containers: u64) -> Self {
        self.waiting = containers;
        self
    }

    /// The owner made it, and not Macus. It has no repository, and the app can
    /// neither give it one nor close it.
    pub fn made_by_owner(mut self) -> Self {
        self.own = true;
        self
    }

    /// It is not in Incus any more. `command` makes it again, empty. This
    /// holds until the product says something else, whatever the list has.
    pub fn gone(mut self, command: Option<String>) -> Self {
        (self.gone, self.command) = (true, command);
        self
    }

    /// It changed after its limits were read.
    pub fn may_be_old(mut self) -> Self {
        self.age = Age::MayBeOld;
        self
    }

    /// Macus stopped answering.
    pub fn last_known(mut self) -> Self {
        self.age = Age::LastKnown;
        self
    }

    /// Drop what may be in memory only while the page shows it: the
    /// repository, the command and the limits. The agents and how many
    /// containers wait stay, because Macus says those without a reading.
    fn strip(&mut self) {
        self.source = None;
        self.command = None;
        self.uses = None;
        for member in &mut self.members {
            member.normal = None;
        }
        self.stripped = true;
    }

    /// Its limits are here.
    fn is_read(&self) -> bool {
        self.uses.is_some()
    }

    /// The page needs more than it has.
    fn lacks(&self) -> bool {
        self.stripped || !self.gone && !self.is_read()
    }

    /// The largest total of a normal. Each covers the whole project, so they
    /// do not add up.
    fn total(&self, of: impl Fn(&Normal) -> u64) -> Option<u64> {
        let normals = self.members.iter().filter_map(|m| m.normal.as_ref());
        normals.map(of).max()
    }

    fn has(&self, agent: Agent) -> bool {
        self.members.iter().any(|member| member.agent == agent)
    }
}

/// Pass this back with the answer to this one read. A later visit, catalog
/// or request supersedes it, even if the name and ID are the same.
pub struct Reading(Rc<()>);

pub(crate) type Read = Box<dyn Fn(&str, &str, Reading)>;

/// The controls of the agents and of the project, and what they are about.
pub(super) struct Board {
    projects: Vec<AgentProject>,
    /// An empty reply is as complete as one that names projects.
    has_catalog: bool,
    /// Reads one of them. Without it the page offers nothing.
    read: Option<Read>,
    /// The ID of the project that is read.
    pending: Option<(String, Rc<()>)>,
    /// By the ID of a project, the last change that Macus did not confirm. Only
    /// a later reading of that project ends it.
    unsure: HashMap<String, Change>,
    visit: Visit,
    /// Counts the projects that the controls were for. A press that began on
    /// one of them is none on the next.
    turn: u64,
    controls: Controls,
    /// Of the details of the project.
    scroll: ScrollHandle,
    /// Of the agents below a list, which scrolls itself.
    below: ScrollHandle,
    /// The control that had the focus when this was drawn.
    focused: Option<FocusHandle>,
}

struct Controls {
    /// One for each of [`Agent::ALL`].
    remove: [FocusHandle; 3],
    add: FocusHandle,
    repository: FocusHandle,
    close: FocusHandle,
    read: FocusHandle,
}

impl Controls {
    fn new(cx: &mut Context<Projects>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            remove: [handle(), handle(), handle()],
            add: handle(),
            repository: handle(),
            close: handle(),
            read: handle(),
        }
    }
}

impl Board {
    pub(super) fn new(cx: &mut Context<Projects>) -> Self {
        Self {
            projects: Vec::new(),
            has_catalog: false,
            read: None,
            pending: None,
            unsure: HashMap::new(),
            visit: Visit::Opened,
            turn: 0,
            controls: Controls::new(cx),
            scroll: ScrollHandle::new(),
            below: ScrollHandle::new(),
            focused: None,
        }
    }

    /// The owner may no longer see any of it, and nothing here reaches the
    /// product that it came from.
    pub(super) fn clear(&mut self) {
        self.projects.clear();
        self.has_catalog = false;
        self.read = None;
        self.pending = None;
        self.unsure.clear();
        self.visit = Visit::Over;
        self.turn += 1;
        self.focused = None;
    }

    pub(super) fn has_any(&self) -> bool {
        !self.projects.is_empty()
    }

    /// The page does not show any more, until the owner opens it. The names
    /// stay for the sidebar.
    pub(super) fn forget(&mut self) {
        self.projects.iter_mut().for_each(AgentProject::strip);
        self.pending = None;
        self.visit = Visit::Opened;
    }

    /// The owner came to the page or chose it again.
    pub(super) fn open(&mut self) {
        // Navigation can replace controls between mouse down and mouse up.
        self.turn += 1;
        // Choosing this page again keeps the read the owner already requested.
        // Leaving it clears the request in forget().
        if self.pending.is_none() {
            self.visit = Visit::Opened;
        }
    }

    /// Nobody sees the window. It can show again without the owner.
    pub(super) fn hide(&mut self) {
        self.forget();
        self.visit = Visit::Over;
    }

    /// The connection is there or not. What the board has can be old after it
    /// was gone for a moment.
    pub(super) fn follow(&mut self, connection: Connection) {
        if connection != Connection::Live {
            for project in &mut self.projects {
                project.age = Age::Returned;
            }
            self.pending = None;
        }
    }

    /// A reading that began before the change says nothing about it.
    fn doubt(&mut self, id: &str, change: Change) {
        self.unsure.insert(id.to_owned(), change);
        if self.pending.take_if(|(read, _)| read == id).is_some() {
            self.visit = Visit::Over;
        }
    }

    fn handle(&self, change: Change) -> &FocusHandle {
        let controls = &self.controls;
        match change {
            Change::AddAgent => &controls.add,
            Change::RemoveAgent(agent) => {
                let at = Agent::ALL.iter().position(|other| *other == agent);
                &controls.remove[at.expect("every agent")]
            }
            Change::Repository => &controls.repository,
            Change::Close => &controls.close,
            Change::Read => &controls.read,
        }
    }
}

/// Whatever Macus says, these are never for agents.
fn is_other(project: &str) -> bool {
    project == CREATION_PROJECT || is_dockers(project)
}

impl Projects {
    /// The open project, if agents have it.
    pub(super) fn for_agents(&self) -> Option<&AgentProject> {
        self.agent_project_named(self.instances.project())
    }

    fn agent_project_named(&self, name: &str) -> Option<&AgentProject> {
        let projects = self.agents.projects.iter();
        let named = projects.filter(|p| p.name == name && !is_other(name));
        // One that is there comes before one that had the name.
        named.min_by_key(|p| p.gone)
    }

    /// The projects of agents whose page can open now, also those without an
    /// instance.
    pub(crate) fn agent_names(&self) -> impl Iterator<Item = &str> {
        use InstanceState::{Connecting, Failed, NotConnected, Removed};
        // Nothing is known for a moment after a hidden window.
        let state = self.instances.data.as_ref().map(|data| data.state);
        let opens = matches!(self.connection, Connection::Live | Connection::Stale)
            && !matches!(state, Some(NotConnected | Connecting | Failed(_) | Removed));
        let names = self.agents.projects.iter().map(|p| p.name.as_str());
        names.filter(move |name| opens && !is_other(name))
    }

    /// The details of the open project show at the right, or those of an
    /// instance in their place.
    pub(crate) fn has_details(&self) -> bool {
        self.instances.beside.is_some() || self.for_agents().is_some()
    }

    /// Macus says that the open project is gone. Rows of it are older than
    /// that, so they change nothing.
    pub(super) fn is_gone(&self) -> bool {
        self.gone_from_incus(self.instances.project())
    }

    pub(crate) fn gone_from_incus(&self, name: &str) -> bool {
        self.agent_project_named(name).is_some_and(|p| p.gone)
    }

    fn age(&self, project: &AgentProject) -> Age {
        match self.connection {
            Connection::Live if matches!(project.age, Age::Returned | Age::LastKnown) => {
                project.age
            }
            Connection::Live if let Some(change) = self.agents.unsure.get(&project.id) => {
                Age::Unsure(*change)
            }
            Connection::Live if project.lacks() && self.agents.visit == Visit::Over => Age::Unread,
            Connection::Live => project.age,
            _ => Age::LastKnown,
        }
    }

    /// What the page offers for the open project, in the order of its controls.
    /// The buttons of the project give way to the details of an instance.
    fn offers(&self) -> Vec<Change> {
        let Some(project) = self.for_agents().filter(|_| self.agents.read.is_some()) else {
            return Vec::new();
        };
        let aside = self.instances.beside().is_some();
        let old = matches!(
            self.age(project),
            Age::MayBeOld | Age::Returned | Age::Unread | Age::Unsure(_)
        );
        let read = (old && !aside).then_some(Change::Read);
        if project.gone {
            return Vec::from_iter(read);
        }
        let members = project.members.iter();
        let mut offers: Vec<_> = members.map(|m| Change::RemoveAgent(m.agent)).collect();
        // The frame lists only current grants. A waiting membership is
        // already in this project and must not be offered a second time.
        if self.facts.agents_known
            && self
                .facts
                .agents
                .iter()
                .any(|(agent, _)| !project.has(*agent))
        {
            offers.push(Change::AddAgent);
        }
        offers.extend(read);
        if !project.own && !aside {
            offers.extend([Change::Repository, Change::Close]);
        }
        offers
    }

    /// Nothing can be changed by what is only last known, or without a card.
    fn can(&self, change: Change) -> bool {
        let age = self.for_agents().map(|project| self.age(project));
        if change != Change::Read && !self.facts.can.change_projects {
            return false;
        }
        match age {
            Some(Age::Current | Age::MayBeOld | Age::Unread) => self.offers().contains(&change),
            Some(Age::Returned | Age::Unsure(_)) => {
                change == Change::Read && self.offers().contains(&change)
            }
            Some(Age::LastKnown) | None => false,
        }
    }

    /// The controls that can go away.
    pub(super) fn agent_handles(&self) -> Vec<FocusHandle> {
        let offers = self.offers().into_iter();
        offers
            .map(|change| self.agents.handle(change).clone())
            .collect()
    }

    /// The page shows the project with this ID, and offers this change of it.
    pub(crate) fn can_change(&self, id: &str, change: Change) -> bool {
        self.for_agents().is_some_and(|project| project.id == id) && self.can(change)
    }

    /// The owner pressed a control of this project.
    fn wish(&mut self, id: &str, change: Change, cx: &mut Context<Self>) {
        if self.can_change(id, change) {
            match change {
                Change::Read => self.request_details(),
                _ => cx.emit(Ask::Change(id.to_owned(), change)),
            }
        }
    }

    /// Nobody knows what became of the last change of this project.
    pub(crate) fn is_change_unknown(&self, id: &str) -> bool {
        self.agents.unsure.contains_key(id)
    }

    /// The ID of the project of agents that the page shows.
    pub(crate) fn shown_agent_project(&self) -> Option<String> {
        self.for_agents().map(|project| project.id.clone())
    }

    pub(crate) fn agent_project_name(&self, id: &str) -> Option<&str> {
        let project = self.agents.projects.iter().find(|p| p.id == id)?;
        Some(&project.name)
    }

    /// The project that a card is for, or the one that has its name now. Only
    /// with what is known to be so at this moment: what was read before the
    /// project changed can be old, and names of containers can be missing in a
    /// list that is not complete. `asks` has the agent of each request for a
    /// container in this project, if that is known.
    pub(crate) fn for_card(
        &self,
        key: &card::Key,
        asks: Option<Vec<Agent>>,
    ) -> Option<card::Project> {
        let mut projects = self.agents.projects.iter();
        let same = projects.find(|p| p.id == key.id && !p.gone);
        let project = same.or_else(|| self.agent_project_named(&key.name).filter(|p| !p.gone))?;
        let read = project.age == Age::Current && !project.stripped;
        let uses = project.uses.filter(|_| read);
        let list = self
            .list()
            .filter(|list| list.state == InstanceState::Current && !list.more);
        let names = list.map(|list| {
            let rows = list.rows.iter().filter(|row| row.project == project.name);
            Vec::from_iter(rows.map(|row| row.name.clone()))
        });
        // Either the list or the reading is behind if they do not agree.
        let names =
            names.filter(|names| uses.is_none_or(|uses| uses.containers == names.len() as u64));
        let asks = asks.filter(|asks| {
            asks.len() as u64 == project.waiting && asks.iter().all(|agent| project.has(*agent))
        });
        let waiting = |agent| match (project.waiting, &project.members[..], &asks) {
            (0, ..) => Some(0),
            (all, [_], _) => Some(all),
            (.., Some(asks)) => Some(asks.iter().filter(|other| **other == agent).count() as u64),
            _ => None,
        };
        let source = project.source.as_ref().filter(|_| read);
        Some(card::Project {
            id: project.id.clone(),
            name: project.name.clone(),
            source: source.map(|(source, _)| source.clone()),
            containers: names,
            memory: uses.and_then(|uses| uses.memory),
            disk: uses.and_then(|uses| uses.disk),
            waiting: project.waiting,
            agents: Vec::from_iter(project.members.iter().map(|member| card::Member {
                agent: member.agent,
                has_normal: read && member.normal.is_some(),
                waiting: waiting(member.agent),
            })),
        })
    }

    /// Opening the page and pressing Read again share the same guard.
    fn request_details(&mut self) {
        if let Some(project) = self.for_agents()
            && let Some(read) = &self.agents.read
        {
            let key = Rc::new(());
            read(&project.name, &project.id, Reading(key.clone()));
            self.agents.pending = Some((project.id.clone(), key));
        }
    }

    /// Macus is read only after a press of the owner. Opening the page is one,
    /// so this asks once for what the page lacks. It is none that the window
    /// shows again or that Macus answers again.
    pub(super) fn ask_for_details(&mut self) {
        if self.agents.visit != Visit::Opened {
            return;
        }
        if self.connection != Connection::Live {
            self.agents.visit = Visit::Over;
            return;
        }
        // A later change in the catalog is not a press of the owner.
        if self.agents.has_catalog && self.for_agents().is_none() {
            self.agents.visit = Visit::Over;
            return;
        }
        // Nothing can be asked before the list and the project are here.
        let project = self.for_agents().filter(|_| self.list().is_some());
        let Some(project) = project.filter(|_| self.agents.read.is_some()) else {
            return;
        };
        if project.lacks() {
            self.agents.visit = Visit::Asked;
            self.request_details();
        } else {
            self.agents.visit = Visit::Over;
        }
    }

    /// Rows that are older than the end of the project do not show, and none
    /// of them stays selected.
    fn put_rows_away(&mut self) {
        if self.instances.shows_rows() || self.instances.beside.is_some() {
            self.deselect();
            self.instances.leave();
        }
    }

    /// `visible` if Instances is in front, including an open instance.
    fn receive_agents(&mut self, all: Vec<AgentProject>, visible: bool, cx: &mut Context<Self>) {
        self.agents.pending = None;
        let id = |this: &Self| this.for_agents().map(|project| project.id.clone());
        let old = id(self);
        let had_catalog = self.agents.has_catalog;
        self.agents.has_catalog = true;
        self.agents.projects = all;
        // Macus says itself that the project is gone.
        let projects = &self.agents.projects;
        let unsure = &mut self.agents.unsure;
        unsure.retain(|id, _| projects.iter().any(|p| p.id == *id && !p.gone));
        self.agents.follow(self.connection);
        let current = id(self);
        let changed = current != old;
        let replaced = changed && old.is_some();
        if changed {
            // Whatever the owner was about to do was not for the replacement.
            self.agents.turn += 1;
            self.agents.controls = Controls::new(cx);
        }
        if replaced {
            self.deselect();
        }
        if self.has_open() && (replaced || self.is_gone()) {
            // Stop following the instance, including any shell or question.
            // The owner did not ask to open the project again.
            self.instances.leave();
            self.withdraw_action();
            self.agents.visit = Visit::Over;
        }
        // Closing the instance can uncover the recovery command. A live
        // project can have the name of a gone one. Keep only what now shows.
        let shows = visible && !self.is_inside();
        let name = self.instances.project();
        for project in &mut self.agents.projects {
            if !shows || project.name != name || current.as_ref() != Some(&project.id) {
                project.strip();
            }
        }
        // Two catalogs can arrive before the next drawing. Only the first
        // can finish opening a page whose project was not yet known.
        if shows && (self.agents.visit == Visit::Asked || (had_catalog && changed)) {
            self.agents.visit = Visit::Over;
        }
        self.after_update(cx);
    }

    fn after_update(&mut self, cx: &mut Context<Self>) {
        if self.is_gone() {
            self.put_rows_away();
        }
        cx.notify();
    }
}

/// What the product says about the projects of agents.
impl Workspace {
    /// Begin to describe a project of agents, for
    /// [`Self::receive_agent_projects`]. `id` stays the same as long as it is
    /// the same project, and another one never has it, also not under the same
    /// name.
    pub fn agent_project(name: impl Into<String>, id: impl Into<String>) -> AgentProject {
        AgentProject::new(name.into(), id.into())
    }

    /// Answer one read of the open project. Never replace the catalog with
    /// this answer, or accept it after the owner has left and returned.
    /// Report a failure with None so the owner can choose to try again.
    pub fn receive_project_read(
        &mut self,
        reading: Reading,
        answer: Option<AgentProject>,
        cx: &mut Context<Self>,
    ) {
        if !self.shows_project_page() {
            return;
        }
        self.projects.update(cx, |projects, cx| {
            let current = projects.agents.pending.as_ref();
            if !current.is_some_and(|(_, key)| Rc::ptr_eq(key, &reading.0)) {
                return;
            }
            projects.agents.pending = None;
            projects.agents.visit = Visit::Over;
            if projects.connection != Connection::Live || projects.is_inside() {
                return;
            }
            if let Some(answer) = answer
                && projects
                    .for_agents()
                    .is_some_and(|p| p.name == answer.name && p.id == answer.id)
                && let Some(entry) = projects
                    .agents
                    .projects
                    .iter_mut()
                    .find(|p| p.id == answer.id)
            {
                projects.agents.unsure.remove(&answer.id);
                *entry = answer;
            }
            projects.after_update(cx);
        });
        cx.notify();
    }

    /// Supply the complete catalog of agent projects, invalidating outstanding
    /// reads. Each entry replaces its previous details, even for the same ID.
    /// Omitted details are not carried over. If a known project is omitted,
    /// the previous ID can no longer be confirmed. Its selection, open
    /// instance and pending question end. The ordinary instance list still
    /// applies. Only an explicit [`AgentProject::gone`] overrides that list.
    /// Without this call no project has agents or limits.
    ///
    /// Only the names, the agents and what they can do are kept for a project
    /// whose page does not show. Another installation and lost access drop
    /// everything, also what [`Self::offer_project_cards`] gave.
    pub fn receive_agent_projects(&mut self, all: Vec<AgentProject>, cx: &mut Context<Self>) {
        let visible = self.shows_project_page();
        self.projects.update(cx, |projects, cx| {
            projects.receive_agents(all, visible, cx);
        });
        cx.notify();
    }

    /// Macus did not confirm this change of the project with this ID, so nobody
    /// knows whether it happened. The page says so and reads the project
    /// again. Until that worked nothing can be changed there, and the project
    /// stays as Macus reported it last. If its page does not show, nothing is
    /// read now. Reading another project changes nothing about this one.
    pub fn project_change_unknown(&mut self, id: &str, change: Change, cx: &mut Context<Self>) {
        let visible = self.shows_project_page();
        self.projects.update(cx, |projects, cx| {
            if change == Change::Read || !projects.agents.projects.iter().any(|p| p.id == id) {
                return;
            }
            projects.agents.doubt(id, change);
            let shown = projects.for_agents().is_some_and(|p| p.id == id);
            let reads = visible && !projects.is_inside();
            if shown && reads && projects.connection == Connection::Live {
                projects.request_details();
            }
            cx.notify();
        });
        cx.notify();
    }

    /// It is certain after all that this change did not happen. The project is
    /// as it was.
    pub(crate) fn project_change_failed(
        &mut self,
        id: &str,
        change: Change,
        cx: &mut Context<Self>,
    ) {
        self.projects.update(cx, |projects, cx| {
            if projects.agents.unsure.get(id) == Some(&change) {
                projects.agents.unsure.remove(id);
                cx.notify();
            }
        });
    }

    fn shows_project_page(&self) -> bool {
        self.page == Page::Instances && self.visible && self.cover.is_none() && self.setup.is_none()
    }

    /// How the page of a project gets its details. See
    /// [`Self::offer_project_cards`].
    pub(crate) fn read_projects_with(&mut self, read: Read, cx: &mut Context<Self>) {
        self.projects.update(cx, |projects, cx| {
            let board = &mut projects.agents;
            board.pending = None;
            if board.visit == Visit::Asked {
                // Replacing it is not an owner request. Offer Read again.
                board.visit = Visit::Over;
            }
            board.read = Some(read);
            cx.notify();
        });
    }

    /// Open the page of this project as if the owner had chosen it. For design
    /// review only.
    pub fn rehearse_project(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.go(place::Place::Project(name.to_owned()), window, cx);
    }
}

#[cfg(test)]
mod tests;
