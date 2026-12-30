//! What Macus says about a project that agents have: who has it, what each can
//! do there, and what its containers may use together. The product supplies
//! it, and the page of every other project stays without it.
//!
//! The page shows only what it was given. A button hands the wish of the owner
//! to the product. It changes nothing here, and shows no result by itself.
use super::*;
use crate::{
    access::agent_name,
    request::{Normal, Source},
};
use observation::{
    is_dockers,
    pairing::{Access, Agent},
};

mod view;
mod words;

/// What the owner wants to change in a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    AddAgent,
    RemoveAgent(Agent),
    Repository,
    Close,
    /// Nothing. Read the project again.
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Member {
    agent: Agent,
    /// None until it is confirmed that the agent can work there.
    access: Option<Access>,
    normal: Option<Normal>,
}

/// What the containers of a project may use together. None if one of them has
/// no limit, because no number is true then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Use {
    containers: u64,
    memory: Option<u64>,
    disk: Option<u64>,
}

/// A project that agents have. [`Workspace::agent_project`] begins one.
#[derive(Clone, PartialEq, Eq)]
pub struct AgentProject {
    name: String,
    /// The owner made it, and not Macus.
    own: bool,
    /// Where the work is, and the agent that says so. Without one it was the
    /// owner.
    source: Option<(Source, Option<Agent>)>,
    members: Vec<Member>,
    uses: Option<Use>,
    waiting: u64,
    /// It is not in Incus any more. With the command that makes it again.
    gone: Option<Option<String>>,
    age: Age,
}

impl AgentProject {
    fn new(name: String) -> Self {
        Self {
            name,
            own: false,
            source: None,
            members: Vec::new(),
            uses: None,
            waiting: 0,
            gone: None,
            age: Age::Current,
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

    /// So many containers wait for the owner.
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

    /// It is not in Incus any more. `command` makes it again, empty.
    pub fn gone(mut self, command: Option<String>) -> Self {
        self.gone = Some(command);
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

type Press = Rc<dyn Fn(&str, Change)>;

/// The controls of the agents and of the project, and what they are about.
pub(super) struct Board {
    projects: Vec<AgentProject>,
    press: Option<Press>,
    /// One for each of [`Agent::ALL`].
    remove: [FocusHandle; 3],
    add: FocusHandle,
    repository: FocusHandle,
    close: FocusHandle,
    read: FocusHandle,
    /// Of the details of the project.
    scroll: ScrollHandle,
    /// Of the agents below a list, which scrolls itself.
    below: ScrollHandle,
    /// The control that had the focus when this was drawn.
    focused: Option<FocusHandle>,
}

impl Board {
    pub(super) fn new(cx: &mut Context<Projects>) -> Self {
        let handle = || cx.focus_handle().tab_stop(true);
        Self {
            projects: Vec::new(),
            press: None,
            remove: [handle(), handle(), handle()],
            add: handle(),
            repository: handle(),
            close: handle(),
            read: handle(),
            scroll: ScrollHandle::new(),
            below: ScrollHandle::new(),
            focused: None,
        }
    }

    fn remove(&self, agent: Agent) -> &FocusHandle {
        let at = Agent::ALL.iter().position(|other| *other == agent);
        &self.remove[at.expect("every agent")]
    }

    fn handle(&self, change: Change) -> &FocusHandle {
        match change {
            Change::AddAgent => &self.add,
            Change::RemoveAgent(agent) => self.remove(agent),
            Change::Repository => &self.repository,
            Change::Close => &self.close,
            Change::Read => &self.read,
        }
    }
}

impl Projects {
    /// The open project, if agents have it.
    fn for_agents(&self) -> Option<&AgentProject> {
        let name = self.instances.project();
        // Whatever Macus says, these are never for agents.
        if name == CREATION_PROJECT || is_dockers(name) {
            return None;
        }
        self.agents.projects.iter().find(|p| p.name == name)
    }

    /// The details of the open project show at the right, or those of an
    /// instance in their place.
    pub(super) fn has_details(&self) -> bool {
        self.instances.beside.is_some() || self.for_agents().is_some()
    }

    /// Macus says that the open project is gone, and the list has nothing of it.
    pub(super) fn is_gone(&self) -> bool {
        let gone = self.for_agents().is_some_and(|p| p.gone.is_some());
        gone && !self.instances.shows_rows()
    }

    fn age(&self, project: &AgentProject) -> Age {
        match self.connection {
            Connection::Live => project.age,
            _ => Age::LastKnown,
        }
    }

    /// What the page offers for the open project, in the order of its controls.
    /// The buttons of the project give way to the details of an instance.
    fn offers(&self) -> Vec<Change> {
        let Some(project) = self.for_agents().filter(|_| self.agents.press.is_some()) else {
            return Vec::new();
        };
        let aside = self.instances.beside().is_some();
        let old = self.age(project) == Age::MayBeOld && !aside;
        let read = old.then_some(Change::Read);
        if self.is_gone() {
            return Vec::from_iter(read);
        }
        let members = project.members.iter();
        let mut offers: Vec<_> = members.map(|m| Change::RemoveAgent(m.agent)).collect();
        offers.push(Change::AddAgent);
        offers.extend(read);
        if !project.own && !aside {
            offers.extend([Change::Repository, Change::Close]);
        }
        offers
    }

    /// The controls that can go away.
    pub(super) fn agent_handles(&self) -> Vec<FocusHandle> {
        let offers = self.offers().into_iter();
        offers
            .map(|change| self.agents.handle(change).clone())
            .collect()
    }

    /// Last known values cannot be changed. The product decides about the rest.
    fn wish(&self, change: Change) {
        let project = self
            .for_agents()
            .filter(|_| self.offers().contains(&change));
        if let Some(project) = project
            && self.age(project) != Age::LastKnown
            && let Some(press) = &self.agents.press
        {
            press(&project.name, change);
        }
    }
}

/// What the product says about the projects of agents.
impl Workspace {
    /// Begin to describe a project of agents, for
    /// [`Self::receive_agent_projects`].
    pub fn agent_project(name: impl Into<String>) -> AgentProject {
        AgentProject::new(name.into())
    }

    /// Show these as the projects of agents, in place of those before. Without
    /// this call the page of every project has neither agents nor limits.
    pub fn receive_agent_projects(&mut self, all: Vec<AgentProject>, cx: &mut Context<Self>) {
        self.projects.update(cx, |projects, cx| {
            projects.agents.projects = all;
            cx.notify();
        });
    }

    /// Offer to change the projects of agents. `press` gets the name of the
    /// project and what the owner chose. Without this call there are no buttons.
    pub fn offer_agent_projects(
        &mut self,
        press: impl Fn(&str, Change) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.projects.update(cx, |projects, cx| {
            projects.agents.press = Some(Rc::new(press));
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
